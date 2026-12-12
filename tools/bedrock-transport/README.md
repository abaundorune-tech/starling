# Experimental connected RakNet transport

This isolated prototype owns the connected UDP endpoint and session and can send
and receive complete, reliable ordered messages. It can send the initial
Request Network Settings packet and parse one response on RakNet. It is **not**
linked into the app, is **not** a Minecraft client, and has no UI, authentication,
gameplay translation, NetherNet, Android lifecycle integration or live server
validation. The prior offline opener in the 0.9.1 patch is independent and is not
used by this library. Do not offer it as a working Bedrock connection.

The adapter uses the Apache-2.0 `raknet-tokio` from
[cinnabar-mc/raknet at 9c54e55d63adb1b951ec1841c7b7776b4cd52009](https://github.com/cinnabar-mc/raknet/tree/9c54e55d63adb1b951ec1841c7b7776b4cd52009).
Upstream marks RakNet deprecated and the repository unmaintained; newer Bedrock
requires NetherNet. No upstream source has been copied here. Its NOTICE describes
MIT go-raknet-derived portions, and would need to be preserved in any distributed
app. CI checks resolved dependency license metadata before building; that is not
a substitute for the per-file and notice review required before distribution.

The loopback regression runs two endpoints from the **same** library over localhost.
It tests a fragmented, ordered Bedrock-style payload beginning with `0xfe`. An
earlier test erroneously began the payload with `0x00`, the RakNet control ping
identifier; the library consumed it as control traffic. That failure did not
establish an ordering bug. The tests do not establish interoperability with a real
Bedrock server, adverse network conditions, or Android runtime behavior.

The prototype previously pinned `unicode-ident` to 1.0.0, declared MIT/Apache-2.0
in its manifest. Its Unicode data provenance is now a blocker despite that
declaration; see the section below. Newer releases declare Unicode-3.0 in
addition to MIT/Apache, which is not on this repository's allowed list. Do not
change the main app's dependency graph on this basis.

Settings code handles only a plain, single-packet batch, before compression or
encryption. It refuses malformed, oversized, multi-packet or unknown responses
rather than silently discarding data. It returns the raw compression choice and
does **not** install or use it; a caller must stop the session after an error or
cancellation. It does not authenticate or enter the game. The settings loopback
is synthetic, with fixed wire bytes, not a real server or Android runtime test.
The packet format comes from the publicly documented protocol at
https://minecraft.wiki/w/Bedrock_Edition_protocol and
https://minecraft.wiki/w/Bedrock_Edition_protocol/Packets (2225 schema). A
protocol version is supplied by the caller; support for particular versions has
not been verified against a live server.

The experimental batch codec supports raw DEFLATE, Snappy and uncompressed
framing after settings, with explicit output selection and size/packet limits.
A typed prototype session now uses the settings choice for protocol 2225,
but does not support encryption; neither its compression behavior nor interoperability has been tested
with a real server. `flate2` (MIT/Apache-2.0) and `snap` (BSD-3-Clause) and their
transitive dependencies require notice and provenance review before distribution.

`session::AwaitSettings` owns an established RakNet transport, requests protocol
2225 settings with a deadline and produces a `Negotiated` session. It selects
DEFLATE, Snappy or no outgoing compression, and uses the declared incoming batch
algorithm. A cancelled/failed send or receive makes that session unusable; stop
it instead of retrying. The experimental session does not authenticate a server:
**never send account tokens through it**. Synthetic loopback tests cannot prove
interoperability or security; 2225-era dedicated servers generally use NetherNet.

## Provenance blocker

The old `unicode-ident` pin has Unicode 14 UCD-derived tables. Its permissive
Cargo declaration does not settle the underlying data terms. CI now blocks the
pinned version before compiling, pending a project licensing decision. Earlier
passing CI runs predate this discovery and are not a compliance approval. See
[UNICODE-PROVENANCE.md](../bedrock-transport/UNICODE-PROVENANCE.md).
