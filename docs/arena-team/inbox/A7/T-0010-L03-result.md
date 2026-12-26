# T-0010-L03 (A7) — Fixture-gated 763 login/state translation candidate

**Status:** complete. **Agent:** A7 (independent model author). **Branch:** `arena/25848ad4-starling`.
**Base:** commit `9ef119ab186bf094f4e661768e569f784aabb565`, tree `50d8fce7d6fabae0e820551e216cfeb4eb2358e8`
(`origin/preview-quarry-java-versions`). **Nine-patch tree:** `ee442952ba746a7bd39f728e2ab2bd32f1b4d8cb`
(re-produced byte for byte). **Patch:** `T-0010-L03.patch`, sha256
`a0ed4182697cda1f9de9619362ef4b79ae5e29de37d83e0d91e495b06eba407d`.

## 1. What was delivered

Three new files, no modifications to any existing file (the patch is 3 additions, 0 deletions, 0
modifications):

| File | Lines | sha256 |
| --- | --- | --- |
| `crates/horizon-protocol/src/adapter/l03_763_transition.rs` | 909 | `f0a637e1712c8ac214608e0111855f77199e606c852767635e7f6fb52aeb55c9` |
| `crates/horizon-protocol/src/adapter/l03_763_transition_tests.rs` | 439 | `03909eab678e46415a8c2918cef3e755333b0eba3aa5de43f7bc9130e7aec12f` |
| `tools/l03_fixture_check.py` | 341 | `b2dac1cf3a2b6dad03bc7c65dcf0bd1abeac73895a6f50e49f9371e1c950673a` |

**This is a candidate, not a wired-in change.** Nothing is compiled by a normal `cargo build`: the
module is not declared in `adapter.rs`, there is no version menu entry for 1.20.1, and no runtime
path calls it. Integration is a mechanical, reviewable edit recorded in the module's `GATE_POINTS`
(six steps, all pointing at `crates/horizon-protocol/src/adapter`). `ServerVersion::ALL` and the
`from_protocol(763) == None` test are deliberately left untouched — L03 does not activate 763.

## 2. The candidate

`l03_763_transition.rs` is self-contained Rust (std only; no `crate::` or `super::` path appears in
code, only in comments). It mirrors the native state machine and adds the 763 transition on top:

- **State/Direction** mirrored from `crate::State` (Handshake/Status/Login/Configuration/Play) and
  `crate::Direction`, with `from_u8_checked` that **refuses** an invalid byte rather than
  defaulting to `Handshake`.
- **Packet-id tables** per protocol × phase × direction, each `PacketRule` carrying both the
  reference name and the pinned 777 id. The 763 tables are the verified reference (login
  clientbound 0–4, login serverbound 0–2); the 764 tables carry the pinned 26.3 ids so existing
  764 behaviour is preserved entry for entry.
- **`decide()`** is the core: it takes **both** halves (reading and writing), so out-of-order
  detection actually runs. A 763 `success` moves **both** halves to `Play` in a single event
  (3 events total, vs 6 for 764). If the other half already moved, the result is a typed
  `Refusal::OutOfOrder` and nothing moves.
- **Typed refusals** `Unknown{protocol,phase,direction,id}` and `OutOfOrder{…,needs}` move nothing,
  replacing the native arm's silent behaviour. `check_passthrough()` enforces that a refused packet
  must not take the `session.rs:178` warn-and-passthrough arm (A15).
- **Gate** (`Gate`/`Fixture`/`GateRefusal`): the module is gated on the exact fixture — base commit,
  base tree, nine-patch tree, the nine patch digests, and a preview flag. Any mismatch (wrong base
  commit, wrong nine tree, a patch digest mismatch, a missing or extra patch, preview off) **closes
  the gate** and the 763 transition refuses to run. The gate is closed by default.
- **`native_login_finished_target` (A13)** and **`native_login_acknowledged_moves` (A16)** are the
  two hook points a real integration uses to version-gate `session.rs:157` and `session.rs:222`.

## 3. Tests

`l03_763_transition_tests.rs` holds **21 tests** (included only under `#[cfg(test)]`), covering:
closed-gate refusal; gate refusal per fixture mismatch (base commit, base tree, nine tree, digest,
missing/extra patch, preview off); table-vs-reference agreement; configuration phase absent for 763
and never reached; `success` moving both halves to Play in one event; other-half-already-moved →
`Refusal::OutOfOrder`; a late `success` in Play → `Action::Unclaimed` (moves nothing); an exhaustive
764-preservation sweep (all 25 half pairs × 32 ids × both directions → `Action::Native`); no wire id
for `login_acknowledged` in 763; the three sendable 763 login packets move nothing; unknown 763 ids
refused by name and number; native gate points agree with the pinned ids; `check_passthrough`; state
byte round-trip with checked (not defaulted) bytes; other protocols out of scope by type; and
manifest/`GATE_POINTS` presence.

## 4. Fixture check (`tools/l03_fixture_check.py`)

This sandbox has **no rustc/cargo**, so nothing was compiled (the task permits this). The checker is
the replacement for a compile: it reads every literal the candidate quotes back out of the
repository and the raw sources and compares them. It runs **108 checks, all passing**:

1. **Base fixture** — base commit resolves, base tree matches the commit, the nine-patch tree is a
   present object, and the module states the same commit/tree.
2. **Nine patches** — each patch file's sha256 matches the manifest, applies cleanly to the base
   commit, and — applied in order into a scratch clone — reproduces tree `ee442952` with the
   expected 20 changed paths.
3. **Anchors** — all 26 A14 anchor lines are present at their recorded byte in the nine-patch tree
   (and, where the blob is unchanged, in the base commit).
4. **Packet-id tables** — 763 has a login phase only and no `login_acknowledged`; 764 carries
   `login_acknowledged` at id 3 and `finish_configuration` at id 2 both ways; the native 26.3 id
   tables parsed out of `adapter/v1_20_2.rs` match the manifest entry for entry.
5. **Module constants** — the module's `NINE_PATCHES` (slot, path, sha256) match the manifest, six
   `GATE_POINTS` are present and point at the adapter, and both module files' sha256 match.

**Syntax verification:** both `.rs` files parse with `tree-sitter` + `tree-sitter-rust` (0 ERROR
nodes). This is a parse check, not a compile; no type checking or code generation was performed.

## 5. Exactness

- The patch is a clean `git diff` from the nine-patch tree `ee442952` to the candidate commit.
- Re-applying the nine patches onto a fresh checkout of `9ef119ab` reproduces `ee442952`; applying
  `T-0010-L03.patch` on top reproduces tree `70002df59224131e552d808370575e8ff95828f2` (the
  candidate commit's tree). Verified with `git apply --check` and `git write-tree`.
- No PR, no APK, no merge to main. Nothing pushed to any branch other than the deliverables on
  `arena/25848ad4-starling`.

## 6. Scope decisions and non-claims

- **No auth changes, no public server, no UI enable.** The candidate is translation-only and
  fixture-gated; it is not wired in.
- **No unverified numeric claims.** Biome and registry numbering for 763 are **not** claimed
  (T-0010-L02-R2 marks the pinned numbers UNVERIFIED). Packet payload layouts, the NBT root-name
  rule, and the registry codec are out of scope for this candidate.
- **763 play/status/handshake packet ids** are not claimed: the verified reference covers login and
  configuration, so those phases answer `Action::Unclaimed`.
- The new 763 Join Game reader (named-root `dimensionCodec`) recorded in A14's §5 is **not**
  implemented here — it is a downstream integration step, not part of this translation candidate.
- `ServerVersion::ALL` and `from_protocol(763) == None` are intentionally unchanged.
