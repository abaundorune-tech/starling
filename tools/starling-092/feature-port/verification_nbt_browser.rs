//! A lossless NBT cursor for traced packet fields and custom-click drafts. Paths use child
//! indices so even compound keys containing unpaired UTF-16 remain navigable.
use super::{
    verification_nbt::{self as tree, Node, Step},
    verification_nbt_fields::{self, Field},
    verification_packet::PacketDocument,
    verification_trace::NbtDocument,
};
use sunrise_core::nbt::{self, Tag};
use sunrise_protocol::State;

enum Source {
    Click(PacketDocument),
    Traced(NbtDocument),
}
pub struct Browser {
    source: Source,
}
impl Browser {
    pub fn decode(state: State, body: Vec<u8>) -> Option<Self> {
        Self::decode_index(state, body, 0)
    }
    pub fn decode_index(state: State, body: Vec<u8>, index: usize) -> Option<Self> {
        let doc = PacketDocument::decode(state, body.clone()).ok()?;
        if doc.custom_click().is_some() {
            return (index == 0).then_some(Self {
                source: Source::Click(doc),
            });
        }
        Some(Self {
            source: Source::Traced(NbtDocument::decode(state, body, index)?),
        })
    }
    pub fn id(&self) -> Option<&str> {
        match &self.source {
            Source::Click(doc) => Some(&doc.custom_click().expect("click").id),
            Source::Traced(_) => None,
        }
    }
    pub fn nbt_selection(&self) -> Option<(usize, usize, &str)> {
        match &self.source {
            Source::Click(_) => None,
            Source::Traced(doc) => Some((doc.index, doc.count, &doc.label)),
        }
    }
    pub fn root(&self) -> Option<&Tag> {
        match &self.source {
            Source::Click(doc) => doc.custom_click_payload(),
            Source::Traced(doc) => Some(doc.root()),
        }
    }
    fn root_mut(&mut self) -> Option<&mut Tag> {
        match &mut self.source {
            Source::Click(doc) => doc.custom_click_mut().and_then(|c| c.payload.as_mut()),
            Source::Traced(doc) => Some(doc.root_mut()),
        }
    }
    pub fn path(&self, indexes: &[usize]) -> Result<Vec<Step>, String> {
        if indexes.len() > 512 {
            return Err("NBT path is too deep".into());
        }
        let root = self.root().ok_or("No NBT payload")?;
        let mut path = Vec::with_capacity(indexes.len());
        for index in indexes {
            let Node::Tag(tag) = tree::get(root, &path).ok_or("Invalid path")? else {
                return Err("Not a container".into());
            };
            path.push(tree::child_step(tag, *index).ok_or("Invalid child index")?);
        }
        Ok(path)
    }
    pub fn child_count(&self, path: &[Step]) -> usize {
        match self.root().and_then(|r| tree::get(r, path)) {
            Some(Node::Tag(tag)) => tree::child_count(tag),
            _ => 0,
        }
    }
    pub fn is_container(&self, path: &[Step]) -> bool {
        matches!(
            self.root().and_then(|r| tree::get(r, path)),
            Some(Node::Tag(
                Tag::Compound(_)
                    | Tag::List(_)
                    | Tag::ByteArray(_)
                    | Tag::IntArray(_)
                    | Tag::LongArray(_)
            ))
        )
    }
    pub fn summary(&self, path: &[Step]) -> String {
        match self.root().and_then(|r| tree::get(r, path)) {
            Some(Node::Tag(t)) => {
                format!("тип {} · дочерних узлов {}", t.id(), tree::child_count(t))
            }
            Some(Node::ByteArrayElement(_)) => "байт массива".into(),
            Some(Node::IntArrayElement(_)) => "int массива".into(),
            Some(Node::LongArrayElement(_)) => "long массива".into(),
            None => "нет NBT".into(),
        }
    }
    pub fn children(&self, path: &[Step], start: usize, limit: usize) -> Vec<String> {
        let Some(Node::Tag(tag)) = self.root().and_then(|r| tree::get(r, path)) else {
            return Vec::new();
        };
        let end = start.saturating_add(limit).min(tree::child_count(tag));
        (start.min(end)..end)
            .filter_map(|i| {
                let step = tree::child_step(tag, i)?;
                let name = match &step {
                    Step::Key(key) => key.to_string_lossy(),
                    Step::Index(n) => format!("[{n}]"),
                };
                let mut child = path.to_vec();
                child.push(step);
                Some(format!("{i}: {name} ({})", self.summary(&child)))
            })
            .collect()
    }
    /// A scalar's text representation, retaining its real path and original
    /// bits. Unchanged text is always a no-op in `apply`.
    pub fn scalar(&self, path: &[Step]) -> Option<Field> {
        let original = match self.root().and_then(|r| tree::get(r, path))? {
            Node::Tag(Tag::Byte(v)) => v.to_string(),
            Node::Tag(Tag::Short(v)) => v.to_string(),
            Node::Tag(Tag::Int(v)) => v.to_string(),
            Node::Tag(Tag::Long(v)) => v.to_string(),
            Node::Tag(Tag::Float(v)) => f32::from_bits(*v).to_string(),
            Node::Tag(Tag::Double(v)) => f64::from_bits(*v).to_string(),
            Node::Tag(Tag::String(v)) => v.to_string_lossy(),
            Node::ByteArrayElement(v) => (v as i8).to_string(),
            Node::IntArrayElement(v) => v.to_string(),
            Node::LongArrayElement(v) => v.to_string(),
            _ => return None,
        };
        Some(Field {
            path: path.to_vec(),
            label: "NBT".into(),
            original,
        })
    }
    pub fn update_scalar(&mut self, field: &Field, value: &str) -> Result<(), String> {
        if field.original == value {
            return Ok(());
        }
        let root = self.root_mut().ok_or("No NBT payload")?;
        verification_nbt_fields::apply(root, field, value).map_err(str::to_owned)
    }
    pub fn update_id(&mut self, id: &str) {
        if self.id().is_some_and(|old| old != id) {
            if let Source::Click(doc) = &mut self.source {
                doc.custom_click_mut().expect("click").id = id.to_owned();
            }
        }
    }
    fn snbt(text: &str) -> Result<Tag, String> {
        let (tag, used) = nbt::parse_snbt(text).map_err(|e| format!("NBT: {e}"))?;
        if !text[used..].trim().is_empty() || matches!(tag, Tag::End) {
            return Err("Invalid NBT or trailing text".into());
        }
        Ok(tag)
    }
    pub fn insert(&mut self, path: &[Step], key: &str, text: &str) -> Result<(), String> {
        let value = Self::snbt(text)?;
        if self.root().is_none() {
            if !path.is_empty() {
                return Err("Invalid path".into());
            }
            match &mut self.source {
                Source::Click(doc) => doc.custom_click_mut().expect("click").payload = Some(value),
                Source::Traced(_) => return Err("Cannot add a missing NBT root here".into()),
            }
            return Ok(());
        }
        let root = self.root_mut().ok_or("No NBT payload")?;
        let parent = tree::get(root, path).ok_or("Invalid path")?;
        let step = match parent {
            Node::Tag(Tag::Compound(_)) => Step::Key(key.into()),
            Node::Tag(Tag::List(_) | Tag::ByteArray(_) | Tag::IntArray(_) | Tag::LongArray(_)) => {
                Step::Index(key.parse().map_err(|_| "Expected insertion index")?)
            }
            _ => return Err("Not a container".into()),
        };
        tree::insert_child(root, path, step, value).map_err(|e| format!("Cannot insert: {e:?}"))
    }
    pub fn delete(&mut self, path: &[Step]) -> Result<(), String> {
        if path.is_empty() {
            return match &mut self.source {
                Source::Click(doc) => {
                    doc.custom_click_mut().expect("click").payload = None;
                    Ok(())
                }
                Source::Traced(_) => Err("Cannot remove a required NBT root".into()),
            };
        }
        let root = self.root_mut().ok_or("No NBT payload")?;
        tree::remove_child(root, &path[..path.len() - 1], path.last().unwrap())
            .map_err(|e| format!("Cannot delete: {e:?}"))?;
        Ok(())
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        match &self.source {
            Source::Click(doc) => doc.encode().map_err(|e| e.to_string()),
            Source::Traced(doc) => doc.encode(),
        }
    }
}
