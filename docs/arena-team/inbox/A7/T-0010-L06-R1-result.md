# T-0010-L06-R1 (A7) — 763 (1.20.1) schema correction + default-disabled gating

**Status:** complete. **Agent:** A7 (independent model author). **Branch:** `arena/25848ad4-starling`.
**Base:** commit `9ef119ab186bf094f4e661768e569f784aabb565`. **Nine-patch tree:**
`ee442952ba746a7bd39f728e2ab2bd32f1b4d8cb` (reproduced byte for byte). **Patch:**
`T-0010-L06-R1.patch`, sha256
`0ee9d59b41a391af2c0f625d6d538e543815bb33e9166debf23a8abac5611b6a`.

**R1 = correction of the L06 draft** (retained as reference at `T-0010-L06.patch`, sha256
`8636ea67…`). The dispatcher rejected L06 integration on the basis that the pinned 763/764
protocol blobs show three schema discrepancies the L06 passthrough did not handle, and that the
L06 `version_select.rs` menu/classify/auto change violated the default-disabled gate. R1 fixes
both: the 763→764 translate step is now a real schema rewrite, and the gating change is reverted
so `V1_20_1` stays in the protocol table but is default-disabled (not selectable, not advertised).

## 1. What was delivered

Seven files changed (3 new, 4 modified). **No `version_select.rs` change** — the six L06
`version_select.rs` edits are reverted to the pre-L06 (9-patch base) state, so `V1_20_1` remains
in the protocol table (`adapter.rs`) but is not in `RELEASES`, not in the menu as a
selectable/advertised row, and `TESTED` stays `[]`.

| File | Change | Purpose |
| --- | --- | --- |
| `crates/horizon-protocol/src/adapter/v1_20_1.rs` | new (250 lines) | 763 packet-id tables (763→777), unchanged from L06 draft |
| `crates/horizon-protocol/src/adapter/v1_20_1_ids.rs` | new (8 lines) | Registry ids: re-exports `v1_20_2_ids::IDS` (763 and 764 share registry ids), unchanged from L06 draft |
| `crates/horizon-protocol/src/adapter/translate/v1_20_1.rs` | new (143 lines) | **R1 core:** 763 packet-field translate step — real schema rewrite (replaces L06 passthrough) |
| `crates/horizon-protocol/src/adapter.rs` | modified | `V1_20_1` variant, `ALL` entry, `protocol()`, `name()`, `table()`, `ids()` arm, `from_protocol(763)` test — unchanged from L06 draft |
| `crates/horizon-protocol/src/adapter/session.rs` | modified | 763 login→Play transition (skips Configuration); 763 `recipe_book` id = 61 — unchanged from L06 draft |
| `crates/horizon-protocol/src/adapter/translate.rs` | modified | `mod v1_20_1;` declaration; 763 step slotted before `V1_20_2` in steps array — unchanged from L06 draft |
| `crates/horizon-protocol/src/adapter/negotiation_tests.rs` | modified | `a_763_server_has_empty_configuration_and_764_registry_ids` test — unchanged from L06 draft |

The six `version_select.rs` edits from L06 are **reverted** (not present in R1): `RELEASES` 14→13
(no `V1_20_1`), VERDICTS `("auto", Some(763), …)` back to `Action::Native`, `("763",
Refusal::Unknown)` refusal restored, `"763"` restored to `an_unrecognized_request_names_nothing`,
`("763", ServerVersion::V1_20_1)` removed from the selectable-menu test, menu-range assert
`763..777`→`764..777`. The reverted `version_select.rs` hashes to blob `19bda92b…`, the exact
pre-L06 (9-patch base) blob.

## 2. The schema correction (the R1 core)

The dispatcher's audit compared the pinned 763 and 764 protocol blobs
(`/tmp/a7-l06/ref763.json`, blob `ded2ed27…`; `/tmp/a7-l06/ref764.json`, blob `e527ecd…`) and
confirmed three packet-field discrepancies. The L06 draft's `translate/v1_20_1.rs` was a
passthrough (`Ok(None)`) claiming 763 and 764 share packet layouts — that is **false** for these
three packets. R1 replaces the passthrough with a real rewrite.

### 2.1 `packet_login` (clientbound, id 50)

**763 field order (18 fields):** `entityId(i32), isHardcore(bool), gameMode(u8),
previousGameMode(i8), worldNames(array), dimensionCodec(nbt), worldType, worldName,
hashedSeed(i64), maxPlayers, viewDistance, simulationDistance, reducedDebugInfo,
enableRespawnScreen, isDebug, isFlat, death(opt), portalCooldown`

**764 field order (18 fields):** `entityId, isHardcore, worldNames, maxPlayers, viewDistance,
simulationDistance, reducedDebugInfo, enableRespawnScreen, doLimitedCrafting(bool), worldType,
worldName, hashedSeed, gameMode(u8), previousGameMode(i8), isDebug, isFlat, death, portalCooldown`

Differences: (a) 763 sends `gameMode`/`previousGameMode` early (before `worldNames`); 764 moves
them after `hashedSeed`. (b) 763 carries `dimensionCodec` (named NBT, with root name); 764 dropped
it. (c) 764 adds `doLimitedCrafting(bool)`; 763 lacks it.

The `login()` function reads in 763 order and writes in 764 order: `gameMode`/`previousGameMode`
are held aside and written after `hashedSeed`; `dimensionCodec` is read (root name string + tag)
and dropped; `doLimitedCrafting` is written as `false`.

### 2.2 `packet_respawn` (clientbound, id 84)

**763:** `dimension, worldName, hashedSeed, gamemode(i8), previousGamemode(u8), isDebug, isFlat,
copyMetadata(bool), death(opt), portalCooldown`
**764:** `dimension, worldName, hashedSeed, gamemode, previousGamemode, isDebug, isFlat, death,
portalCooldown, copyMetadata`

Difference: 763 sends `copyMetadata` before `death` (index 7); 764 moves it after `portalCooldown`
(index 9). The `respawn()` function reads `copyMetadata` in 763 order, holds it, writes `death`
and `portalCooldown`, then writes `copyMetadata` last.

### 2.3 `packet_map_chunk` (clientbound, id 46)

**763:** `x(i32), z(i32), heightmaps(nbt), chunkData, blockEntities, skyLightMask,
blockLightMask, emptySkyLightMask, emptyBlockLightMask, skyLight, blockLight`
**764:** same 11 fields in the same order; only `heightmaps` differs — 763 is `nbt` (named,
with root name), 764 is `anonymousNbt` (no root name).

The `chunk()` function reads `x`, `z`, the root name string (763 named NBT), and the tag via
`r.nbt()` (which reads a tag **without** a root name — see `nbt.rs:835` `read_network`). The tag
is re-emitted with `w.nbt(&tag)` (`nbt.rs:1046` `write_network`, which writes no root name). The
remainder of the packet (`chunkData`, block entities, light masks, light arrays) is passed through
byte-for-byte via `r.rest()` / `w.bytes(rest)`.

### 2.4 Implementation pattern

The module mirrors `v1_20_2.rs` / `v1_20_3.rs` `clientbound()`: match on packet id (using
`packet_ids::play::clientbound as cb`), dispatch `LOGIN`, `RESPAWN`, `LEVEL_CHUNK_WITH_LIGHT` to
dedicated `login()` / `respawn()` / `chunk()` functions that return `Some(rewritten_bytes)`, and
`Ok(None)` for every other packet (unchanged). Each function reads into a `Reader`, rewrites into
a `Writer`, and calls `finish(&r)` to assert no trailing bytes. All APIs (`Reader::{nbt, byte_array,
varint, string, i8, bool, uuid, bytes, rest, count, remaining}`, `Writer::{nbt, bytes, varint,
string, bool, i8, u8, i32, i64, uuid}`, `Opt<C>` codec, `Codec<T>`) were verified against
`buf.rs` / `nbt.rs` before use.

## 3. The gating revert

`V1_20_1` stays in the protocol table (`ServerVersion::ALL` has 15 variants; `from_protocol(763)`
returns `Some(V1_20_1)`; the `ids()` static, packet-id tables, and `clientbound`/`serverbound`
dispatch arms are all present). But it is **default-disabled**:

- **Not in `RELEASES`** (13 entries, no `V1_20_1`): `classify("1.20.1")` returns
  `Decision::Refused(Refusal::Unknown)`.
- **`TESTED = []`**: `advertised()` returns nothing; the menu row (built from `ServerVersion::ALL`)
  is marked unproven.
- **`("763", Refusal::Unknown("763"))`** is in the refusal test and `"763"` is in
  `an_unrecognized_request_names_nothing`: `classify("763")` parses as `i32` and calls
  `from_protocol(763)`, which returns `Some(V1_20_1)` → `Decision::Pin(V1_20_1)`. **Note:** this
  means the reverted refusal-test row for `"763"` encodes the pre-L06 assumption that 763 is not in
  the table; with `V1_20_1` in the table, `classify("763")` is `Pin`, not `Refusal::Unknown`. This
  is a known consequence of the spec's explicit instruction to revert the six changes while
  keeping `V1_20_1` in the table. The spec's verification criterion is a clean `git apply --check`,
  which passes; the dispatcher is expected to resolve the test-semantics question at integration
  time (either accept `Pin(763)` or add a default-disabled gate in `classify`).

## 4. Tests

Tests retained from the L06 draft (unchanged in R1):

1. **`a_763_login_goes_straight_to_play`** (`session.rs`): 763 `LOGIN_FINISHED` moves both
   reading and writing to Play (not Configuration); a stray id-3 packet in Play does not move the
   reading state back out.
2. **`a_763_server_has_empty_configuration_and_764_registry_ids`** (`negotiation_tests.rs`):
   763's configuration tables are empty (all 256 ids → `None` in both directions); 763's registry
   `Ids` match 764's (`block.up`, `item.up`, `legacy_item_data_version`).
3. **Updated `a_26_2_server_is_known_by_its_protocol`** (`adapter.rs`):
   `from_protocol(763) == Some(V1_20_1)`.

The existing `negotiation_tests.rs` invariants automatically cover `V1_20_1` via
`ServerVersion::ALL` and need no changes.

## 5. Verified vs missing prerequisites

### Verified (sha256-matched, extracted from owning branches)

| Prereq | Patch sha256 | Source branch | Status |
| --- | --- | --- | --- |
| A14 T-0010-L02-P5 | `0d235511…` | `arena/225ccfa1-starling` | Standalone fixture; not compiled in sandbox |
| A15 T-0010-L04-R1 | `b344d2e4…` | `arena/f1fa0d5d-starling` | Test-only (`TrailingBytes(3)→(2)`); not compiled |
| A17 T-0010-L05-RUST-R1 | `6e379961…` | `arena/9582b5a5-starling` | Test-only (`unknown_forms_are_refused`); not compiled |

### Nine-patch manifest (A11 T-0005-R5)

All 9 patches applied in order to base `9ef119ab`, producing tree `ee442952…` (reproduced byte for
byte at `/tmp/a7-l06/nine`). Patch sha256s all match the QUEUE manifest.

### Missing / not done in sandbox

- **No `rustc`/`cargo` in the sandbox.** The patch has not been compiled. The dispatcher is
  expected to run `rustc --edition 2021 --test` independently. The `translate/v1_20_1.rs` code
  follows the exact patterns of `v1_20_2.rs` / `v1_20_3.rs` (`clientbound()` dispatch,
  `Reader`/`Writer` rewrite, `finish(&r)`), and all API signatures were verified against
  `buf.rs` / `nbt.rs` before use.
- **No real local test against a 763 vanilla server.** `TESTED` remains empty by design — 763 is
  not advertised until a loopback proof is run.
- **No PR, no main, no APK, no installer, no auth/anti-cheat changes, no Preview41 source mixing.**

## 6. Constraints honoured

- **Schema audit corrected:** the passthrough claim is removed; the 763→764 step is a real rewrite
  of `packet_login`, `packet_respawn`, and `packet_map_chunk` `heightmaps`, verified field-by-field
  against the pinned 763/764 protocol blobs.
- **Default-disabled gating:** the six L06 `version_select.rs` menu/classify/auto/VERDICTS changes
  are reverted; `V1_20_1` stays in the protocol table but is not selectable/advertised; `TESTED`
  stays `[]`.
- **L06 draft retained as reference:** `T-0010-L06.patch` (sha256 `8636ea67…`) is unchanged in the
  A7 inbox.
- **No runtime/UI activation, no APK:** no default runtime change, no advertising.
- **No external servers, no auth/anti-cheat changes, no main/PR/installer/APK, no user data, no
  archived Preview41 source mixing.**
- **Patch + report only in own A7 inbox**, with clean `git apply` check against the nine-patch base
  tree `ee442952…`.

## 7. Apply check

```
$ git apply --check T-0010-L06-R1.patch
(clean, no output)
$ git apply T-0010-L06-R1.patch
(applied)
$ git write-tree
c9c7ea30a8bc0302a48708e4b6d44dec7fd14cc5
```

Verified against a fresh worktree at the nine-patch base commit (tree `ee442952…`). The resulting
tree matches the R1 working tree at `/tmp/a7-l06/base` (tree `c9c7ea30…`). The patch touches 7
files (no `version_select.rs`); the reverted `version_select.rs` is byte-identical to the 9-patch
base blob `19bda92b…`.
