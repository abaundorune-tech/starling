//! Lossless navigation and scalar editing for NBT packet fields.
//!
//! Paths keep compound keys as Java UTF-16, including unpaired surrogates.
//! Values that were not edited are never converted to strings or re-created.
use horizon_core::nbt::{JavaString, Tag};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Key(JavaString),
    Index(usize),
}

/// A node in a tag tree, including individual elements of primitive arrays.
#[derive(Debug, PartialEq, Eq)]
pub enum Node<'a> {
    Tag(&'a Tag),
    ByteArrayElement(u8),
    IntArrayElement(i32),
    LongArrayElement(i64),
}

/// Fetch one child by visual index without flattening or copying the full tree.
/// Compound children are in the NBT map's stable key order.
pub fn child_step(tag: &Tag, index: usize) -> Option<Step> {
    match tag {
        Tag::Compound(map) => map.keys().nth(index).cloned().map(Step::Key),
        Tag::List(list) if index < list.len() => Some(Step::Index(index)),
        Tag::ByteArray(list) if index < list.len() => Some(Step::Index(index)),
        Tag::IntArray(list) if index < list.len() => Some(Step::Index(index)),
        Tag::LongArray(list) if index < list.len() => Some(Step::Index(index)),
        _ => None,
    }
}

pub fn child_count(tag: &Tag) -> usize {
    match tag {
        Tag::Compound(v) => v.len(),
        Tag::List(v) => v.len(),
        Tag::ByteArray(v) => v.len(),
        Tag::IntArray(v) => v.len(),
        Tag::LongArray(v) => v.len(),
        _ => 0,
    }
}

/// Resolve a path without lossy conversion or recursion.
pub fn get<'a>(root: &'a Tag, path: &[Step]) -> Option<Node<'a>> {
    let mut tag = root;
    for (position, step) in path.iter().enumerate() {
        match (tag, step) {
            (Tag::Compound(map), Step::Key(key)) => tag = map.get(key)?,
            (Tag::List(list), Step::Index(index)) => tag = list.get(*index)?,
            (Tag::ByteArray(list), Step::Index(index)) if position + 1 == path.len() => {
                return list.get(*index).copied().map(Node::ByteArrayElement);
            }
            (Tag::IntArray(list), Step::Index(index)) if position + 1 == path.len() => {
                return list.get(*index).copied().map(Node::IntArrayElement);
            }
            (Tag::LongArray(list), Step::Index(index)) if position + 1 == path.len() => {
                return list.get(*index).copied().map(Node::LongArrayElement);
            }
            _ => return None,
        }
    }
    Some(Node::Tag(tag))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditError {
    /// Path is invalid or ends inside a scalar.
    Missing,
    /// Replacement must preserve the tag/array element type.
    WrongType,
    /// A compound already contains this key.
    DuplicateKey,
}

fn tag_mut<'a>(root: &'a mut Tag, path: &[Step]) -> Result<&'a mut Tag, EditError> {
    let mut tag = root;
    for step in path {
        tag = match (tag, step) {
            (Tag::Compound(map), Step::Key(key)) => map.get_mut(key).ok_or(EditError::Missing)?,
            (Tag::List(list), Step::Index(index)) => {
                list.get_mut(*index).ok_or(EditError::Missing)?
            }
            _ => return Err(EditError::Missing),
        };
    }
    Ok(tag)
}

/// Insert an entry into a compound, list, or primitive array. Array elements
/// must have their corresponding scalar tag type; duplicate keys are refused.
pub fn insert_child(
    root: &mut Tag,
    parent: &[Step],
    step: Step,
    value: Tag,
) -> Result<(), EditError> {
    if matches!(value, Tag::End) {
        return Err(EditError::WrongType);
    }
    match (tag_mut(root, parent)?, step, value) {
        (Tag::Compound(map), Step::Key(key), value) => {
            if map.contains_key(&key) {
                return Err(EditError::DuplicateKey);
            }
            map.insert(key, value);
        }
        (Tag::List(list), Step::Index(index), value) if index <= list.len() => {
            list.insert(index, value)
        }
        (Tag::ByteArray(list), Step::Index(index), Tag::Byte(value)) if index <= list.len() => {
            list.insert(index, value as u8)
        }
        (Tag::IntArray(list), Step::Index(index), Tag::Int(value)) if index <= list.len() => {
            list.insert(index, value)
        }
        (Tag::LongArray(list), Step::Index(index), Tag::Long(value)) if index <= list.len() => {
            list.insert(index, value)
        }
        _ => return Err(EditError::WrongType),
    }
    Ok(())
}

/// Remove and return one child, retaining array element types as scalar tags.
pub fn remove_child(root: &mut Tag, parent: &[Step], step: &Step) -> Result<Tag, EditError> {
    match (tag_mut(root, parent)?, step) {
        (Tag::Compound(map), Step::Key(key)) => map.remove(key).ok_or(EditError::Missing),
        (Tag::List(list), Step::Index(index)) if *index < list.len() => Ok(list.remove(*index)),
        (Tag::ByteArray(list), Step::Index(index)) if *index < list.len() => {
            Ok(Tag::Byte(list.remove(*index) as i8))
        }
        (Tag::IntArray(list), Step::Index(index)) if *index < list.len() => {
            Ok(Tag::Int(list.remove(*index)))
        }
        (Tag::LongArray(list), Step::Index(index)) if *index < list.len() => {
            Ok(Tag::Long(list.remove(*index)))
        }
        _ => Err(EditError::Missing),
    }
}

/// Replace an existing scalar or array element, without changing its type.
/// Container tags are not replaced here, so accidental text edits cannot erase
/// an entire subtree. Compound/list structure can be edited separately.
pub fn replace_scalar(root: &mut Tag, path: &[Step], replacement: Tag) -> Result<(), EditError> {
    let mut tag = root;
    for (position, step) in path.iter().enumerate() {
        let last = position + 1 == path.len();
        match (tag, step) {
            (Tag::Compound(map), Step::Key(key)) => {
                tag = map.get_mut(key).ok_or(EditError::Missing)?
            }
            (Tag::List(list), Step::Index(index)) => {
                tag = list.get_mut(*index).ok_or(EditError::Missing)?
            }
            (Tag::ByteArray(list), Step::Index(index)) if last => {
                let target = list.get_mut(*index).ok_or(EditError::Missing)?;
                if let Tag::Byte(value) = replacement {
                    *target = value as u8;
                    return Ok(());
                }
                return Err(EditError::WrongType);
            }
            (Tag::IntArray(list), Step::Index(index)) if last => {
                let target = list.get_mut(*index).ok_or(EditError::Missing)?;
                if let Tag::Int(value) = replacement {
                    *target = value;
                    return Ok(());
                }
                return Err(EditError::WrongType);
            }
            (Tag::LongArray(list), Step::Index(index)) if last => {
                let target = list.get_mut(*index).ok_or(EditError::Missing)?;
                if let Tag::Long(value) = replacement {
                    *target = value;
                    return Ok(());
                }
                return Err(EditError::WrongType);
            }
            _ => return Err(EditError::Missing),
        }
    }
    if matches!(
        tag,
        Tag::End
            | Tag::List(_)
            | Tag::Compound(_)
            | Tag::ByteArray(_)
            | Tag::IntArray(_)
            | Tag::LongArray(_)
    ) || tag.id() != replacement.id()
    {
        return Err(EditError::WrongType);
    }
    *tag = replacement;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_paths_preserve_utf16_and_unedited_float_bits() {
        let odd = JavaString(vec![0xd800]);
        let mut root = Tag::compound([
            (
                odd.clone(),
                Tag::List(vec![
                    Tag::String(JavaString(vec![0xdfff])),
                    Tag::Float(0x7fc00001),
                ]),
            ),
            (JavaString::from("array"), Tag::ByteArray(vec![0, 255])),
        ]);
        let string_path = [Step::Key(odd.clone()), Step::Index(0)];
        let float_path = [Step::Key(odd), Step::Index(1)];
        let array_path = [Step::Key("array".into()), Step::Index(1)];
        assert_eq!(
            get(&root, &string_path),
            Some(Node::Tag(&Tag::String(JavaString(vec![0xdfff]))))
        );
        assert_eq!(get(&root, &array_path), Some(Node::ByteArrayElement(255)));
        assert_eq!(
            replace_scalar(&mut root, &array_path, Tag::Byte(-2)),
            Ok(())
        );
        assert_eq!(get(&root, &array_path), Some(Node::ByteArrayElement(254)));
        assert_eq!(
            replace_scalar(&mut root, &string_path, Tag::Int(1)),
            Err(EditError::WrongType)
        );
        assert_eq!(
            get(&root, &float_path),
            Some(Node::Tag(&Tag::Float(0x7fc00001)))
        );
    }
    #[test]
    fn insert_and_remove_preserve_structure_and_types() {
        let mut root = Tag::compound([
            ("items", Tag::List(vec![Tag::Int(3)])),
            ("bytes", Tag::ByteArray(vec![255])),
        ]);
        let items = [Step::Key("items".into())];
        let bytes = [Step::Key("bytes".into())];
        assert_eq!(
            insert_child(&mut root, &items, Step::Index(1), Tag::String("new".into())),
            Ok(())
        );
        assert_eq!(
            remove_child(&mut root, &items, &Step::Index(0)),
            Ok(Tag::Int(3))
        );
        assert_eq!(
            insert_child(&mut root, &bytes, Step::Index(0), Tag::Byte(-2)),
            Ok(())
        );
        assert_eq!(
            remove_child(&mut root, &bytes, &Step::Index(1)),
            Ok(Tag::Byte(-1))
        );
        assert_eq!(
            insert_child(&mut root, &[], Step::Key("items".into()), Tag::Int(2)),
            Err(EditError::DuplicateKey)
        );
        assert_eq!(
            insert_child(&mut root, &bytes, Step::Index(0), Tag::Int(2)),
            Err(EditError::WrongType)
        );
        assert_eq!(
            get(&root, &[Step::Key("bytes".into()), Step::Index(0)]),
            Some(Node::ByteArrayElement(254))
        );
    }

    #[test]
    fn invalid_paths_and_replacements_do_not_change_tree() {
        let mut root = Tag::List(vec![Tag::Int(3), Tag::LongArray(vec![7])]);
        let before = root.clone();
        assert_eq!(
            replace_scalar(&mut root, &[Step::Index(0), Step::Index(0)], Tag::Int(9)),
            Err(EditError::Missing)
        );
        assert_eq!(
            replace_scalar(&mut root, &[Step::Index(1), Step::Index(0)], Tag::Int(9)),
            Err(EditError::WrongType)
        );
        assert_eq!(
            replace_scalar(&mut root, &[], Tag::Int(9)),
            Err(EditError::WrongType)
        );
        assert_eq!(root, before);
        assert_eq!(child_count(&root), 2);
        assert_eq!(child_step(&root, 1), Some(Step::Index(1)));
        assert_eq!(
            get(&root, &[Step::Index(1), Step::Index(0)]),
            Some(Node::LongArrayElement(7))
        );
    }
}
