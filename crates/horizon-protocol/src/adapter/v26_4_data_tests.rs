//! Checks on the ported 26.4 data (T-0005-R2): the archive's generated runs must be well formed
//! and mutually inverse, agree with Horizon's own pinned tables where the two meet, and stay out
//! of the negotiation. Data-mapping tests only, against the constants in [`super::v26_4_data`]:
//! no claim that a 26.4 adapter works, and nothing here is reachable on the wire.

use super::v26_4_data as data;
use super::*;

/// An independent reimplementation of the runs lookup (a linear scan, unlike the adapter's
/// partition point), so the inverse checks do not lean on the code they cross-check.
fn lookup(runs: &[(u16, u16, u16)], id: i32) -> Option<i32> {
    for &(from, to, length) in runs {
        if id >= i32::from(from) && id < i32::from(from) + i32::from(length) {
            return Some(i32::from(to) + (id - i32::from(from)));
        }
    }
    None
}

/// Runs sorted by `from`, not overlapping, inside `u16`, targets inside `u16` and increasing.
fn assert_well_formed(runs: &[(u16, u16, u16)]) {
    for window in runs.windows(2) {
        let (from, to, length) = window[0];
        let (next_from, next_to, _) = window[1];
        assert!(
            u32::from(from) + u32::from(length) <= u32::from(next_from),
            "runs overlap: {from}..+{length} then {next_from}"
        );
        assert!(
            u32::from(to) < u32::from(next_to),
            "targets not increasing: {to} then {next_to}"
        );
    }
    for &(from, to, length) in runs {
        assert!(
            u32::from(from) + u32::from(length) <= u16::MAX as u32 + 1,
            "run {from}..+{length} passes u16"
        );
        assert!(
            u32::from(to) + u32::from(length) <= u16::MAX as u32 + 1,
            "run ..{to}+{length} passes u16"
        );
    }
}

/// Every id the up runs cover reads back through the down runs, and the other way round.
fn assert_mutual_inverses(up: &[(u16, u16, u16)], down: &[(u16, u16, u16)]) {
    for &(from, _, length) in up {
        for id in i32::from(from)..i32::from(from) + i32::from(length) {
            let mapped = lookup(up, id).expect("a covered id maps");
            assert_eq!(
                lookup(down, mapped),
                Some(id),
                "up {id} -> {mapped} does not read back"
            );
        }
    }
    for &(from, _, length) in down {
        for id in i32::from(from)..i32::from(from) + i32::from(length) {
            let mapped = lookup(down, id).expect("a covered id maps");
            assert_eq!(
                lookup(up, mapped),
                Some(id),
                "down {id} -> {mapped} does not read back"
            );
        }
    }
}

/// The block-state runs: the archive's strict name-and-properties map between 26.4's
/// `SOURCE_STATES` states and the pinned 26.3's `TARGET_STATES`, ported exactly, its two
/// directions exact inverses of each other, and reading correctly through Horizon's own
/// `Remap` machinery.
#[test]
fn the_26_4_block_state_runs_are_well_formed_mutual_inverses() {
    assert_well_formed(data::BLOCK_TO_26_3);
    assert_well_formed(data::BLOCK_TO_26_4);
    assert_mutual_inverses(data::BLOCK_TO_26_3, data::BLOCK_TO_26_4);

    let derived_down: Vec<(u16, u16, u16)> = data::BLOCK_TO_26_3
        .iter()
        .map(|&(from, to, length)| (to, from, length))
        .collect();
    assert_eq!(
        derived_down.as_slice(),
        data::BLOCK_TO_26_4,
        "the archive's two block tables are not exact inverses"
    );

    // The runs end exactly at the stated release sizes and cover the same states both ways;
    // 26.4 has states the pinned release lacks, and the pinned release has states 26.4 lacks.
    let up_len: u32 = data::BLOCK_TO_26_3.iter().map(|&(_, _, l)| u32::from(l)).sum();
    let down_len: u32 = data::BLOCK_TO_26_4.iter().map(|&(_, _, l)| u32::from(l)).sum();
    assert_eq!(up_len, down_len, "the two directions cover different state counts");
    let last_up = data::BLOCK_TO_26_3.last().unwrap();
    let last_down = data::BLOCK_TO_26_4.last().unwrap();
    assert_eq!(
        u32::from(last_up.0) + u32::from(last_up.2),
        data::SOURCE_STATES as u32,
        "the up runs do not end at the 26.4 state count"
    );
    assert_eq!(
        u32::from(last_down.0) + u32::from(last_down.2),
        data::TARGET_STATES as u32,
        "the down runs do not end at the pinned state count"
    );
    assert!(data::SOURCE_STATES > data::TARGET_STATES);
    assert!(up_len < data::TARGET_STATES as u32, "26.4 would keep every pinned state");
    assert!(
        (0..data::TARGET_STATES as i32).any(|id| lookup(data::BLOCK_TO_26_4, id).is_none()),
        "the pinned release would have no state 26.4 lacks"
    );

    // Horizon's own machinery reads the ported runs the same way the independent scan does.
    let remap = ids::Remap::Runs {
        up: data::BLOCK_TO_26_3,
        down: data::BLOCK_TO_26_4,
    };
    for id in 0..data::SOURCE_STATES as i32 {
        assert_eq!(remap.up(id), lookup(data::BLOCK_TO_26_3, id), "up {id}");
    }

    // The archive's own test markers hold: the first moved state and the first state with
    // no pinned counterpart are where the runs say they are.
    let first_moved = data::BLOCK_TO_26_3
        .iter()
        .find(|&&(from, to, _)| from != to)
        .map(|&(from, to, _)| (i32::from(from), i32::from(to)));
    assert_eq!(first_moved, Some(data::MOVED));
    let first_unmapped = (0..data::SOURCE_STATES as i32)
        .find(|id| remap.up(*id).is_none())
        .expect("26.4 has states the pinned release lacks");
    assert_eq!(first_unmapped, data::UNMAPPED);
}

/// The four registries the archive generated from the reports: items, block entities, entity
/// types and data components. The archive states one direction, so the other is derived here
/// and must be its exact inverse. The entity map carries the pinned release's falling block
/// across unchanged.
#[test]
fn the_26_4_registry_runs_are_well_formed_mutual_inverses() {
    for (name, up) in [
        ("ITEM", data::ITEM),
        ("BLOCK_ENTITY", data::BLOCK_ENTITY),
        ("ENTITY", data::ENTITY),
        ("COMPONENT", data::COMPONENT),
    ] {
        assert!(!up.is_empty(), "{name}: no runs");
        assert_well_formed(up);
        let down: Vec<(u16, u16, u16)> = up
            .iter()
            .map(|&(from, to, length)| (to, from, length))
            .collect();
        assert_well_formed(&down);
        assert_mutual_inverses(up, &down);
    }

    // The 26.4 falling block is the pinned release's falling block, by the archive's entity
    // runs and by the pinned table Horizon generates for itself.
    assert_eq!(lookup(data::ENTITY, data::FALLING_BLOCK), Some(super::pinned_ids::entity_type::FALLING_BLOCK));
    assert_eq!(
        lookup(data::ENTITY, super::pinned_ids::entity_type::FALLING_BLOCK),
        Some(data::FALLING_BLOCK)
    );
}

/// Where the archive's numbers meet Horizon's own generated tables they agree: the pinned
/// block-state count is the same 35723 the 26.2 and 1.21.11 tables state, and the falling
/// block is the same entry. A disagreement would mean the archive was cut against another
/// pinned release and must not be ported as is.
#[test]
fn the_26_4_data_agrees_with_horizons_pinned_tables() {
    assert_eq!(
        data::TARGET_STATES as u32,
        super::v26_2_ids::PINNED_STATES,
        "the archive's pinned state count disagrees with the 26.2 table"
    );
    assert_eq!(
        data::TARGET_STATES as u32,
        super::v1_21_11_ids::PINNED_STATES,
        "the archive's pinned state count disagrees with the 1.21.11 table"
    );
    assert_eq!(data::FALLING_BLOCK, super::pinned_ids::entity_type::FALLING_BLOCK);
}

/// The data is not wired into negotiation: 778 is refused like any unknown protocol, no
/// release names itself 26.4, and the pinned version is still 26.3. A future adapter turns
/// these checks into its own regression tests by changing them, deliberately.
#[test]
fn the_26_4_data_is_not_wired_into_negotiation() {
    assert_eq!(ServerVersion::from_protocol(data::PROTOCOL), None);
    assert!(!ServerVersion::ALL.iter().any(|v| v.name() == "26.4"));
    assert_ne!(crate::GAME_VERSION, "26.4");
    assert!(data::PROTOCOL > crate::PROTOCOL_VERSION);
}
