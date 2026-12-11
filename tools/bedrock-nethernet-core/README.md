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
