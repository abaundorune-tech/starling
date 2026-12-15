# Bedrock auth candidate: metadata-only

`bedrock-services` revision `cf4bfc5f59eaade09b0d075463e5f77b7d8c2e63`
claims to mint a Bedrock multiplayer token bound to a P-384 key. Its upstream
root license is MIT and it contains third-party notices. A Java Edition token
is **not** a replacement. This pinned manifest evaluates dependency metadata
only: no third-party source is copied, and no source or account is used by
this placeholder. The dependency graph is not locked; this is a preliminary
snapshot, not a reproducible approval.

The workflow runs `cargo metadata` and the existing fail-closed policy checker
for Linux and Android. It never builds this graph, regardless of the outcome.
Any Unicode or other license/provenance conflict requires a project-owner
licensing decision, not a version downgrade or bypass. Even a clean metadata
result does not replace per-file, security and third-party notice review. No
real credentials, network login, account storage, or identity proof is tested.
This is not part of Preview and cannot log in.

Metadata-only CI run 48836194939 blocked both the Linux and Android dependency
graphs. Its unlocked resolution included Unicode-3.0 packages (including ICU
and `unicode-ident`) and ambiguous slash-style license expressions; the report
is a snapshot, not a full provenance or legal analysis. The candidate was not
compiled. No licensing exception is assumed.
