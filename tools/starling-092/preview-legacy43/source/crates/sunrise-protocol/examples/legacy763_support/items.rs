//! Plain old item stacks only, using the exact R6 map. Complex NBT is rejected
//! instead of being lost. This is a local fixture, not a live inventory adapter.
use sunrise_core::nbt::{self,Tag};
use sunrise_protocol::{Error,Result,buf::{Codec,Reader},item::{Slot,Stack}};
use sunrise_core::vanilla_bytes::Writer;
mod strict_item_ids;
fn up(id:i32)->Option<i32>{
    let a=strict_item_ids::ITEM_UP;
    let i=a.partition_point(|&(x,_,_)|x<=id).checked_sub(1)?;
    let (x,y,n)=a[i];
    (id<x+n).then(||y+id-x)
}
pub fn plain(r:&mut Reader,payload:&[u8])->Result<Option<Stack>>{
    if !r.bool()?{return Ok(None)}
    let id=r.varint()?;
    let item=up(id).filter(|i|*i>0).ok_or_else(||Error::new("unmapped or empty 763 item"))?;
    let count=r.i8()?;
    if count<=0{return Err(Error::new("invalid 763 item count"))}
    let at=r.position();
    match payload.get(at){
        Some(0)=>{r.u8()?;},
        Some(10)=>{
            let (named,used)=nbt::read_named(&payload[at..],nbt::Limits::network()).map_err(|e|Error::new(format!("763 item NBT: {e}")))?;
            if !matches!(named.tag,Tag::Compound(ref c) if c.is_empty()){return Err(Error::new("tagged 763 item conversion is not implemented"))}
            r.bytes(used)?;
        },
        _=>return Err(Error::new("invalid 763 item NBT marker")),
    }
    let stack=Stack::new(item,i32::from(count));
    let mut w=Writer::new();Slot::write(&Some(stack.clone()),&mut w);
    let mut read=Reader::new(&w.data);
    let decoded=Slot::read(&mut read)?.ok_or_else(||Error::new("native slot unexpectedly empty"))?;
    if read.remaining()!=0||(decoded.item,decoded.count)!=(stack.item,stack.count)||!decoded.added.is_empty()||!decoded.removed.is_empty(){
        return Err(Error::new("native item roundtrip changed stack"));
    }
    Ok(Some(decoded))
}
#[cfg(test)] mod tests{
    use super::*;
    #[test]fn exact_plain_items_decode_in_native_slot_codec(){
        let mut n=0;
        for id in 1..1255{if let Some(target)=up(id){
            let mut w=Writer::new();w.bool(true);w.varint(id);w.i8(5);w.u8(0);
            let mut r=Reader::new(&w.data);let s=plain(&mut r,&w.data).unwrap().unwrap();
            assert_eq!((s.item,s.count,r.remaining()),(target,5,0));n+=1;
        }}
        assert_eq!(n,1251);
        for bad in [173,334,757,1255]{assert!(up(bad).is_none());}
    }
    #[test]fn empty_and_tagged_stacks_are_distinct(){
        let mut r=Reader::new(&[0]);assert!(plain(&mut r,&[0]).unwrap().is_none());
        // A non-empty compound with an ordinary "Damage" tag is deliberately not dropped.
        let bytes=[1,1,1,10,0,0,3,0,6,b'D',b'a',b'm',b'a',b'g',b'e',0,0,0,1,0];
        let mut r=Reader::new(&bytes);assert!(plain(&mut r,&bytes).is_err());
    }
}
