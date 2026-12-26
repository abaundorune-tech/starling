#![allow(dead_code)]
pub extern crate nbt;
extern crate self as horizon_core;
#[derive(Debug)] pub struct Error(String); impl Error { pub fn new(s:impl Into<String>)->Self{Self(s.into())} } pub type Result<T>=std::result::Result<T,Error>;
pub mod packets {pub mod custom_payload {pub struct PayloadCodecs;} }
pub mod retained {pub trait OwnedHeap {fn owned_heap_bytes(&self)->usize;} impl OwnedHeap for String {fn owned_heap_bytes(&self)->usize{self.capacity()}} impl OwnedHeap for [i32;3]{fn owned_heap_bytes(&self)->usize{0}}}
#[path="buf.rs"] pub mod buf;
mod play { use crate::buf::{Ident,Pos}; crate::packet!(GlobalPos { dimension: String => Ident, pos: [i32; 3] => Pos }); }
use buf::{Reader,Writer,Codec};
fn finish(r:&Reader)->Result<()>{if r.remaining()==0{Ok(())}else{Err(Error::new("trailing bytes"))}}
fn r1(payload: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::new();
    // 763: dimension, worldName, hashedSeed, gamemode, previousGamemode, isDebug, isFlat,
    //      copyMetadata, death, portalCooldown
    // 764: dimension, worldName, hashedSeed, gamemode, previousGamemode, isDebug, isFlat,
    //      death, portalCooldown, copyMetadata
    w.string(&r.string(32767)?);     // dimension
    w.string(&r.string(32767)?);     // worldName
    w.i64(r.i64()?);                 // hashedSeed
    w.i8(r.i8()?);                   // gamemode
    w.u8(r.u8()?);                   // previousGamemode
    w.bool(r.bool()?);               // isDebug
    w.bool(r.bool()?);               // isFlat
    let copy_metadata = r.bool()?;   // 763: copyMetadata (before death)
    let death: Option<play::GlobalPos> = <crate::buf::Opt<play::GlobalPos>>::read(&mut r)?;
    w.varint(r.varint()?);           // portalCooldown
    <crate::buf::Opt<play::GlobalPos>>::write(&death, &mut w);
    w.bool(copy_metadata);           // 764: copyMetadata (after portalCooldown)
    finish(&r)?;
    Ok(w.data)
}
fn respawn(payload: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::new();
    // 763: dimension, worldName, hashedSeed, gamemode, previousGamemode, isDebug, isFlat,
    //      copyMetadata, death, portalCooldown
    // 764: dimension, worldName, hashedSeed, gamemode, previousGamemode, isDebug, isFlat,
    //      death, portalCooldown, copyMetadata
    w.string(&r.string(32767)?);     // dimension
    w.string(&r.string(32767)?);     // worldName
    w.i64(r.i64()?);                 // hashedSeed
    w.i8(r.i8()?);                   // gamemode
    w.u8(r.u8()?);                   // previousGamemode
    w.bool(r.bool()?);               // isDebug
    w.bool(r.bool()?);               // isFlat
    let keep_flags = r.u8()?;   // 763: copyMetadata (before death)
    let death: Option<play::GlobalPos> = <crate::buf::Opt<play::GlobalPos>>::read(&mut r)?;
    let portal_cooldown = r.varint()?;
    <crate::buf::Opt<play::GlobalPos>>::write(&death, &mut w);
    w.varint(portal_cooldown);
    w.u8(keep_flags);                // preserve every data-to-keep bit
    finish(&r)?;
    Ok(w.data)
}
#[cfg(test)] mod d3 {use super::*; const P:&str="03783a7403783a77010203040506070802ff0100";
fn bytes(s:&str)->Vec<u8>{s.as_bytes().chunks_exact(2).map(|p|u8::from_str_radix(std::str::from_utf8(p).unwrap(),16).unwrap()).collect()}
fn pkt(t:&str)->Vec<u8>{bytes(&format!("{P}{t}"))}
#[test] fn no_death(){assert_eq!(respawn(&pkt("0200ac02")).unwrap(),pkt("00ac0202"))}
#[test] fn some_death(){assert_eq!(respawn(&pkt("030103783a6400000040000020038101")).unwrap(),pkt("0103783a640000004000002003810103"))}
#[test] fn exact_r1_fails_no_death_vector(){assert_ne!(r1(&pkt("0200ac02")).unwrap(),pkt("00ac0202"))}
#[test] fn exact_r1_fails_some_death_vector(){assert_ne!(r1(&pkt("030103783a6400000040000020038101")).unwrap(),pkt("0103783a640000004000002003810103"))}
#[test] fn keep_bits(){for k in 0..=3 {assert_eq!(respawn(&pkt(&format!("{k:02x}0009"))).unwrap(),pkt(&format!("0009{k:02x}")))}}
#[test] fn truncated_death(){assert!(respawn(&pkt("030103783a6400000040")).is_err())}
#[test] fn truncated_cooldown(){assert!(respawn(&pkt("0200ac")).is_err())}
#[test] fn unexpected_tail(){assert!(respawn(&pkt("0200ac0200")).is_err())}
}

impl std::fmt::Display for Error {fn fmt(&self, f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(&self.0)}}
