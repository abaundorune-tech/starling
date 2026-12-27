//! Regression tests for the negotiation surface and the current per-release adapter tables
//! (T-0005): what every join depends on before any packet body is translated. The protocol
//! table's own invariants and the unknown-protocol refusal are the subjects of `adapter.rs`'s
//! tests; these cover the packet-id tables, the hand-stated serializer remaps, the server-list
//! names and the honest refusals, for every release the adapter knows, in every state and
//! direction.

use super::*;
// There are two `ids` modules: the adapter's own `crate::adapter::ids` (`Remap`, `Ids`), which the
// glob above brings in as `ids` like the rest of `adapter`, and the protocol's root
// `crate::ids` (packet-id constants), aliased here as `packet_ids`.
use crate::ids as packet_ids;

/// Every connection state the id tables cover.
const STATES: [State; 5] = [
    State::Handshake,
    State::Status,
    State::Login,
    State::Configuration,
    State::Play,
];

/// The join starts here: every release, the pinned one included, numbers the handshake's
/// intention packet `0` and reads `0` back to it, and the intent's body crosses untouched.
/// A table edit that lost the handshake row would end every join before the version is known.
#[test]
fn the_handshake_intent_reaches_every_release_and_back() {
    let intent = packet_ids::handshake::serverbound::INTENTION;
    for v in ServerVersion::ALL {
        assert_eq!(v.serverbound_id(State::Handshake, intent), Some(0), "{v:?}");
        assert_eq!(
            v.serverbound_id_up(State::Handshake, 0),
            Some(intent),
            "{v:?}"
        );
        let mut body = Vec::new();
        write_varint(&mut body, intent);
        body.extend_from_slice(&[9, 26, 3]);
        assert_eq!(
            v.serverbound_body(State::Handshake, &body).unwrap(),
            Some(body),
            "{v:?}"
        );
    }
}

/// The id tables are bijections between an older release's wire ids and the pinned ones: no
/// two packets share a mapped id, and every mapping reads back through the inverse lookup in
/// both directions. The tables are generated, so a regeneration that drifted would otherwise
/// misnumber a packet silently, and the inverse would answer with the wrong one.
#[test]
fn the_id_tables_are_mutual_inverses_in_every_state() {
    for v in ServerVersion::ALL {
        if v == ServerVersion::Current {
            continue; // no tables: ids pass through
        }
        for state in STATES {
            for wire in 0..256i32 {
                if let Some(pinned) = v.clientbound_id(state, wire) {
                    assert_eq!(
                        v.clientbound_id_down(state, pinned),
                        Some(wire),
                        "{v:?} {state:?} clientbound {wire}"
                    );
                }
                if let Some(pinned) = v.serverbound_id_up(state, wire) {
                    assert_eq!(
                        v.serverbound_id(state, pinned),
                        Some(wire),
                        "{v:?} {state:?} serverbound {wire}"
                    );
                }
            }
            for pinned in 0..256i32 {
                if let Some(wire) = v.clientbound_id_down(state, pinned) {
                    assert_eq!(
                        v.clientbound_id(state, wire),
                        Some(pinned),
                        "{v:?} {state:?} clientbound down {pinned}"
                    );
                }
                if let Some(wire) = v.serverbound_id(state, pinned) {
                    assert_eq!(
                        v.serverbound_id_up(state, wire),
                        Some(pinned),
                        "{v:?} {state:?} serverbound up {pinned}"
                    );
                }
            }
        }
    }
}

/// The entity-data-serializer remaps are stated by hand in `ids()` (the runs, unlike the
/// generated packet tables), so their shape is checked instead of assumed: runs sorted and
/// not overlapping, inside `u16`, as many entries covered up as down, and each side reading
/// back through the other. A wrong run would renumber an entity's fields silently.
#[test]
fn the_entity_serializer_remaps_are_well_formed_inverses() {
    for v in ServerVersion::ALL {
        let Some(table) = v.ids() else {
            assert_eq!(v, ServerVersion::Current, "{v:?} has no remap");
            continue;
        };
        let remap = table.entity_data_serializer;
        match remap {
            ids::Remap::Same => {
                for id in 0..64i32 {
                    assert_eq!(remap.up(id), Some(id), "{v:?} up {id}");
                    assert_eq!(remap.down(id), Some(id), "{v:?} down {id}");
                }
            }
            ids::Remap::Runs { up, down } => {
                for (name, runs) in [("up", up), ("down", down)] {
                    for window in runs.windows(2) {
                        let (from, _, length) = window[0];
                        let (next, _, _) = window[1];
                        assert!(
                            u32::from(from) + u32::from(length) <= u32::from(next),
                            "{v:?} {name}: runs overlap at {from}"
                        );
                    }
                    for &(from, to, length) in runs {
                        assert!(
                            u32::from(from) + u32::from(length) <= u16::MAX as u32 + 1,
                            "{v:?} {name}: run {from}..+{length} passes u16"
                        );
                        assert!(
                            u32::from(to) + u32::from(length) <= u16::MAX as u32 + 1,
                            "{v:?} {name}: run ..{to}+{length} passes u16"
                        );
                    }
                }
                let up_entries: u32 = up.iter().map(|&(_, _, l)| u32::from(l)).sum();
                let down_entries: u32 = down.iter().map(|&(_, _, l)| u32::from(l)).sum();
                assert_eq!(
                    up_entries, down_entries,
                    "{v:?}: the serializer runs cover different entry counts up and down"
                );
                for id in 0..4096i32 {
                    if let Some(pinned) = remap.up(id) {
                        assert_eq!(remap.down(pinned), Some(id), "{v:?} up {id} -> {pinned}");
                    }
                    if let Some(older) = remap.down(id) {
                        assert_eq!(remap.up(older), Some(id), "{v:?} down {id} -> {older}");
                    }
                }
            }
        }
    }
}

/// The release name a server list shows: every version has one, no two share it, and the
/// pinned version's is this game's. A duplicate or an empty name would show one release as
/// another instead of saying so.
#[test]
fn every_release_has_its_own_server_list_name() {
    for v in ServerVersion::ALL {
        assert!(!v.name().is_empty(), "{v:?} has no name");
    }
    for (i, a) in ServerVersion::ALL.iter().enumerate() {
        for b in &ServerVersion::ALL[i + 1..] {
            assert_ne!(a.name(), b.name(), "{a:?} and {b:?} share a name");
        }
    }
    assert_eq!(ServerVersion::Current.name(), crate::GAME_VERSION);
}

/// An id no table answers is refused, not guessed: negative and beyond-the-table ids map to
/// `None` in every state and direction, so a packet the other side does not know is dropped
/// instead of sent under a wrong number. The pinned version passes ids through unchanged.
#[test]
fn an_id_no_table_answers_is_refused() {
    for v in ServerVersion::ALL {
        if v == ServerVersion::Current {
            continue;
        }
        for state in STATES {
            for id in [-1, 256, i32::MAX, i32::MIN] {
                assert_eq!(v.clientbound_id(state, id), None, "{v:?} {state:?} clientbound {id}");
                assert_eq!(
                    v.clientbound_id_down(state, id),
                    None,
                    "{v:?} {state:?} clientbound down {id}"
                );
                assert_eq!(v.serverbound_id(state, id), None, "{v:?} {state:?} serverbound {id}");
                assert_eq!(
                    v.serverbound_id_up(state, id),
                    None,
                    "{v:?} {state:?} serverbound up {id}"
                );
            }
        }
    }
}

/// The 763 experimental fixture has no wire Configuration phase. This tests packet
/// id table absence only; the candidate's registry remaps are deliberately not asserted
/// to equal 764, since the wire block-state and sound-event registries differ.
#[test]
fn a_763_fixture_adapter_has_empty_configuration() {
    let v = ServerVersion::V1_20_1;
    assert_eq!(v.protocol(), 763);
    assert_eq!(v.name(), "1.20.1");
    // 763 has no configuration phase: no id in either direction maps in that state.
    for id in 0..256i32 {
        assert_eq!(v.clientbound_id(State::Configuration, id), None, "763 cb config {id}");
        assert_eq!(v.serverbound_id(State::Configuration, id), None, "763 sb config {id}");
    }
}

/// The pinned version is no adapter at all: every id passes through in every state and
/// direction, and there is no registry remap to consult.
#[test]
fn the_pinned_version_passes_every_id_through() {
    assert!(ServerVersion::Current.ids().is_none());
    for state in STATES {
        for id in [0, 1, 44, 255, i32::MAX] {
            assert_eq!(
                ServerVersion::Current.clientbound_id(state, id),
                Some(id),
                "{state:?} clientbound {id}"
            );
            assert_eq!(
                ServerVersion::Current.clientbound_id_down(state, id),
                Some(id),
                "{state:?} clientbound down {id}"
            );
            assert_eq!(
                ServerVersion::Current.serverbound_id(state, id),
                Some(id),
                "{state:?} serverbound {id}"
            );
            assert_eq!(
                ServerVersion::Current.serverbound_id_up(state, id),
                Some(id),
                "{state:?} serverbound up {id}"
            );
        }
    }
}
