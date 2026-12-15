# Experimental NetherNet transport

An isolated, local-only transport test. This is not linked into the app and it
cannot join Minecraft. It uses self-signed synthetic identities on loopback; it
does not verify server trust for Internet connections or acquire an account.
It does not implement Minecraft authentication, game packets, gameplay or Android
background behavior. No real credentials are used in tests.

Dependencies: Apache-2.0 [cinnabar-mc/nethernet revision
22bd8877a1a75de41701c817309a25f9b0c707c6](https://github.com/cinnabar-mc/nethernet/tree/22bd8877a1a75de41701c817309a25f9b0c707c6)
and its RTC dependencies, patched at the revision specified by upstream. Its
NOTICE and third-party licenses must be retained and all dependency provenance
reviewed before distribution. CI audits declared license metadata before building;
that alone does not establish licensing or security suitability.

The synthetic test binds HTTP and ICE to loopback, exchanges signed test-only
signaling and reliable messages, and checks a payload requiring fragmentation.
The default test trust policy accepts synthetic identities and is not safe as an
Internet server-authentication policy. No real server or Android runtime test is
implied by a passing loopback or compilation check. Network addressing, lifecycle,
trust and authentication require explicit integration before a public dial API.

## Current blocker

The dependency audit currently fails before compilation. Some resolved ICU and
Unicode packages declare `Unicode-3.0`, which is not in this repository's
permitted license list. Pinning the old `unicode-ident` used in the RakNet
prototype is insufficient: Cargo must also resolve a WebAssembly dependency that
requires a newer version. The local test and Android check have therefore **not
run**. Do not bypass the gate or ship this candidate: use a dependency graph
that meets the project policy or obtain an explicit project licensing decision.
