//! Byte-exact, schema-derived packet field inspection. Codecs record their
//! ranges while decoding, so a field edit does not re-encode unrelated fields.
use horizon_core::nbt::{self, Tag};
use horizon_protocol::{
    State,
    buf::{Codec, FieldSpan, FieldTrace, Reader, Writer},
};

const MAX_FIELDS: usize = 256;
const MAX_FIELD_TEXT: usize = 4096;
const MAX_TOTAL_TEXT: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Hex,
    Nbt,
    Byte,
    UByte,
    Short,
    UShort,
    Int,
    Long,
    VarInt,
    VarLong,
    Float,
    Double,
    Bool,
    String,
    Uuid,
    Pos,
    ChunkPos,
    SectionPos,
    OptVarInt,
    ByteArray,
}

#[derive(Clone, Debug)]
pub struct Field {
    pub label: String,
    pub original: String,
    start: usize,
    end: usize,
    kind: Kind,
}
pub struct Document {
    state: State,
    body: Vec<u8>,
    pub fields: Vec<Field>,
    lengths: Vec<LengthPrefix>,
}
#[derive(Clone, Debug)]
struct LengthPrefix {
    start: usize,
    content: usize,
    end: usize,
}
struct Edit {
    start: usize,
    end: usize,
    replacement: Vec<u8>,
}
fn length_prefixes(body: &[u8], offset: usize, trace: &FieldTrace) -> Option<Vec<LengthPrefix>> {
    let mut lengths = Vec::new();
    for span in trace
        .fields
        .iter()
        .filter(|span| span.codec == "length_prefixed_varint")
    {
        let start = offset.checked_add(span.start)?;
        let end = offset.checked_add(span.end)?;
        let mut reader = Reader::new(body.get(start..end)?);
        let size = usize::try_from(reader.varint().ok()?).ok()?;
        let content = start.checked_add(reader.position())?;
        if end.checked_sub(content)? != size {
            return None;
        }
        lengths.push(LengthPrefix {
            start,
            content,
            end,
        });
    }
    // Inner prefixes must be recomputed first: their own size can change.
    lengths.sort_by_key(|span| span.end - span.start);
    Some(lengths)
}
fn apply_edits(
    body: &[u8],
    mut edits: Vec<Edit>,
    lengths: &[LengthPrefix],
) -> Result<Vec<u8>, String> {
    for span in lengths {
        let mut size = i64::try_from(span.end - span.content).map_err(|_| "Length overflow")?;
        let mut changed = false;
        for edit in &edits {
            if edit.start >= span.content && edit.end <= span.end {
                size += i64::try_from(edit.replacement.len()).map_err(|_| "Length overflow")?
                    - i64::try_from(edit.end - edit.start).map_err(|_| "Length overflow")?;
                changed = true;
            }
        }
        if changed {
            let size = i32::try_from(size).map_err(|_| "Length overflow")?;
            if size < 0 {
                return Err("Invalid length".into());
            }
            let mut writer = Writer::new();
            writer.varint(size);
            edits.push(Edit {
                start: span.start,
                end: span.content,
                replacement: writer.data,
            });
        }
    }
    edits.sort_by_key(|edit| std::cmp::Reverse(edit.start));
    let mut previous = body.len();
    let mut result = body.to_vec();
    for edit in edits {
        if edit.end > previous || edit.start > edit.end {
            return Err("Overlapping packet edits".into());
        }
        previous = edit.start;
        result.splice(edit.start..edit.end, edit.replacement);
    }
    Ok(result)
}
fn trace(state: State, id: i32, payload: &[u8]) -> horizon_protocol::Result<FieldTrace> {
    use horizon_protocol::packets::{configuration, handshake, login, play};
    match state {
        State::Handshake => handshake::Serverbound::trace_fields(id, payload),
        State::Login => login::Serverbound::trace_fields(id, payload),
        State::Configuration => configuration::Serverbound::trace_fields(id, payload),
        State::Play => play::Serverbound::trace_fields(id, payload),
        _ => Err(horizon_protocol::Error::new("unsupported state")),
    }
}
fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut s = String::with_capacity(bytes.len().saturating_mul(3));
    for (index, byte) in bytes.iter().enumerate() {
        if index != 0 {
            s.push(' ');
        }
        write!(s, "{byte:02x}").expect("String write");
    }
    s
}
fn unhex(s: &str) -> Result<Vec<u8>, String> {
    s.split_whitespace()
        .map(|s| {
            if s.len() != 2 || !s.bytes().all(|c| c.is_ascii_hexdigit()) {
                return Err("Expected two hex digits per byte".to_owned());
            }
            u8::from_str_radix(s, 16).map_err(|_| "Invalid byte".to_owned())
        })
        .collect()
}
fn scalar(codec: &str, raw: &[u8]) -> Option<(Kind, String)> {
    let mut r = Reader::new(raw);
    let codec = codec.rsplit("::").next()?;
    let (kind, text) = match codec {
        "Byte" => (Kind::Byte, r.i8().ok()?.to_string()),
        "UByte" => (Kind::UByte, r.u8().ok()?.to_string()),
        "Short" => (Kind::Short, r.i16().ok()?.to_string()),
        "UShort" => (Kind::UShort, r.u16().ok()?.to_string()),
        "Int" => (Kind::Int, r.i32().ok()?.to_string()),
        "Long" => (Kind::Long, r.i64().ok()?.to_string()),
        "VarInt" => (Kind::VarInt, r.varint().ok()?.to_string()),
        "VarLong" => (Kind::VarLong, r.varlong().ok()?.to_string()),
        "Float" => (Kind::Float, r.f32().ok()?.to_string()),
        "Double" => (Kind::Double, r.f64().ok()?.to_string()),
        "Bool" => (Kind::Bool, r.bool().ok()?.to_string()),
        "Uuid" => {
            let value = r.uuid().ok()?;
            let text = format!("{value:032x}");
            (
                Kind::Uuid,
                format!(
                    "{}-{}-{}-{}-{}",
                    &text[..8],
                    &text[8..12],
                    &text[12..16],
                    &text[16..20],
                    &text[20..]
                ),
            )
        }
        "Pos" => {
            let p = horizon_protocol::buf::Pos::read(&mut r).ok()?;
            (Kind::Pos, format!("{}, {}, {}", p[0], p[1], p[2]))
        }
        "ChunkPos" => {
            let p = horizon_protocol::buf::ChunkPos::read(&mut r).ok()?;
            (Kind::ChunkPos, format!("{}, {}", p[0], p[1]))
        }
        "SectionPos" => {
            let p = horizon_protocol::buf::SectionPos::read(&mut r).ok()?;
            (Kind::SectionPos, format!("{}, {}, {}", p[0], p[1], p[2]))
        }
        "OptVarInt" => {
            let v = horizon_protocol::buf::OptVarInt::read(&mut r).ok()?;
            (
                Kind::OptVarInt,
                v.map_or_else(|| "none".into(), |n| n.to_string()),
            )
        }
        c if c == "Bytes" || c == "BitSet" || c.starts_with("BytesN") => {
            let bytes = r.byte_array(r.remaining()).ok()?;
            (Kind::ByteArray, hex(&bytes))
        }
        c if c == "Str" || c == "Ident" || c.starts_with("StrN") => {
            (Kind::String, r.string(32767).ok()?)
        }
        _ => return None,
    };
    (r.remaining() == 0).then_some((kind, text))
}
fn encode_scalar(kind: Kind, text: &str) -> Result<Vec<u8>, String> {
    let mut w = Writer::new();
    macro_rules! number {
        ($ty:ty, $method:ident) => {
            w.$method(
                text.parse::<$ty>()
                    .map_err(|_| format!("Invalid {}", stringify!($ty)))?,
            )
        };
    }
    match kind {
        Kind::Byte => number!(i8, i8),
        Kind::UByte => number!(u8, u8),
        Kind::Short => number!(i16, i16),
        Kind::UShort => number!(u16, u16),
        Kind::Int => number!(i32, i32),
        Kind::Long => number!(i64, i64),
        Kind::VarInt => number!(i32, varint),
        Kind::VarLong => number!(i64, varlong),
        Kind::Float => number!(f32, f32),
        Kind::Double => number!(f64, f64),
        Kind::Bool => w.bool(text.parse::<bool>().map_err(|_| "Expected true or false")?),
        Kind::String => w.string(text),
        Kind::Uuid => {
            let compact: String = text.chars().filter(|c| *c != '-').collect();
            if compact.len() != 32 || !compact.bytes().all(|c| c.is_ascii_hexdigit()) {
                return Err("Expected UUID".into());
            }
            w.uuid(u128::from_str_radix(&compact, 16).map_err(|_| "Invalid UUID")?);
        }
        Kind::Pos | Kind::ChunkPos | Kind::SectionPos => {
            let parts: Vec<i32> = text
                .split(',')
                .map(|part| part.trim().parse().map_err(|_| "Invalid coordinate"))
                .collect::<Result<_, _>>()?;
            match kind {
                Kind::Pos if parts.len() == 3 => {
                    let v = [parts[0], parts[1], parts[2]];
                    if horizon_protocol::buf::unpack_block_pos(
                        horizon_protocol::buf::pack_block_pos(v),
                    ) != v
                    {
                        return Err("Block position out of range".into());
                    }
                    horizon_protocol::buf::Pos::write(&v, &mut w);
                }
                Kind::ChunkPos if parts.len() == 2 => {
                    horizon_protocol::buf::ChunkPos::write(&[parts[0], parts[1]], &mut w)
                }
                Kind::SectionPos if parts.len() == 3 => {
                    let v = [parts[0], parts[1], parts[2]];
                    horizon_protocol::buf::SectionPos::write(&v, &mut w);
                    if horizon_protocol::buf::SectionPos::read(&mut Reader::new(&w.data))
                        .map_err(|e| e.to_string())?
                        != v
                    {
                        return Err("Section position out of range".into());
                    }
                }
                _ => return Err("Expected comma-separated coordinates".into()),
            }
        }
        Kind::OptVarInt => {
            let v = if text.trim().eq_ignore_ascii_case("none") {
                None
            } else {
                let n: i32 = text
                    .trim()
                    .parse()
                    .map_err(|_| "Invalid optional integer")?;
                if n < 0 || n == i32::MAX {
                    return Err("Optional integer out of range".into());
                }
                Some(n)
            };
            horizon_protocol::buf::OptVarInt::write(&v, &mut w);
        }
        Kind::ByteArray => w.byte_array(&unhex(text)?),
        Kind::Hex | Kind::Nbt => return Err("Not a scalar".into()),
    }
    Ok(w.data)
}
fn label(spans: &[FieldSpan], index: usize) -> String {
    let mut names = Vec::new();
    let mut cursor = Some(index);
    while let Some(i) = cursor {
        let field = &spans[i];
        let repeated = matches!(
            field.name,
            "element"
                | "line"
                | "added"
                | "component_id"
                | "removed_component_id"
                | "component"
                | "offset"
                | "size"
        );
        if repeated {
            let ordinal = spans[..i]
                .iter()
                .filter(|other| other.parent == field.parent && other.name == field.name)
                .count();
            names.push(format!("{}[{}]", field.name, ordinal));
        } else {
            names.push(field.name.to_owned());
        }
        cursor = field.parent;
    }
    names.reverse();
    format!("{} · {}", names.join(" / "), spans[index].codec)
}
impl Document {
    /// Unknown, malformed, oversized or partially traced packets use raw edit.
    pub fn decode(state: State, body: Vec<u8>) -> Option<Self> {
        let mut reader = Reader::new(&body);
        let id = reader.varint().ok()?;
        let offset = reader.position();
        let trace = trace(state, id, reader.rest()).ok()?;
        if trace.truncated || trace.fields.is_empty() {
            return None;
        }
        let lengths = length_prefixes(&body, offset, &trace)?;
        let mut has_children = vec![false; trace.fields.len()];
        for span in &trace.fields {
            if let Some(parent) = span.parent {
                has_children[parent] = true;
            }
        }
        let mut fields = Vec::new();
        let mut total = 0usize;
        for (index, span) in trace.fields.iter().enumerate() {
            if has_children[index] || span.end == span.start {
                continue;
            }
            if fields.len() == MAX_FIELDS {
                return None;
            }
            let start = offset.checked_add(span.start)?;
            let end = offset.checked_add(span.end)?;
            let raw = body.get(start..end)?;
            let (kind, original) = if span.codec == "network_nbt" {
                let parsed = nbt::read_network(raw, nbt::Limits::network()).ok();
                match parsed {
                    Some((tag, used)) if used == raw.len() => {
                        let text = crate::snbt::to_snbt(&tag);
                        let exact = nbt::parse_snbt(&text)
                            .is_ok_and(|(back, used)| used == text.len() && back == tag);
                        if exact {
                            (Kind::Nbt, text)
                        } else {
                            (Kind::Hex, hex(raw))
                        }
                    }
                    _ => (Kind::Hex, hex(raw)),
                }
            } else {
                scalar(span.codec, raw).unwrap_or_else(|| (Kind::Hex, hex(raw)))
            };
            if original.chars().count() > MAX_FIELD_TEXT {
                return None;
            }
            total = total.checked_add(original.len())?;
            if total > MAX_TOTAL_TEXT {
                return None;
            }
            fields.push(Field {
                label: format!("{} · {:?}", label(&trace.fields, index), kind),
                original,
                start,
                end,
                kind,
            });
        }
        // Do not silently hide bytes that hand-written codecs consumed outside
        // traced children. Expose gaps explicitly, except managed length prefixes.
        let mut covered: Vec<(usize, usize)> = fields
            .iter()
            .map(|f| (f.start, f.end))
            .chain(lengths.iter().map(|length| (length.start, length.content)))
            .collect();
        covered.sort_unstable();
        let mut cursor = offset;
        for (start, end) in covered
            .into_iter()
            .chain(std::iter::once((body.len(), body.len())))
        {
            if start > cursor {
                let original = hex(body.get(cursor..start)?);
                if original.chars().count() > MAX_FIELD_TEXT {
                    return None;
                }
                total = total.checked_add(original.len())?;
                if total > MAX_TOTAL_TEXT || fields.len() == MAX_FIELDS {
                    return None;
                }
                fields.push(Field {
                    label: format!("Нераспознанные байты {}–{} · Hex", cursor, start),
                    original,
                    start: cursor,
                    end: start,
                    kind: Kind::Hex,
                });
            }
            cursor = cursor.max(end);
        }
        fields.sort_by_key(|field| field.start);
        if fields.is_empty() {
            return None;
        }
        Some(Self {
            state,
            body,
            fields,
            lengths,
        })
    }

    /// Apply changed leaves and update traced byte-length prefixes, then
    /// re-decode the complete packet before releasing it.
    pub fn encode(&self, values: &[String]) -> Result<Vec<u8>, String> {
        if values.len() != self.fields.len() {
            return Err("Missing field".into());
        }
        let mut edits = Vec::new();
        for (field, value) in self.fields.iter().zip(values) {
            if *value == field.original {
                continue;
            }
            let replacement = if field.kind == Kind::Nbt {
                let (tag, used) = nbt::parse_snbt(value).map_err(|e| format!("NBT: {e}"))?;
                if !value[used..].trim().is_empty() || matches!(tag, Tag::End) {
                    return Err("Invalid NBT or trailing text".into());
                }
                nbt::write_network(&tag, nbt::Limits::network()).map_err(|e| format!("NBT: {e}"))?
            } else if field.kind == Kind::Hex {
                unhex(value)?
            } else {
                encode_scalar(field.kind, value)?
            };
            edits.push(Edit {
                start: field.start,
                end: field.end,
                replacement,
            });
        }
        let body = apply_edits(&self.body, edits, &self.lengths)?;
        let mut r = Reader::new(&body);
        let id = r.varint().map_err(|e| e.to_string())?;
        trace(self.state, id, r.rest()).map_err(|e| format!("Invalid edited packet: {e}"))?;
        Ok(body)
    }
}

/// A byte-preserving editor for a traced network NBT value. Unlike the text
/// editor, this works even when SNBT cannot round-trip unusual UTF-16 or NaNs.
pub struct NbtDocument {
    state: State,
    body: Vec<u8>,
    start: usize,
    end: usize,
    lengths: Vec<LengthPrefix>,
    root: Tag,
    original: Tag,
    pub index: usize,
    pub count: usize,
    pub label: String,
}
impl NbtDocument {
    pub fn decode(state: State, body: Vec<u8>, selected: usize) -> Option<Self> {
        let mut reader = Reader::new(&body);
        let id = reader.varint().ok()?;
        let offset = reader.position();
        let trace = trace(state, id, reader.rest()).ok()?;
        if trace.truncated {
            return None;
        }
        let lengths = length_prefixes(&body, offset, &trace)?;
        let indexes: Vec<_> = trace
            .fields
            .iter()
            .enumerate()
            .filter(|(_, span)| {
                if span.codec != "network_nbt" || span.end <= span.start {
                    return false;
                }
                let Some(start) = offset.checked_add(span.start) else {
                    return false;
                };
                let Some(end) = offset.checked_add(span.end) else {
                    return false;
                };
                body.get(start..end)
                    .is_some_and(|bytes| bytes.first().is_some_and(|id| *id != 0))
            })
            .map(|(index, _)| index)
            .collect();
        let index = *indexes.get(selected)?;
        let span = &trace.fields[index];
        let start = offset.checked_add(span.start)?;
        let end = offset.checked_add(span.end)?;
        let raw = body.get(start..end)?;
        let (root, used) = nbt::read_network(raw, nbt::Limits::network()).ok()?;
        if used != raw.len() || matches!(root, Tag::End) {
            return None;
        }
        Some(Self {
            state,
            body,
            start,
            end,
            lengths,
            original: root.clone(),
            root,
            index: selected,
            count: indexes.len(),
            label: label(&trace.fields, index),
        })
    }
    pub fn root(&self) -> &Tag {
        &self.root
    }
    pub fn root_mut(&mut self) -> &mut Tag {
        &mut self.root
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        if self.root == self.original {
            return Ok(self.body.clone());
        }
        if matches!(self.root, Tag::End) {
            return Err("NBT root cannot be End".into());
        }
        let replacement = nbt::write_network(&self.root, nbt::Limits::network())
            .map_err(|e| format!("NBT: {e}"))?;
        let body = apply_edits(
            &self.body,
            vec![Edit {
                start: self.start,
                end: self.end,
                replacement,
            }],
            &self.lengths,
        )?;
        let checked = Self::decode(self.state, body.clone(), self.index)
            .ok_or("Edited packet is invalid or cannot be traced")?;
        if checked.root != self.root {
            return Err("NBT could not be represented exactly".into());
        }
        Ok(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_protocol::packets::play::{self, Serverbound};
    #[test]
    fn manual_client_information_and_payload_codecs_are_inspectable() {
        use horizon_protocol::packets::configuration::{self, Serverbound as C};
        let body = C::ClientInformation(configuration::ClientInformation::new(8)).encode();
        let doc = Document::decode(State::Configuration, body).unwrap();
        let distance = doc
            .fields
            .iter()
            .position(|f| f.label.contains("view_distance"))
            .unwrap();
        let mut values: Vec<_> = doc.fields.iter().map(|f| f.original.clone()).collect();
        values[distance] = "12".into();
        let bytes = doc.encode(&values).unwrap();
        let mut r = Reader::new(&bytes);
        let id = r.varint().unwrap();
        let C::ClientInformation(info) = C::decode(id, r.rest()).unwrap() else {
            panic!("client info")
        };
        assert_eq!(info.view_distance, 12);
        let body = C::CustomPayload(configuration::CustomPayload {
            channel: "example:test".into(),
            data: vec![7, 8],
        })
        .encode();
        let doc = Document::decode(State::Configuration, body).unwrap();
        assert!(
            doc.fields
                .iter()
                .any(|f| f.label.contains("channel") && f.original == "example:test")
        );
        assert!(
            doc.fields
                .iter()
                .any(|f| f.label.contains("data") && f.original == "07 08")
        );
    }

    #[test]
    fn brand_payload_is_a_text_field_not_opaque_hex() {
        use horizon_protocol::packets::configuration::{self, Serverbound as C};
        let mut brand = Writer::new();
        brand.string("vanilla");
        let body = C::CustomPayload(configuration::CustomPayload {
            channel: "minecraft:brand".into(),
            data: brand.data,
        })
        .encode();
        let doc = Document::decode(State::Configuration, body.clone()).unwrap();
        let index = doc
            .fields
            .iter()
            .position(|f| f.label.contains("brand"))
            .unwrap();
        assert_eq!(doc.fields[index].original, "vanilla");
        let mut values: Vec<_> = doc.fields.iter().map(|f| f.original.clone()).collect();
        assert_eq!(doc.encode(&values).unwrap(), body);
        values[index] = "custom-client".into();
        let bytes = doc.encode(&values).unwrap();
        let mut r = Reader::new(&bytes);
        let id = r.varint().unwrap();
        let C::CustomPayload(p) = C::decode(id, r.rest()).unwrap() else {
            panic!("payload")
        };
        assert_eq!(Reader::new(&p.data).string(32767).unwrap(), "custom-client");
    }

    #[test]
    fn decodes_positions_uuids_lists_and_optional_values_as_text() {
        let uuid = 0x00112233445566778899aabbccddeeffu128;
        let body = Serverbound::TeleportToEntity(play::TeleportToEntity { uuid }).encode();
        let doc = Document::decode(State::Play, body.clone()).unwrap();
        assert_eq!(
            doc.fields[0].original,
            "00112233-4455-6677-8899-aabbccddeeff"
        );
        assert_eq!(doc.encode(&[doc.fields[0].original.clone()]).unwrap(), body);
        let changed = doc
            .encode(&["ffeeddcc-bbaa-9988-7766-554433221100".into()])
            .unwrap();
        let mut r = Reader::new(&changed);
        let id = r.varint().unwrap();
        let Serverbound::TeleportToEntity(p) = Serverbound::decode(id, r.rest()).unwrap() else {
            panic!("uuid")
        };
        assert_eq!(p.uuid, 0xffeeddccbbaa99887766554433221100u128);

        let body = Serverbound::BlockEntityTagQuery(play::BlockEntityTagQuery {
            transaction: 1,
            pos: [-7, 64, 9],
        })
        .encode();
        let doc = Document::decode(State::Play, body).unwrap();
        let index = doc
            .fields
            .iter()
            .position(|field| field.label.contains(" / pos "))
            .unwrap();
        assert_eq!(doc.fields[index].original, "-7, 64, 9");
        let mut values: Vec<_> = doc
            .fields
            .iter()
            .map(|field| field.original.clone())
            .collect();
        values[index] = "42, -10, 3".into();
        let bytes = doc.encode(&values).unwrap();
        let mut r = Reader::new(&bytes);
        let id = r.varint().unwrap();
        let Serverbound::BlockEntityTagQuery(p) = Serverbound::decode(id, r.rest()).unwrap() else {
            panic!("pos")
        };
        assert_eq!(p.pos, [42, -10, 3]);
        values[index] = "33554432, 0, 0".into();
        assert!(doc.encode(&values).is_err());

        let body = Serverbound::SetGameRule(play::SetGameRule {
            entries: vec![
                play::GameRuleEntry {
                    name: "example:a".into(),
                    value: "one".into(),
                },
                play::GameRuleEntry {
                    name: "example:b".into(),
                    value: "two".into(),
                },
            ],
        })
        .encode();
        let doc = Document::decode(State::Play, body.clone()).unwrap();
        assert!(
            doc.fields
                .iter()
                .any(|f| f.label.contains("count") && f.original == "2")
        );
        assert!(
            doc.fields
                .iter()
                .any(|f| f.label.contains("element[0]") && f.original == "one")
        );
        assert!(
            doc.fields
                .iter()
                .any(|f| f.label.contains("element[1]") && f.original == "two")
        );
        let values: Vec<_> = doc
            .fields
            .iter()
            .map(|field| field.original.clone())
            .collect();
        assert_eq!(doc.encode(&values).unwrap(), body);

        let body = Serverbound::SetBeacon(play::SetBeacon {
            primary: Some(7),
            secondary: None,
        })
        .encode();
        let doc = Document::decode(State::Play, body).unwrap();
        assert!(
            doc.fields
                .iter()
                .any(|f| f.label.contains("primary / value") && f.original == "7")
        );
        assert!(
            doc.fields
                .iter()
                .any(|f| f.label.contains("secondary / present") && f.original == "false")
        );
    }

    #[test]
    fn item_components_and_hashed_slots_show_named_fields() {
        use horizon_protocol::item::{Component, Hashed, Stack, component};
        let mut item = Stack::new(42, 5);
        item.added.push((component::DAMAGE, Component::Int(17)));
        item.added.push((
            component::CUSTOM_DATA,
            Component::Nbt(Tag::compound([("key", Tag::Int(3))])),
        ));
        let body = Serverbound::SetCreativeModeSlot(play::SetCreativeModeSlot {
            slot: 2,
            item: Some(item),
        })
        .encode();
        let doc = Document::decode(State::Play, body.clone()).unwrap();
        for (name, value) in [
            ("item_id", "42"),
            ("added_count", "2"),
            ("component_id[0]", "3"),
            ("value", "17"),
        ] {
            assert!(
                doc.fields
                    .iter()
                    .any(|f| f.label.contains(name) && f.original == value),
                "{name}"
            );
        }
        assert!(
            !doc.fields
                .iter()
                .any(|f| f.label.contains("Нераспознанные байты"))
        );
        let values: Vec<_> = doc
            .fields
            .iter()
            .map(|field| field.original.clone())
            .collect();
        assert_eq!(doc.encode(&values).unwrap(), body);

        let hash = Hashed {
            item: 42,
            count: 5,
            added: vec![(3, 12345)],
            removed: vec![1],
        };
        let body = Serverbound::ContainerClick(play::ContainerClick {
            container: 1,
            state: 2,
            slot: 3,
            button: 0,
            input: 0,
            changed: vec![(3, Some(hash))],
            carried: None,
        })
        .encode();
        let doc = Document::decode(State::Play, body.clone()).unwrap();
        assert!(
            doc.fields
                .iter()
                .any(|f| f.label.contains("hash") && f.original == "12345")
        );
        assert!(
            doc.fields
                .iter()
                .any(|f| f.label.contains("removed_component_id") && f.original == "1")
        );
        let values: Vec<_> = doc
            .fields
            .iter()
            .map(|field| field.original.clone())
            .collect();
        assert_eq!(doc.encode(&values).unwrap(), body);
    }

    #[test]
    fn nested_length_prefixes_resize_across_varint_boundaries() {
        // Outer length = inner prefix + 125 bytes; both prefixes grow when the
        // inner content crosses 127, and both shrink again on the next edit.
        let mut original = vec![126, 125];
        original.extend(std::iter::repeat_n(7, 125));
        let lengths = vec![
            LengthPrefix {
                start: 1,
                content: 2,
                end: 127,
            },
            LengthPrefix {
                start: 0,
                content: 1,
                end: 127,
            },
        ];
        let expanded = apply_edits(
            &original,
            vec![Edit {
                start: 2,
                end: 127,
                replacement: vec![9; 130],
            }],
            &lengths,
        )
        .unwrap();
        let mut r = Reader::new(&expanded);
        assert_eq!(r.varint().unwrap(), 132);
        assert_eq!(r.varint().unwrap(), 130);
        assert_eq!(r.rest(), &[9; 130]);
        let shrunk = apply_edits(
            &expanded,
            vec![Edit {
                start: 4,
                end: expanded.len(),
                replacement: vec![5; 3],
            }],
            &[
                LengthPrefix {
                    start: 2,
                    content: 4,
                    end: expanded.len(),
                },
                LengthPrefix {
                    start: 0,
                    content: 2,
                    end: expanded.len(),
                },
            ],
        )
        .unwrap();
        assert_eq!(shrunk, [4, 3, 5, 5, 5]);
    }

    #[test]
    fn delimited_item_nbt_resize_updates_length_and_preserves_other_component() {
        use horizon_protocol::item::{Component, Stack, component};
        let mut item = Stack::new(42, 1);
        item.added.push((
            component::CUSTOM_DATA,
            Component::Nbt(Tag::compound([("x", Tag::Int(1))])),
        ));
        item.added.push((
            component::CUSTOM_NAME,
            Component::Text(Tag::String("name".into())),
        ));
        let body = Serverbound::SetCreativeModeSlot(play::SetCreativeModeSlot {
            slot: 7,
            item: Some(item),
        })
        .encode();
        let mut doc = NbtDocument::decode(State::Play, body.clone(), 0).unwrap();
        assert_eq!(doc.count, 2);
        let second_before = NbtDocument::decode(State::Play, body.clone(), 1)
            .unwrap()
            .root()
            .clone();
        assert_eq!(doc.encode().unwrap(), body);
        *doc.root_mut() = Tag::compound([("big", Tag::String("a".repeat(200).as_str().into()))]);
        let bigger = doc.encode().unwrap();
        assert_eq!(
            NbtDocument::decode(State::Play, bigger.clone(), 1)
                .unwrap()
                .root(),
            &second_before
        );
        let edited = NbtDocument::decode(State::Play, bigger.clone(), 0).unwrap();
        assert_eq!(edited.root(), doc.root());
        let mut r = Reader::new(&bigger);
        let id = r.varint().unwrap();
        let Serverbound::SetCreativeModeSlot(packet) = Serverbound::decode(id, r.rest()).unwrap()
        else {
            panic!("creative slot")
        };
        assert_eq!(packet.slot, 7);
        let fields = Document::decode(State::Play, bigger.clone()).unwrap();
        let target = fields
            .fields
            .iter()
            .position(|field| field.kind == Kind::Nbt)
            .unwrap();
        let mut values: Vec<_> = fields
            .fields
            .iter()
            .map(|field| field.original.clone())
            .collect();
        values[target] = "{x:2}".into();
        let shorter = fields.encode(&values).unwrap();
        assert_eq!(
            NbtDocument::decode(State::Play, shorter.clone(), 1)
                .unwrap()
                .root(),
            &second_before
        );
        assert_eq!(
            NbtDocument::decode(State::Play, shorter, 0)
                .unwrap()
                .root()
                .get("x"),
            Some(&Tag::Int(2))
        );
    }

    #[test]
    fn schema_trace_exposes_and_edits_nbt_inside_a_serverbound_packet() {
        let body = Serverbound::TestInstanceBlockAction(play::TestInstanceBlockAction {
            pos: [1, 2, 3],
            action: 2,
            data: play::TestInstanceData {
                test: None,
                size: [2, 3, 4],
                rotation: 0,
                ignore_entities: false,
                status: 1,
                error_message: Some(Tag::compound([("old", Tag::Int(1))])),
            },
        })
        .encode();
        let document = Document::decode(State::Play, body.clone()).unwrap();
        let nbt_index = document
            .fields
            .iter()
            .position(|f| f.kind == Kind::Nbt)
            .unwrap();
        let mut values: Vec<_> = document.fields.iter().map(|f| f.original.clone()).collect();
        values[nbt_index] = "{new:2,extra:[1,2,3]}".into();
        let bytes = document.encode(&values).unwrap();
        let mut r = Reader::new(&bytes);
        let id = r.varint().unwrap();
        let Serverbound::TestInstanceBlockAction(decoded) =
            Serverbound::decode(id, r.rest()).unwrap()
        else {
            panic!("action")
        };
        assert_eq!(
            decoded.data.error_message.unwrap().get("new"),
            Some(&Tag::Int(2))
        );
        assert_eq!(decoded.data.size, [2, 3, 4]);
        values[nbt_index] = "{broken:".into();
        assert!(document.encode(&values).is_err());
    }

    #[test]
    fn schema_fields_are_nested_and_edited_without_reencoding_neighbours() {
        let body = Serverbound::Interact(play::Interact {
            id: 9,
            hand: 1,
            location: [0.0; 3],
            secondary: true,
        })
        .encode();
        let document = Document::decode(State::Play, body.clone()).unwrap();
        let id = document
            .fields
            .iter()
            .position(|f| f.label.contains(" / id "))
            .unwrap();
        let mut values: Vec<_> = document.fields.iter().map(|f| f.original.clone()).collect();
        assert_eq!(document.encode(&values).unwrap(), body);
        values[id] = "10".into();
        let edited = document.encode(&values).unwrap();
        let mut r = Reader::new(&edited);
        let id = r.varint().unwrap();
        let Serverbound::Interact(decoded) = Serverbound::decode(id, r.rest()).unwrap() else {
            panic!("interact")
        };
        assert_eq!(decoded.id, 10);
        assert_eq!(decoded.hand, 1);
        values[0] = "zz".into();
        assert!(document.encode(&values).is_err());
    }
}
