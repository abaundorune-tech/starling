use crate::nbt::{self, Limits, Tag};

pub struct NamedCompound<'a> {
    pub tag: Tag,
    pub used: usize,
    pub value_payload: &'a [u8],
}

pub fn decode_named(src: &[u8], limits: Limits) -> Result<NamedCompound<'_>, String> {
    // Both dimensionCodec and heightmaps must have a compound root.
    if src.first() != Some(&10) { return Err("expected TAG_Compound root".into()); }
    let h = src.get(1..3).ok_or("truncated root name length")?;
    let payload_at = 3 + usize::from(u16::from_be_bytes([h[0], h[1]]));
    // The pinned implementation validates all nested fields and reports exact consumption.
    let (root, used) = nbt::read_named(src, limits).map_err(|e| e.to_string())?;
    let value_payload = src.get(payload_at..used).ok_or("invalid named NBT bounds")?;
    Ok(NamedCompound { tag: root.tag, used, value_payload })
}