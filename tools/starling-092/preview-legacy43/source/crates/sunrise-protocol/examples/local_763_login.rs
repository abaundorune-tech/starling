//! Owner-approved, loopback-only 1.20.1 protocol probe. No live selector,
//! online auth changes, Configuration ACK, or public server. Ordinary movement only.
mod legacy763_support;
use std::time::Duration;
use sunrise_core::vanilla_bytes::Writer;
use sunrise_protocol::{buf::{Codec,Reader},connection::Connection,crypto::offline_uuid,packets::{handshake,login}};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let port:u16=std::env::args().nth(1).ok_or("loopback port required")?.parse()?;
    let host="127.0.0.1"; let name="walker763";
    let mut c=Connection::connect(host,port,Duration::from_secs(5))?;
    c.reader.set_read_timeout(Some(Duration::from_secs(10)))?;
    c.send(&handshake::Serverbound::Intention(handshake::Intention{protocol:763,host:host.into(),port,intent:handshake::LOGIN}).encode())?;
    // 763 LoginStart: name followed by optional profile UUID.
    let uuid=offline_uuid(name);
    let mut w=Writer::new();w.varint(0);w.string(name);w.bool(true);w.uuid(uuid);c.send(&w.data)?;
    for _ in 0..32 {
        let (id,body)=c.recv()?;
        let mut r=Reader::new(&body);
        match id {
            0=>return Err(format!("login refused: {}",r.string(262144)?).into()),
            1=>return Err("probe only supports owner-approved local test server; online authentication not attempted".into()),
            2=>{
                let profile=login::GameProfile::read(&mut r)?;
                assert!(r.remaining()==0&&profile.name==name&&profile.uuid==uuid);
                println!("763 login profile verified: {}",profile.name);
                // Direct Play: no LoginAcknowledged or Configuration messages.
                let mut joined=false;
                let mut chunk=false;
                let mut position=None;
                let mut dimensions=None;
                let mut moved=false;
                let mut got_item=false;
                for _ in 0..512 {
                    let (id,payload)=c.recv()?;
                    let mut r=Reader::new(&payload);
                    match id {
                        0x28=>{
                            let j=legacy763_support::read_join(&payload)?;
                            println!("763 play join: entity={} world={} dimension={} registries={} entries={}",j.player_id,j.world,j.dimension_id,j.registries.len(),j.registries.iter().map(|p|p.entries.len()).sum::<usize>());
                            let dim=&j.registries.iter().find(|p| p.registry=="minecraft:dimension_type").ok_or("no dimension")?.entries[j.dimension_id as usize];
                            let Some(sunrise_core::nbt::Tag::Int(height))=dim.data.as_ref().and_then(|v|v.get("height")) else{return Err("no dimension height".into())};
                            let biomes=j.registries.iter().find(|p|p.registry=="minecraft:worldgen/biome").ok_or("no biomes")?.entries.len();
                            dimensions=Some((*height as usize/16,biomes));
                            joined=true;
                            // Ordinary settings and brand, in the pre-Configuration Play state.
                            let mut w=Writer::new();w.varint(8);w.string("en_us");w.i8(3);
                            w.varint(0);w.bool(true);w.u8(0x7f);w.varint(1);w.bool(false);w.bool(true);c.send(&w.data)?;
                            let mut w=Writer::new();w.varint(0x0d);w.string("minecraft:brand");w.string("vanilla");c.send(&w.data)?;
                        },
                        0x3c=>{
                            let x=r.f64()?;let y=r.f64()?;let z=r.f64()?;
                            r.f32()?;r.f32()?;
                            assert_eq!(r.i8()?,0,"initial flat-world teleport should be absolute");
                            let teleport=r.varint()?;assert_eq!(r.remaining(),0);
                            let mut w=Writer::new();w.varint(0);w.varint(teleport);c.send(&w.data)?;
                            position=Some((x,y,z));
                        },
                        0x24 if !chunk=>{
                            let (x,z,bytes)=legacy763_support::chunk_envelope(&payload)?;
                            let (sections,biomes)=dimensions.ok_or("chunk before legacy join")?;
                            let (section_count,values,padding)=legacy763_support::palette::convert_sections(bytes,sections,biomes)?;
                            println!("763 chunk envelope: {x},{z}, {} section bytes; {section_count} sections, {values} block/biome values roundtrip in native Sunrise palettes; {padding} bounded zero padding bytes",bytes.len());
                            chunk=true;
                        },
                        0x14=>{
                            r.i8()?;r.varint()?;r.i16()?;
                            if let Some(s)=legacy763_support::items::plain(&mut r,&payload)? {
                                if s.item==1&&s.count==5{got_item=true;println!("763 server inventory: 5 stone mapped to native item {}",s.item);}
                            }
                            assert_eq!(r.remaining(),0);
                        },
                        0x12=>{
                            r.u8()?;r.varint()?;
                            for _ in 0..r.count(256)?{
                                if let Some(s)=legacy763_support::items::plain(&mut r,&payload)? {
                                    if s.item==1&&s.count==5 {got_item=true;println!("763 server inventory: 5 stone mapped to native item {}",s.item);}
                                }
                            }
                            legacy763_support::items::plain(&mut r,&payload)?;assert_eq!(r.remaining(),0);
                        },
                        0x23=>{let mut w=Writer::new();w.varint(0x12);w.i64(r.i64()?);c.send(&w.data)?;},
                        0x32=>{let mut w=Writer::new();w.varint(0x20);w.i32(r.i32()?);c.send(&w.data)?;},
                        0x1a=>return Err(format!("server disconnected: {}",r.string(262144)?).into()),
                        _=>{}
                    }
                    if joined&&chunk&&!moved&&let Some((x,y,z))=position{
                        for step in 1..=4 {
                            std::thread::sleep(Duration::from_millis(55));
                            let mut w=Writer::new();w.varint(0x14);w.f64(x+f64::from(step)/10.0);w.f64(y);w.f64(z);w.bool(true);c.send(&w.data)?;
                        }
                        println!("movement expected x={}",x+0.4);
                        moved=true;
                    }
                    if moved&&got_item{
                        std::thread::sleep(Duration::from_secs(2));return Ok(());
                    }
                }
                return Err("legacy ordinary join did not deliver position and chunk".into())
            },
            3=>{let threshold=r.varint()?;assert_eq!(r.remaining(),0);c.set_compression(threshold);},
            4=>return Err("unexpected login plugin query in vanilla fixture".into()),
            _=>return Err(format!("unexpected 763 login packet {id}").into()),
        }
    }
    Err("login not complete".into())
}
