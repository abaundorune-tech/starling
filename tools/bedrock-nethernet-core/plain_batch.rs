//! Initial post-settings, unencrypted, *uncompressed-only* Bedrock batches.
//! Based on public packet documentation. No Login, crypto, or compression.
//! A caller MUST reject compressed/encrypted input and close the connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error { InvalidLimits, EmptyBatch, EmptyPacket, TooLarge, TooManyPackets, InvalidVarInt, Truncated, UnsupportedAlgorithm, Allocation }

#[derive(Clone, Copy)]
pub struct Limits { bytes: usize, packets: usize }
impl Limits {
    pub fn new(bytes: usize, packets: usize) -> Result<Self, Error> {
        if !(3..=4*1024*1024).contains(&bytes) || !(1..=512).contains(&packets) { return Err(Error::InvalidLimits); }
        Ok(Self { bytes, packets })
    }
}
fn varint(mut n: u32, out: &mut Vec<u8>) {
    while n >= 0x80 { out.push((n as u8 & 0x7f) | 0x80); n >>= 7; }
    out.push(n as u8);
}
fn read(input: &[u8], cursor: &mut usize) -> Result<usize, Error> {
    let mut result = 0u32;
    for i in 0..5 {
        let b = *input.get(*cursor).ok_or(Error::Truncated)?; *cursor += 1;
        if i == 4 && (b & 0xf0) != 0 { return Err(Error::InvalidVarInt); }
        result |= u32::from(b & 0x7f) << (i * 7);
        if (b & 0x80) == 0 {
            if i > 0 && b == 0 { return Err(Error::InvalidVarInt); }
            return Ok(result as usize);
        }
    }
    Err(Error::InvalidVarInt)
}
/// Packets include their Bedrock packet headers and payloads, not length prefixes.
pub fn encode(packets: &[&[u8]], limits: Limits) -> Result<Vec<u8>, Error> {
    encode_for(packets, limits, true)
}
/// NetherNet has no RakNet 0xFE marker; the compression byte is first.
pub fn encode_nethernet(packets: &[&[u8]], limits: Limits) -> Result<Vec<u8>, Error> {
    encode_for(packets, limits, false)
}
fn encode_for(packets: &[&[u8]], limits: Limits, raknet: bool) -> Result<Vec<u8>, Error> {
    if packets.is_empty() { return Err(Error::EmptyBatch); }
    if packets.len() > limits.packets { return Err(Error::TooManyPackets); }
    let mut out = Vec::new();
    out.try_reserve(2).map_err(|_| Error::Allocation)?;
    if raknet { out.push(0xfe); }
    out.push(0xff);
    for packet in packets {
        if packet.is_empty() { return Err(Error::EmptyPacket); }
        let n = u32::try_from(packet.len()).map_err(|_| Error::TooLarge)?;
        let mut prefix = Vec::new(); prefix.try_reserve(5).map_err(|_| Error::Allocation)?; varint(n, &mut prefix);
        let extra = prefix.len().checked_add(packet.len()).ok_or(Error::TooLarge)?;
        if extra > limits.bytes - out.len() { return Err(Error::TooLarge); }
        out.try_reserve(extra).map_err(|_| Error::Allocation)?;
        out.extend_from_slice(&prefix); out.extend_from_slice(packet);
    }
    Ok(out)
}
/// Returns all packets, or none on malformed/truncated/unsupported batches.
pub fn decode(bytes: &[u8], limits: Limits) -> Result<Vec<Vec<u8>>, Error> {
    decode_for(bytes, limits, true)
}
pub fn decode_nethernet(bytes: &[u8], limits: Limits) -> Result<Vec<Vec<u8>>, Error> {
    decode_for(bytes, limits, false)
}
fn decode_for(bytes: &[u8], limits: Limits, raknet: bool) -> Result<Vec<Vec<u8>>, Error> {
    if bytes.len() > limits.bytes { return Err(Error::TooLarge); }
    let prefix = if raknet { 2 } else { 1 };
    if bytes.len() < prefix { return Err(Error::Truncated); }
    if (raknet && bytes[0] != 0xfe) || bytes[prefix-1] != 0xff { return Err(Error::UnsupportedAlgorithm); }
    let mut cursor = prefix; let mut packets = Vec::new();
    while cursor < bytes.len() {
        if packets.len() == limits.packets { return Err(Error::TooManyPackets); }
        let n = read(bytes, &mut cursor)?;
        if n == 0 { return Err(Error::EmptyPacket); }
        if n > bytes.len() - cursor { return Err(Error::Truncated); }
        let mut packet = Vec::new(); packet.try_reserve_exact(n).map_err(|_| Error::Allocation)?;
        packet.extend_from_slice(&bytes[cursor..cursor+n]); cursor += n;
        packets.try_reserve(1).map_err(|_| Error::Allocation)?; packets.push(packet);
    }
    if packets.is_empty() { return Err(Error::EmptyBatch); }
    Ok(packets)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_wire_and_multiple_packet_roundtrip() {
        let limits = Limits::new(256, 4).unwrap();
        let result = encode(&[&[0x8f,1], &[0x02,7,8]], limits).unwrap();
        assert_eq!(result, [0xfe,0xff,2,0x8f,1,3,2,7,8]);
        assert_eq!(decode(&result, limits).unwrap(), vec![vec![0x8f,1],vec![2,7,8]]);
    }
    #[test]
    fn nethernet_does_not_accept_raknet_marker() {
        let limits = Limits::new(256, 4).unwrap();
        let packets = [&[0x55,1][..], &[0x66,2,3][..]];
        let encoded = encode_nethernet(&packets, limits).unwrap();
        assert_eq!(encoded, [0xff,2,0x55,1,3,0x66,2,3]);
        assert_eq!(decode_nethernet(&encoded, limits).unwrap(), vec![vec![0x55,1],vec![0x66,2,3]]);
        assert_eq!(decode_nethernet(&encode(&packets, limits).unwrap(), limits), Err(Error::UnsupportedAlgorithm));
        assert_eq!(decode(&encoded, limits), Err(Error::UnsupportedAlgorithm));
    }
    #[test]
    fn rejects_compression_truncation_bad_lengths_and_bounds() {
        let lim=Limits::new(16,1).unwrap();
        for data in [&[][..], &[0xfe][..], &[0xfe,0xff,2,1][..]] { assert_eq!(decode(data,lim),Err(Error::Truncated)); }
        for alg in [0,1,2] { assert_eq!(decode(&[0xfe,alg,1,1],lim),Err(Error::UnsupportedAlgorithm)); }
        assert_eq!(decode(&[0xfe,0xff],lim),Err(Error::EmptyBatch));
        assert_eq!(decode(&[0xfe,0xff,0],lim),Err(Error::EmptyPacket));
        assert_eq!(decode(&[0xfe,0xff,0x81,0,1],lim),Err(Error::InvalidVarInt));
        assert_eq!(decode(&[0xfe,0xff,0xff,0xff,0xff,0xff,0x10],lim),Err(Error::InvalidVarInt));
        assert_eq!(decode(&[0xfe,0xff,1,1,1,2],lim),Err(Error::TooManyPackets));
        assert_eq!(encode(&[&[0;20]],lim),Err(Error::TooLarge));
        assert_eq!(encode(&[&[]],lim),Err(Error::EmptyPacket));
        assert_eq!(encode(&[],lim),Err(Error::EmptyBatch));
    }
    #[test]
    fn every_truncated_prefix_rejects_single_packet_fixture() {
        let lim=Limits::new(256,4).unwrap(); let full=encode(&[&[0xaa;130]],lim).unwrap();
        for i in 0..full.len() { assert!(decode(&full[..i],lim).is_err(), "prefix {i}"); }
    }
}
