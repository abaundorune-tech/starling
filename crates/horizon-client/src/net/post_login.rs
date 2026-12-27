//! The pinned client has two possible initial admission shapes. The 763 shape is
//! a fixture candidate only; the stable selector and protocol gates remain authoritative.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Flow {
    Configuration,
    DirectPlayFixture,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum IntroPhase {
    Configuration,
    Play,
}
impl Flow {
    pub(super) fn for_protocol(protocol: i32) -> Self {
        if protocol == 763 {
            Self::DirectPlayFixture
        } else {
            Self::Configuration
        }
    }
    pub(super) fn admitted(self) -> bool {
        // Defense in depth: no setting, environment knob or status result permits 763.
        self == Self::Configuration
    }
}
pub(super) enum Intro<L> {
    Configure,
    DirectPlay(L),
}
impl<L> Intro<L> {
    fn phase(&self) -> IntroPhase {
        match self {
            Self::Configure => IntroPhase::Configuration,
            Self::DirectPlay(_) => IntroPhase::Play,
        }
    }
}
pub(super) trait IntroIo {
    type Error;
    type LegacyJoin;
    fn acknowledge(&mut self) -> Result<(), Self::Error>;
    fn phase(&mut self, phase: IntroPhase);
    fn read_legacy_join(&mut self) -> Result<Self::LegacyJoin, Self::Error>;
    fn brand(&mut self, phase: IntroPhase) -> Result<(), Self::Error>;
    fn information(&mut self, phase: IntroPhase) -> Result<(), Self::Error>;
}
/// Run immediately after a successfully decoded LoginFinished; no Login ACK on 763.
pub(super) fn begin<I: IntroIo>(flow: Flow, io: &mut I) -> Result<Intro<I::LegacyJoin>, I::Error> {
    let next = match flow {
        Flow::Configuration => {
            io.acknowledge()?;
            io.phase(IntroPhase::Configuration);
            Intro::Configure
        }
        Flow::DirectPlayFixture => {
            io.phase(IntroPhase::Play);
            Intro::DirectPlay(io.read_legacy_join()?)
        }
    };
    io.brand(next.phase())?;
    io.information(next.phase())?;
    Ok(next)
}
pub(super) trait AdmissionIo<L> {
    type Error;
    type Registries;
    type Packet;
    fn install_writer(&mut self, phase: IntroPhase) -> Result<(), Self::Error>;
    fn configure(&mut self) -> Result<Self::Registries, Self::Error>;
    fn finish_direct_play(&mut self, first: L)
        -> Result<(Self::Registries, Self::Packet), Self::Error>;
    fn joined(&mut self, registries: Self::Registries) -> Result<(), Self::Error>;
}
/// Own the first translated Play LOGIN until Joined is accepted by the same ingress queue.
pub(super) fn admit<L, I: AdmissionIo<L>>(
    intro: Intro<L>,
    io: &mut I,
) -> Result<Option<I::Packet>, I::Error> {
    io.install_writer(intro.phase())?;
    let (registries, first) = match intro {
        Intro::Configure => (io.configure()?, None),
        Intro::DirectPlay(first) => {
            let (registries, packet) = io.finish_direct_play(first)?;
            (registries, Some(packet))
        }
    };
    io.joined(registries)?;
    Ok(first)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Default)]
    struct Io {
        calls: Vec<&'static str>,
        fail: Option<&'static str>,
    }
    impl Io {
        fn call(&mut self, step: &'static str) -> Result<(), &'static str> {
            self.calls.push(step);
            if self.fail == Some(step) {
                Err(step)
            } else {
                Ok(())
            }
        }
        fn go(&mut self, flow: Flow) -> Result<Option<u8>, &'static str> {
            let intro = begin(flow, self)?;
            admit(intro, self)
        }
    }
    impl IntroIo for Io {
        type Error = &'static str;
        type LegacyJoin = (u16, u8);
        fn acknowledge(&mut self) -> Result<(), Self::Error> {
            self.call("login_ack")
        }
        fn phase(&mut self, p: IntroPhase) {
            self.calls.push(match p {
                IntroPhase::Configuration => "early_config",
                IntroPhase::Play => "early_play",
            })
        }
        fn read_legacy_join(&mut self) -> Result<Self::LegacyJoin, Self::Error> {
            self.call("read_valid_first_login")?;
            Ok((145, 0x28))
        }
        fn brand(&mut self, p: IntroPhase) -> Result<(), Self::Error> {
            self.call(match p {
                IntroPhase::Configuration => "config_brand",
                IntroPhase::Play => "play_brand",
            })
        }
        fn information(&mut self, p: IntroPhase) -> Result<(), Self::Error> {
            self.call(match p {
                IntroPhase::Configuration => "config_information",
                IntroPhase::Play => "play_information",
            })
        }
    }
    impl AdmissionIo<(u16, u8)> for Io {
        type Error = &'static str;
        type Registries = u16;
        type Packet = u8;
        fn install_writer(&mut self, p: IntroPhase) -> Result<(), Self::Error> {
            self.call(match p {
                IntroPhase::Configuration => "writer_config",
                IntroPhase::Play => "writer_play",
            })
        }
        fn configure(&mut self) -> Result<u16, Self::Error> {
            self.call("configuration_barrier")?;
            Ok(145)
        }
        fn finish_direct_play(&mut self, first: (u16, u8)) -> Result<(u16, u8), Self::Error> {
            self.call("legacy_payload_epoch")?;
            Ok(first)
        }
        fn joined(&mut self, count: u16) -> Result<(), Self::Error> {
            assert_eq!(count, 145);
            self.call("joined_with_registries")
        }
    }
    #[test]
    fn production_never_admits_candidate() {
        assert!(!Flow::for_protocol(763).admitted());
        for protocol in 764..=777 {
            assert!(Flow::for_protocol(protocol).admitted());
        }
    }
    #[test]
    fn v764_uses_real_configuration() {
        let mut io = Io::default();
        assert_eq!(io.go(Flow::for_protocol(764)), Ok(None));
        assert_eq!(io.calls, [
            "login_ack", "early_config", "config_brand", "config_information",
            "writer_config", "configuration_barrier", "joined_with_registries",
        ]);
    }
    #[test]
    fn v763_fixture_never_uses_configuration_ids_and_buffers_login() {
        let mut io = Io::default();
        assert_eq!(io.go(Flow::DirectPlayFixture), Ok(Some(0x28)));
        assert_eq!(io.calls, [
            "early_play", "read_valid_first_login", "play_brand", "play_information",
            "writer_play", "legacy_payload_epoch", "joined_with_registries",
        ]);
    }
    #[test]
    fn bad_first_login_never_sends_introductions_or_publishes_admission() {
        let mut io = Io { fail: Some("read_valid_first_login"), ..Io::default() };
        assert_eq!(io.go(Flow::DirectPlayFixture), Err("read_valid_first_login"));
        assert_eq!(io.calls, ["early_play", "read_valid_first_login"]);
    }
    #[test]
    fn rejected_764_ack_never_changes_phase() {
        let mut io = Io { fail: Some("login_ack"), ..Io::default() };
        assert_eq!(io.go(Flow::Configuration), Err("login_ack"));
        assert_eq!(io.calls, ["login_ack"]);
    }
    #[test]
    fn rejected_play_brand_prevents_info_and_writer_install() {
        let mut io = Io { fail: Some("play_brand"), ..Io::default() };
        assert_eq!(io.go(Flow::DirectPlayFixture), Err("play_brand"));
        assert_eq!(io.calls, ["early_play", "read_valid_first_login", "play_brand"]);
    }
    #[test]
    fn writer_error_prevents_legacy_payload_epoch_and_joined() {
        let mut io = Io { fail: Some("writer_play"), ..Io::default() };
        assert_eq!(io.go(Flow::DirectPlayFixture), Err("writer_play"));
        assert_eq!(io.calls.last(), Some(&"writer_play"));
        assert!(!io.calls.contains(&"joined_with_registries"));
    }
    #[test]
    fn required_payload_failure_never_joins() {
        let mut io = Io { fail: Some("legacy_payload_epoch"), ..Io::default() };
        assert_eq!(io.go(Flow::DirectPlayFixture), Err("legacy_payload_epoch"));
        assert!(!io.calls.contains(&"joined_with_registries"));
    }
    #[test]
    fn rejected_joined_never_releases_first_packet() {
        let mut io = Io { fail: Some("joined_with_registries"), ..Io::default() };
        assert_eq!(io.go(Flow::DirectPlayFixture), Err("joined_with_registries"));
    }
}
