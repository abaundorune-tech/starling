//! Packet-field translation for 1.20.1 (protocol 763) against the pinned 26.3.
//!
//! The following candidate rewrites address only explicitly reviewed 763→764 body differences:
//!
//! * `packet_login`: 1.20.1 sends `gameMode` and `previousGameMode` before `worldNames`, carries a
//!   `dimensionCodec` NBT that 1.20.2 dropped, and lacks `doLimitedCrafting`. The fields are read
//!   in 763 order and written in 764 order, with `doLimitedCrafting` written as `false`.
//! * `packet_respawn`: 1.20.1 sends `copyMetadata` before `death`; 1.20.2 moves it after
//!   `portalCooldown`.
//! * `packet_map_chunk`: 1.20.1's `heightmaps` is a named NBT (`nbt`, with a root name); 1.20.2's
//!   is anonymous (`anonymousNbt`, no root name). The root name is read and dropped; the tag is
//!   re-emitted without it. Every optional block entity payload (including standalone
//!   BlockEntityData) changes named to anonymous in the same way.
//!
//! * Unload Chunk: 763 writes x then z; 764 writes z then x.
//! * Scoreboard Display Objective: 763 writes a signed byte; 764 expects a VarInt.
//! Other packet bodies and registry mappings still require independent verification; this
//! translation step is not evidence that 763 is ready to enable.

use super::*;

mod field_order;

pub(super) fn clientbound(
    _session: &Session,
    state: State,
    id: i32,
    payload: &[u8],
) -> Result<Option<Vec<u8>>> {
    if state != State::Play {
        return Ok(None);
    }
    use packet_ids::play::clientbound as cb;
    Ok(match id {
        cb::FORGET_LEVEL_CHUNK => Some(field_order::unload_chunk(payload)?),
        cb::SET_DISPLAY_OBJECTIVE => Some(field_order::scoreboard_display_objective(payload)?),
        cb::LOGIN => Some(login(payload)?),
        cb::RESPAWN => Some(respawn(payload)?),
        cb::LEVEL_CHUNK_WITH_LIGHT => Some(chunk(payload)?),
        cb::BLOCK_ENTITY_DATA => Some(block_entity_update(payload)?),
        _ => None,
    })
}

fn finish(r: &Reader) -> Result<()> {
    if r.remaining() == 0 {
        Ok(())
    } else {
        Err(crate::Error::new("trailing 1.20.1 packet bytes"))
    }
}

/// 763 `packet_login` to 764: the field order differs, 763 carries `dimensionCodec` (absent in
/// 764), and 764 adds `doLimitedCrafting` (absent in 763). Read in 763 order, write in 764 order.
fn login(payload: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::new();
    // 763: entityId, isHardcore, gameMode, previousGameMode, worldNames, dimensionCodec,
    //      worldType, worldName, hashedSeed, maxPlayers, viewDistance, simulationDistance,
    //      reducedDebugInfo, enableRespawnScreen, isDebug, isFlat, death, portalCooldown
    // 764: entityId, isHardcore, worldNames, maxPlayers, viewDistance, simulationDistance,
    //      reducedDebugInfo, enableRespawnScreen, doLimitedCrafting, worldType, worldName,
    //      hashedSeed, gameMode, previousGameMode, isDebug, isFlat, death, portalCooldown
    w.i32(r.i32()?);          // entityId
    w.bool(r.bool()?);        // isHardcore
    let game_mode = r.u8()?;       // 763: gameMode
    let prev_game_mode = r.i8()?;  // 763: previousGameMode
    // worldNames: same count and strings in both.
    let n = r.count(r.remaining())?;
    w.varint(n as i32);
    for _ in 0..n {
        w.string(&r.string(32767)?);
    }
    // The session has prepared a validated dynamic RegistryData snapshot from
    // this compound, and will publish it only after the full Login succeeds.
    crate::adapter::legacy::read_v763_named_compound(payload, &mut r)?;
    // Fields that move to later positions in 764.
    let world_type = r.string(32767)?;
    let world_name = r.string(32767)?;
    let hashed_seed = r.i64()?;
    // maxPlayers, viewDistance, simulationDistance: same values, 764 order.
    w.varint(r.varint()?);  // maxPlayers
    w.varint(r.varint()?);  // viewDistance
    w.varint(r.varint()?);  // simulationDistance
    // reducedDebugInfo, enableRespawnScreen: same, 764 order.
    w.bool(r.bool()?);  // reducedDebugInfo
    w.bool(r.bool()?);  // enableRespawnScreen
    w.bool(false);      // doLimitedCrafting: absent in 763, false in 764.
    // Fields held for 764 order.
    let is_debug = r.bool()?;
    let is_flat = r.bool()?;
    let death: Option<play::GlobalPos> = <crate::buf::Opt<play::GlobalPos>>::read(&mut r)?;
    let portal_cooldown = r.varint()?;
    // 764 order: worldType, worldName, hashedSeed, gameMode, previousGameMode, isDebug, isFlat.
    w.string(&world_type);
    w.string(&world_name);
    w.i64(hashed_seed);
    w.u8(game_mode);
    w.i8(prev_game_mode);
    w.bool(is_debug);
    w.bool(is_flat);
    <crate::buf::Opt<play::GlobalPos>>::write(&death, &mut w);
    w.varint(portal_cooldown);
    finish(&r)?;
    Ok(w.data)
}

/// 763 `packet_respawn` to 764: 763 sends `copyMetadata` before `death`; 764 moves it after
/// `portalCooldown`. Read in 763 order, write in 764 order.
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
    let keep_flags = r.u8()?;         // 763 data-to-keep bitmask
    let death: Option<play::GlobalPos> = <crate::buf::Opt<play::GlobalPos>>::read(&mut r)?;
    let portal_cooldown = r.varint()?;
    <crate::buf::Opt<play::GlobalPos>>::write(&death, &mut w);
    w.varint(portal_cooldown);
    w.u8(keep_flags);                // preserve every data-to-keep bit
    finish(&r)?;
    Ok(w.data)
}

/// Convert exactly one 763 named compound (or optional End marker) into
/// 764's anonymous encoding. The payload is copied verbatim after validation;
/// reserializing the Tag could change key order, float bits and opaque data.
fn named_nbt_up(
    payload: &[u8], r: &mut Reader<'_>, w: &mut Writer, optional: bool,
) -> Result<()> {
    let at = r.position();
    if optional && payload.get(at) == Some(&0) {
        r.u8()?;
        w.u8(0);
        return Ok(());
    }
    let tag = crate::adapter::legacy::read_v763_named_compound(payload, r)?;
    // The pinned named reader already validated marker, u16 name and payload.
    let name_len = usize::from(u16::from_be_bytes([
        payload[at + 1], payload[at + 2],
    ]));
    debug_assert_eq!(tag.id(), 10);
    w.u8(10);
    w.bytes(&payload[at + 3 + name_len..r.position()]);
    Ok(())
}

/// Verify and retain the whole legacy light tail: four VarInt-count arrays
/// of big-endian longs, then two VarInt-count arrays of 2048-byte layers.
/// Semantic mask/column translation remains a later existing adapter step.
fn light_tail_up(r: &mut Reader<'_>, w: &mut Writer) -> Result<()> {
    let at = r.position();
    for _ in 0..4 {
        let n = r.count(r.remaining() / 8)?;
        r.bytes(n * 8)?;
    }
    for _ in 0..2 {
        let n = r.count(r.remaining() / 2048)?;
        for _ in 0..n {
            if r.count(2048)? != 2048 {
                return Err(crate::Error::new("invalid 763 light layer length"));
            }
            r.bytes(2048)?;
        }
    }
    finish(r)?;
    w.bytes(r.since(at));
    Ok(())
}

/// 763→764 Chunk Data: remove the named root from heightmaps AND each
/// block-entity's optional compound. Retain all other framed bytes exactly.
/// The numeric block-entity type is kept as a raw wire id, not a proven
/// mapping; registry remapping belongs to a separately verified adapter.
fn chunk(payload: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::new();
    w.bytes(r.bytes(8)?); // x, z
    named_nbt_up(payload, &mut r, &mut w, false)?;

    let at = r.position();
    let n = r.count(r.remaining())?;
    r.bytes(n)?; // chunkData
    w.bytes(r.since(at));

    let at = r.position();
    // At least packedXZ(1) + y(2) + kind VarInt(1) + optional NBT marker(1).
    let n = r.count(r.remaining() / 5)?;
    w.bytes(r.since(at));
    for _ in 0..n {
        let at = r.position();
        r.bytes(3)?; // packedXZ, y
        if r.varint()? < 0 {
            return Err(crate::Error::new("negative 763 block entity type"));
        }
        w.bytes(r.since(at));
        named_nbt_up(payload, &mut r, &mut w, true)?;
    }
    light_tail_up(&mut r, &mut w)?;
    Ok(w.data)
}

/// Standalone BlockEntityData has the same optional root change.
fn block_entity_update(payload: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::new();
    let at = r.position();
    r.bytes(8)?; // packed position
    if r.varint()? < 0 {
        return Err(crate::Error::new("negative 763 block entity type"));
    }
    w.bytes(r.since(at));
    named_nbt_up(payload, &mut r, &mut w, true)?;
    finish(&r)?;
    Ok(w.data)
}

#[cfg(test)] mod tests{
    use super::*;
    use horizon_core::nbt;
    const EMPTY:&[u8]=&[10,0,0,0];
    const EMPTY_ANON:&[u8]=&[10,0];
    // Explicit named compound named "root", one Int child "v" = 42.
    const NAMED:&[u8]=&[10,0,4,b'r',b'o',b'o',b't',3,0,1,b'v',0,0,0,42,0];
    const ANON:&[u8]=&[10,3,0,1,b'v',0,0,0,42,0];
    const XY:&[u8]=&[0xff,0xff,0xff,0xfe,0,0,0,3];
    const NO_LIGHT:&[u8]=&[0,0,0,0,0,0];
    fn simple(entities:&[u8])->Vec<u8>{
        [XY,EMPTY,&[0][..],entities,NO_LIGHT].concat()
    }
    fn mixed_light()->Vec<u8>{
        // Four masks, then one sky layer and one block layer.
        let mut v=vec![1,0,0,0,0,0,0,0,1,1,0,0,0,0,0,0,0,2,0,0];
        v.extend([1,0x80,0x10]); v.extend([0xaa;2048]);
        v.extend([1,0x80,0x10]); v.extend([0x55;2048]); v
    }
    #[test] fn mixed_entities_and_light_are_byte_exact() {
        let light=mixed_light();
        // Noncanonical but decodable VarInts used deliberately so this
        // test proves framing is copied, not re-encoded.
        let data=&[0x83,0x00,0x11,0x22,0x33];
        let count=&[0x83,0x00];
        let e1=&[0xab,0xff,0xfe,0x81,0x00];
        let e2=&[0x21,0x00,0x40,0x05];
        let e3=&[0x33,0,0,0x00];
        let old=[XY,NAMED,data,count,e1,NAMED,e2,&[0][..],e3,EMPTY,&light].concat();
        let exp=[XY,ANON,data,count,e1,ANON,e2,&[0][..],e3,EMPTY_ANON,&light].concat();
        assert_eq!(chunk(&old).unwrap(),exp);
        assert_eq!(horizon_core::nbt::read_network(ANON,nbt::Limits::network()).unwrap().0,
            horizon_core::nbt::read_named(NAMED,nbt::Limits::network()).unwrap().0.tag);
    }
    #[test] fn zero_entity_count_and_zero_light() {
        assert_eq!(chunk(&simple(&[0])).unwrap(),[XY,EMPTY_ANON,&[0,0][..],NO_LIGHT].concat());
    }
    #[test] fn rejects_all_truncated_offsets(){
        let old=simple(&[1,0x21,0,5,0,10,0,4,b'r',b'o',b'o',b't',3,0,1,b'v',0,0,0,42,0]);
        assert!(chunk(&old).is_ok());
        for i in 0..old.len(){assert!(chunk(&old[..i]).is_err(),"len={i}");}
    }
    #[test] fn malformed_optional_or_heightmap_not_guessed(){
        for marker in [1,3,8,9,13,255]{
            let old=simple(&[1,0,0,0,0,marker,0,0,0,0,0,0,0,0]);
            assert!(chunk(&old).is_err(),"marker={marker}");
        }
        let old=[XY,&[0][..],&[0,0][..],NO_LIGHT].concat();assert!(chunk(&old).is_err());
        // Overflowed root name length in entity payload.
        assert!(chunk(&simple(&[1,0,0,0,0,10,0xff,0xff])).is_err());
    }
    #[test] fn invalid_counts_and_negative_kind(){
        assert!(chunk(&simple(&[0xff,0xff,0xff,0xff,0x0f])).is_err());
        assert!(chunk(&simple(&[0xff,0xff,0xff,0xff,0x07])).is_err());
        assert!(chunk(&simple(&[1,0,0,0,0xff,0xff,0xff,0xff,0x0f,0])).is_err());
        let bad_data=[XY,EMPTY,&[0xff,0xff,0xff,0xff,0x0f,0][..],NO_LIGHT].concat();
        assert!(chunk(&bad_data).is_err());
    }
    #[test] fn unknown_lights_or_tail_rejected() {
        let mut old=simple(&[0]);old.push(1);assert!(chunk(&old).is_err());
        let prefix=[XY,EMPTY,&[0,0][..]].concat();
        let mut broken=[prefix.as_slice(),&[0,0,0,0,1,0xff,0x0f][..]].concat();
        broken.extend([0u8;2047]);broken.push(0);assert!(chunk(&broken).is_err());
        let mut light=mixed_light();light.pop();
        assert!(chunk(&[prefix.as_slice(),&light].concat()).is_err());
        let invalid_mask=[prefix.as_slice(),&[0x7f,0,0,0,0,0][..]].concat();
        assert!(chunk(&invalid_mask).is_err());
    }
    #[test] fn optional_compound_limits_enforced() {
        let mut nbt=vec![10,0,0,7,0,1,b'v'];
        nbt.extend((2_097_152i32).to_be_bytes());nbt.extend(vec![0;2_097_152]);nbt.push(0);
        let old=[XY,EMPTY,&[0,1,0,0,0,0][..],&nbt,NO_LIGHT].concat();
        assert!(chunk(&old).is_err());
    }
    #[test] fn standalone_preserves_position_kind_and_optional_absence() {
        let pos:&[u8]=&[0xff,0xee,0xdd,0xcc,0xbb,0xaa,0x99,0x88];
        let kind:&[u8]=&[0x80,0x00];
        assert_eq!(block_entity_update(&[pos,kind,NAMED].concat()).unwrap(),[pos,kind,ANON].concat());
        let absent=[pos,kind,&[0][..]].concat();assert_eq!(block_entity_update(&absent).unwrap(),absent);
        let named=[pos,kind,NAMED].concat();
        for i in 0..named.len(){assert!(block_entity_update(&named[..i]).is_err());}
        assert!(block_entity_update(&[pos,&[0xff,0xff,0xff,0xff,0x0f][..],&[0][..]].concat()).is_err());
    }
    #[test] fn raw_payload_key_order_and_bits_preserved() {
        // named empty root: Float z = negative zero then Byte a = 7.
        let n=&[10,0,0,5,0,1,b'z',0x80,0,0,0,1,0,1,b'a',7,0];
        let old=[XY,EMPTY,&[0,1,0,0,0,0][..],n,NO_LIGHT].concat();
        let exp=[XY,EMPTY_ANON,&[0,1,0,0,0,0,10][..],&n[3..],NO_LIGHT].concat();
        assert_eq!(chunk(&old).unwrap(),exp);
    }
}
