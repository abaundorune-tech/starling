# Experimental WebRTC foundation

A standalone candidate for an on-device NetherNet transport. It uses
[str0m 0.25.0](https://github.com/algesten/str0m/tree/5f2183ce7c67117cd1960dfeb11bed11fc188b66)
(MIT/Apache-2.0), with its Rust-crypto backend. Unlike the earlier candidate, its
locked Linux and Android dependency metadata passed the automated license gate
in CI run 48509885795, which also passed the synthetic test and Android arm64
compile check. This is not a complete license review; it still needs file,
provenance, notice, security, and Android runtime review. The deliberately
old unicode-ident pin is experimental, not an approval to distribute it.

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
