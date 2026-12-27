# Loopback join matrix (horizon-*)

A local-only check that a vanilla Java Edition server you own and have licensed accepts an offline login from
the repository's protocol probe, on 127.0.0.1, with online-mode off and a whitelist of one test name.

Adapted from the archived `tools/starling-092/preview-java-versions/run_local.py` (Preview38, `sunrise-*` paths).
The archived script downloaded JARs, wrote `eula=true` itself, used a shell probe string, and needed a patched
probe for movement. This version does none of those things. It runs only what you point it at.

## Rules it enforces

- No download of server JARs, no contact with any public game server, no non-loopback target.
- No EULA acceptance by the tool. `eula.txt` is written only with `--owner-accepts-eula`, which only the owner
  passes after reading the Minecraft EULA. Without it every case is `blocked` before any process starts.
- Paths are made absolute before anything changes directory. The server runs in its own per-case world
  directory under `--workdir`. Probes run with `--repo-root` (default: the repository root) as cwd, because the
  default cargo probe needs `Cargo.toml` there.
- Commands are argv lists. No shell is involved, so arguments such as `;` or `$(...)` are passed literally.
- The server binds 127.0.0.1 with `online-mode=false`, `white-list=true`, and one whitelisted name.
- The probe identity matches the repository probe: name `HorizonProbe`, offline UUID computed as
  `horizon_protocol::crypto::offline_uuid` does (MD5 of `OfflinePlayer:<name>`, version 3, RFC 4122 variant).

## Inputs

- `--jar-dir DIR`: expects `DIR/<label>/server.jar`, for example `DIR/1.21.8/server.jar`. Labels come from `matrix.json`.
- `--jar LABEL=PATH`: overrides one JAR path. Repeatable.
- `--java EXE`: a path, or a bare name looked up on PATH. Resolved to an absolute path at start.
- `--workdir DIR`, `--repo-root DIR`: resolved to absolute paths at start.
- `--only LABEL`: run one case. Repeatable.
- `--probe-arg TOKEN`: one token of the probe argv, repeatable. Placeholders `@PORT@ @PROTOCOL@ @LABEL@`.
  Default argv: `cargo run -q -p horizon-protocol --example protocol_probe -- 127.0.0.1:@PORT@ 5`.
  For protocols other than 777 the harness appends `--server-protocol <protocol>`.
- `--movement-probe-arg TOKEN`: optional, repeatable. Same rules; exit 0 means the movement step passed.
- Timeouts: `--start-timeout`, `--probe-timeout`, `--stop-timeout` (seconds).

## Commands

```sh
# Tests: Java, the probe and cargo are stubs. No Rust, JDK or JAR needed.
python3 -m unittest discover -s tools/loopback-matrix/tests -v

# The matrix, after the owner has read the EULA and placed JARs
python3 tools/loopback-matrix/run_loopback.py \
  --jar-dir .local/server-jars --java .local/jdk25/bin/java \
  --workdir .local/loopback-matrix --owner-accepts-eula
```

Exit codes: 0 all selected cases pass; 1 at least one fail, or a usage error; 2 nothing failed but a case is blocked.
Results go to `<workdir>/results.json`: per case the JAR SHA-256, the probe argv and cwd, the probe output tail,
decode-error and chunk-batch counts, join and stop flags, and error-line counts.

## What a pass means

`pass` means all of the following:
- the server reached `Done`;
- every probe exited 0, printed no `decode error`, and reported at least one `N chunk batches` with N ≥ 1;
- the server log has `HorizonProbe joined the game`;
- the server stopped on the `stop` command within the timeout.

It says nothing about movement (unless `--movement-probe-arg` is given), inventory, chat, resource packs, or online
authentication, and nothing about versions whose JAR you did not run.

## Release-by-release check: 1.20.x

`matrix-1.20.x.json` contains five **independent release** cases: 1.20.2 (764),
1.20.3 and 1.20.4 (765), 1.20.5 and 1.20.6 (766). Shared wire protocol does not
prove that both actual release JARs were tested. Protocol 763 is intentionally absent.
Each owner-provided JAR must match its own release label. Keep application credentials
out of this development check. Before running any server, the owner must read and
accept the applicable Minecraft EULA; without owner acceptance no server starts.

Use the existing test-only harness with `--matrix tools/loopback-matrix/matrix-1.20.x.json`
and a compatible owner-provided local JDK and JARs (Java 17 applies to 1.20.2–1.20.4,
Java 21 to 1.20.5–1.20.6). Use `--only` to run a release separately where appropriate.
This matrix additionally requires:
- the server's own startup log identifies the exact release, not just its protocol;
- the ordinary probe reports the expected local fixture profile;
- nonempty dimension-type and biome registries, a Play login packet,
  an initial teleported position and at least one decoded chunk;
- at least one chunk batch, server-side join, no packet/chunk decode errors,
  and successful probe and server shutdown.

The detailed positive indicators and full probe output log are recorded alongside
the per-JAR hash and results. The fixture tests check harness plumbing, including
missing evidence and wrong-release detection, but do **not** establish a real join.
Initial position confirmation is not sustained movement, rendering, inventory,
online authentication, Android, or complete gameplay verification.
