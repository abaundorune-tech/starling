# Experimental WebRTC foundation

A standalone candidate for an on-device NetherNet transport. It uses
[str0m 0.25.0](https://github.com/algesten/str0m/tree/5f2183ce7c67117cd1960dfeb11bed11fc188b66)
(MIT/Apache-2.0), with its Rust-crypto backend. Unlike the earlier candidate, its
locked Linux and Android dependency metadata passed the earlier metadata-only
license gate in CI run 48509885795, which also passed the synthetic test and
Android arm64 compile check. A subsequent provenance review found an unresolved
Unicode-data question in the old unicode-ident pin. The gate now blocks it
before compilation. See the provenance blocker below. File, notice, security,
and Android runtime review are also outstanding.

WebRTC is only a foundation: HTTP/LAN signaling, authenticated identity binding,
server trust, packet fragmentation, game protocol, lifecycle and real-server tests
are not implemented here. This crate has no public networking API. Do not send
real credentials or ship it in an APK.

The synthetic test exchanges a single binary message between two in-memory
peers using fake localhost addresses and no real sockets. It does not authenticate
external signaling or validate NetherNet interoperability.

The `unicode-ident 1.0.1` tag declares MIT OR Apache-2.0 in both its
manifest and README; that declaration alone does not settle the provenance
of generated Unicode data. Resolve that question before distribution.

## Provenance blocker

The old `unicode-ident` pin has Unicode 14 UCD-derived tables. Its permissive
Cargo declaration does not settle the underlying data terms. CI now blocks the
pinned version before compiling, pending a project licensing decision. Earlier
passing CI runs predate this discovery and are not a compliance approval. See
[UNICODE-PROVENANCE.md](../bedrock-transport/UNICODE-PROVENANCE.md).
