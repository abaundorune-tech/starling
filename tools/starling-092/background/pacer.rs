//! Bounded pacing for the *experimental*, opt-in Android background tick path.
//! This does not establish Android process lifetime or prove tick handlers safe.
use std::time::{Duration, Instant};

const INTERVAL: Duration = Duration::from_millis(50);
const MAX_ELAPSED: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    pub enabled: bool,
    pub detached: bool,
    pub remote_ready: bool,
    pub integrated_world: bool,
    pub transition_pending: bool,
}

impl State {
    pub fn eligible(self) -> bool {
        self.enabled && self.detached && self.remote_ready && !self.integrated_world
            && !self.transition_pending
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Inactive,
    Wait(Duration),
    Tick(Duration),
}

/// No catch-up loop: a stalled process advances by at most five normal ticks.
/// The caller records the actual current time after a Tick, dropping excess lag.
pub fn plan(state: State, elapsed: Duration) -> Action {
    if !state.eligible() {
        return Action::Inactive;
    }
    if elapsed < INTERVAL {
        return Action::Wait(INTERVAL - elapsed);
    }
    Action::Tick(elapsed.min(MAX_ELAPSED))
}

/// A clock belongs to one eligible session and one uninterrupted suspension.
/// Any transition or new session starts a new interval instead of replaying old time.
#[derive(Default)]
pub struct SessionClock {
    active: Option<u64>,
    previous: Option<Instant>,
}
impl SessionClock {
    pub fn reset(&mut self) {
        self.active = None;
        self.previous = None;
    }

    pub fn step(&mut self, state: State, serial: Option<u64>, now: Instant) -> Action {
        let Some(serial) = serial.filter(|_| state.eligible()) else {
            self.reset();
            return Action::Inactive;
        };
        if self.active != Some(serial) || self.previous.is_none() {
            self.active = Some(serial);
            self.previous = Some(now);
            return Action::Wait(INTERVAL);
        }
        let elapsed = now.saturating_duration_since(self.previous.expect("checked above"));
        let action = plan(state, elapsed);
        if matches!(action, Action::Tick(_)) {
            self.previous = Some(now);
        }
        action
    }
}

/// A poll can disconnect or replace the connection (including during transfer).
/// Never apply an old session's elapsed time to a newly installed session.
pub fn may_tick_after_poll(state: State, before: Option<u64>, after: Option<u64>) -> bool {
    state.eligible() && before.is_some() && before == after
}

/// The actual background poll/tick turn is shared with a test driver so that
/// ordering and disconnect/transfer behavior can be checked without a world.
pub trait Driver {
    type Error;
    fn state(&self) -> State;
    fn session(&self) -> Option<u64>;
    fn poll(&mut self) -> Result<(), Self::Error>;
    // Advance the clock and drain any pre-tick backlog; return false if no tick is due.
    fn prepare(&mut self, elapsed: Duration) -> Result<bool, Self::Error>;
    fn tick(&mut self) -> Result<(), Self::Error>;
}

#[derive(Debug, PartialEq, Eq)]
pub enum Turn { Skipped, Ticked }

/// Re-check gates and identity after each packet-processing phase. A failed
/// phase never ticks, and a replacement session never consumes the old tick.
pub fn run_tick<D: Driver>(driver: &mut D, elapsed: Duration) -> Result<Turn, D::Error> {
    let before = driver.session();
    if !driver.state().eligible() || before.is_none() {
        return Ok(Turn::Skipped);
    }
    driver.poll()?;
    if !may_tick_after_poll(driver.state(), before, driver.session()) {
        return Ok(Turn::Skipped);
    }
    if !driver.prepare(elapsed.min(MAX_ELAPSED))? {
        return Ok(Turn::Skipped);
    }
    // prepare can itself process packets, disconnect, or replace the session.
    if !may_tick_after_poll(driver.state(), before, driver.session()) {
        return Ok(Turn::Skipped);
    }
    driver.tick()?;
    Ok(Turn::Ticked)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ready() -> State {
        State { enabled: true, detached: true, remote_ready: true,
            integrated_world: false, transition_pending: false }
    }
    #[test]
    fn defaults_to_inactive_when_any_safety_gate_closes() {
        let s = ready();
        for denied in [
            State { enabled: false, ..s }, State { detached: false, ..s },
            State { remote_ready: false, ..s }, State { integrated_world: true, ..s },
            State { transition_pending: true, ..s },
        ] {
            assert_eq!(plan(denied, Duration::from_secs(10)), Action::Inactive);
        }
    }
    #[test]
    fn ticks_at_fifty_ms_without_busy_spinning() {
        assert_eq!(plan(ready(), Duration::ZERO), Action::Wait(INTERVAL));
        assert_eq!(plan(ready(), Duration::from_millis(49)), Action::Wait(Duration::from_millis(1)));
        assert_eq!(plan(ready(), Duration::from_millis(50)), Action::Tick(INTERVAL));
        assert_eq!(plan(ready(), Duration::from_millis(100)), Action::Tick(Duration::from_millis(100)));
    }
    #[test]
    fn a_disconnect_or_replacement_during_poll_cannot_tick_the_new_session() {
        assert!(may_tick_after_poll(ready(), Some(3), Some(3)));
        assert!(!may_tick_after_poll(ready(), Some(3), Some(4)));
        assert!(!may_tick_after_poll(ready(), Some(3), None));
        assert!(!may_tick_after_poll(ready(), None, None));
        assert!(!may_tick_after_poll(State { remote_ready: false, ..ready() }, Some(3), Some(3)));
    }
    #[test]
    fn per_step_gate_stops_remaining_ticks_after_session_or_service_change() {
        // Model a 5-step catch-up: the same predicate used by the Android
        // driver is called before each step, not only before the batch.
        for scenario in 0..4 {
            let mut state = ready();
            let mut serial = Some(11);
            let mut applied = 0;
            for _ in 0..5 {
                if !may_tick_after_poll(state, Some(11), serial) { break; }
                applied += 1;
                if applied == 2 {
                    match scenario {
                        0 => serial = None,
                        1 => serial = Some(12),
                        2 => state.remote_ready = false,
                        _ => state.detached = false,
                    }
                }
            }
            assert_eq!(applied, 2);
        }
        assert_eq!((0..5).filter(|_| may_tick_after_poll(ready(), Some(11), Some(11))).count(), 5);
    }

    #[test]
    fn session_clock_rebases_on_transfer_pause_and_foreground_return() {
        let mut clock = SessionClock::default();
        let now = Instant::now();
        let ms = |n| now + Duration::from_millis(n);
        assert_eq!(clock.step(ready(), Some(1), ms(0)), Action::Wait(INTERVAL));
        assert_eq!(clock.step(ready(), Some(1), ms(49)), Action::Wait(Duration::from_millis(1)));
        assert_eq!(clock.step(ready(), Some(1), ms(50)), Action::Tick(INTERVAL));
        assert_eq!(clock.step(ready(), Some(1), ms(1000)), Action::Tick(MAX_ELAPSED));
        // New session receives no part of the previous session's elapsed time.
        assert_eq!(clock.step(ready(), Some(2), ms(2000)), Action::Wait(INTERVAL));
        assert_eq!(clock.step(ready(), Some(2), ms(2050)), Action::Tick(INTERVAL));
        let paused = State { transition_pending: true, ..ready() };
        assert_eq!(clock.step(paused, Some(2), ms(2100)), Action::Inactive);
        assert_eq!(clock.step(ready(), Some(2), ms(9000)), Action::Wait(INTERVAL));
        assert_eq!(clock.step(ready(), None, ms(9050)), Action::Inactive);
        assert_eq!(clock.step(ready(), Some(2), ms(9100)), Action::Wait(INTERVAL));
        clock.reset(); // The activity returned to the foreground.
        assert_eq!(clock.step(ready(), Some(2), ms(9200)), Action::Wait(INTERVAL));
    }

    #[derive(Clone, Copy)]
    enum DuringPoll { Stable, Disconnect, Replace, Reconfigure, LoseService, Resume, Fail, TickFail,
        PrepareDisconnect, PrepareReplace, PrepareLoseService, PrepareFail, NoSteps }
    struct FakeDriver {
        state: State,
        serial: Option<u64>,
        during: DuringPoll,
        trace: Vec<&'static str>,
        elapsed: Option<Duration>,
    }
    impl Driver for FakeDriver {
        type Error = &'static str;
        fn state(&self) -> State { self.state }
        fn session(&self) -> Option<u64> { self.serial }
        fn poll(&mut self) -> Result<(), Self::Error> {
            self.trace.push("poll");
            match self.during {
                DuringPoll::Stable | DuringPoll::TickFail | DuringPoll::PrepareDisconnect |
                DuringPoll::PrepareReplace | DuringPoll::PrepareLoseService |
                DuringPoll::PrepareFail | DuringPoll::NoSteps => {},
                DuringPoll::Disconnect => self.serial = None,
                DuringPoll::Replace => self.serial = Some(2),
                DuringPoll::Reconfigure => self.state.transition_pending = true,
                // remote_ready includes the Android foreground-service gate.
                DuringPoll::LoseService => self.state.remote_ready = false,
                DuringPoll::Resume => self.state.detached = false,
                DuringPoll::Fail => return Err("poll failed"),
            }
            Ok(())
        }
        fn prepare(&mut self, elapsed: Duration) -> Result<bool, Self::Error> {
            self.trace.push("prepare");
            self.elapsed = Some(elapsed);
            match self.during {
                DuringPoll::PrepareDisconnect => self.serial = None,
                DuringPoll::PrepareReplace => self.serial = Some(2),
                DuringPoll::PrepareLoseService => self.state.remote_ready = false,
                DuringPoll::PrepareFail => return Err("prepare failed"),
                DuringPoll::NoSteps => return Ok(false),
                _ => {}
            }
            Ok(true)
        }
        fn tick(&mut self) -> Result<(), Self::Error> {
            self.trace.push("tick");
            if matches!(self.during, DuringPoll::TickFail) { return Err("tick failed"); }
            Ok(())
        }
    }
    fn driver(during: DuringPoll) -> FakeDriver {
        FakeDriver { state: ready(), serial: Some(1), during, trace: vec![], elapsed: None }
    }
    #[test]
    fn turn_polls_before_tick_and_bounds_elapsed() {
        let mut d = driver(DuringPoll::Stable);
        assert_eq!(run_tick(&mut d, Duration::from_secs(10)), Ok(Turn::Ticked));
        assert_eq!(d.trace, ["poll", "prepare", "tick"]);
        assert_eq!(d.elapsed, Some(MAX_ELAPSED));
    }
    #[test]
    fn no_tick_for_ineligible_disconnect_transfer_or_reconfiguration() {
        let mut inactive = driver(DuringPoll::Stable);
        inactive.state.integrated_world = true;
        assert_eq!(run_tick(&mut inactive, INTERVAL), Ok(Turn::Skipped));
        assert!(inactive.trace.is_empty());
        let mut absent = driver(DuringPoll::Stable);
        absent.serial = None;
        assert_eq!(run_tick(&mut absent, INTERVAL), Ok(Turn::Skipped));
        assert!(absent.trace.is_empty());
        for change in [DuringPoll::Disconnect, DuringPoll::Replace, DuringPoll::Reconfigure,
            DuringPoll::LoseService, DuringPoll::Resume] {
            let mut d = driver(change);
            assert_eq!(run_tick(&mut d, INTERVAL), Ok(Turn::Skipped));
            assert_eq!(d.trace, ["poll"]);
        }
    }
    #[test]
    fn backlog_drain_must_recheck_session_and_service_before_tick() {
        for change in [DuringPoll::PrepareDisconnect, DuringPoll::PrepareReplace,
            DuringPoll::PrepareLoseService, DuringPoll::NoSteps] {
            let mut d = driver(change);
            assert_eq!(run_tick(&mut d, INTERVAL), Ok(Turn::Skipped));
            assert_eq!(d.trace, ["poll", "prepare"]);
        }
        let mut d = driver(DuringPoll::PrepareFail);
        assert_eq!(run_tick(&mut d, INTERVAL), Err("prepare failed"));
        assert_eq!(d.trace, ["poll", "prepare"]);
    }

    #[test]
    fn poll_and_tick_errors_propagate_without_extra_actions() {
        let mut d = driver(DuringPoll::Fail);
        assert_eq!(run_tick(&mut d, INTERVAL), Err("poll failed"));
        assert_eq!(d.trace, ["poll"]);
        let mut d = driver(DuringPoll::TickFail);
        assert_eq!(run_tick(&mut d, INTERVAL), Err("tick failed"));
        assert_eq!(d.trace, ["poll", "prepare", "tick"]);
    }

    /// Exercise the same poll/guard/tick turn with actual local sockets and
    /// synthetic messages. This does not implement Minecraft's protocol.
    #[test]
    #[ignore = "uses loopback networking and a helper thread"]
    fn synthetic_loopback_dispatches_only_the_original_live_session() {
        use std::{io::{Read, Write}, net::{TcpListener, TcpStream}, thread};
        struct SocketDriver { stream: TcpStream, state: State, serial: Option<u64> }
        impl Driver for SocketDriver {
            type Error = std::io::Error;
            fn state(&self) -> State { self.state }
            fn session(&self) -> Option<u64> { self.serial }
            fn poll(&mut self) -> Result<(), Self::Error> {
                let mut cmd = [0];
                self.stream.read_exact(&mut cmd)?;
                match cmd[0] {
                    b'T' => {},
                    b'D' => self.serial = None,
                    b'R' => self.serial = Some(2),
                    b'C' => self.state.transition_pending = true,
                    _ => return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "bad mock command")),
                }
                Ok(())
            }
            fn prepare(&mut self, _: Duration) -> Result<bool, Self::Error> { Ok(true) }
            fn tick(&mut self) -> Result<(), Self::Error> {
                self.stream.write_all(b"K")
            }
        }
        for command in [b'T', b'D', b'R', b'C', b'E'] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let server = thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
                stream.write_all(&[command]).unwrap();
                let mut reply = [0];
                match stream.read_exact(&mut reply) {
                    Ok(()) => Some(reply[0]),
                    Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => None,
                    Err(e) => panic!("mock server read failed: {e}"),
                }
            });
            let stream = TcpStream::connect(address).unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            let mut driver = SocketDriver { stream, state: ready(), serial: Some(1) };
            let result = run_tick(&mut driver, INTERVAL);
            match command {
                b'T' => assert_eq!(result.unwrap(), Turn::Ticked),
                b'D' | b'R' | b'C' => assert_eq!(result.unwrap(), Turn::Skipped),
                _ => assert!(result.is_err()),
            }
            drop(driver);
            assert_eq!(server.join().unwrap(), if command == b'T' { Some(b'K') } else { None });
        }
    }

    #[test]
    fn long_suspensions_do_not_produce_an_unbounded_catch_up() {
        assert_eq!(plan(ready(), Duration::from_millis(250)), Action::Tick(MAX_ELAPSED));
        assert_eq!(plan(ready(), Duration::from_secs(86400)), Action::Tick(MAX_ELAPSED));
        assert_eq!(plan(ready(), Duration::MAX), Action::Tick(MAX_ELAPSED));
    }
}
