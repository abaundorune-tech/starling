//! Bedrock 1.26.60 / protocol 2225 clientbound MovePlayer packet decoder.
//! Public field specification: https://mojang.github.io/bedrock-protocol-docs/1.26.60/packets/move-player-packet/
//! This retains Bedrock coordinates, modes and tick; it does not yet map entity
//! identities, eye heights, teleport acknowledgements or Java gameplay.
//! For this experiment non-finite floats and non-canonical varints are refused;
//! these are local safety restrictions, not claims about all peer decoders.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode { Normal, Respawn, Teleport, HeadOnly }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Teleport { pub cause: i32, pub source_actor_type: i32 }
#[derive(Debug, Clone, PartialEq)]
pub struct MovePlayer {
    pub runtime_id: u64,
    pub position: [f32; 3],
    /// Documented X and Y rotation components, in degrees.
    pub rotation: [f32; 2],
    pub head_y: f32,
    pub mode: Mode,
    pub on_ground: bool,
    pub riding_runtime_id: u64,
    pub teleport: Option<Teleport>,
    pub tick: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error { TooLarge, Truncated, InvalidVarint, WrongPacket, Subclient, InvalidMode, NonFinite, Trailing }

struct Reader<'a> { bytes: &'a [u8], pos: usize }
impl Reader<'_> {
    fn byte(&mut self) -> Result<u8, Error> {
        let byte = *self.bytes.get(self.pos).ok_or(Error::Truncated)?; self.pos += 1; Ok(byte)
    }
    fn u64(&mut self) -> Result<u64, Error> {
        let mut value = 0u64;
        for i in 0..10 {
            let b = self.byte()?;
            if i == 9 && b > 1 { return Err(Error::InvalidVarint); }
            value |= u64::from(b & 0x7f) << (7 * i);
            if b & 0x80 == 0 {
                if i > 0 && b == 0 { return Err(Error::InvalidVarint); }
                return Ok(value);
            }
        }
        Err(Error::InvalidVarint)
    }
    fn fixed(&mut self) -> Result<[u8;4], Error> {
        let end = self.pos.checked_add(4).ok_or(Error::Truncated)?;
        let src = self.bytes.get(self.pos..end).ok_or(Error::Truncated)?;
        self.pos = end; Ok([src[0],src[1],src[2],src[3]])
    }
    fn float(&mut self) -> Result<f32, Error> {
        let v = f32::from_le_bytes(self.fixed()?);
        if !v.is_finite() { return Err(Error::NonFinite); } Ok(v)
    }
}

/// Decode one packet *including* the Bedrock packet header but excluding the
/// enclosing batch length. Restricted to primary subclient; no implicit fixes.
pub fn decode(packet: &[u8]) -> Result<MovePlayer, Error> {
    // At most 4-byte packet header + three u64s + six floats + mode/bool + teleport.
    if packet.len() > 80 { return Err(Error::TooLarge); }
    let mut r=Reader { bytes:packet, pos:0 };
    let header=r.u64()?;
    if header & 0x3ff != 19 { return Err(Error::WrongPacket); }
    if header != 19 { return Err(Error::Subclient); }
    let runtime_id=r.u64()?;
    let position=[r.float()?,r.float()?,r.float()?];
    let rotation=[r.float()?,r.float()?];
    let head_y=r.float()?;
    let mode=match r.byte()? { 0=>Mode::Normal,1=>Mode::Respawn,2=>Mode::Teleport,3=>Mode::HeadOnly,_=>return Err(Error::InvalidMode) };
    // Mojang's boolean reader accepts any nonzero byte, not just the writer's 1.
    let on_ground=r.byte()? != 0;
    let riding_runtime_id=r.u64()?;
    let teleport=if mode==Mode::Teleport {
        Some(Teleport {cause:i32::from_le_bytes(r.fixed()?),source_actor_type:i32::from_le_bytes(r.fixed()?)})
    } else { None };
    let tick=r.u64()?;
    if r.pos != packet.len() { return Err(Error::Trailing); }
    Ok(MovePlayer {runtime_id,position,rotation,head_y,mode,on_ground,riding_runtime_id,teleport,tick})
}

#[cfg(test)]
mod tests {
    use super::*;
    fn varint(mut v:u64, out:&mut Vec<u8>) { while v>=128 {out.push((v as u8 & 127)|128);v>>=7;} out.push(v as u8); }
    fn packet(mode:u8)->Vec<u8> {
        let mut p=vec![19]; varint(300,&mut p);
        for value in [12.25f32,-4.0,8.5,30.0,180.0,-90.0] { p.extend_from_slice(&value.to_le_bytes()); }
        p.extend_from_slice(&[mode,1]); varint(512,&mut p);
        if mode==2 { p.extend_from_slice(&(-2i32).to_le_bytes()); p.extend_from_slice(&7i32.to_le_bytes()); }
        varint(123456,&mut p); p
    }
    #[test]
    fn normal_and_teleport_preserve_all_fields() {
        for (m,mode) in [(0,Mode::Normal),(1,Mode::Respawn),(2,Mode::Teleport),(3,Mode::HeadOnly)] {
            let p=decode(&packet(m)).unwrap();
            assert_eq!(p.runtime_id,300); assert_eq!(p.position,[12.25,-4.0,8.5]);
            assert_eq!(p.rotation,[30.0,180.0]); assert_eq!(p.head_y,-90.0);
            assert_eq!(p.mode,mode); assert!(p.on_ground); assert_eq!(p.riding_runtime_id,512); assert_eq!(p.tick,123456);
            assert_eq!(p.teleport,if m==2 {Some(Teleport {cause:-2,source_actor_type:7})} else {None});
        }
    }
    #[test]
    fn literal_wire_vector_not_constructed_by_test_encoder() {
        // Hand-specified synthetic bytes, not a capture from a server. Little-endian
        // floats, a two-byte runtime ID, signed fixed-width teleport fields, then tick.
        let wire: &[u8] = &[
            0x13, 0xac, 0x02,
            0x00, 0x00, 0x40, 0x41, 0x00, 0x00, 0x80, 0xc0,
            0x00, 0x00, 0x08, 0x41, 0x00, 0x00, 0xf0, 0x41,
            0x00, 0x00, 0x34, 0x43, 0x00, 0x00, 0xb4, 0xc2,
            0x02, 0x01, 0x80, 0x04,
            0xfe, 0xff, 0xff, 0xff, 0x07, 0x00, 0x00, 0x00,
            0xc0, 0xc4, 0x07,
        ];
        assert_eq!(decode(wire), Ok(MovePlayer {
            runtime_id: 300, position: [12.0, -4.0, 8.5], rotation: [30.0, 180.0],
            head_y: -90.0, mode: Mode::Teleport, on_ground: true, riding_runtime_id: 512,
            teleport: Some(Teleport { cause: -2, source_actor_type: 7 }), tick: 123456,
        }));
    }

    #[test]
    fn malformed_packets_do_not_become_positions() {
        let p=packet(2);
        for n in 0..p.len() { assert!(decode(&p[..n]).is_err(),"prefix {n}"); }
        let mut trailing=p.clone(); trailing.push(0); assert_eq!(decode(&trailing),Err(Error::Trailing));
        let mut wrong=p.clone(); wrong[0]=20; assert_eq!(decode(&wrong),Err(Error::WrongPacket));
        let mut sub=p.clone(); sub.splice(0..1,[0x93,0x08]); assert_eq!(decode(&sub),Err(Error::Subclient));
        let mut mode=packet(0); mode[27]=4; assert_eq!(decode(&mode),Err(Error::InvalidMode));
        let mut boolean=packet(0); boolean[28]=2; assert!(decode(&boolean).unwrap().on_ground);
        boolean[28]=255; assert!(decode(&boolean).unwrap().on_ground);
        boolean[28]=0; assert!(!decode(&boolean).unwrap().on_ground);
        let mut float=packet(0); float[3..7].copy_from_slice(&f32::NAN.to_le_bytes()); assert_eq!(decode(&float),Err(Error::NonFinite));
        assert_eq!(decode(&[19,0x80,0]),Err(Error::InvalidVarint));
        assert_eq!(decode(&[19,0xff,0xff,0xff,0xff,0xff,0xff,0xff,0xff,0xff,2]),Err(Error::InvalidVarint));
        assert_eq!(decode(&[0;81]),Err(Error::TooLarge));
    }
}
