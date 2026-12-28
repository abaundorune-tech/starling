//! Loopback QA only. Not connected to the in-game selector or transport.
//! Registry conversion based on the user's R2/D2 Horizon candidate; old 763
//! fixture from PrismarineJS/minecraft-data (Git blob 57f168679fd8b9fca0c2f7d08ab3a0094ecb30c7).
pub mod palette;
pub mod items;
use std::collections::BTreeSet;
use sunrise_core::nbt::{self, Tag};
use sunrise_protocol::{
    Error, Result, buf::{Codec,Reader,Pos},
    packets::configuration::{RegistryData,RegistryEntry},
    registry::DimensionType,
};
fn valid_id(s:&str)->bool {
    let Some((n,p))=s.split_once(':') else{return false};
    let common=|c:u8| c.is_ascii_lowercase()||c.is_ascii_digit()||b"_.-".contains(&c);
    !n.is_empty()&&n!=".."&&!p.is_empty()&&n.bytes().all(common)&&p.bytes().all(|c|common(c)||c==b'/')
}
fn strict_name(tag:Option<&Tag>)->Result<String>{
    let Some(Tag::String(s))=tag else{return Err(Error::new("missing registry name"))};
    let s=s.to_string().map_err(|_|Error::new("invalid registry string"))?;
    if !valid_id(&s){return Err(Error::new("invalid registry identifier"))}
    Ok(s)
}
fn registries(codec:&Tag, dimension:&str)->Result<(Vec<RegistryData>,i32)>{
    let Tag::Compound(all)=codec else{return Err(Error::new("763 codec not a compound"))};
    if all.is_empty()||all.len()>512||!valid_id(dimension){return Err(Error::new("invalid registry set"))}
    let mut packets=Vec::new();
    for (key,reg) in all {
        let name=key.to_string().map_err(|_|Error::new("invalid registry name"))?;
        if strict_name(reg.get("type"))?!=name{return Err(Error::new("registry type mismatch"))}
        let Some(Tag::List(entries))=reg.get("value") else{return Err(Error::new("missing registry entries"))};
        if entries.len()>65536{return Err(Error::new("too many registry entries"))}
        let mut ordered=vec![None;entries.len()];
        let mut names=BTreeSet::new();
        for entry in entries {
            let id=strict_name(entry.get("name"))?;
            if !names.insert(id.clone()){return Err(Error::new("duplicate registry name"))}
            let Some(Tag::Int(raw))=entry.get("id") else{return Err(Error::new("missing registry id"))};
            let slot=usize::try_from(*raw).ok().and_then(|n|ordered.get_mut(n)).ok_or_else(||Error::new("invalid registry id"))?;
            if slot.is_some(){return Err(Error::new("duplicate registry id"))}
            let Some(data@Tag::Compound(_))=entry.get("element") else{return Err(Error::new("missing registry element"))};
            if name=="minecraft:dimension_type" {
                let int=|k|match data.get(k){Some(Tag::Int(n))=>Some(*n),_=>None};
                let (Some(min),Some(height),Some(logical))=(int("min_y"),int("height"),int("logical_height")) else{return Err(Error::new("missing dimension shape"))};
                if !DimensionType::valid_shape(min,height)||!(0..=height).contains(&logical)||
                   !matches!(data.get("has_skylight"),Some(Tag::Byte(0|1)))||!matches!(data.get("has_ceiling"),Some(Tag::Byte(0|1))) {
                    return Err(Error::new("invalid old dimension shape"));
                }
            }
            *slot=Some(RegistryEntry{id,data:Some(data.clone())});
        }
        let entries=ordered.into_iter().collect::<Option<Vec<_>>>().ok_or_else(||Error::new("sparse registry ids"))?;
        packets.push(RegistryData{registry:name,entries});
    }
    let dim=packets.iter().find(|p|p.registry=="minecraft:dimension_type")
        .and_then(|p|p.entries.iter().position(|e|e.id==dimension)).ok_or_else(||Error::new("unknown dimension"))?;
    if !packets.iter().any(|p|p.registry=="minecraft:worldgen/biome"&&!p.entries.is_empty()){
        return Err(Error::new("missing biome registry"));
    }
    Ok((packets,dim as i32))
}
#[derive(Debug)]
pub struct Join {
    pub player_id:i32,
    pub world:String,
    pub dimension_id:i32,
    pub registries:Vec<RegistryData>,
}
/// 1.20/1.20.1's Play Join Game packet contains the registry codec itself.
/// Read all fields, including the named NBT root, before returning a snapshot.
pub fn read_join(payload:&[u8])->Result<Join>{
    let mut r=Reader::new(payload);
    let player_id=r.i32()?;
    r.bool()?; // hardcore
    if r.u8()?>3{return Err(Error::new("invalid game mode"))}
    if !(-1..=3).contains(&r.i8()?){return Err(Error::new("invalid previous game mode"))}
    let mut worlds=BTreeSet::new();
    for _ in 0..r.count(1024)? {
        let world=r.string(32767)?;
        if !valid_id(&world)||!worlds.insert(world){return Err(Error::new("invalid world list"))}
    }
    let source=&payload[r.position()..];
    if source.first()!=Some(&10){return Err(Error::new("expected named compound"))}
    let (codec,used)=nbt::read_named(source,nbt::Limits::network()).map_err(|e|Error::new(format!("763 NBT: {e}")))?;
    r.bytes(used)?;
    let dimension=r.string(32767)?;
    let world=r.string(32767)?;
    if !worlds.contains(&world){return Err(Error::new("join world absent from list"))}
    r.i64()?; // hashed seed
    r.varint()?; // max players
    r.varint()?; // view distance
    r.varint()?; // simulation distance
    for _ in 0..4 {r.bool()?;}
    if r.bool()? {
        let death_world=r.string(32767)?;
        if !valid_id(&death_world){return Err(Error::new("invalid death dimension"))}
        Pos::read(&mut r)?;
    }
    r.varint()?; // portal cooldown
    if r.remaining()!=0{return Err(Error::new("extra 763 join bytes"))}
    let (registries,dimension_id)=registries(&codec.tag,&dimension)?;
    Ok(Join{player_id,world,dimension_id,registries})
}
#[cfg(test)]
mod tests {
    use super::*;
    use sunrise_core::vanilla_bytes::Writer;
    use sunrise_protocol::registry::Dynamic;
    const FIX:&[u8]=include_bytes!("fixture-763.nbt");
    fn packet()->Vec<u8>{
        let mut w=Writer::new();
        w.i32(7);w.bool(false);w.u8(0);w.i8(-1);
        w.varint(1);w.string("minecraft:overworld");
        w.bytes(FIX);w.string("minecraft:overworld");w.string("minecraft:overworld");
        w.i64(42);w.varint(1);w.varint(4);w.varint(3);
        for b in [false,true,false,true,false] {w.bool(b);}
        w.varint(0);w.data
    }
    #[test]
    fn actual_fixture_transfers_ids_and_data_to_sunrise_registries(){
        let j=read_join(&packet()).unwrap();
        assert_eq!((j.player_id,j.world.as_str()),(7,"minecraft:overworld"));
        assert_eq!(j.registries.len(),6);
        assert_eq!(j.registries.iter().map(|p|p.entries.len()).sum::<usize>(),145);
        let (source,used)=nbt::read_named(FIX,nbt::Limits::network()).unwrap();
        assert_eq!(used,FIX.len());
        let mut dyns=Dynamic::default();
        for p in j.registries {
            let Some(Tag::List(old))=source.tag.get(&p.registry).unwrap().get("value") else{panic!()};
            for old in old {
                let Some(Tag::Int(raw))=old.get("id") else{panic!()};
                assert_eq!(p.entries[*raw as usize].data.as_ref(),old.get("element"));
                assert_eq!(p.entries[*raw as usize].id,strict_name(old.get("name")).unwrap());
            }
            dyns.add(p);
        }
        assert_eq!(dyns.name("minecraft:dimension_type",j.dimension_id),Some("minecraft:overworld"));
        assert_eq!(dyns.data("minecraft:dimension_type",j.dimension_id).unwrap().get("min_y"),Some(&Tag::Int(-64)));
    }
    #[test]
    fn invalid_tail_never_yields_partial_snapshot(){
        let packet=packet();
        assert!(read_join(&packet[..packet.len()-1]).is_err());
        let mut extra=packet;extra.push(0);assert!(read_join(&extra).is_err());
    }
}

/// Check the entire old chunk envelope, retaining the old section bytes.
/// Decoding palette IDs to native blocks remains a separate compatibility step.
pub fn chunk_envelope(payload:&[u8])->Result<(i32,i32,&[u8])>{
    fn named(payload:&[u8],r:&mut Reader,optional:bool)->Result<()> {
        if optional&&payload.get(r.position())==Some(&0){r.u8()?;return Ok(())}
        let source=&payload[r.position()..];
        if source.first()!=Some(&10){return Err(Error::new("expected 763 named compound"))}
        let (_,used)=nbt::read_named(source,nbt::Limits::network()).map_err(|e|Error::new(format!("763 chunk NBT: {e}")))?;
        r.bytes(used)?;Ok(())
    }
    let mut r=Reader::new(payload);
    let x=r.i32()?;let z=r.i32()?;
    named(payload,&mut r,false)?;
    let count=r.count(r.remaining())?;
    let sections=r.bytes(count)?;
    if count==0{return Err(Error::new("empty chunk section data"))}
    for _ in 0..r.count(r.remaining()/5)? {
        r.bytes(3)?;
        if r.varint()?<0{return Err(Error::new("invalid block entity type"))}
        named(payload,&mut r,true)?;
    }
    for _ in 0..4 {let n=r.count(r.remaining()/8)?;r.bytes(n*8)?;}
    for _ in 0..2 {for _ in 0..r.count(r.remaining()/2048)? {
        if r.count(2048)?!=2048{return Err(Error::new("invalid light layer size"))}
        r.bytes(2048)?;
    }}
    if r.remaining()!=0{return Err(Error::new("extra chunk data"))}
    Ok((x,z,sections))
}
