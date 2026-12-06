//! Byte-exact, schema-derived packet field inspection. Codecs record their
//! ranges while decoding, so a field edit does not re-encode unrelated fields.
use horizon_protocol::{State, buf::{FieldSpan, FieldTrace, Reader}};
use horizon_core::nbt::{self, Tag};

const MAX_FIELDS: usize = 256;
const MAX_FIELD_TEXT: usize = 4096;
const MAX_TOTAL_TEXT: usize = 64 * 1024;

#[derive(Clone, Debug)]
pub struct Field {
    pub label: String,
    pub original: String,
    start: usize,
    end: usize,
    nbt: bool,
}
pub struct Document {
    state: State,
    body: Vec<u8>,
    pub fields: Vec<Field>,
}
fn trace(state: State, id: i32, payload: &[u8]) -> horizon_protocol::Result<FieldTrace> {
    use horizon_protocol::packets::{handshake, login, configuration, play};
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
        if index != 0 { s.push(' '); }
        write!(s, "{byte:02x}").expect("String write");
    }
    s
}
fn unhex(s: &str) -> Result<Vec<u8>, String> {
    s.split_whitespace().map(|s| {
        if s.len() != 2 || !s.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err("Expected two hex digits per byte".to_owned());
        }
        u8::from_str_radix(s, 16).map_err(|_| "Invalid byte".to_owned())
    }).collect()
}
fn label(spans: &[FieldSpan], index: usize) -> String {
    let mut names = Vec::new();
    let mut cursor = Some(index);
    while let Some(i) = cursor {
        let field = &spans[i];
        names.push(field.name);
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
        if trace.truncated || trace.fields.is_empty() { return None; }
        let mut has_children = vec![false; trace.fields.len()];
        for span in &trace.fields { if let Some(parent) = span.parent { has_children[parent] = true; } }
        let mut fields = Vec::new();
        let mut total = 0usize;
        for (index, span) in trace.fields.iter().enumerate() {
            if has_children[index] || span.end == span.start { continue; }
            if fields.len() == MAX_FIELDS { return None; }
            let start = offset.checked_add(span.start)?;
            let end = offset.checked_add(span.end)?;
            let raw = body.get(start..end)?;
            let mut is_nbt = false;
            let original = if span.codec == "network_nbt" {
                let parsed = nbt::read_network(raw, nbt::Limits::network()).ok();
                match parsed {
                    Some((tag, used)) if used == raw.len() => {
                        let text = crate::snbt::to_snbt(&tag);
                        let exact = nbt::parse_snbt(&text).is_ok_and(|(back, used)| used == text.len() && back == tag);
                        if exact { is_nbt = true; text } else { hex(raw) }
                    }
                    _ => hex(raw),
                }
            } else { hex(raw) };
            if original.chars().count() > MAX_FIELD_TEXT { return None; }
            total = total.checked_add(original.len())?;
            if total > MAX_TOTAL_TEXT { return None; }
            fields.push(Field { label: label(&trace.fields, index), original, start, end, nbt: is_nbt });
        }
        if fields.is_empty() { return None; }
        Some(Self { state, body, fields })
    }

    /// Apply only changed leaves, in reverse byte order, and re-decode the
    /// whole packet. Length-prefixed ancestors may reject variable-size edits.
    pub fn encode(&self, values: &[String]) -> Result<Vec<u8>, String> {
        if values.len() != self.fields.len() { return Err("Missing field".into()); }
        let mut body = self.body.clone();
        for (field, value) in self.fields.iter().zip(values).rev() {
            if *value == field.original { continue; }
            let replacement = if field.nbt {
                let (tag, used) = nbt::parse_snbt(value).map_err(|e| format!("NBT: {e}"))?;
                if !value[used..].trim().is_empty() || matches!(tag, Tag::End) {
                    return Err("Invalid NBT or trailing text".into());
                }
                nbt::write_network(&tag, nbt::Limits::network()).map_err(|e| format!("NBT: {e}"))?
            } else { unhex(value)? };
            body.splice(field.start..field.end, replacement);
        }
        let mut r = Reader::new(&body);
        let id = r.varint().map_err(|e| e.to_string())?;
        trace(self.state, id, r.rest()).map_err(|e| format!("Invalid edited packet: {e}"))?;
        Ok(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_protocol::packets::play::{self, Serverbound};
    #[test]
    fn schema_trace_exposes_and_edits_nbt_inside_a_serverbound_packet() {
        let body = Serverbound::TestInstanceBlockStatus(play::TestInstanceBlockStatus {
            status: Tag::compound([("old", Tag::Int(1))]), size: Some([2, 3, 4]),
        }).encode();
        let document = Document::decode(State::Play, body.clone()).unwrap();
        let nbt_index = document.fields.iter().position(|f| f.nbt).unwrap();
        let mut values: Vec<_> = document.fields.iter().map(|f| f.original.clone()).collect();
        values[nbt_index] = "{new:2,extra:[1,2,3]}".into();
        let bytes = document.encode(&values).unwrap();
        let mut r = Reader::new(&bytes);
        let id = r.varint().unwrap();
        let Serverbound::TestInstanceBlockStatus(decoded) = Serverbound::decode(id, r.rest()).unwrap() else { panic!("status") };
        assert_eq!(decoded.status.get("new"), Some(&Tag::Int(2)));
        assert_eq!(decoded.size, Some([2, 3, 4]));
        values[nbt_index] = "{broken:".into();
        assert!(document.encode(&values).is_err());
    }

    #[test]
    fn schema_fields_are_nested_and_edited_without_reencoding_neighbours() {
        let body = Serverbound::Interact(play::Interact { id: 9, hand: 1, location: [0.0; 3], secondary: true }).encode();
        let document = Document::decode(State::Play, body.clone()).unwrap();
        let id = document.fields.iter().position(|f| f.label.contains(" / id ")).unwrap();
        let mut values: Vec<_> = document.fields.iter().map(|f| f.original.clone()).collect();
        assert_eq!(document.encode(&values).unwrap(), body);
        values[id] = "0a".into();
        let edited = document.encode(&values).unwrap();
        let mut r = Reader::new(&edited);
        let id = r.varint().unwrap();
        let Serverbound::Interact(decoded) = Serverbound::decode(id, r.rest()).unwrap() else { panic!("interact") };
        assert_eq!(decoded.id, 10);
        assert_eq!(decoded.hand, 1);
        values[0] = "zz".into();
        assert!(document.encode(&values).is_err());
    }
}
