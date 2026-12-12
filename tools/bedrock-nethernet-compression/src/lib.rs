//! Isolated unencrypted NetherNet batch compression; NOT a game connection.
//! Wire description: https://minecraft.wiki/w/Bedrock_Edition_protocol#Packet_Format
//! This module is not a replacement for peer trust, auth, Login, or license review.
use std::io::Write;
use flate2::{write::DeflateEncoder, Compression, Decompress, FlushDecompress, Status};
#[path = "../../bedrock-nethernet-core/plain_batch.rs"]
mod plain_batch;

#[path = "../../bedrock-nethernet-core/settings_session.rs"]
pub mod settings_session;
#[path = "../../bedrock-nethernet-core/move_player.rs"]
pub mod move_player;
// CI diagnostic only; exposes a narrowly bounded C ABI, never production JNI.
#[cfg(feature = "fixture-compression")]
#[path = "../../bedrock-nethernet-core/fixture_ffi.rs"]
mod fixture_ffi;
use settings_session::session::{self, Channel, Frame, Session};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Algorithm { None, Deflate }
#[derive(Debug, PartialEq, Eq)]
pub enum Error { InvalidLimits, WireTooLarge, PlainTooLarge, Malformed, Unsupported, Batch, Allocation,
    Settings(settings_session::Error), Session(session::Error) }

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

/// A compression-aware owner of one already-negotiated NetherNet session.
/// This does not provide signaling, trust, authentication or Login. Its owner
/// must shut down WebRTC on fatal errors and schedule `check_timeout`.
pub struct BatchSession { transport: Session, codec: Codec }
impl BatchSession {
    pub fn from_settings(settings: settings_session::SettingsSession, wire: usize, plain: usize, packets: usize) -> Result<Self, Error> {
        let (mut transport, negotiated) = settings.into_negotiated_parts().map_err(Error::Settings)?;
        let algorithm = match negotiated.algorithm {
            settings_session::Algorithm::None => Algorithm::None,
            settings_session::Algorithm::Deflate => Algorithm::Deflate,
            settings_session::Algorithm::Snappy => { transport.transport_failed(); return Err(Error::Unsupported); }
        };
        let codec = match Codec::new(algorithm, negotiated.threshold, wire, plain, packets) {
            Ok(codec) => codec,
            Err(error) => { transport.transport_failed(); return Err(error); }
        };
        Ok(Self { transport, codec })
    }
    /// A failed queue admission leaves no frame queued; backpressure is retryable.
    pub fn send(&mut self, channel: Channel, packets: &[&[u8]]) -> Result<(), Error> {
        let bytes = self.codec.encode(packets)?;
        self.transport.send(channel, &bytes).map_err(Error::Session)
    }
    pub fn send_packets(&mut self, channel: Channel, packets: &[&[u8]]) -> Result<(), Error> {
        self.send(channel, packets)
    }
    pub fn next_frame(&self) -> Result<Option<&Frame>, Error> { self.transport.next_frame().map_err(Error::Session) }
    pub fn frame_admitted(&mut self) -> Result<(), Error> { self.transport.frame_admitted().map_err(Error::Session) }
    pub fn receive_frame(&mut self, channel: Channel, bytes: &[u8], now: Instant) -> Result<(), Error> {
        self.transport.receive_frame(channel, bytes, now).map_err(Error::Session)
    }
    pub fn next_packets(&mut self) -> Result<Option<(Channel, Vec<Vec<u8>>)>, Error> {
        let Some(message) = self.transport.next_message().map_err(Error::Session)? else { return Ok(None); };
        match self.codec.decode(&message.bytes) {
            Ok(packets) => Ok(Some((message.channel, packets))),
            Err(error) => { self.transport.transport_failed(); Err(error) }
        }
    }
    pub fn check_timeout(&mut self, now: Instant) -> Result<(), Error> { self.transport.check_timeout(now).map_err(Error::Session) }
    pub fn transport_failed(&mut self) { self.transport.transport_failed(); }
    pub fn close(&mut self) { self.transport.close(); }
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
    fn negotiated(algorithm: u16, threshold: u16) -> settings_session::SettingsSession {
        use settings_session::session::{self, framing::Limits, QueueLimits};
        use std::time::Duration;
        let mut transport = session::Session::new(
            Limits::new(128,1024,Duration::from_secs(10)).unwrap(),
            QueueLimits::new(16,4096,8,4096).unwrap());
        transport.activate_after_external_verification().unwrap(); // test fixture only, not trust
        let mut s = settings_session::SettingsSession::new(transport);
        let now = Instant::now(); s.begin(2225,now).unwrap(); s.frame_admitted().unwrap();
        let [t0,t1] = threshold.to_le_bytes(); let [a0,a1] = algorithm.to_le_bytes();
        s.receive_frame(Channel::Reliable,&[0,12,0x8f,1,t0,t1,a0,a1,0,0,0,0,0,0],now).unwrap();
        s
    }
    #[test]
    fn negotiated_session_uses_selected_compression_and_rejects_snappy() {
        let mut a=BatchSession::from_settings(negotiated(0,20),1024,1000,8).unwrap();
        let mut b=BatchSession::from_settings(negotiated(0,20),1024,1000,8).unwrap();
        let packet:Vec<u8>=(0..500).map(|x| (x%251) as u8).collect();
        a.send(Channel::Reliable,&[&packet]).unwrap();
        let mut frames=0;
        while let Some(frame)=a.next_frame().unwrap() {
            let frame=frame.bytes.clone(); b.receive_frame(Channel::Reliable,&frame,Instant::now()).unwrap();
            a.frame_admitted().unwrap(); frames+=1;
        }
        assert!(frames>=2); // compressed, but deliberately requires fragmentation
        assert_eq!(b.next_packets().unwrap(),Some((Channel::Reliable,vec![packet])));
        b.receive_frame(Channel::Reliable,&[0,0,1,2,3],Instant::now()).unwrap();
        assert!(b.next_packets().is_err());
        assert_eq!(b.next_frame(),Err(Error::Session(session::Error::Failed)));
        assert!(matches!(BatchSession::from_settings(negotiated(1,20),1024,1000,8),Err(Error::Unsupported)));
    }

    #[test]
    fn decoded_compressed_batch_exposes_documented_move_player_fields() {
        let mut a=BatchSession::from_settings(negotiated(0,1),1024,1000,8).unwrap();
        let mut b=BatchSession::from_settings(negotiated(0,1),1024,1000,8).unwrap();
        let mut packet=vec![19,42];
        for f in [1.5f32,64.0,-3.25,15.0,90.0,90.0] { packet.extend_from_slice(&f.to_le_bytes()); }
        packet.extend_from_slice(&[0,1,0,7]);
        a.send(Channel::Reliable,&[&packet]).unwrap();
        while let Some(frame)=a.next_frame().unwrap() {
            let bytes=frame.bytes.clone(); b.receive_frame(Channel::Reliable,&bytes,Instant::now()).unwrap();
            a.frame_admitted().unwrap();
        }
        let (_, packets)=b.next_packets().unwrap().unwrap();
        let movement=move_player::decode(&packets[0]).unwrap();
        assert_eq!(movement.runtime_id,42); assert_eq!(movement.position,[1.5,64.0,-3.25]);
        assert_eq!(movement.mode,move_player::Mode::Normal); assert_eq!(movement.tick,7);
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
