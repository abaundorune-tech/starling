# 1.20.1 (763): native initial-join checkpoint
This is a source milestone, not an APK or complete compatibility claim. Parent: fork 47235d5dbe7e15f72c2fa2a4db81c57f69033714, branch preview-quarry-legacy-43.

Prepare the exact Preview42 Sunrise tree (upstream 4dd63858a1eba1ab8d52d0f5d8912eeff2ea14ef, existing layers 10–15), apply the verified 16-java-771.patch, copy the preview-legacy43/source tree and decode fixture-763.nbt.b64 to fixture-763.nbt as documented in that checkpoint. Verify patches.sha256, then git apply --check and git apply 17-763-native-initial.patch. All five changed source paths were checked against that exact prepared baseline. No package ID, signer, version code, MD3, or normal authentication change.

## What changed
- Shared Sunrise protocol java_older::legacy763 owns the named-NBT registry codec parser, validates ID/name/element and dimension shape, preserves legacy Join Game fields and level order. Its owner-local vanilla fixture projection constructs a typed native Play Login and connection-local Dynamic snapshot. Existing QA probe now uses this code, not a duplicate parser.
- Actual client InitialJoin publication is shared by normal Configuration and the test-only direct-Play fixture. Joined snapshot is queued first; if publication fails the pending first packet cannot be released.
- Actual receive_play_with_first accepts a pending native Login exactly once before the next physical frame, without retranslation or incorrectly recording it as a native received frame. The ordinary path has no pending frame and remains unchanged.
- Production 763 is still refused by Version/from_protocol, the picker, and an explicit guard before the Java handshake. No new exposed transport profile or auth bypass. The fixture projection explicitly uses local vanilla flags only; production writer initial phase, normal online legacy login, custom declarations/no-offer validation, and generalized play/registry/item translation still require work.

## Verified results
- Rust 1.99.1: 7/7 actual protocol example unit tests (including native Login encode/decode with old named registry data); 3/3 actual sunrise-client-lib tests (real ingress Joined → Login exactly once → following Ping, closed queue rejection, normal configuration path); 1/1 existing ordinary play ping/teleport test.
- Official owner-approved, whitelist-bound 127.0.0.1 vanilla 1.20.1 real protocol QA: profile, direct Play Join, 6 registries/145 entries, native first Play Login roundtrip and Dynamic snapshot, 24 sections/99,840 block/biome values, 5 stone native Slot, ordinary movement saved by the server at X=-2.1. Server stopped. User previously explicitly accepted EULA for local testing. Not a full 1.20.1 native Session connection.
- No Android/public server/online-authentication test. No APK built or signed.

Commands on the isolated prepared tree:
cargo test --locked -p sunrise-protocol --features protocol-778-dev --example local_763_login
cargo test --locked -p sunrise-client-lib --lib --no-default-features --features protocol-778-dev legacy763_initial_join
cargo test --locked -p sunrise-client-lib --lib --no-default-features --features protocol-778-dev pings_wait_behind_teleports

Regression: 9/9 actual 771 and 772 protocol tests passed after the patch (cargo test --locked -p sunrise-protocol --lib --features protocol-778-dev tests_77). The 763 fixture and client tests were 7 + 3; ordinary ping test was 1. These are separate targeted checks; no full suite claim.
