extern crate nbt;
#[path="legacy_named.rs"] mod legacy_named;
#[cfg(test)]
mod d2 {
    use crate::{legacy_named::decode_named,nbt::{read_network,Limits,Tag}};
    const NET: Limits=Limits::network();
    fn reemit(s: &[u8], limits: Limits) -> Result<(Vec<u8>,usize,Tag),String> {
        let c=decode_named(s,limits)?; let mut out=vec![10]; out.extend_from_slice(c.value_payload);
        Ok((out,c.used,c.tag))
    }
    #[test] fn empty_and_preserve_tail() {
        let s=[10,0,0,0,0x55,0xaa]; let (o,n,t)=reemit(&s,NET).unwrap();
        assert_eq!(n,4); assert_eq!(&s[n..], &[0x55,0xaa]); assert_eq!(o, [10,0]);
        assert_eq!(read_network(&o,NET).unwrap(), (t,2));
    }
    #[test] fn named_nonempty_compound() {
        let s=[10,0,1,b'r',3,0,1,b'x',0,0,0,42,0,0xef];
        let (o,n,t)=reemit(&s,NET).unwrap(); assert_eq!(n,13); assert_eq!(&s[n..], &[0xef]);
        assert_eq!(o,[10,3,0,1,b'x',0,0,0,42,0]);
        assert_eq!(t.get("x"),Some(&Tag::Int(42))); assert_eq!(read_network(&o,NET).unwrap(),(t,o.len()));
    }
    #[test] fn length_bytes_are_big_endian_not_varint() {
        let mut s=vec![10,1,0]; s.extend([b'R';256]); s.extend([0,0xee]);
        let (o,n,_)=reemit(&s,NET).unwrap(); assert_eq!(n,260); assert_eq!(o,[10,0]); assert_eq!(s[n],0xee);
    }
    #[test] fn root_name_not_carried_and_mutf8_name_consumed() {
        let s=[10,0,2,0xc0,0x80,0]; assert_eq!(reemit(&s,NET).unwrap().0,[10,0]);
    }
    #[test] fn raw_payload_preserves_key_order_and_bits() {
        let s=[10,0,0,5,0,1,b'z',0x80,0,0,0,1,0,1,b'a',7,0,0x84]; let(o,n,_)=reemit(&s,NET).unwrap();
        assert_eq!(o[0],10); assert_eq!(&o[1..],&s[3..n]); assert_eq!(&s[n..], &[0x84]);
    }
    #[test] fn rejects_truncated_type_name_and_body() {
        let s=[10,0,1,b'r',3,0,1,b'x',0,0,0,42,0];
        for i in 0..s.len(){assert!(decode_named(&s[..i],NET).is_err(),"len={i}");}
    }
    #[test] fn rejects_noncompound() {
        for s in [&[0][..], &[3,0,0,0,0,0,1][..]]{assert!(decode_named(s,NET).is_err());}
    }
    #[test] fn byte_limit_checked_on_named_input_not_entire_packet() {
        let s=[10,0,0,0,0xfe]; assert!(decode_named(&s,Limits{max_bytes:3,..NET}).is_err());
        assert_eq!(decode_named(&s,Limits{max_bytes:4,..NET}).unwrap().used,4);
    }
    #[test] fn node_depth_limits_propagate() {
        let s=[10,0,0,10,0,1,b'x',0,0]; assert!(decode_named(&s,Limits{max_depth:1,..NET}).is_err());
        assert!(decode_named(&s,Limits{max_nodes:1,..NET}).is_err());
        assert!(decode_named(&s,Limits{max_nodes:2,max_depth:2,..NET}).is_ok());
    }
}