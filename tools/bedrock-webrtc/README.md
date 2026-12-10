# Experimental WebRTC foundation

A standalone candidate for an on-device NetherNet transport. It uses
[str0m 0.25.0](https://github.com/algesten/str0m/tree/5f2183ce7c67117cd1960dfeb11bed11fc188b66)
(MIT/Apache-2.0), with its Rust-crypto backend. Unlike the earlier candidate, its
published dependency graph may not require ICU; this still needs a complete
metadata, file, provenance, notice, security, and Android review. The deliberately
old unicode-ident pin is experimental, not an approval to distribute it.

WebRTC is only a foundation: HTTP/LAN signaling, authenticated identity binding,
server trust, packet fragmentation, game protocol, lifecycle and real-server tests
are not implemented here. This crate has no public networking API. Do not send
real credentials or ship it in an APK.
