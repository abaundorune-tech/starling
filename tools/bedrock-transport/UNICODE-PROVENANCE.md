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
