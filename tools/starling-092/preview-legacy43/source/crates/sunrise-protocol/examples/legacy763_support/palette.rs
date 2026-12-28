//! Fixture-only 763 chunk section palette converter. No live transport admission.
use sunrise_protocol::{
    Error,Result,buf::Reader,
    chunk::{self,Paletted,Strategy},
};
use sunrise_core::vanilla_bytes::Writer;
mod strict_block_ids;
fn map_block(id:i32)->Result<i32>{
    let m=strict_block_ids::BLOCK_UP;
    let i=m.partition_point(|&(a,_,_)|a<=id).checked_sub(1).ok_or_else(||Error::new("unknown 763 block state"))?;
    let (a,b,n)=m[i];
    if id>=a+n{return Err(Error::new(format!("unmapped 763 block state {id}")))}
    Ok(b+id-a)
}
fn palette(r:&mut Reader,blocks:bool,biomes:usize)->Result<Vec<i32>>{
    let (entries,max_id,global_bits)=if blocks {(4096,24135,15)}else{
        if biomes==0||biomes>65536{return Err(Error::new("invalid biome registry size"))}
        (64,biomes as i32,(usize::BITS-(biomes-1).leading_zeros()) as u8)
    };
    let bits=r.u8()?;
    let mut local=Vec::new();
    let bound=|v|if v<0||v>=max_id {Err(Error::new("palette id out of range"))}else{Ok(v)};
    if bits==0 {
        let id=bound(r.varint()?)?;
        if r.count(0)?!=0{return Err(Error::new("constant palette contains storage"))}
        return Ok(vec![id;entries]);
    }
    let local_bits=if blocks{(4..=8).contains(&bits)}else{(1..=3).contains(&bits)};
    if local_bits{
        let n=r.count(1usize<<bits)?;
        if n==0{return Err(Error::new("invalid local palette"))}
        for _ in 0..n{local.push(bound(r.varint()?)?);}
    }else if bits!=global_bits{return Err(Error::new("unexpected 763 global palette width"))}
    let words=chunk::storage_len(bits,entries);
    if r.count(words)?!=words{return Err(Error::new("wrong legacy palette word count"))}
    let mut data=Vec::with_capacity(words);
    for _ in 0..words{data.push(r.i64()?)}
    (0..entries).map(|i|{
        let value=chunk::storage_get(&data,bits,i) as usize;
        if local_bits{local.get(value).copied().ok_or_else(||Error::new("invalid legacy palette reference"))}
        else{bound(value as i32)}
    }).collect()
}
/// Read exactly the dimension's section count and turn both palettes into the
/// current Sunrise representation; check roundtrip through its real reader.
pub fn convert_sections(bytes:&[u8],sections:usize,biomes:usize)->Result<(usize,usize,usize)>{
    if sections==0||sections>254{return Err(Error::new("invalid section count"))}
    let mut r=Reader::new(bytes);
    let mut mapped=0;
    for _ in 0..sections{
        let count=r.i16()?;
        if !(0..=4096).contains(&count){return Err(Error::new("invalid block count"))}
        let block=palette(&mut r,true,biomes)?;
        let biome=palette(&mut r,false,biomes)?;
        let values=block.into_iter().map(map_block).collect::<Result<Vec<_>>>()?;
        let biome_bits=(usize::BITS-(biomes-1).leading_zeros()) as u8;
        for (values,strategy,bits) in [(values,Strategy::Blocks,16),(biome,Strategy::Biomes,biome_bits)]{
            let p=Paletted::from_values(&values,strategy,bits);
            let mut w=Writer::new();p.write(&mut w);
            let mut read=Reader::new(&w.data);let parsed=Paletted::read(&mut read,strategy,bits)?;
            if read.remaining()!=0||values.iter().enumerate().any(|(i,v)|parsed.get(i)!=*v){
                return Err(Error::new("native palette roundtrip changed value"));
            }
            mapped+=values.len();
        }
    }
    // Two independent 1.20.1 flat-world captures carried 23 zero bytes
    // after their 24 complete sections. Preserve strict section count and
    // never treat nonzero or larger trailing data as valid. Fixture-only policy;
    // general allocation/padding behavior still needs game-code confirmation.
    let padding=r.remaining();
    if padding>sections*2||r.rest().iter().any(|&b|b!=0){
        return Err(Error::new("unexpected legacy section tail"));
    }
    Ok((sections,mapped,padding))
}
#[cfg(test)] mod tests{
 use super::*;
 #[test]fn all_strict_map_ids_roundtrip_and_unknowns_are_rejected(){
  let mut total=0;let mut seen=std::collections::BTreeSet::new();
  for id in 0..24135{if let Ok(x)=map_block(id){total+=1;assert!(seen.insert(x));}}
  assert_eq!(total,23994);assert!(map_block(-1).is_err());assert!(map_block(24135).is_err());
 }
 #[test]fn constant_section_uses_native_codec(){
  let mut w=Writer::new();w.i16(0);w.u8(0);w.varint(0);w.varint(0);w.u8(0);w.varint(0);w.varint(0);
  assert_eq!(convert_sections(&w.data,1,63).unwrap(),(1,4160,0));
  w.u8(0);assert_eq!(convert_sections(&w.data,1,63).unwrap(),(1,4160,1));
  w.u8(1);assert!(convert_sections(&w.data,1,63).is_err());
 }
}
