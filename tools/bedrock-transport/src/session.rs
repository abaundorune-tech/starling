//! Experimental connection state for the documented Bedrock protocol 2225.
//!
//! This is a networking foundation, **not** an authenticated game client.
//! It does not verify server identity, acquire tokens, perform Login, enable
//! encryption, implement NetherNet, or translate game packets.
//!
//! A pending operation poisons the session until it completes; a cancelled
//! send/receive must not be retried on that connection. Close it instead.

use std::{error::Error, fmt, time::Duration};
use crate::{Transport, batch::{self, Algorithm, Limits, Outgoing}, settings::{NetworkSettings, SettingsResponse}};

const PROTOCOL: i32 = 2225;

#[derive(Debug, PartialEq, Eq)]
pub enum SessionError {
    Timeout,
    Transport,
    InvalidSettings,
    UnsupportedCompression(u16),
    Rejected(i32),
    Poisoned,
    Batch(batch::BatchError),
}
impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "Bedrock session error: {self:?}") }
}
impl Error for SessionError {}

fn outgoing_2225(settings: NetworkSettings) -> Result<Outgoing, SessionError> {
    // Protocol 2225 uses 65535 for None, not the value used by older versions.
    // A zero threshold disables outgoing compression, regardless of algorithm.
    let algorithm = match settings.compression_algorithm {
        0 => Some(Algorithm::Deflate),
        1 => Some(Algorithm::Snappy),
        65535 => None,
        other => return Err(SessionError::UnsupportedCompression(other)),
    };
    Ok(match (algorithm, settings.compression_threshold) {
        (Some(algorithm), n) if n != 0 => Outgoing::Compressed { algorithm, threshold: n as usize },
        _ => Outgoing::Uncompressed,
    })
}

/// A connection whose initial Bedrock settings have not yet been requested.
pub struct AwaitSettings { transport: Transport }
impl AwaitSettings {
    /// Takes ownership of an established RakNet connection.
    pub fn new(transport: Transport) -> Self { Self { transport } }

    /// Makes exactly one initial settings request. On a timeout or error the
    /// endpoint is shut down; do not reuse it. This version is pinned to 2225.
    /// If the caller cancels this *entire future*, normal async drop semantics
    /// apply and shutdown is not awaited; prefer the timeout argument instead.
    pub async fn negotiate_2225(mut self, timeout: Duration, limits: Limits) -> Result<Negotiated, SessionError> {
        let outcome = tokio::time::timeout(timeout, self.transport.request_settings(PROTOCOL)).await;
        let settings = match outcome {
            Err(_) => { self.transport.stop().await; return Err(SessionError::Timeout); }
            Ok(Err(_)) => { self.transport.stop().await; return Err(SessionError::InvalidSettings); }
            Ok(Ok(SettingsResponse::PlayStatus(status))) => { self.transport.stop().await; return Err(SessionError::Rejected(status)); }
            Ok(Ok(SettingsResponse::Settings(settings))) => settings,
        };
        let outgoing = match outgoing_2225(settings) {
            Ok(outgoing) => outgoing,
            Err(error) => { self.transport.stop().await; return Err(error); }
        };
        Ok(Negotiated { transport: self.transport, settings, outgoing, limits, usable: true })
    }

    pub async fn stop(self) { self.transport.stop().await; }
}

/// The server's compression choice has been recorded. No login has occurred.
pub struct Negotiated {
    transport: Transport,
    settings: NetworkSettings,
    outgoing: Outgoing,
    limits: Limits,
    usable: bool,
}
impl Negotiated {
    pub fn settings(&self) -> NetworkSettings { self.settings }

    /// Sends encoded packet headers and bodies as one compression-framed batch.
    /// No proof of server identity exists here: do not send account tokens.
    /// Completion means local admission, not delivery. Cancellation poisons the
    /// connection because the operation may already have been admitted.
    pub async fn send_packets(&mut self, packets: &[&[u8]]) -> Result<(), SessionError> {
        if !self.usable { return Err(SessionError::Poisoned); }
        let bytes = batch::encode(packets, self.outgoing, self.limits).map_err(SessionError::Batch)?;
        self.usable = false;
        match self.transport.send(bytes.into_boxed_slice()).await {
            Ok(()) => { self.usable = true; Ok(()) }
            Err(_) => Err(SessionError::Transport),
        }
    }

    /// Returns every packet from one batch in order. A malformed or cancelled
    /// receive poisons the session: no decoded packet can be silently skipped.
    pub async fn receive_packets(&mut self) -> Result<Vec<Vec<u8>>, SessionError> {
        if !self.usable { return Err(SessionError::Poisoned); }
        self.usable = false;
        let bytes = self.transport.recv().await.map_err(|_| SessionError::Transport)?;
        let packets = batch::decode(&bytes, self.limits).map_err(SessionError::Batch)?;
        self.usable = true;
        Ok(packets)
    }

    /// This terminates the endpoint, not a delivery acknowledgment.
    pub async fn stop(self) { self.transport.stop().await; }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn settings(algorithm: u16, threshold: u16) -> NetworkSettings {
        NetworkSettings { compression_algorithm: algorithm, compression_threshold: threshold,
            client_throttle_enabled: false, client_throttle_threshold: 0, client_throttle_scalar: 0.0 }
    }
    #[test]
    fn supports_only_documented_2225_algorithms() {
        assert!(matches!(outgoing_2225(settings(0, 10)), Ok(Outgoing::Compressed { algorithm: Algorithm::Deflate, threshold: 10 })));
        assert!(matches!(outgoing_2225(settings(1, 1)), Ok(Outgoing::Compressed { algorithm: Algorithm::Snappy, threshold: 1 })));
        assert!(matches!(outgoing_2225(settings(0, 0)), Ok(Outgoing::Uncompressed)));
        assert!(matches!(outgoing_2225(settings(65535, 42)), Ok(Outgoing::Uncompressed)));
        assert!(matches!(outgoing_2225(settings(2, 0)), Err(SessionError::UnsupportedCompression(2))));
    }
}
