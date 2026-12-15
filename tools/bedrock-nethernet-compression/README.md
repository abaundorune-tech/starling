# NetherNet raw-DEFLATE experiment — not a player build

This isolated, bounded Rust codec implements the post-settings NetherNet batch
compression envelope (`0x00` raw DEFLATE or `0xff` uncompressed, without the
RakNet-only `0xfe` byte), threshold selection, length-delimited packets and
bounded expansion. A zero threshold disables compression. Snappy, login,
authentication, server trust and gameplay are deliberately not implemented.
It is not linked to the game or Preview. A test-only Android JNI fixture links
this codec after the same metadata gate; no player data enters it. `BatchSession` consumes a `SettingsSession` and selects only the negotiated
Deflate/None algorithms; Snappy and malformed inbound batches fail closed.

The pinned `flate2` Rust backend and all resolved transitive dependencies must
pass the repository's license/provenance metadata gate **before compilation**.
A passing metadata check is not full per-file or legal review or permission to
ship. This small graph is independent and does not unblock or build the blocked
RakNet, WebRTC or authentication dependency graphs. CI checks raw-DEFLATE with
Python's independent zlib implementation and Android ARM64 typechecking. No
real Bedrock peer or physical phone is used.

Wire behavior follows public [Bedrock protocol documentation](https://minecraft.wiki/w/Bedrock_Edition_protocol#Packet_Format)
and Mojang's [NetworkSettings](https://mojang.github.io/bedrock-protocol-docs/html/NetworkSettingsPacket.html).
Actual server interoperability and the maximum safe limits require review.
