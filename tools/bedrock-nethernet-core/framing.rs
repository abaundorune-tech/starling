//! Transport-neutral NetherNet data-channel framing; no networking or auth.
//!
//! Format: https://mojang.github.io/bedrock-protocol-docs/guides/nether-net-onboarding-guide/
//! Independent implementation of the public 1-byte fragment countdown format.
//! This isolated library is not linked to Starling or a real Bedrock connection.
use std::time::{Duration, Instant};

pub const MAX_FRAME_BYTES: usize = 65_536;
pub const MAX_MESSAGE_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidLimits, MessageTooLarge, TooManyFragments, UnreliableFragment,
    InvalidFrame, Countdown, Deadline, ClockRegressed, Allocation, Poisoned,
}

#[derive(Clone, Copy, Debug)]
pub struct Limits { frame: usize, message: usize, timeout: Duration }
impl Limits {
    /// `frame` includes the one-byte header and should not exceed the negotiated
    /// SCTP maximum. These caps are defensive limits, not protocol constants.
    pub fn new(frame: usize, message: usize, timeout: Duration) -> Result<Self, Error> {
        if !(2..=MAX_FRAME_BYTES).contains(&frame) || !(1..=MAX_MESSAGE_BYTES).contains(&message)
            || timeout.is_zero() || timeout > MAX_TIMEOUT { return Err(Error::InvalidLimits); }
        Ok(Self { frame, message, timeout })
    }
}

/// Encodes one application message. The unreliable channel must fit one frame;
/// the reliable channel can use at most 256 frames. An empty message is allowed.
pub fn encode(payload: &[u8], limits: Limits, reliable: bool) -> Result<Vec<Vec<u8>>, Error> {
    if payload.len() > limits.message { return Err(Error::MessageTooLarge); }
    let capacity = limits.frame - 1;
    let count = if payload.is_empty() { 1 } else { 1 + (payload.len() - 1) / capacity };
    if !reliable && count != 1 { return Err(Error::UnreliableFragment); }
    if count > 256 { return Err(Error::TooManyFragments); }
    let mut out = Vec::new();
    out.try_reserve_exact(count).map_err(|_| Error::Allocation)?;
    for i in 0..count {
        let start = i * capacity;
        let end = payload.len().min(start + capacity);
        let mut frame = Vec::new();
        frame.try_reserve_exact(1 + end - start).map_err(|_| Error::Allocation)?;
        frame.push((count - 1 - i) as u8);
        frame.extend_from_slice(&payload[start..end]);
        out.push(frame);
    }
    Ok(out)
}

/// Decodes exactly one unreliable frame. Unreliable messages never reassemble.
pub fn decode_unreliable(frame: &[u8], limits: Limits) -> Result<Vec<u8>, Error> {
    if frame.is_empty() || frame.len() > limits.frame || frame[0] != 0 { return Err(Error::InvalidFrame); }
    if frame.len() - 1 > limits.message { return Err(Error::MessageTooLarge); }
    let mut result = Vec::new();
    result.try_reserve_exact(frame.len() - 1).map_err(|_| Error::Allocation)?;
    result.extend_from_slice(&frame[1..]);
    Ok(result)
}

/// Own one receiver per reliable channel and call `check_timeout` even when
/// no frames arrive. Any malformed frame, clock error or timeout poisons it;
/// the owner must close the channel rather than resynchronize silently.
pub struct Receiver {
    limits: Limits,
    bytes: Vec<u8>,
    expected: Option<u8>,
    deadline: Option<Instant>,
    last: Option<Instant>,
    poisoned: bool,
}
impl Receiver {
    pub fn new(limits: Limits) -> Self {
        Self { limits, bytes: Vec::new(), expected: None, deadline: None, last: None, poisoned: false }
    }
    fn fail<T>(&mut self, e: Error) -> Result<T, Error> {
        self.bytes.clear(); self.expected = None; self.deadline = None; self.poisoned = true; Err(e)
    }
    pub fn check_timeout(&mut self, now: Instant) -> Result<(), Error> {
        if self.poisoned { return Err(Error::Poisoned); }
        if self.last.is_some_and(|last| now < last) { return self.fail(Error::ClockRegressed); }
        self.last = Some(now);
        if self.deadline.is_some_and(|end| now >= end) { return self.fail(Error::Deadline); }
        Ok(())
    }
    pub fn accept(&mut self, frame: &[u8], now: Instant) -> Result<Option<Vec<u8>>, Error> {
        self.check_timeout(now)?;
        if frame.is_empty() || frame.len() > self.limits.frame { return self.fail(Error::InvalidFrame); }
        let countdown = frame[0];
        if self.expected.is_some_and(|expected| expected != countdown) { return self.fail(Error::Countdown); }
        let part = &frame[1..];
        if part.len() > self.limits.message - self.bytes.len() { return self.fail(Error::MessageTooLarge); }
        if self.bytes.try_reserve(part.len()).is_err() { return self.fail(Error::Allocation); }
        self.bytes.extend_from_slice(part);
        if countdown > 0 {
            if self.deadline.is_none() {
                let Some(deadline) = now.checked_add(self.limits.timeout) else { return self.fail(Error::InvalidLimits); };
                self.deadline = Some(deadline);
            }
            self.expected = Some(countdown - 1);
            Ok(None)
        } else {
            self.expected = None; self.deadline = None;
            Ok(Some(std::mem::take(&mut self.bytes)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn limits() -> Limits { Limits::new(128, 1024, Duration::from_secs(10)).unwrap() }
    #[test]
    fn four_fragment_fixture_matches_browser_and_roundtrips() {
        let bytes: Vec<u8> = (0..400).map(|n| (n % 251) as u8).collect();
        let frames = encode(&bytes, limits(), true).unwrap();
        assert_eq!(frames.iter().map(|f| f[0]).collect::<Vec<_>>(), [3,2,1,0]);
        assert_eq!(frames.iter().map(Vec::len).collect::<Vec<_>>(), [128,128,128,20]);
        let mut recv = Receiver::new(limits()); let now = Instant::now();
        for frame in &frames[..3] { assert_eq!(recv.accept(frame, now), Ok(None)); }
        assert_eq!(recv.accept(&frames[3], now), Ok(Some(bytes)));
        assert_eq!(recv.accept(&[0], now), Ok(Some(vec![])));
    }
    #[test]
    fn bad_sequence_or_timeout_poison_receiver() {
        let now = Instant::now(); let mut r = Receiver::new(limits());
        assert_eq!(r.accept(&[2, 1], now), Ok(None));
        assert_eq!(r.accept(&[0, 2], now), Err(Error::Countdown));
        assert_eq!(r.accept(&[0, 3], now), Err(Error::Poisoned));
        let mut r = Receiver::new(limits()); assert_eq!(r.accept(&[1, 3], now), Ok(None));
        assert_eq!(r.check_timeout(now + Duration::from_secs(10)), Err(Error::Deadline));
        assert_eq!(r.check_timeout(now), Err(Error::Poisoned));
        let mut r = Receiver::new(limits()); assert_eq!(r.check_timeout(now), Ok(()));
        assert_eq!(r.check_timeout(now - Duration::from_millis(1)), Err(Error::ClockRegressed));
    }
    #[test]
    fn invalid_limits_sizes_and_unreliable_cases_fail_closed() {
        assert!(Limits::new(1, 2, Duration::from_secs(1)).is_err());
        assert!(Limits::new(2, 2, Duration::ZERO).is_err());
        assert!(Limits::new(2, 2, MAX_TIMEOUT + Duration::from_nanos(1)).is_err());
        assert_eq!(encode(&vec![7; 128], limits(), false), Err(Error::UnreliableFragment));
        assert_eq!(decode_unreliable(&[1, 4], limits()), Err(Error::InvalidFrame));
        assert_eq!(decode_unreliable(&[0, 8, 7, 6], limits()), Ok(vec![8,7,6]));
        let tiny = Limits::new(2, 257, Duration::from_secs(1)).unwrap();
        assert_eq!(encode(&[1;257], tiny, true), Err(Error::TooManyFragments));
        assert_eq!(encode(&[1;258], tiny, true), Err(Error::MessageTooLarge));
        let mut r = Receiver::new(Limits::new(10, 2, Duration::from_secs(1)).unwrap());
        assert_eq!(r.accept(&[1, 1, 2], Instant::now()), Ok(None));
        assert_eq!(r.accept(&[0, 3], Instant::now()), Err(Error::MessageTooLarge));
    }
}
