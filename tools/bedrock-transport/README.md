# Experimental connected RakNet transport

This isolated prototype owns the connected UDP endpoint and session and can send
and receive complete, reliable ordered messages. It is **not** linked into the
app, is **not** a Minecraft client, and has no UI, authentication, packet codecs,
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
The fragmented ordered-message test has **failed**: after sending a 60,000-byte
message followed by a short message, the short message arrived first. The cause
and direction of the ordering failure are not yet isolated. Do not integrate or
ship this transport until the regression is understood and fixed. The CI failure
is intentional as long as the invariant is broken. This does not establish interoperability
with a real Bedrock server, adverse network conditions, or Android runtime behavior.

The prototype pins `unicode-ident` to 1.0.0 (declared MIT/Apache-2.0 at that
release) for CI's permitted-license gate. Newer releases declare Unicode-3.0 in
addition to MIT/Apache, which is not on this repository's allowed list. This
pin is experimental: check data provenance, security and compatibility before
distribution, and do not change the main app's dependency graph on this basis.
