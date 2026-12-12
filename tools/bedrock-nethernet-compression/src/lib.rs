//! Isolated unencrypted NetherNet batch compression; NOT a game connection.
//! Wire description: https://minecraft.wiki/w/Bedrock_Edition_protocol#Packet_Format
//! This module is not a replacement for peer trust, auth, Login, or license review.
use std::io::Write;
use flate2::{write::DeflateEncoder, Compression, Decompress, FlushDecompress, Status};
#[path = "../../bedrock-nethernet-core/plain_batch.rs"]
mod plain_batch;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Algorithm { None, Deflate }
#[derive(Debug, PartialEq, Eq)]
pub enum Error { InvalidLimits, WireTooLarge, PlainTooLarge, Malformed, Unsupported, Batch, Allocation }

/// Separate wire and expansion budgets; values are policy limits, not protocol maxima.
pub struct Codec { algorithm: Algorithm, threshold: usize, wire: usize, plain: usize, packets: usize }
impl Codec {
    pub fn new(algorithm: Algorithm, threshold: u16, wire: usize, plain: usize, packets: usize) -> Result<Self, Error> {
        if !(4..=4*1024*1024).contains(&wire) || !(3..4*1024*1024).contains(&plain)
            || !(1..=512).contains(&packets) { return Err(Error::InvalidLimits); }
        Ok(Self { algorithm, threshold: usize::from(threshold), wire, plain, packets })
    }
    /// Threshold zero disables compression; it does not mean compress everything.
    pub fn encode(&self, packets: &[&[u8]]) -> Result<Vec<u8>, Error> {
        // Reserve room for the algorithm byte in the decompressed budget.
        let limits = plain_batch::Limits::new(self.plain + 1, self.packets).map_err(|_| Error::InvalidLimits)?;
        let raw = plain_batch::encode_nethernet(packets, limits).map_err(|_| Error::Batch)?;
        let body = &raw[1..];
        if self.algorithm == Algorithm::None || self.threshold == 0 || body.len() < self.threshold {
            if raw.len() > self.wire { return Err(Error::WireTooLarge); }
            return Ok(raw);
        }
        let mut compressor = DeflateEncoder::new(Vec::new(), Compression::fast());
        compressor.write_all(body).map_err(|_| Error::Malformed)?;
        let compressed = compressor.finish().map_err(|_| Error::Malformed)?;
        if compressed.len() >= self.wire { return Err(Error::WireTooLarge); }
        let mut output = Vec::new();
        output.try_reserve_exact(compressed.len()+1).map_err(|_| Error::Allocation)?;
        output.push(0); output.extend_from_slice(&compressed); Ok(output)
    }
    /// Reject trailing bytes, truncation, unexpected algorithms, and expansion
    /// above the hard limit. Caller must close a session on error.
    pub fn decode(&self, wire: &[u8]) -> Result<Vec<Vec<u8>>, Error> {
        if wire.len() > self.wire { return Err(Error::WireTooLarge); }
        let (&marker, body) = wire.split_first().ok_or(Error::Malformed)?;
        let raw = match marker {
            0xff => {
                if body.len() > self.plain { return Err(Error::PlainTooLarge); }
                body.to_vec()
            }
            0 if self.algorithm == Algorithm::Deflate && self.threshold != 0 => inflate_bounded(body, self.plain)?,
            _ => return Err(Error::Unsupported),
        };
        let mut batch = Vec::new();
        batch.try_reserve_exact(raw.len()+1).map_err(|_| Error::Allocation)?;
        batch.push(0xff); batch.extend_from_slice(&raw);
        let limits = plain_batch::Limits::new(self.plain + 1, self.packets).map_err(|_| Error::InvalidLimits)?;
        plain_batch::decode_nethernet(&batch, limits).map_err(|_| Error::Batch)
    }
}

fn inflate_bounded(input: &[u8], limit: usize) -> Result<Vec<u8>, Error> {
    let mut inflater = Decompress::new(false); // false = raw DEFLATE, not zlib/gzip
    let mut output = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let before_in = inflater.total_in(); let before_out = inflater.total_out();
        let offset = usize::try_from(before_in).map_err(|_| Error::Malformed)?;
        if offset > input.len() { return Err(Error::Malformed); }
        let status = inflater.decompress(&input[offset..], &mut chunk, FlushDecompress::None).map_err(|_| Error::Malformed)?;
        let read = usize::try_from(inflater.total_in() - before_in).map_err(|_| Error::Malformed)?;
        let written = usize::try_from(inflater.total_out() - before_out).map_err(|_| Error::Malformed)?;
        if written > limit - output.len() { return Err(Error::PlainTooLarge); }
        output.try_reserve(written).map_err(|_| Error::Allocation)?;
        output.extend_from_slice(&chunk[..written]);
        if status == Status::StreamEnd {
            if offset + read != input.len() { return Err(Error::Malformed); }
            return Ok(output);
        }
        if read == 0 && written == 0 { return Err(Error::Malformed); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn codec(threshold:u16, wire:usize, plain:usize) -> Codec { Codec::new(Algorithm::Deflate,threshold,wire,plain,8).unwrap() }
    #[test]
    fn threshold_none_and_deflate_roundtrip() {
        let c=codec(10,2048,1024);
        let small=c.encode(&[b"abc"]).unwrap(); assert_eq!(small,[0xff,3,b'a',b'b',b'c']);
        let large=vec![0x45;200]; let zipped=c.encode(&[&large]).unwrap(); assert_eq!(zipped[0],0);
        assert_eq!(c.decode(&zipped).unwrap(),vec![large.clone()]);
        let c=codec(0,2048,1024); assert_eq!(c.encode(&[&large]).unwrap()[0],0xff);
        assert_eq!(c.decode(&zipped),Err(Error::Unsupported));
        let c=Codec::new(Algorithm::None,10,2048,1024,8).unwrap();
        assert_eq!(c.encode(&[&large]).unwrap()[0],0xff);
        assert_eq!(c.decode(&zipped),Err(Error::Unsupported));
    }
    #[test]
    fn rejects_bombs_trailing_truncated_and_bad_framing() {
        let c=codec(1,2048,1024); let zipped=c.encode(&[&[0x55;200]]).unwrap();
        let small=codec(1,2048,64); assert_eq!(small.decode(&zipped),Err(Error::PlainTooLarge));
        for n in 0..zipped.len() { assert!(c.decode(&zipped[..n]).is_err(),"prefix {n}"); }
        let mut trailing=zipped.clone(); trailing.push(0); assert_eq!(c.decode(&trailing),Err(Error::Malformed));
        assert_eq!(c.decode(&[1,0]),Err(Error::Unsupported));
        assert_eq!(c.decode(&[0xff,0]),Err(Error::Batch));
        assert_eq!(c.decode(&vec![0xff;2049]),Err(Error::WireTooLarge));
        assert!(Codec::new(Algorithm::Deflate,1,1,10,1).is_err());
        assert!(Codec::new(Algorithm::Deflate,1,10,4*1024*1024,1).is_err());
    }
}
