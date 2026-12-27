//! Data for a future Java 26.4 (protocol 778) adapter, ported verbatim from the public
//! archive `tools/starling-092/preview-java-264/10-java-26-4.patch` at the T-0005 base
//! `9ef119ab186bf094f4e661768e569f784aabb565` (patch sha256 `da1399187a3e107d022b75c3d40cdbb9
//! 00d76797d0348c30ed5f4968b5a70779`, checked against the archive's own `patches.sha256`). The
//! runs were generated there from Mojang's data-generator reports of the two releases by the
//! archive's `tools/generate_26_4_block_states.py` and `tools/generate_26_4_registry_ids.py`
//! ("Generated ... Do not edit" headers kept); only `pub(super)` became `pub(crate)` and the
//! block tables gained their `BLOCK_` prefix, because one flat module holds them all.
//!
//! Nothing here is wired into negotiation: no `ServerVersion` variant, no entry in
//! [`ServerVersion::ALL`], so `from_protocol(778)` still refuses and the login path is untouched
//! (`the_26_4_data_is_not_wired_into_negotiation` keeps that honest). The packet-id tables a full
//! adapter would need are not in the archive (they live in an external crate there), so this
//! carries only the data the archive does, checked for internal consistency and against
//! Horizon's own pinned tables by [`super::v26_4_data_tests`]. This is data, not a working
//! adapter: no claim is made beyond what these tests state.

// --- protocol ---------------------------------------------------------------
/// The protocol number 26.4's handshake states (the archive's `v26_4_connection.rs`).
pub const PROTOCOL: i32 = 778;
// --- block states -----------------------------------------------------------
pub(crate) const SOURCE_STATES: usize = 37840;
pub(crate) const TARGET_STATES: usize = 35723;
pub(crate) const BLOCK_TO_26_3: &[(u16, u16, u16)] = &[
    (0, 0, 8599),
    (9010, 8599, 34),
    (9048, 8635, 6127),
    (15587, 14762, 2064),
    (17655, 16826, 9934),
    (27601, 26760, 3758),
    (32594, 30518, 621),
    (33216, 31139, 2427),
    (35683, 33566, 2157),
];
pub(crate) const BLOCK_TO_26_4: &[(u16, u16, u16)] = &[
    (0, 0, 8599),
    (8599, 9010, 34),
    (8635, 9048, 6127),
    (14762, 15587, 2064),
    (16826, 17655, 9934),
    (26760, 27601, 3758),
    (30518, 32594, 621),
    (31139, 33216, 2427),
    (33566, 35683, 2157),
];
#[cfg(test)]
pub(crate) const MOVED: (i32, i32) = (9010, 8599);
#[cfg(test)]
pub(crate) const UNMAPPED: i32 = 8599;

// --- registries -------------------------------------------------------------
pub(crate) const ITEM: &[(u16, u16, u16)] = &[
    (0, 0, 12),
    (24, 12, 401),
    (429, 413, 94),
    (524, 507, 91),
    (620, 598, 189),
    (810, 787, 346),
    (1157, 1133, 193),
    (1351, 1326, 142),
    (1494, 1468, 103),
    (1599, 1571, 87),
];
pub(crate) const BLOCK_ENTITY: &[(u16, u16, u16)] = &[(0, 0, 49)];
pub(crate) const ENTITY: &[(u16, u16, u16)] = &[(0, 0, 57), (58, 57, 12), (71, 69, 92)];
pub(crate) const COMPONENT: &[(u16, u16, u16)] = &[(0, 0, 45), (46, 45, 77)];
pub(crate) const FALLING_BLOCK: i32 = 52;
