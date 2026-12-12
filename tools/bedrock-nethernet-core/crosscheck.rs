//! CI-only deterministic CLI, no player data or networking.
#[path = "framing.rs"] mod framing;
use std::{env, process, time::{Duration, Instant}};
fn hex(bytes: &[u8]) -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() }
fn unhex(s: &str) -> Result<Vec<u8>, ()> {
    if s.len() % 2 != 0 || !s.is_ascii() { return Err(()); }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i+2],16).map_err(|_| ())).collect()
}
fn run() -> Result<(), ()> {
    let a: Vec<_> = env::args().collect();
    if a.len() != 6 { return Err(()); }
    let frame = a[2].parse().map_err(|_| ())?; let msg = a[3].parse().map_err(|_| ())?;
    let reliable = match a[4].as_str() { "r" => true, "u" => false, _ => return Err(()) };
    let limits = framing::Limits::new(frame, msg, Duration::from_secs(10)).map_err(|_| ())?;
    if a[1] == "encode" {
        let len: usize = a[5].parse().map_err(|_| ())?;
        if len > framing::MAX_MESSAGE_BYTES + 1 { return Err(()); }
        let data: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
        let frames = framing::encode(&data, limits, reliable).map_err(|_| ())?;
        println!("{}", frames.iter().map(|f| hex(f)).collect::<Vec<_>>().join(","));
    } else if a[1] == "decode" {
        let frames: Vec<_> = a[5].split(',').map(unhex).collect::<Result<_,_>>()?;
        let result = if reliable {
            let mut receiver = framing::Receiver::new(limits); let now = Instant::now(); let mut out = None;
            for f in &frames { if out.is_some() { return Err(()); } out = receiver.accept(f, now).map_err(|_| ())?; }
            out.ok_or(())?
        } else {
            if frames.len() != 1 { return Err(()); }
            framing::decode_unreliable(&frames[0], limits).map_err(|_| ())?
        };
        println!("{}", hex(&result));
    } else { return Err(()); }
    Ok(())
}
fn main() { if run().is_err() { process::exit(1); } }
