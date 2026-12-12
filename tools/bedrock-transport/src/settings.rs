//! First Bedrock protocol exchange over RakNet, before compression or Login.
//!
//! This intentionally does not process encrypted or compression-framed batches.
//! Packet formats: <https://minecraft.wiki/w/Bedrock_Edition_protocol> and
//! <https://minecraft.wiki/w/Bedrock_Edition_protocol/Packets> (protocol 2225).
//! A supplied version is sent verbatim and is not a compatibility guarantee.

use std::{error::Error, fmt};

const BATCH_MARKER: u8 = 0xfe;
const REQUEST_NETWORK_SETTINGS: u32 = 0xc1;
const NETWORK_SETTINGS: u32 = 0x8f;
const PLAY_STATUS: u32 = 0x02;
// Settings should fit comfortably here. Refuse untrusted large batches before
// allocating a packet list; this bound is not a general gameplay packet limit.
const MAX_SETTINGS_BATCH: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NetworkSettings {
    pub compression_threshold: u16,
    /// Wire value; supported algorithms depend on the Bedrock protocol version.
    /// No compression is performed by this prototype.
    pub compression_algorithm: u16,
    pub client_throttle_enabled: bool,
    pub client_throttle_threshold: u8,
    pub client_throttle_scalar: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SettingsResponse {
    Settings(NetworkSettings),
    /// The server can reject an unsupported version with a PlayStatus packet.
    /// This is its raw signed status, not evidence of a successful login.
    PlayStatus(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    MissingMarker,
    BatchTooLarge,
    Truncated,
    InvalidVarInt,
    EmptyPacket,
    InvalidHeader,
    UnexpectedPacket,
    /// Do not silently discard packets arriving alongside the settings reply.
    MultiplePackets,
    InvalidPayload,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "invalid Bedrock settings response: {self:?}") }
}
impl Error for DecodeError {}

fn write_varint(mut value: u32, out: &mut Vec<u8>) {
    while value >= 0x80 {
        out.push((value as u8 & 0x7f) | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

fn read_varint(input: &mut &[u8]) -> Result<u32, DecodeError> {
    let mut result = 0u32;
    for i in 0..5 {
        let (&byte, rest) = input.split_first().ok_or(DecodeError::Truncated)?;
        *input = rest;
        if i == 4 && byte & 0xf0 != 0 { return Err(DecodeError::InvalidVarInt); }
        result |= u32::from(byte & 0x7f) << (7 * i);
        if byte & 0x80 == 0 { return Ok(result); }
    }
    Err(DecodeError::InvalidVarInt)
}

/// Encode Request Network Settings without a transport-specific batch marker.
pub fn request_network_settings_nethernet(protocol_version: i32) -> Box<[u8]> {
    let mut packet = Vec::with_capacity(6);
    write_varint(REQUEST_NETWORK_SETTINGS, &mut packet);
    packet.extend_from_slice(&protocol_version.to_be_bytes());
    let mut batch = Vec::with_capacity(7);
    write_varint(packet.len() as u32, &mut batch);
    batch.extend_from_slice(&packet);
    batch.into_boxed_slice()
}

/// RakNet adds 0xFE; NetherNet delivers only the length-prefixed batch.
pub fn request_network_settings(protocol_version: i32) -> Box<[u8]> {
    let body = request_network_settings_nethernet(protocol_version);
    let mut batch = Vec::with_capacity(body.len() + 1);
    batch.push(BATCH_MARKER);
    batch.extend_from_slice(&body);
    batch.into_boxed_slice()
}

/// Decode one initial uncompressed RakNet batch.
pub fn parse_settings_response(batch: &[u8]) -> Result<SettingsResponse, DecodeError> {
    if batch.len() > MAX_SETTINGS_BATCH { return Err(DecodeError::BatchTooLarge); }
    let (&marker, remaining) = batch.split_first().ok_or(DecodeError::MissingMarker)?;
    if marker != BATCH_MARKER { return Err(DecodeError::MissingMarker); }
    parse_settings_response_nethernet(remaining)
}

/// NetherNet has no 0xFE RakNet packet marker. Multiple packets fail closed.
pub fn parse_settings_response_nethernet(mut remaining: &[u8]) -> Result<SettingsResponse, DecodeError> {
    if remaining.len() > MAX_SETTINGS_BATCH { return Err(DecodeError::BatchTooLarge); }
    let mut result = None;
    while !remaining.is_empty() {
        let size = read_varint(&mut remaining)? as usize;
        if size == 0 { return Err(DecodeError::EmptyPacket); }
        if size > remaining.len() { return Err(DecodeError::Truncated); }
        let (mut packet, rest) = remaining.split_at(size);
        remaining = rest;
        if result.is_some() { return Err(DecodeError::MultiplePackets); }
        let header = read_varint(&mut packet)?;
        // This prototype does not implement subclients or extensions.
        if header > 0x3ff { return Err(DecodeError::InvalidHeader); }
        result = Some(match header {
            NETWORK_SETTINGS => {
                if packet.len() != 10 { return Err(DecodeError::InvalidPayload); }
                SettingsResponse::Settings(NetworkSettings {
                    compression_threshold: u16::from_le_bytes([packet[0], packet[1]]),
                    compression_algorithm: u16::from_le_bytes([packet[2], packet[3]]),
                    client_throttle_enabled: packet[4] != 0,
                    client_throttle_threshold: packet[5],
                    client_throttle_scalar: f32::from_le_bytes([packet[6], packet[7], packet[8], packet[9]]),
                })
            }
            PLAY_STATUS => {
                if packet.len() != 4 { return Err(DecodeError::InvalidPayload); }
                SettingsResponse::PlayStatus(i32::from_be_bytes([packet[0], packet[1], packet[2], packet[3]]))
            }
            _ => return Err(DecodeError::UnexpectedPacket),
        });
    }
    result.ok_or(DecodeError::EmptyPacket)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_big_endian_and_packet_is_uncompressed() {
        assert_eq!(&*request_network_settings(2225), &[0xfe, 6, 0xc1, 1, 0, 0, 8, 0xb1]);
        assert_eq!(&*request_network_settings_nethernet(2225), &[6, 0xc1, 1, 0, 0, 8, 0xb1]);
        assert!(parse_settings_response_nethernet(&[0xfe, 12, 0x8f, 1, 0, 2, 0xff, 0xff, 1, 5, 0, 0, 0x80, 0x3f]).is_err());
    }

    #[test]
    fn parses_settings_and_play_status() {
        let settings = [0xfe, 12, 0x8f, 1, 0x00, 0x02, 0x01, 0x00, 1, 5, 0, 0, 0x80, 0x3f];
        assert_eq!(parse_settings_response_nethernet(&settings[1..]), parse_settings_response(&settings));
        assert_eq!(parse_settings_response(&settings), Ok(SettingsResponse::Settings(NetworkSettings {
            compression_threshold: 512, compression_algorithm: 1, client_throttle_enabled: true,
            client_throttle_threshold: 5, client_throttle_scalar: 1.0,
        })));
        assert_eq!(parse_settings_response(&[0xfe, 5, 2, 0, 0, 0, 1]), Ok(SettingsResponse::PlayStatus(1)));
    }

    #[test]
    fn rejects_truncation_overflow_reserved_and_multiple() {
        assert_eq!(parse_settings_response(&[]), Err(DecodeError::MissingMarker));
        assert_eq!(parse_settings_response(&[0xfe, 0]), Err(DecodeError::EmptyPacket));
        assert_eq!(parse_settings_response(&[0xfe, 0x80]), Err(DecodeError::Truncated));
        assert_eq!(parse_settings_response(&[0xfe, 0xff, 0xff, 0xff, 0xff, 0x10]), Err(DecodeError::InvalidVarInt));
        assert_eq!(parse_settings_response(&[0xfe, 5, 2, 0, 0, 0]), Err(DecodeError::Truncated));
        assert_eq!(parse_settings_response(&[0xfe, 2, 0x82, 8]), Err(DecodeError::InvalidHeader));
        assert_eq!(parse_settings_response(&[0xfe, 5, 2, 0, 0, 0, 1, 1, 2]), Err(DecodeError::MultiplePackets));
        assert_eq!(parse_settings_response(&[0xfe, 2, 0x8f, 1]), Err(DecodeError::InvalidPayload));
        assert_eq!(parse_settings_response(&vec![0xfe; MAX_SETTINGS_BATCH + 1]), Err(DecodeError::BatchTooLarge));
    }

    #[test]
    fn all_truncated_prefixes_are_safe() {
        let valid = [0xfe, 12, 0x8f, 1, 0x00, 0x02, 0x01, 0x00, 1, 5, 0, 0, 0x80, 0x3f];
        for n in 0..valid.len() { assert!(parse_settings_response(&valid[..n]).is_err(), "prefix {n}"); }
    }
}
