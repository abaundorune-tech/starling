//! Bounded Bedrock batch framing after network settings, without encryption.
//!
//! Based on the public wire format at
//! <https://minecraft.wiki/w/Bedrock_Edition_protocol>. This is a prototype,
//! not a complete implementation of the connection's encryption or lifecycle.

use std::{error::Error, fmt, io::Write};
use flate2::{Compression, Decompress, FlushDecompress, Status, write::DeflateEncoder};

const RAKNET_MARKER: u8 = 0xfe;
const DEFLATE: u8 = 0x00;
const SNAPPY: u8 = 0x01;
const UNCOMPRESSED: u8 = 0xff;

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Maximum size including the RakNet marker and compression byte.
    pub max_encoded_bytes: usize,
    /// Maximum size after decompression, including packet length prefixes.
    pub max_decoded_bytes: usize,
    pub max_packets: usize,
}
impl Default for Limits {
    fn default() -> Self { Self { max_encoded_bytes: 2 * 1024 * 1024, max_decoded_bytes: 4 * 1024 * 1024, max_packets: 512 } }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Algorithm { Deflate, Snappy }

/// Explicit sender configuration. Selecting this requires version-specific
/// interpretation of the server's settings; it is not inferred automatically.
#[derive(Debug, Clone, Copy)]
pub enum Outgoing {
    /// Compression framing is active, but this batch will be sent uncompressed.
    Uncompressed,
    /// Compress batches of at least `threshold` bytes; smaller ones use 0xff.
    Compressed { algorithm: Algorithm, threshold: usize },
}

#[derive(Debug, PartialEq, Eq)]
pub enum BatchError {
    MissingMarker, MissingAlgorithm, UnknownAlgorithm(u8), TooLarge,
    TooManyPackets, EmptyPacket, EmptyBatch, InvalidVarInt, Truncated,
    Compression, TrailingCompressedData,
}
impl fmt::Display for BatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "invalid Bedrock batch: {self:?}") }
}
impl Error for BatchError {}

fn put_varint(mut value: u32, out: &mut Vec<u8>) {
    while value >= 0x80 { out.push((value as u8 & 0x7f) | 0x80); value >>= 7; }
    out.push(value as u8);
}
fn get_varint(input: &mut &[u8]) -> Result<u32, BatchError> {
    let mut result = 0u32;
    for i in 0..5 {
        let (&b, rest) = input.split_first().ok_or(BatchError::Truncated)?;
        *input = rest;
        if i == 4 && b & 0xf0 != 0 { return Err(BatchError::InvalidVarInt); }
        result |= u32::from(b & 0x7f) << (i * 7);
        if b & 0x80 == 0 { return Ok(result); }
    }
    Err(BatchError::InvalidVarInt)
}

/// Encodes one RakNet batch after compression framing has been enabled.
/// Each input contains a packet header and payload, but not its length prefix.
pub fn encode(packets: &[&[u8]], outgoing: Outgoing, limits: Limits) -> Result<Vec<u8>, BatchError> {
    if packets.is_empty() { return Err(BatchError::EmptyBatch); }
    if packets.len() > limits.max_packets { return Err(BatchError::TooManyPackets); }
    let mut plain = Vec::new();
    for packet in packets {
        if packet.is_empty() { return Err(BatchError::EmptyPacket); }
        let len = u32::try_from(packet.len()).map_err(|_| BatchError::TooLarge)?;
        let mut length = Vec::with_capacity(5);
        put_varint(len, &mut length);
        let size = plain.len().checked_add(length.len()).and_then(|n| n.checked_add(packet.len())).ok_or(BatchError::TooLarge)?;
        if size > limits.max_decoded_bytes { return Err(BatchError::TooLarge); }
        plain.extend_from_slice(&length);
        plain.extend_from_slice(packet);
    }
    let (tag, body) = match outgoing {
        Outgoing::Uncompressed => (UNCOMPRESSED, plain),
        Outgoing::Compressed { algorithm, threshold } if plain.len() >= threshold => match algorithm {
            Algorithm::Deflate => {
                let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
                encoder.write_all(&plain).map_err(|_| BatchError::Compression)?;
                (DEFLATE, encoder.finish().map_err(|_| BatchError::Compression)?)
            }
            Algorithm::Snappy => (SNAPPY, snap::raw::Encoder::new().compress_vec(&plain).map_err(|_| BatchError::Compression)?),
        },
        Outgoing::Compressed { .. } => (UNCOMPRESSED, plain),
    };
    if body.len().checked_add(2).ok_or(BatchError::TooLarge)? > limits.max_encoded_bytes { return Err(BatchError::TooLarge); }
    let mut result = Vec::with_capacity(body.len() + 2);
    result.extend_from_slice(&[RAKNET_MARKER, tag]);
    result.extend_from_slice(&body);
    Ok(result)
}

fn inflate(input: &[u8], limit: usize) -> Result<Vec<u8>, BatchError> {
    let mut decoder = Decompress::new(false); // raw DEFLATE, no zlib wrapper
    let mut output = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        let before_in = decoder.total_in();
        let before_out = decoder.total_out();
        let input_pos = usize::try_from(before_in).map_err(|_| BatchError::TooLarge)?;
        let available = input.get(input_pos..).ok_or(BatchError::Compression)?;
        let status = decoder.decompress(available, &mut chunk, FlushDecompress::None).map_err(|_| BatchError::Compression)?;
        let written = usize::try_from(decoder.total_out() - before_out).map_err(|_| BatchError::TooLarge)?;
        if output.len().checked_add(written).ok_or(BatchError::TooLarge)? > limit { return Err(BatchError::TooLarge); }
        output.extend_from_slice(&chunk[..written]);
        if status == Status::StreamEnd {
            if decoder.total_in() != input.len() as u64 { return Err(BatchError::TrailingCompressedData); }
            return Ok(output);
        }
        if decoder.total_in() == before_in && decoder.total_out() == before_out { return Err(BatchError::Truncated); }
    }
}

/// Decodes and validates an entire post-negotiation batch before returning any
/// packets. Decompression and packet-count limits are enforced on untrusted input.
pub fn decode(batch: &[u8], limits: Limits) -> Result<Vec<Vec<u8>>, BatchError> {
    if batch.len() > limits.max_encoded_bytes { return Err(BatchError::TooLarge); }
    let (&marker, rest) = batch.split_first().ok_or(BatchError::MissingMarker)?;
    if marker != RAKNET_MARKER { return Err(BatchError::MissingMarker); }
    let (&tag, body) = rest.split_first().ok_or(BatchError::MissingAlgorithm)?;
    let plain = match tag {
        UNCOMPRESSED => {
            if body.len() > limits.max_decoded_bytes { return Err(BatchError::TooLarge); }
            body.to_vec()
        }
        DEFLATE => inflate(body, limits.max_decoded_bytes)?,
        SNAPPY => {
            let decoded = snap::raw::decompress_len(body).map_err(|_| BatchError::Compression)?;
            if decoded > limits.max_decoded_bytes { return Err(BatchError::TooLarge); }
            snap::raw::Decoder::new().decompress_vec(body).map_err(|_| BatchError::Compression)?
        }
        other => return Err(BatchError::UnknownAlgorithm(other)),
    };
    let mut input = plain.as_slice();
    let mut packets = Vec::new();
    while !input.is_empty() {
        if packets.len() >= limits.max_packets { return Err(BatchError::TooManyPackets); }
        let size = get_varint(&mut input)? as usize;
        if size == 0 { return Err(BatchError::EmptyPacket); }
        if size > input.len() { return Err(BatchError::Truncated); }
        let (packet, rest) = input.split_at(size);
        packets.push(packet.to_vec());
        input = rest;
    }
    if packets.is_empty() { return Err(BatchError::EmptyBatch); }
    Ok(packets)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrips_both_algorithms_and_small_uncompressed_batch() {
        let payload = vec![42; 100_000];
        let packets: &[&[u8]] = &[&[0x8f, 1], &payload];
        for algorithm in [Algorithm::Deflate, Algorithm::Snappy] {
            let wire = encode(packets, Outgoing::Compressed { algorithm, threshold: 1 }, Limits::default()).unwrap();
            assert_eq!(wire[1], if algorithm == Algorithm::Deflate { 0 } else { 1 });
            assert_eq!(decode(&wire, Limits::default()).unwrap(), vec![packets[0].to_vec(), payload.clone()]);
            let small = encode(&[b"x"], Outgoing::Compressed { algorithm, threshold: 99 }, Limits::default()).unwrap();
            assert_eq!(small, [0xfe, 0xff, 1, b'x']);
            assert_eq!(decode(&small, Limits::default()).unwrap(), vec![b"x".to_vec()]);
        }
    }
    #[test]
    fn decodes_independent_raw_deflate_and_snappy_vectors() {
        // Raw DEFLATE produced independently by Python zlib with wbits=-15.
        let deflate = [0xfe, 0x00, 0x63, 0xea, 0x67, 0x04, 0x00];
        // Snappy block with an uncompressed three-byte literal: length, tag, data.
        let snappy = [0xfe, 0x01, 0x03, 0x08, 0x02, 0x8f, 0x01];
        for wire in [&deflate[..], &snappy[..]] {
            assert_eq!(decode(wire, Limits::default()).unwrap(), vec![vec![0x8f, 1]]);
        }
    }
    #[test]
    fn rejects_limits_malformed_and_truncated_streams() {
        let limits = Limits { max_encoded_bytes: 100, max_decoded_bytes: 10, max_packets: 1 };
        assert_eq!(decode(&[], limits), Err(BatchError::MissingMarker));
        assert_eq!(decode(&[0xfe], limits), Err(BatchError::MissingAlgorithm));
        assert_eq!(decode(&[0xfe, 9], limits), Err(BatchError::UnknownAlgorithm(9)));
        assert_eq!(decode(&[0xfe, 0xff, 0], limits), Err(BatchError::EmptyPacket));
        assert_eq!(decode(&[0xfe, 0xff, 5, 1], limits), Err(BatchError::Truncated));
        assert_eq!(decode(&[0xfe, 0xff, 0xff, 0xff, 0xff, 0xff, 0x10], limits), Err(BatchError::InvalidVarInt));
        assert_eq!(decode(&[0xfe, 0xff, 1, 1, 1, 2], limits), Err(BatchError::TooManyPackets));
        let large = encode(&[&[1; 50]], Outgoing::Compressed { algorithm: Algorithm::Deflate, threshold: 1 }, Limits::default()).unwrap();
        assert_eq!(decode(&large, limits), Err(BatchError::TooLarge));
        let snappy = encode(&[&[1; 50]], Outgoing::Compressed { algorithm: Algorithm::Snappy, threshold: 1 }, Limits::default()).unwrap();
        assert_eq!(decode(&snappy, limits), Err(BatchError::TooLarge));
        let mut bad = large.clone(); bad.pop();
        assert!(decode(&bad, Limits::default()).is_err());
        let mut trailing = large; trailing.push(0);
        assert_eq!(decode(&trailing, Limits::default()), Err(BatchError::TrailingCompressedData));
    }
}
