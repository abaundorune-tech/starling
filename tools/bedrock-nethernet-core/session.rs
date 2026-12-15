//! Bounded transport-neutral NetherNet channel session.
//!
//! No sockets, threads, accounts, tokens, certificates, or Minecraft packets.
//! This is not linked to Starling. The owner must authenticate the peer and
//! close its transport on every fatal error, including failed sends and timeout.
#[path = "framing.rs"] pub mod framing;
use std::{collections::VecDeque, time::Instant};
use framing::{Limits, Receiver};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel { Reliable, Unreliable }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State { AwaitingVerification, Active, Failed, Closed }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Inactive, AlreadyActivated, Backpressure, InvalidQueueLimits,
    Framing(framing::Error), InboundOverflow, Transport, Failed, Closed,
}

/// Queue caps are deliberate engineering limits, not protocol constants.
#[derive(Clone, Copy)]
pub struct QueueLimits { frames: usize, outbound_bytes: usize, messages: usize, inbound_bytes: usize }
impl QueueLimits {
    pub fn new(frames: usize, outbound_bytes: usize, messages: usize, inbound_bytes: usize) -> Result<Self, Error> {
        if !(1..=4096).contains(&frames) || !(1..=8*1024*1024).contains(&outbound_bytes)
            || !(1..=256).contains(&messages) || !(1..=4*1024*1024).contains(&inbound_bytes) {
            return Err(Error::InvalidQueueLimits);
        }
        Ok(Self { frames, outbound_bytes, messages, inbound_bytes })
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Frame { pub channel: Channel, pub bytes: Vec<u8> }
#[derive(Debug, PartialEq, Eq)]
pub struct Message { pub channel: Channel, pub bytes: Vec<u8> }

pub struct Session {
    state: State,
    framing: Limits,
    limits: QueueLimits,
    receiver: Receiver,
    outbound: VecDeque<Frame>,
    outbound_bytes: usize,
    inbound: VecDeque<Message>,
    inbound_bytes: usize,
}
impl Session {
    pub fn new(framing: Limits, limits: QueueLimits) -> Self {
        Self { state: State::AwaitingVerification, framing, limits, receiver: Receiver::new(framing),
            outbound: VecDeque::new(), outbound_bytes: 0, inbound: VecDeque::new(), inbound_bytes: 0 }
    }
    pub fn state(&self) -> State { self.state }
    /// This method does not authenticate anything. Invoke it only after the
    /// owning application has independently verified the peer and its trust
    /// anchor. The experiment provides no such verifier or production bridge.
    pub fn activate_after_external_verification(&mut self) -> Result<(), Error> {
        match self.state {
            State::AwaitingVerification => { self.state = State::Active; Ok(()) }
            State::Active => Err(Error::AlreadyActivated),
            State::Failed => Err(Error::Failed), State::Closed => Err(Error::Closed),
        }
    }
    fn active(&self) -> Result<(), Error> {
        match self.state {
            State::Active => Ok(()), State::AwaitingVerification => Err(Error::Inactive),
            State::Failed => Err(Error::Failed), State::Closed => Err(Error::Closed),
        }
    }
    fn clear(&mut self) {
        self.outbound.clear(); self.inbound.clear(); self.outbound_bytes = 0; self.inbound_bytes = 0;
        self.receiver = Receiver::new(self.framing);
    }
    fn fail<T>(&mut self, error: Error) -> Result<T, Error> {
        self.clear(); self.state = State::Failed; Err(error)
    }
    /// Atomically queue all frames for a message or none. Backpressure means
    /// caller retains the message and may retry only while still active.
    pub fn send(&mut self, channel: Channel, payload: &[u8]) -> Result<(), Error> {
        self.active()?;
        let frames = framing::encode(payload, self.framing, channel == Channel::Reliable).map_err(Error::Framing)?;
        let bytes = frames.iter().try_fold(0usize, |sum, f| sum.checked_add(f.len())).ok_or(Error::Backpressure)?;
        if frames.len() > self.limits.frames - self.outbound.len() || bytes > self.limits.outbound_bytes - self.outbound_bytes {
            return Err(Error::Backpressure);
        }
        self.outbound.try_reserve(frames.len()).map_err(|_| Error::Backpressure)?;
        self.outbound_bytes += bytes;
        self.outbound.extend(frames.into_iter().map(|bytes| Frame { channel, bytes }));
        Ok(())
    }
    /// Inspect the oldest pending frame without removing it. The WebRTC owner
    /// must preserve reliable-channel ordering. Never log frame contents.
    pub fn next_frame(&self) -> Result<Option<&Frame>, Error> { self.active()?; Ok(self.outbound.front()) }
    /// Only after local transport admission succeeds. This is not remote delivery.
    /// If admission fails or its outcome is unknown, call `transport_failed`.
    pub fn frame_admitted(&mut self) -> Result<(), Error> {
        self.active()?;
        let frame = self.outbound.pop_front().ok_or(Error::Transport)?;
        self.outbound_bytes -= frame.bytes.len();
        Ok(())
    }
    /// Framing/queue errors are fatal; malformed packets must not be skipped.
    /// Caller schedules `check_timeout` even when no traffic is arriving.
    pub fn receive_frame(&mut self, channel: Channel, bytes: &[u8], now: Instant) -> Result<(), Error> {
        self.active()?;
        let result = match channel {
            Channel::Reliable => self.receiver.accept(bytes, now),
            Channel::Unreliable => framing::decode_unreliable(bytes, self.framing).map(Some),
        };
        let value = match result { Ok(value) => value, Err(err) => return self.fail(Error::Framing(err)) };
        if let Some(bytes) = value {
            if self.inbound.len() == self.limits.messages || bytes.len() > self.limits.inbound_bytes - self.inbound_bytes {
                return self.fail(Error::InboundOverflow);
            }
            if self.inbound.try_reserve(1).is_err() { return self.fail(Error::InboundOverflow); }
            self.inbound_bytes += bytes.len();
            self.inbound.push_back(Message { channel, bytes });
        }
        Ok(())
    }
    pub fn next_message(&mut self) -> Result<Option<Message>, Error> {
        self.active()?;
        let value = self.inbound.pop_front();
        if let Some(message) = &value { self.inbound_bytes -= message.bytes.len(); }
        Ok(value)
    }
    pub fn check_timeout(&mut self, now: Instant) -> Result<(), Error> {
        self.active()?;
        if let Err(error) = self.receiver.check_timeout(now) { return self.fail(Error::Framing(error)); }
        Ok(())
    }
    pub fn transport_failed(&mut self) { self.clear(); if self.state != State::Closed { self.state = State::Failed; } }
    pub fn close(&mut self) { self.clear(); self.state = State::Closed; }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    fn session(frames: usize, out: usize, messages: usize, incoming: usize) -> Session {
        Session::new(Limits::new(128, 1024, Duration::from_secs(10)).unwrap(), QueueLimits::new(frames,out,messages,incoming).unwrap())
    }
    #[test]
    fn guarded_activation_send_receive_and_close() {
        let now = Instant::now(); let mut a = session(8, 2048, 4, 2048); let mut b = session(8, 2048, 4, 2048);
        assert_eq!(a.send(Channel::Reliable, b"hidden"), Err(Error::Inactive));
        assert_eq!(b.receive_frame(Channel::Reliable, &[0, 1], now), Err(Error::Inactive));
        a.activate_after_external_verification().unwrap(); b.activate_after_external_verification().unwrap();
        assert_eq!(a.activate_after_external_verification(), Err(Error::AlreadyActivated));
        let data: Vec<_> = (0..400).map(|x| (x%251) as u8).collect();
        a.send(Channel::Reliable, &data).unwrap(); a.send(Channel::Unreliable, b"abc").unwrap();
        while let Some(frame) = a.next_frame().unwrap() {
            b.receive_frame(frame.channel, &frame.bytes, now).unwrap(); a.frame_admitted().unwrap();
        }
        assert_eq!(b.next_message().unwrap(), Some(Message { channel:Channel::Reliable, bytes:data }));
        assert_eq!(b.next_message().unwrap(), Some(Message { channel:Channel::Unreliable, bytes:b"abc".to_vec() }));
        assert_eq!(b.next_message().unwrap(), None);
        a.close(); assert_eq!(a.next_frame(), Err(Error::Closed)); assert_eq!(a.activate_after_external_verification(), Err(Error::Closed));
    }
    #[test]
    fn queue_admission_is_atomic_and_retryable() {
        let mut a = session(4, 500, 4, 500); a.activate_after_external_verification().unwrap();
        a.send(Channel::Reliable, &[1;400]).unwrap();
        assert_eq!(a.send(Channel::Unreliable, &[2]), Err(Error::Backpressure));
        assert_eq!(a.next_frame().unwrap().unwrap().bytes[0], 3);
        a.frame_admitted().unwrap();
        a.send(Channel::Unreliable, &[2]).unwrap();
        assert_eq!(a.next_frame().unwrap().unwrap().bytes[0], 2);
        a.transport_failed(); assert_eq!(a.next_frame(), Err(Error::Failed));
        assert_eq!(a.send(Channel::Reliable, b"data"), Err(Error::Failed));
    }
    #[test]
    fn inbound_overflow_timeout_and_invalid_frames_are_fatal() {
        let now = Instant::now(); let mut a = session(4, 500, 1, 1); a.activate_after_external_verification().unwrap();
        a.receive_frame(Channel::Unreliable, &[0,1], now).unwrap();
        assert_eq!(a.receive_frame(Channel::Unreliable, &[0,2], now), Err(Error::InboundOverflow));
        assert_eq!(a.next_message(), Err(Error::Failed));
        let mut b = session(4, 500, 4, 500); b.activate_after_external_verification().unwrap();
        b.receive_frame(Channel::Reliable, &[1,1], now).unwrap();
        assert_eq!(b.check_timeout(now + Duration::from_secs(10)), Err(Error::Framing(framing::Error::Deadline)));
        assert_eq!(b.state(), State::Failed);
        let mut c = session(4, 500, 4, 500); c.activate_after_external_verification().unwrap();
        assert_eq!(c.receive_frame(Channel::Unreliable, &[1,1], now), Err(Error::Framing(framing::Error::InvalidFrame)));
        assert_eq!(c.state(), State::Failed);
    }
    #[test]
    fn empty_messages_still_count_towards_inbound_limit() {
        let now = Instant::now(); let mut a = session(4, 500, 1, 1); a.activate_after_external_verification().unwrap();
        a.receive_frame(Channel::Unreliable, &[0], now).unwrap();
        assert_eq!(a.receive_frame(Channel::Unreliable, &[0], now), Err(Error::InboundOverflow));
    }
}
