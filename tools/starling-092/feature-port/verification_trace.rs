//! Byte-exact, schema-derived packet field inspection. Codecs record their
//! ranges while decoding, so a field edit does not re-encode unrelated fields.
use sunrise_core::nbt::{self, Tag};
use sunrise_protocol::{
    State,
    buf::{Codec, FieldSpan, FieldTrace, Reader},
};

use sunrise_core::vanilla_bytes::Writer;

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
fn trace(state: State, id: i32, payload: &[u8]) -> sunrise_protocol::Result<FieldTrace> {
    use sunrise_protocol::packets::{configuration, handshake, login, play};
    match state {
        State::Handshake => handshake::Serverbound::trace_fields(id, payload),
        State::Login => login::Serverbound::trace_fields(id, payload),
        State::Configuration => configuration::Serverbound::trace_fields(id, payload),
        State::Play => play::Serverbound::trace_fields(id, payload),
        _ => Err(sunrise_protocol::Error::new("unsupported state")),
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
            let p = sunrise_protocol::buf::Pos::read(&mut r).ok()?;
            (Kind::Pos, format!("{}, {}, {}", p[0], p[1], p[2]))
        }
        "ChunkPos" => {
            let p = sunrise_protocol::buf::ChunkPos::read(&mut r).ok()?;
            (Kind::ChunkPos, format!("{}, {}", p[0], p[1]))
        }
        "SectionPos" => {
            let p = sunrise_protocol::buf::SectionPos::read(&mut r).ok()?;
            (Kind::SectionPos, format!("{}, {}, {}", p[0], p[1], p[2]))
        }
        "OptVarInt" => {
            let v = sunrise_protocol::buf::OptVarInt::read(&mut r).ok()?;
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
                    if sunrise_protocol::buf::unpack_block_pos(
                        sunrise_protocol::buf::pack_block_pos(v),
                    ) != v
                    {
                        return Err("Block position out of range".into());
                    }
                    sunrise_protocol::buf::Pos::write(&v, &mut w);
                }
                Kind::ChunkPos if parts.len() == 2 => {
                    sunrise_protocol::buf::ChunkPos::write(&[parts[0], parts[1]], &mut w)
                }
                Kind::SectionPos if parts.len() == 3 => {
                    let v = [parts[0], parts[1], parts[2]];
                    sunrise_protocol::buf::SectionPos::write(&v, &mut w);
                    if sunrise_protocol::buf::SectionPos::read(&mut Reader::new(&w.data))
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
            sunrise_protocol::buf::OptVarInt::write(&v, &mut w);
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
