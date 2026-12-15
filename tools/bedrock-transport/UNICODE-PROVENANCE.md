# Unicode identifier data: unresolved policy question

**Status: blocked.** Do not compile or ship the experimental Bedrock transport
or WebRTC dependency graphs until a project licensing decision is made and
compliance is verified. This is not a conclusion that Unicode data cannot be
used under any circumstances; it is a fail-closed application of the project's
current allowed-license rules to an unresolved case.

## Evidence

* `unicode-ident` [1.0.0](https://github.com/dtolnay/unicode-ident/tree/1.0.0)
  and [1.0.1](https://github.com/dtolnay/unicode-ident/tree/1.0.1) each declare
  `MIT OR Apache-2.0` in their Cargo manifests. This is not sufficient to
  establish the license of all underlying data.
* Both versions' [generator instructions](https://github.com/dtolnay/unicode-ident/blob/1.0.0/generate/src/main.rs)
  identify `UCD.zip` version 14.0.0 as the input for the XID_Start and
  XID_Continue tables; the 1.0.1
  [table header](https://github.com/dtolnay/unicode-ident/blob/1.0.1/src/tables.rs)
  also identifies the same source. The 1.0.0 generator and 1.0.1 table header
  were inspected under the upstream's declared crate license, before this data
  provenance concern was identified. No Unicode tables have been copied here.
* The upstream [1.0.1-to-1.0.2 comparison](https://github.com/dtolnay/unicode-ident/compare/1.0.1...1.0.2)
  changed licensing material but did not change `src/tables.rs`: GitHub reports
  the same Git blob ID `a697636b6de303a1c5029490bc31ecce31229ce4` for that
  file in both releases. Version 1.0.2 [declares](https://github.com/dtolnay/unicode-ident/blob/1.0.2/Cargo.toml)
  `(MIT OR Apache-2.0) AND Unicode-DFS-2016`, and its
  [license explanation](https://github.com/dtolnay/unicode-ident/tree/1.0.2#license)
  says both sets of terms apply to generated tables. This is strong evidence
  against relying on the 1.0.1 manifest alone. The 1.0.0 table blob differs;
  its generator separately identifies the same UCD source.
* [Unicode-DFS-2016](https://opensource.org/license/Unicode-DFS-2016) is
  OSI-approved and permissive but is **not** in the project's current allowed
  list. It requires preservation of copyright and permission notices with
  copies or associated documentation. That does not by itself resolve the
  applicable terms for every historical file or give project approval.
* The Unicode project [14.0 data notice](https://github.com/unicode-org/unicodetools/blob/main/unicodetools/data/ucd/14.0.0-Update/ReadMe.txt)
  points to its terms. Unicode's [licensing policy](https://www.unicode.org/policies/licensing_policy.html)
  explains that data and software generally have Unicode-specific terms, but
  that current policy alone does not establish the historical license for every
  specific input, or whether the generated tables carry those obligations.
* `CONTRIBUTING.md` permits a specific list of licenses and requires asking when
  in doubt. The applicable terms, their effect on generated tables, and whether
  the project permits them need a project decision. No exception is assumed.

The metadata checker now refuses both old versions independently of their
manifest declarations, on Linux and Android, including build dependencies.
It is a targeted precaution, not a complete file-level audit or proof that all
other versions and dependencies are acceptable.

## Effect on previous results

Transport CI 48508515651 and WebRTC CI 48509885795 compiled and passed their
synthetic tests *before* this provenance issue was discovered. Those results
remain technical observations, not license approval. Both prototypes remain
isolated from the APK. The existing newer NetherNet dependency graph also fails
its metadata gate; it has not been built. Until the licensing question is
resolved, CI will stop before compilation. Do not replace the pin with a
similarly unreviewed data-derived package or weaken the gate just to pass.

## Dependency impact and possible decisions

Both experimental manifests directly pin the old crate, and the lockfiles also
contain transitive paths (for example through `tokio-macros` or `serde_derive`,
then `proc-macro2`). Removing only the direct pin therefore does not by itself
eliminate the dependency. The newer NetherNet graph additionally contains ICU
crates declaring `Unicode-3.0`; permitting only the older 2016 license would
not clear that graph.

A project owner can seek a licensing review and decide whether to amend the
policy for one or both Unicode licenses, with appropriate notices and a full
dependency/file review. Alternatively, keep the current policy and investigate
a genuinely independent permitted graph. Neither route has been approved or
verified by this document; no tests should be built by silently changing pins
or bypassing the gate.
