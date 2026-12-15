//! CI helper only. Input is a hex fixture; no network or credentials.
use std::io::{self, Read};
use starling_bedrock_compression_experiment::{Algorithm, Codec};
fn main() {
    let mut input=String::new(); io::stdin().read_to_string(&mut input).unwrap();
    let s=input.trim();
    assert!(s.len()%2==0 && s.len() <= 8192);
    let bytes:Vec<u8>=(0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i+2],16).unwrap()).collect();
    let c=Codec::new(Algorithm::Deflate,1,4096,2048,4).unwrap();
    let result=match std::env::args().nth(1).as_deref() {
        Some("encode") => c.encode(&[&bytes]),
        Some("decode") => c.decode(&bytes).map(|packets| { assert_eq!(packets.len(),1); packets[0].clone() }),
        _ => panic!("expected encode or decode"),
    };
    match result { Ok(bytes) => { for b in bytes { print!("{b:02x}"); } println!(); }, Err(_) => std::process::exit(2) }
}
