# DOT-R1-D1 — Rust dispatcher return type

Model GPT-6.2 Astra Ultra. Related Arena task T-0011-A7. Original R1 blob `a3e36315bdf71de3fc5ea99b3c7135333d45e8d9`. Original `translate/v1_20_1.rs` postimage `a7155d76479e406fa8b6848c3d0d4ba6d4e0d552`.

`clientbound` returns `Result<Option<Vec<u8>>>`; original tail is bare `Option`. Wrap match in `Ok(match id { … })`. Actual source scope contains `Codec`, `Reader`, `Writer`, `play::GlobalPos`, IDs 46/50/84: no extra imports needed. R1 exact function gave Rust E0308 in source-signature-matched stub crate, fixed typecheck succeeded. Root independently reran 6/6 Rust 1.95.0 dispatcher tests (login/respawn/chunk routing; nonplay and unknown no-op, propagation). Handler bodies stubbed, not a full client build.

[Focused patch](fixtures/D1-after-R1.patch) SHA256 `4bd95e66caeee34cf556206e5ae398e778faf6949e7590d8f907890019913881`. [Fixture](fixtures/d1_dispatch.rs): `rustc --edition=2021 --test d1_dispatch.rs -o d1-tests && ./d1-tests`. Patch applies to exact recreated R1 file. No runtime merge or real join.
