//! Scalar field rows for the verification dialog's NBT tree editor.
//! Rows preserve native UTF-16 paths, and unchanged scalar values are left
//! untouched (including non-canonical NaNs and unpaired surrogates).
use super::verification_nbt::{self as tree, Node, Step};
use horizon_core::nbt::Tag;

#[derive(Clone, Debug)]
pub struct Field {
    pub path: Vec<Step>,
    pub label: String,
    pub original: String,
}

/// Produce browsable, ordered leaf paths. Refuse oversized trees instead of
/// silently omitting a field or truncating its value in the dialog.
pub fn fields(root: &Tag, limit: usize, max_text: usize) -> Result<Vec<Field>, &'static str> {
    let mut rows = Vec::new();
    let mut work = vec![(Vec::new(), String::from("NBT"))];
    while let Some((path, label)) = work.pop() {
        let node = tree::get(root, &path).ok_or("NBT path became invalid")?;
        let scalar = match node {
            Node::Tag(Tag::End) => None,
            Node::Tag(Tag::Byte(v)) => Some(v.to_string()),
            Node::Tag(Tag::Short(v)) => Some(v.to_string()),
            Node::Tag(Tag::Int(v)) => Some(v.to_string()),
            Node::Tag(Tag::Long(v)) => Some(v.to_string()),
            Node::Tag(Tag::Float(v)) => Some(f32::from_bits(*v).to_string()),
            Node::Tag(Tag::Double(v)) => Some(f64::from_bits(*v).to_string()),
            Node::Tag(Tag::String(v)) => Some(v.to_string_lossy()),
            Node::ByteArrayElement(v) => Some((v as i8).to_string()),
            Node::IntArrayElement(v) => Some(v.to_string()),
            Node::LongArrayElement(v) => Some(v.to_string()),
            Node::Tag(tag) => {
                let n = tree::child_count(tag);
                // Bound the work list as well as the result vector. A malicious
                // packet may contain a very large primitive array.
                if n > limit.saturating_sub(rows.len()).saturating_sub(work.len()) {
                    return Err("NBT has too many fields for this editor");
                }
                for index in (0..n).rev() {
                    let step = tree::child_step(tag, index).ok_or("NBT child missing")?;
                    let child_label = match &step {
                        Step::Key(key) => format!("{label}.{}", key.to_string_lossy()),
                        Step::Index(i) => format!("{label}[{i}]"),
                    };
                    let mut child = path.clone();
                    child.push(step);
                    work.push((child, child_label));
                }
                None
            }
        };
        if let Some(original) = scalar {
            if rows.len() >= limit {
                return Err("NBT has too many fields for this editor");
            }
            if original.chars().count() > max_text {
                return Err("An NBT value is too long for this editor");
            }
            rows.push(Field {
                path,
                label,
                original,
            });
        }
    }
    Ok(rows)
}

/// Apply one field's text atomically. The unchanged case is a no-op so merely
/// displaying a string or NaN never loses bits.
pub fn apply(root: &mut Tag, field: &Field, text: &str) -> Result<(), &'static str> {
    if text == field.original {
        return Ok(());
    }
    let parsed = match tree::get(root, &field.path).ok_or("NBT path became invalid")? {
        Node::Tag(Tag::Byte(_)) | Node::ByteArrayElement(_) => {
            Tag::Byte(text.parse().map_err(|_| "Expected a signed byte")?)
        }
        Node::Tag(Tag::Short(_)) => Tag::Short(text.parse().map_err(|_| "Expected a short")?),
        Node::Tag(Tag::Int(_)) | Node::IntArrayElement(_) => {
            Tag::Int(text.parse().map_err(|_| "Expected an integer")?)
        }
        Node::Tag(Tag::Long(_)) | Node::LongArrayElement(_) => {
            Tag::Long(text.parse().map_err(|_| "Expected a long")?)
        }
        Node::Tag(Tag::Float(_)) => Tag::Float(
            text.parse::<f32>()
                .map_err(|_| "Expected a float")?
                .to_bits(),
        ),
        Node::Tag(Tag::Double(_)) => Tag::Double(
            text.parse::<f64>()
                .map_err(|_| "Expected a double")?
                .to_bits(),
        ),
        Node::Tag(Tag::String(_)) => Tag::String(text.into()),
        _ => return Err("NBT field is not a scalar"),
    };
    tree::replace_scalar(root, &field.path, parsed).map_err(|_| "NBT field could not be updated")
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_core::nbt::JavaString;
    #[test]
    fn rows_and_edits_keep_untouched_values_exact() {
        let key = JavaString(vec![0xd800]);
        let mut root = Tag::compound([
            (key.clone(), Tag::String(JavaString(vec![0xdfff]))),
            ("nan".into(), Tag::Float(0x7fc00001)),
            ("bytes".into(), Tag::ByteArray(vec![255])),
        ]);
        let rows = fields(&root, 10, 100).unwrap();
        for row in &rows {
            apply(&mut root, row, &row.original).unwrap();
        }
        assert_eq!(
            tree::get(&root, &[Step::Key(key)]),
            Some(Node::Tag(&Tag::String(JavaString(vec![0xdfff]))))
        );
        assert_eq!(root.get("nan"), Some(&Tag::Float(0x7fc00001)));
        let byte = rows.iter().find(|r| r.label.ends_with("bytes[0]")).unwrap();
        apply(&mut root, byte, "-2").unwrap();
        assert_eq!(root.get("bytes"), Some(&Tag::ByteArray(vec![254])));
    }
    #[test]
    fn bounds_and_invalid_numbers_are_rejected() {
        let mut root = Tag::List(vec![Tag::Int(1), Tag::Int(2)]);
        assert!(fields(&root, 1, 20).is_err());
        let rows = fields(&root, 2, 20).unwrap();
        assert!(apply(&mut root, &rows[0], "not a number").is_err());
        assert_eq!(root, Tag::List(vec![Tag::Int(1), Tag::Int(2)]));
    }
}
