//! Connection-local registry names used by the pre-component NBT item format.
use super::{ServerVersion, ids, v1_20_1_ids as candidate, v1_20_2_ids as before, v1_20_3_ids as old};
use crate::{Error, Result, packets::configuration, registry};
use horizon_core::nbt::Tag;
use std::sync::Arc;

pub(super) fn registries(version: ServerVersion) -> ids::LegacyRegistries {
    let Some(ids) = version.ids() else {
        return Default::default();
    };
    if !version.at_most(ServerVersion::V1_20_3) {
        return Default::default();
    }
    let mut out = ids::LegacyRegistries::new();
    let tables: &[(&str, &[&str])] = if version == ServerVersion::V1_20_1 {
        // Only independently checked fixed name data belongs in the candidate.
        // The synchronized registries are supplied by the actual legacy codec.
        &[("minecraft:sound_event", candidate::SOUND_EVENT_NAMES)]
    } else if version.at_most(ServerVersion::V1_20_2) {
        &[
            ("minecraft:item", before::OLD_ITEM_NAMES),
            ("minecraft:block", before::BLOCK_NAMES),
            ("minecraft:entity_type", before::ENTITY_TYPE_NAMES),
            (
                "minecraft:block_entity_type",
                before::BLOCK_ENTITY_TYPE_NAMES,
            ),
            ("minecraft:attribute", before::ATTRIBUTE_NAMES),
            ("minecraft:sound_event", before::SOUND_EVENT_NAMES),
            ("minecraft:mob_effect", before::MOB_EFFECT_NAMES),
            ("minecraft:potion", before::POTION_NAMES),
            ("minecraft:enchantment", before::ENCHANTMENT_NAMES),
            ("minecraft:painting_variant", before::PAINTING_VARIANT_NAMES),
            ("minecraft:banner_pattern", before::BANNER_PATTERN_NAMES),
            ("minecraft:instrument", before::INSTRUMENT_NAMES),
        ]
    } else {
        &[
            ("minecraft:item", old::OLD_ITEM_NAMES),
            ("minecraft:block", old::BLOCK_NAMES),
            ("minecraft:entity_type", old::ENTITY_TYPE_NAMES),
            ("minecraft:block_entity_type", old::BLOCK_ENTITY_TYPE_NAMES),
            ("minecraft:attribute", old::ATTRIBUTE_NAMES),
            ("minecraft:sound_event", old::SOUND_EVENT_NAMES),
            ("minecraft:mob_effect", old::MOB_EFFECT_NAMES),
            ("minecraft:potion", old::POTION_NAMES),
            ("minecraft:enchantment", old::ENCHANTMENT_NAMES),
            ("minecraft:painting_variant", old::PAINTING_VARIANT_NAMES),
            ("minecraft:banner_pattern", old::BANNER_PATTERN_NAMES),
            ("minecraft:instrument", old::INSTRUMENT_NAMES),
        ]
    };
    let aliases = if version == ServerVersion::V1_20_1 {
        &[] as &[(&str, &str, &str)]
    } else if version.at_most(ServerVersion::V1_20_2) {
        before::NAME_ALIASES
    } else {
        old::NAME_ALIASES
    };
    for &(registry, names) in tables {
        let remap = ids.by_registry(registry);
        let mut table = registry::Ids::default();
        for (raw, name) in names.iter().enumerate() {
            let pinned = if registry == "minecraft:potion" {
                // 1.20.5 removed EMPTY: all 42 surviving potions moved down one slot.
                (raw > 0).then_some(raw as i32 - 1)
            } else {
                remap.up(raw as i32)
            };
            let Some(pinned) = pinned.and_then(|id| usize::try_from(id).ok()) else {
                continue;
            };
            table
                .names
                .resize(table.names.len().max(pinned + 1), String::new());
            table.names[pinned] = (*name).into();
            table.ids.insert((*name).into(), pinned as i32);
        }
        for &(kind, before, current) in aliases {
            if kind == registry
                && let Some(id) = table.id(before)
            {
                table.ids.insert(current.into(), id);
            }
        }
        out.insert(registry.into(), table);
    }
    out
}

/// A 765 RegistryAccess codec writes all synchronized registries in one compound, with explicit ids.
/// Split that compound into current per-registry packets while retaining each registry's order.
pub(super) fn split_registry_data(tag: &Tag) -> Result<Vec<configuration::RegistryData>> {
    let Tag::Compound(registries) = tag else {
        return Err(Error::new("invalid legacy registry compound"));
    };
    let mut out = Vec::new();
    for (key, value) in registries {
        let registry = key.to_string_lossy();
        let Some(Tag::List(entries)) = value.get("value") else {
            return Err(Error::new("missing legacy registry entries"));
        };
        if entries.len() > 65536 {
            return Err(Error::new("legacy registry is too large"));
        }
        let mut ordered = vec![None; entries.len()];
        for entry in entries {
            let Some(Tag::String(name)) = entry.get("name") else {
                return Err(Error::new("missing legacy registry name"));
            };
            let Some(Tag::Int(id)) = entry.get("id") else {
                return Err(Error::new("missing legacy registry id"));
            };
            let id = usize::try_from(*id).map_err(|_| Error::new("negative legacy registry id"))?;
            let slot = ordered
                .get_mut(id)
                .ok_or_else(|| Error::new("legacy registry id out of range"))?;
            if slot.is_some() {
                return Err(Error::new("duplicate legacy registry id"));
            }
            *slot = Some(configuration::RegistryEntry {
                id: name.to_string_lossy(),
                data: entry.get("element").cloned(),
            });
        }
        let entries = ordered
            .into_iter()
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| Error::new("non-contiguous legacy registry ids"))?;
        out.push(configuration::RegistryData { registry, entries });
    }
    Ok(out)
}

/// 763 Play Login carries the old RegistryAccess compound. Keep server-provided
/// numeric order and entries, never substitute 764 built-in registry tables.
/// Does not mutate session or enable the protocol; prepare before committing state.
pub(super) fn prepare_v763_registries(
    codec: &Tag,
    dimension_type: &str,
) -> Result<(Vec<configuration::RegistryData>, i32)> {
    use std::collections::BTreeSet;

    // Canonical namespaced identifiers from vanilla registries. Reject malformed
    // UTF-16 instead of letting the old split helper perform a lossy conversion.
    fn valid_id(s: &str) -> bool {
        let Some((n, p)) = s.split_once(':') else { return false };
        let common = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit() || b"_.-".contains(&c);
        !n.is_empty() && n != ".." && !p.is_empty()
            && n.bytes().all(common) && p.bytes().all(|c| common(c) || c == b'/')
    }
    let Tag::Compound(registries) = codec else {
        return Err(Error::new("invalid 763 registry codec"));
    };
    if registries.is_empty() || registries.len() > 512 || !valid_id(dimension_type) {
        return Err(Error::new("invalid 763 registry set or dimension type"));
    }
    for (key, value) in registries {
        let key = key.to_string().map_err(|_| Error::new("invalid 763 registry name UTF-16"))?;
        // A 763 codec synchronizes dynamic registries only. Its data cannot
        // override the independently locked fixed sound registry (especially
        // the transactional name snapshot that bypasses legacy::remember).
        if key == "minecraft:sound_event" {
            return Err(Error::new("fixed sound registry in 763 dynamic codec"));
        }
        let Some(Tag::String(kind)) = value.get("type") else {
            return Err(Error::new("missing 763 registry type"));
        };
        let kind = kind.to_string().map_err(|_| Error::new("invalid 763 registry type UTF-16"))?;
        if !valid_id(&key) || kind != key {
            return Err(Error::new("mismatched or invalid 763 registry type"));
        }
        let Some(Tag::List(entries)) = value.get("value") else {
            return Err(Error::new("missing 763 registry entries"));
        };
        // Same per-registry bound as split_registry_data. The named NBT reader
        // must independently apply Limits::network() to the whole codec.
        if entries.len() > 65536 {
            return Err(Error::new("763 registry is too large"));
        }
        let mut names = BTreeSet::new();
        for entry in entries {
            let Some(Tag::String(name)) = entry.get("name") else {
                return Err(Error::new("missing 763 registry entry name"));
            };
            let name = name.to_string().map_err(|_| Error::new("invalid 763 entry name UTF-16"))?;
            if !valid_id(&name) || !names.insert(name) {
                return Err(Error::new("invalid or duplicate 763 registry entry name"));
            }
            let Some(element @ Tag::Compound(_)) = entry.get("element") else {
                return Err(Error::new("missing 763 registry entry compound"));
            };
            if key == "minecraft:dimension_type" {
                let int = |name| match element.get(name) {
                    Some(Tag::Int(v)) => Some(*v),
                    _ => None,
                };
                let (Some(min_y), Some(height), Some(logical)) =
                    (int("min_y"), int("height"), int("logical_height")) else {
                    return Err(Error::new("missing 763 dimension shape"));
                };
                if !registry::DimensionType::valid_shape(min_y, height)
                    || !(0..=height).contains(&logical)
                    || !matches!(element.get("has_skylight"), Some(Tag::Byte(0 | 1)))
                    || !matches!(element.get("has_ceiling"), Some(Tag::Byte(0 | 1)))
                {
                    return Err(Error::new("unsupported 763 dimension shape or light flags"));
                }
            }
        }
    }

    // Existing 765 split checks negative, huge, duplicate and sparse explicit IDs.
    let packets = split_registry_data(codec)?;
    let dimension = packets.iter()
        .find(|p| p.registry == "minecraft:dimension_type")
        .and_then(|p| p.entries.iter().position(|e| e.id == dimension_type))
        .ok_or_else(|| Error::new("unknown 763 dimension type"))?;
    if !packets.iter().any(|p| p.registry == "minecraft:worldgen/biome" && !p.entries.is_empty()) {
        return Err(Error::new("missing 763 biome registry"));
    }
    Ok((packets, dimension as i32))
}

/// A 763 codec root is named (u16 modified-UTF name length), not anonymous.
/// Only consume the root, never the following Login fields.
pub(super) fn read_v763_named_compound(
    payload: &[u8], r: &mut crate::buf::Reader<'_>
) -> Result<Tag> {
    let source = &payload[r.position()..];
    if source.first() != Some(&10) {
        return Err(Error::new("expected 763 compound root"));
    }
    let (root, used) = horizon_core::nbt::read_named(source, horizon_core::nbt::Limits::network())
        .map_err(|e| Error::new(format!("763 NBT: {e}")))?;
    r.bytes(used)?;
    Ok(root.tag)
}

/// Extract only data needed to prepare connection-local registry state. The
/// full play Login decoder still checks every remaining field before commit.
pub(super) fn prepare_v763_login(
    payload: &[u8],
) -> Result<(Vec<configuration::RegistryData>, i32)> {
    let mut r = crate::buf::Reader::new(payload);
    r.i32()?;
    r.bool()?;
    r.u8()?;
    r.i8()?;
    for _ in 0..r.count(r.remaining())? {
        r.string(32767)?;
    }
    let codec = read_v763_named_compound(payload, &mut r)?;
    let dimension = r.string(32767)?;
    prepare_v763_registries(&codec, &dimension)
}

pub(super) fn remember(session: &super::Session, packet: &configuration::RegistryData) {
    // Sound events are a fixed registry. A 763 codec/fixture must not replace
    // this candidate's fixed name table with unrelated dynamic numbering.
    if session.version == ServerVersion::V1_20_1 && packet.registry == "minecraft:sound_event" {
        return;
    }
    let mut tables = session.legacy_registries.lock().unwrap();
    Arc::make_mut(&mut tables).insert(
        packet.registry.clone(),
        registry::Ids::from_names(packet.entries.iter().map(|e| e.id.clone()).collect()),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, id: i32) -> Tag {
        Tag::compound([
            ("name", Tag::String(name.into())),
            ("id", Tag::Int(id)),
            (
                "element",
                Tag::compound([("synthetic", Tag::Int(id.saturating_add(10)))]),
            ),
        ])
    }

    #[test]
    fn whole_registry_sync_uses_explicit_ids_and_connection_local_names() {
        let tag = Tag::compound([(
            "minecraft:trim_material",
            Tag::compound([
                ("type", Tag::String("minecraft:trim_material".into())),
                (
                    "value",
                    Tag::List(vec![entry("minecraft:gold", 1), entry("minecraft:iron", 0)]),
                ),
            ]),
        )]);
        let packets = split_registry_data(&tag).unwrap();
        assert_eq!(packets.len(), 1);
        assert_eq!(packets[0].entries[0].id, "minecraft:iron");
        assert_eq!(
            packets[0].entries[1]
                .data
                .as_ref()
                .unwrap()
                .get("synthetic"),
            Some(&Tag::Int(11))
        );
        let session = super::super::Session::new(ServerVersion::V1_20_3);
        remember(&session, &packets[0]);
        let _names = ids::legacy_registries(session.legacy_registries.lock().unwrap().clone());
        assert_eq!(
            ids::legacy_registry_id("minecraft:trim_material", "minecraft:gold"),
            Some(1)
        );
        assert_eq!(
            ids::legacy_registry_name("minecraft:trim_material", 0).as_deref(),
            Some("minecraft:iron")
        );
        assert_eq!(
            ids::legacy_registry_id("minecraft:item", "minecraft:turtle_scute"),
            ids::legacy_registry_id("minecraft:item", "minecraft:scute")
        );
        assert_eq!(
            ids::legacy_registry_id("minecraft:potion", "minecraft:water"),
            Some(0)
        );
    }

    #[test]
    fn d5_registry_sound_names_follow_763_not_764() {
        let v = ServerVersion::V1_20_1;
        let known = registries(v);
        assert_eq!(known.len(), 1);
        let sound = &known["minecraft:sound_event"];
        let remap = v.ids().unwrap().sound_event;
        for (raw, name) in candidate::SOUND_EVENT_NAMES.iter().enumerate() {
            let mapped = remap.up(raw as i32);
            assert_eq!(sound.id(name), mapped);
            if let Some(pinned) = mapped {
                assert_eq!(sound.name(pinned), Some(*name));
            }
        }
        assert_eq!(sound.id("minecraft:item.spyglass.use"), Some(1594));
        assert_eq!(sound.id("minecraft:block.sponge.break"), None);
        assert_eq!(sound.id("minecraft:item.goat_horn.play"), None);
        // Keep 764's own names, remaps and other legacy name tables.
        let prior = registries(ServerVersion::V1_20_2);
        assert_eq!(prior.len(), 12);
        assert_eq!(prior["minecraft:sound_event"].id("minecraft:block.sponge.break"), Some(1588));
        assert!(prior.contains_key("minecraft:item"));
    }

    #[test]
    fn d5_registry_dynamic_codec_does_not_replace_fixed_sound() {
        let session = super::super::Session::new(ServerVersion::V1_20_1);
        let packet = |registry: &str, name: &str| configuration::RegistryData {
            registry: registry.into(),
            entries: vec![configuration::RegistryEntry { id: name.into(), data: None }],
        };
        remember(&session, &packet("minecraft:sound_event", "minecraft:fixture_wrong_sound"));
        remember(&session, &packet("minecraft:dimension_type", "minecraft:fixture_dimension"));
        let tables = session.legacy_registries.lock().unwrap();
        assert_eq!(tables["minecraft:sound_event"].id("minecraft:item.spyglass.use"), Some(1594));
        assert_eq!(tables["minecraft:sound_event"].id("minecraft:fixture_wrong_sound"), None);
        assert_eq!(tables["minecraft:dimension_type"].id("minecraft:fixture_dimension"), Some(0));
        assert!(!tables.contains_key("minecraft:item"));
    }

    #[test]
    fn malformed_registry_ids_fail_instead_of_reordering_or_allocating_by_id() {
        for entries in [
            vec![entry("a", -1)],
            vec![entry("a", i32::MAX)],
            vec![entry("a", 0), entry("b", 0)],
        ] {
            let tag = Tag::compound([(
                "minecraft:trim_material",
                Tag::compound([("value", Tag::List(entries))]),
            )]);
            assert!(split_registry_data(&tag).is_err());
        }
    }

    fn v763_test_registry(name: &str, entries: Vec<Tag>) -> Tag {
        Tag::compound([
            ("type", Tag::String(name.into())),
            ("value", Tag::List(entries)),
        ])
    }

    fn v763_test_codec() -> Tag {
        fn dim(name: &str, id: i32) -> Tag {
            Tag::compound([
                ("name", Tag::String(name.into())),
                ("id", Tag::Int(id)),
                ("element", Tag::compound([
                    ("min_y", Tag::Int(-64)),
                    ("height", Tag::Int(384)),
                    ("logical_height", Tag::Int(384)),
                    ("has_skylight", Tag::Byte(1)),
                    ("has_ceiling", Tag::Byte(0)),
                ])),
            ])
        }
        Tag::compound([
            ("minecraft:dimension_type", v763_test_registry("minecraft:dimension_type",
                vec![dim("minecraft:overworld", 1), dim("minecraft:the_nether", 0)])),
            ("minecraft:worldgen/biome", v763_test_registry("minecraft:worldgen/biome",
                vec![entry("minecraft:plains", 1), entry("minecraft:forest", 0)])),
        ])
    }

    fn v763_test_login() -> Vec<u8> {
        use crate::buf::Writer;
        use horizon_core::nbt::{Limits, NamedTag, write_named};
        let codec = write_named(&NamedTag { name: "fixture".into(), tag: v763_test_codec() },
                                Limits::network()).unwrap();
        let mut w = Writer::new();
        w.i32(42);
        w.bool(false);
        w.u8(1);
        w.i8(-1);
        w.varint(1);
        w.string("minecraft:overworld");
        w.bytes(&codec);
        w.string("minecraft:overworld");
        w.string("minecraft:overworld");
        w.i64(123456);
        w.varint(10);
        w.varint(8);
        w.varint(6);
        w.bool(false);
        w.bool(true);
        w.bool(false);
        w.bool(false);
        w.bool(false); // no death position
        w.varint(37); // distinctive final field
        w.data
    }

    #[test]
    fn v763_named_compound_consumes_only_root() {
        use crate::buf::Reader;
        let payload = [0x7f, 10, 0, 1, b'n', 0, 0x55];
        let mut r = Reader::new(&payload);
        assert_eq!(r.u8().unwrap(), 0x7f);
        let tag = read_v763_named_compound(&payload, &mut r).unwrap();
        assert_eq!(tag, Tag::compound([] as [(&str, Tag);0]));
        assert_eq!(r.position(), 6);
        assert_eq!(r.u8().unwrap(), 0x55);
        let malformed = [10, 0, 1, b'n'];
        assert!(read_v763_named_compound(&malformed, &mut Reader::new(&malformed)).is_err());
    }

    #[test]
    fn v763_registry_preparation_preserves_numeric_order() {
        let (packets, dim) = prepare_v763_registries(&v763_test_codec(), "minecraft:overworld").unwrap();
        assert_eq!(dim, 1);
        let dims = packets.iter().find(|r| r.registry == "minecraft:dimension_type").unwrap();
        assert_eq!(dims.entries[0].id, "minecraft:the_nether");
        assert_eq!(dims.entries[1].id, "minecraft:overworld");
        let biomes = packets.iter().find(|r| r.registry == "minecraft:worldgen/biome").unwrap();
        assert_eq!(biomes.entries[0].id, "minecraft:forest");
        assert_eq!(biomes.entries[1].id, "minecraft:plains");
    }

    #[test]
    fn d5_registry_dynamic_codec_rejects_fixed_sound_claim_before_commit() {
        let Tag::Compound(mut entries) = v763_test_codec() else { unreachable!() };
        entries.insert("minecraft:sound_event".into(),
            v763_test_registry("minecraft:sound_event", vec![entry("minecraft:fixture_wrong_sound", 0)]));
        let codec = Tag::Compound(entries);
        let err = prepare_v763_registries(&codec, "minecraft:overworld").err().unwrap();
        assert_eq!(err.to_string(), "fixed sound registry in 763 dynamic codec");
        // Valid dimension/biome source is still accepted without the fixed claim.
        let (packets, dim) = prepare_v763_registries(&v763_test_codec(), "minecraft:overworld").unwrap();
        assert_eq!(packets.len(), 2);
        assert_eq!(dim, 1);
    }

    #[test]
    fn v763_fixture_login_commits_registry_once_after_full_decode() {
        use crate::{State, buf::{Codec, Reader}, packets::play};
        let session = super::super::Session::fixture_763();
        let handshake = crate::packets::handshake::Serverbound::Intention(
            crate::packets::handshake::Intention {
                protocol: crate::PROTOCOL_VERSION, host: "fixture.invalid".into(),
                port: 25565, intent: crate::packets::handshake::LOGIN,
            }).encode();
        assert!(session.serverbound(&handshake).unwrap().is_some());
        assert_eq!((session.reading(), session.writing()), (State::Login, State::Login));
        let mut finished = crate::buf::Writer::new();
        finished.uuid(1);
        finished.string("Fixture");
        finished.varint(0); // empty profile properties
        assert!(session.clientbound(crate::ids::login::clientbound::LOGIN_FINISHED,
                                    finished.data).unwrap().is_some());
        assert_eq!((session.reading(), session.writing()), (State::Play, State::Play));
        let full = v763_test_login();
        let mut truncated = full.clone();
        truncated.pop();
        assert!(session.clientbound(40, truncated).is_err());
        assert!(session.take_legacy_login_registries().is_err());
        let (id, body) = session.clientbound(40, full.clone()).unwrap().unwrap();
        assert_eq!(id, crate::ids::play::clientbound::LOGIN);
        let mut reader = Reader::new(&body);
        let native = play::Login::read(&mut reader).unwrap();
        assert_eq!(reader.remaining(), 0);
        assert_eq!(native.spawn.dimension_type, 1);
        assert_eq!(native.spawn.dimension, "minecraft:overworld");
        assert_eq!(native.spawn.seed, 123456);
        assert_eq!(native.spawn.portal_cooldown, 37);
        let snapshot = session.take_legacy_login_registries().unwrap();
        assert_eq!(snapshot.len(), 2);
        assert!(session.take_legacy_login_registries().is_err());
        assert!(session.clientbound(40, full).is_err());
    }
}
