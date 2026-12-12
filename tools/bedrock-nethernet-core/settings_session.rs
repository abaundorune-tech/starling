//! Initial Bedrock settings exchange on a transport-neutral NetherNet session.
//! No real server, Login, compression implementation, crypto or gameplay.
#[path = "session.rs"] pub mod session;
#[path = "../bedrock-transport/src/settings.rs"] pub mod settings;
#[path = "plain_batch.rs"] pub mod plain_batch;
use std::time::{Duration, Instant};
use session::{Channel, Frame, Session};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase { New, AwaitingSettings, Ready, Rejected(i32), Failed, Closed }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Algorithm { Deflate, Snappy, None }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Negotiated { pub threshold: u16, pub algorithm: Algorithm }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    WrongPhase, UnsupportedVersion, Session(session::Error), InvalidResponse,
    UnexpectedChannel, UnsupportedCompression(u16), ResponseBeforeAdmission, Deadline,
    Batch(plain_batch::Error),
}

pub struct SettingsSession { phase: Phase, transport: Session, negotiated: Option<Negotiated>, deadline: Option<Instant> }
impl SettingsSession {
    /// Owner must independently verify peer identity before activating transport.
    /// This type does not perform identity verification, auth, or login.
    pub fn new(transport: Session) -> Self { Self { phase: Phase::New, transport, negotiated: None, deadline: None } }
    pub fn phase(&self) -> Phase { self.phase }
    pub fn negotiated(&self) -> Option<Negotiated> { self.negotiated }
    fn fail<T>(&mut self, error: Error) -> Result<T, Error> {
        self.transport.transport_failed(); self.negotiated = None; self.deadline = None; self.phase = Phase::Failed; Err(error)
    }
    /// Queues one uncompressed request atomically. No state change on queue
    /// backpressure; caller may retry only while transport remains active.
    pub fn begin(&mut self, version: i32, now: Instant) -> Result<(), Error> {
        if self.phase != Phase::New { return Err(Error::WrongPhase); }
        if version != 2225 { return Err(Error::UnsupportedVersion); }
        let deadline = now.checked_add(Duration::from_secs(15)).ok_or(Error::Deadline)?;
        let request = settings::request_network_settings_nethernet(version);
        self.transport.send(Channel::Reliable, &request).map_err(Error::Session)?;
        self.deadline = Some(deadline);
        self.phase = Phase::AwaitingSettings;
        Ok(())
    }
    pub fn next_frame(&self) -> Result<Option<&Frame>, Error> { self.transport.next_frame().map_err(Error::Session) }
    pub fn frame_admitted(&mut self) -> Result<(), Error> { self.transport.frame_admitted().map_err(Error::Session) }
    /// Call for received data-channel frames. Any malformed or additional
    /// packet fails the session rather than discarding it. No credentials enter.
    pub fn receive_frame(&mut self, channel: Channel, bytes: &[u8], now: Instant) -> Result<(), Error> {
        if self.phase != Phase::AwaitingSettings { return self.fail(Error::WrongPhase); }
        self.check_timeout(now)?;
        if channel != Channel::Reliable { return self.fail(Error::UnexpectedChannel); }
        match self.transport.next_frame() {
            Ok(Some(_)) => return self.fail(Error::ResponseBeforeAdmission),
            Ok(None) => {}, Err(e) => return self.fail(Error::Session(e)),
        }
        if let Err(e) = self.transport.receive_frame(channel, bytes, now) { return self.fail(Error::Session(e)); }
        let message = match self.transport.next_message() {
            Ok(m) => m, Err(e) => return self.fail(Error::Session(e)),
        };
        let Some(message) = message else { return Ok(()); };
        let reply = match settings::parse_settings_response_nethernet(&message.bytes) {
            Ok(r) => r, Err(_) => return self.fail(Error::InvalidResponse),
        };
        self.deadline = None;
        match reply {
            settings::SettingsResponse::PlayStatus(status) => { self.phase = Phase::Rejected(status); self.transport.close(); }
            settings::SettingsResponse::Settings(s) => {
                let algorithm = match s.compression_algorithm {
                    0 => Algorithm::Deflate, 1 => Algorithm::Snappy, 65535 => Algorithm::None,
                    other => return self.fail(Error::UnsupportedCompression(other)),
                };
                if !s.client_throttle_scalar.is_finite() { return self.fail(Error::InvalidResponse); }
                self.negotiated = Some(Negotiated { threshold:s.compression_threshold, algorithm });
                self.phase = Phase::Ready;
            }
        }
        Ok(())
    }
    pub fn check_timeout(&mut self, now: Instant) -> Result<(), Error> {
        if self.phase != Phase::AwaitingSettings { return Err(Error::WrongPhase); }
        if self.deadline.is_some_and(|end| now >= end) { return self.fail(Error::Deadline); }
        if let Err(e) = self.transport.check_timeout(now) { return self.fail(Error::Session(e)); }
        Ok(())
    }
    /// Hand the transport and negotiated parameters to a separate codec owner.
    /// Does not authenticate a peer, perform Login, or authorize credentials.
    /// The caller must close its transport on any later protocol error.
    pub fn into_negotiated_parts(self) -> Result<(Session, Negotiated), Error> {
        if self.phase != Phase::Ready { return Err(Error::WrongPhase); }
        let negotiated = self.negotiated.ok_or(Error::WrongPhase)?;
        Ok((self.transport, negotiated))
    }
    /// Move into the unencrypted/plain stage only if the server selected None.
    /// This experiment must not send Login, keys, or any player data.
    pub fn into_plain(self, limits: plain_batch::Limits) -> Result<PlainSession, Error> {
        if self.phase != Phase::Ready { return Err(Error::WrongPhase); }
        match self.negotiated {
            Some(Negotiated {algorithm:Algorithm::None, ..}) => Ok(PlainSession { transport:self.transport, limits }),
            Some(Negotiated {algorithm:Algorithm::Deflate, ..}) => Err(Error::UnsupportedCompression(0)),
            Some(Negotiated {algorithm:Algorithm::Snappy, ..}) => Err(Error::UnsupportedCompression(1)),
            None => Err(Error::WrongPhase),
        }
    }
    pub fn transport_failed(&mut self) { self.transport.transport_failed(); self.phase = Phase::Failed; self.negotiated = None; self.deadline = None; }
    pub fn close(&mut self) { self.transport.close(); self.phase = Phase::Closed; self.negotiated = None; self.deadline = None; }
}

/// Unencrypted and uncompressed batches only; not authenticated gameplay.
/// Incoming compression, encryption or malformed batches poison the transport.
pub struct PlainSession { transport: Session, limits: plain_batch::Limits }
impl PlainSession {
    pub fn send_packets(&mut self, channel: Channel, packets: &[&[u8]]) -> Result<(), Error> {
        let batch = plain_batch::encode_nethernet(packets, self.limits).map_err(Error::Batch)?;
        self.transport.send(channel, &batch).map_err(Error::Session)
    }
    pub fn next_frame(&self) -> Result<Option<&Frame>, Error> { self.transport.next_frame().map_err(Error::Session) }
    pub fn frame_admitted(&mut self) -> Result<(), Error> { self.transport.frame_admitted().map_err(Error::Session) }
    pub fn receive_frame(&mut self, channel: Channel, bytes: &[u8], now: Instant) -> Result<(), Error> {
        self.transport.receive_frame(channel, bytes, now).map_err(Error::Session)
    }
    pub fn next_packets(&mut self) -> Result<Option<(Channel, Vec<Vec<u8>>)>, Error> {
        let Some(message) = self.transport.next_message().map_err(Error::Session)? else { return Ok(None); };
        match plain_batch::decode_nethernet(&message.bytes, self.limits) {
            Ok(packets) => Ok(Some((message.channel, packets))),
            Err(error) => { self.transport.transport_failed(); Err(Error::Batch(error)) }
        }
    }
    pub fn check_timeout(&mut self, now: Instant) -> Result<(), Error> { self.transport.check_timeout(now).map_err(Error::Session) }
    pub fn transport_failed(&mut self) { self.transport.transport_failed(); }
    pub fn close(&mut self) { self.transport.close(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use session::{framing::{self, Limits}, QueueLimits};
    use std::time::Duration;
    fn build() -> SettingsSession {
        let mut transport = Session::new(Limits::new(128,1024,Duration::from_secs(10)).unwrap(), QueueLimits::new(8,2048,8,2048).unwrap());
        transport.activate_after_external_verification().unwrap(); SettingsSession::new(transport)
    }
    fn fixture() -> [u8;13] { [12,0x8f,1,0,2,1,0,1,5,0,0,0x80,0x3f] }
    fn send_response(s: &mut SettingsSession, payload: &[u8]) -> Result<(), Error> {
        if s.next_frame()?.is_some() { s.frame_admitted()?; }
        let limit = Limits::new(128,1024,Duration::from_secs(10)).unwrap();
        for frame in framing::encode(payload, limit, true).unwrap() { s.receive_frame(Channel::Reliable, &frame, Instant::now())?; }
        Ok(())
    }
    #[test]
    fn negotiates_only_after_queued_request_and_checks_protocol_bytes() {
        let mut s = build(); assert_eq!(s.begin(1,Instant::now()), Err(Error::UnsupportedVersion));
        s.begin(2225,Instant::now()).unwrap(); assert_eq!(s.phase(), Phase::AwaitingSettings);
        assert_eq!(s.begin(2225,Instant::now()), Err(Error::WrongPhase));
        assert_eq!(s.next_frame().unwrap().unwrap().bytes, [0,6,0xc1,1,0,0,8,0xb1]);
        s.frame_admitted().unwrap();
        send_response(&mut s, &fixture()).unwrap();
        assert_eq!(s.negotiated(), Some(Negotiated {threshold:512,algorithm:Algorithm::Snappy}));
        assert_eq!(s.phase(), Phase::Ready);
        assert_eq!(s.receive_frame(Channel::Reliable,&[0],Instant::now()), Err(Error::WrongPhase));
        assert_eq!(s.phase(), Phase::Failed);
    }
    #[test]
    fn malformed_unknown_and_rejected_settings_close_or_poison() {
        let mut s = build(); s.begin(2225,Instant::now()).unwrap();
        assert_eq!(s.receive_frame(Channel::Reliable, &[0,0xfe,0], Instant::now()), Err(Error::ResponseBeforeAdmission));
        assert_eq!(s.phase(), Phase::Failed);
        let mut s = build(); s.begin(2225,Instant::now()).unwrap();
        assert_eq!(send_response(&mut s, &[0]), Err(Error::InvalidResponse)); assert_eq!(s.phase(),Phase::Failed);
        let mut s = build(); s.begin(2225,Instant::now()).unwrap(); let mut value=fixture(); value[5]=2;
        assert_eq!(send_response(&mut s,&value),Err(Error::UnsupportedCompression(2))); assert_eq!(s.phase(),Phase::Failed);
        let mut s = build(); s.begin(2225,Instant::now()).unwrap();
        send_response(&mut s,&[5,2,0,0,0,1]).unwrap(); assert_eq!(s.phase(),Phase::Rejected(1));
        let mut s = build(); s.begin(2225,Instant::now()).unwrap(); s.frame_admitted().unwrap();
        assert_eq!(s.receive_frame(Channel::Unreliable,&[0,1],Instant::now()),Err(Error::UnexpectedChannel));
    }
    #[test]
    fn uncompressed_session_preserves_packets_and_poisoning() {
        let mut s=build(); s.begin(2225,Instant::now()).unwrap();
        let mut response=fixture(); response[5]=0xff; response[6]=0xff;
        send_response(&mut s,&response).unwrap();
        let mut plain=s.into_plain(plain_batch::Limits::new(1024,8).unwrap()).unwrap();
        plain.send_packets(Channel::Reliable,&[&[0x55,1],&[0x66,2,3]]).unwrap();
        let frame=plain.next_frame().unwrap().unwrap().bytes.clone();
        assert_eq!(frame,[0,0xff,2,0x55,1,3,0x66,2,3]);
        plain.frame_admitted().unwrap();
        plain.receive_frame(Channel::Reliable,&frame,Instant::now()).unwrap();
        assert_eq!(plain.next_packets().unwrap(),Some((Channel::Reliable,vec![vec![0x55,1],vec![0x66,2,3]])));
        plain.receive_frame(Channel::Reliable,&[0,0,1,2],Instant::now()).unwrap();
        assert_eq!(plain.next_packets(),Err(Error::Batch(plain_batch::Error::UnsupportedAlgorithm)));
        assert_eq!(plain.next_frame(),Err(Error::Session(session::Error::Failed)));
        let mut s=build(); s.begin(2225,Instant::now()).unwrap(); send_response(&mut s,&fixture()).unwrap();
        assert!(matches!(s.into_plain(plain_batch::Limits::new(1024,8).unwrap()),Err(Error::UnsupportedCompression(1))));
    }
    #[test]
    fn timeout_and_disconnect_are_fatal() {
        let mut s=build(); let t=Instant::now(); s.begin(2225,t).unwrap(); s.frame_admitted().unwrap();
        s.receive_frame(Channel::Reliable,&[1,0xfe],t).unwrap();
        assert!(matches!(s.check_timeout(t+Duration::from_secs(10)),Err(Error::Session(_)))); assert_eq!(s.phase(),Phase::Failed);
        let mut s=build(); s.begin(2225,t).unwrap();
        assert_eq!(s.check_timeout(t+Duration::from_secs(15)),Err(Error::Deadline));
        let mut s=build(); s.begin(2225,Instant::now()).unwrap(); s.transport_failed(); assert_eq!(s.phase(),Phase::Failed); assert_eq!(s.negotiated(),None);
    }
}
