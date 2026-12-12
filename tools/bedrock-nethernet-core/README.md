# Isolated Rust NetherNet framing

Dependency-free, transport-neutral implementation of the public NetherNet
reliable/unreliable one-byte framing format. It owns no socket, identity,
account, server or game state. The caller supplies the SCTP frame limit and
must schedule a fragment timeout even when no messages arrive. Reject and
close the channel on any receiver error. Limits are conservative experiment
limits, not protocol guarantees. Empty messages and at most 256 fragments are
supported. No catch-up, background or lifetime guarantee is implied.

This Rust code is not linked into Preview or the game. The unit tests include
the same 400-byte fixture used by the Android WebView diagnostic. It does not
implement HTTP signaling, trust, Login, encryption, compression, the Bedrock
packet codec, or Java-to-Bedrock translation. Android cross-compilation and
synthetic tests are not real-server compatibility or security review.

The CI cross-check runs independently generated Rust and browser framing on the
same inputs in both directions, including empty, boundary and rejected
unreliable messages. This checks wire agreement for the fixture set, not
interoperability with arbitrary peers or SCTP implementations.

`fixture_ffi.rs` is a separate, strictly bounded C ABI used **only** by the
synthetic Android emulator test. It accepts caller-owned raw pointers and is not
a safe production JNI interface. The diagnostic compares Rust-generated frames
to WebRTC fixtures; no player data or credentials enter this test shim.

`session.rs` adds a dependency-free, bounded queue and channel state machine:
all fragments of a send are admitted atomically, the owner acknowledges local
frame admission, and inbound overflow, timeout or transport error fails the
session closed. The activation method is only a call-site contract: it does not
verify a key, authenticate the server, or authorize credentials. No production
transport or player API consumes it yet.

`settings_session.rs` connects this queue to the initial uncompressed Bedrock
protocol-2225 settings request, with a bounded deadline and fail-closed parsing.
It records a compression selection but does not enable compression or send a
Login packet. The external-verification activation still proves nothing by
itself. This is standalone Rust and is not wired into a player application.

`plain_batch.rs` and `SettingsSession::into_plain` support bounded, unencrypted,
uncompressed batches only after the fixture selects the protocol's `None`
algorithm. Deflate, Snappy, encryption and Login are deliberately rejected;
no credentials or player data may be sent. An Android JNI fixture exercises
settings-to-plain state transitions entirely with synthetic bytes.

`fixture_session_ffi.rs` is a test-only registry with at most four bounded Rust
sessions; it supports generating, admitting and receiving a single synthetic
settings frame and closes handles on cleanup. It is NOT a production JNI API
and does not authenticate its caller or a server.
The test-only session handle also sends one fixed unencrypted/plain packet and
reassembles a two-frame, fixed synthetic reply after successful settings. It
intentionally rejects other fixture operations and must not be treated as a
general-purpose JNI API.


NetherNet messages do not include RakNet's `0xFE` batch marker. Earlier local
fixtures incorrectly included it and do not demonstrate wire compatibility.
The settings and plain-batch functions now explicitly distinguish the two
transports. This is based on the public
[Bedrock packet format](https://minecraft.wiki/w/Bedrock_Edition_protocol#Packet_Format);
it remains unverified against a real Bedrock peer.


`move_player.rs` decodes protocol 2225's clientbound movement packet after the
batch layer, preserving position, rotations, runtime IDs, mode and tick. It is
not a complete movement implementation: Bedrock entity identity, Java movement
translation, teleports and acknowledgements are not wired into the game.

The movement decoder follows Mojang's documented boolean *reader* semantics
(nonzero is true), while intentionally rejecting non-finite coordinates and
non-canonical varints as stricter experimental policy. The literal fixture is
hand-authored, not a capture from a real server.
