#!/usr/bin/env python3
"""Loopback-only join matrix for Java Edition servers the owner has licensed locally.

Adapted from tools/starling-092/preview-java-versions/run_local.py (Preview38, sunrise-* paths).

- No download. Server JARs come from `--jar-dir DIR` (expects DIR/<label>/server.jar) or `--jar LABEL=PATH`.
- No EULA acceptance by the tool. `eula.txt` is written only with `--owner-accepts-eula`, which only the owner
  passes after reading the Minecraft EULA. Without it every case is `blocked` before any process starts.
- Every path is made absolute at start-up, before the server's working directory is changed. Probes run with
  the repository root as cwd (the default cargo probe needs Cargo.toml there); the server runs in its own
  per-case world directory.
- Commands are argv lists, never shell strings. Probe arguments are given as repeated `--probe-arg` tokens.
- Only loopback targets are allowed: a `host:port` token must name 127.0.0.1.
- The probe identity is the one the repository probe uses: name `HorizonProbe`, offline UUID computed the way
  horizon_protocol::crypto::offline_uuid does (MD5 of "OfflinePlayer:<name>", version 3, RFC 4122 variant).

Exit codes: 0 all selected cases pass, 1 at least one fail or a usage error, 2 nothing failed but a case is blocked.
"""

import argparse
import contextlib
import hashlib
import json
import pathlib
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import uuid

CURRENT_PROTOCOL = 777  # horizon-core version.rs PROTOCOL_VERSION (26.3)
PROBE_NAME = "HorizonProbe"  # the name crates/horizon-protocol/examples/probe.rs logs in with
LOOPBACK = "127.0.0.1"
LABEL_RE = re.compile(r"[A-Za-z0-9._-]{1,32}")
NAME_RE = re.compile(r"[A-Za-z0-9_]{3,16}")
HOST_PORT_RE = re.compile(r"([A-Za-z0-9._-]+):(\d+)")
ERROR_RE = re.compile(r"(Exception|ERROR|decode error|Can't keep up)", re.IGNORECASE)
TOOL_DIR = pathlib.Path(__file__).resolve().parent
DEFAULT_MATRIX = TOOL_DIR / "matrix.json"
DEFAULT_REPO_ROOT = TOOL_DIR.parent.parent
DEFAULT_PROBE_ARGV = [
    "cargo", "run", "-q", "-p", "horizon-protocol", "--example", "protocol_probe", "--",
    f"{LOOPBACK}:@PORT@", "5",
]


class UsageError(Exception):
    pass


def offline_uuid(name):
    """Same as horizon_protocol::crypto::offline_uuid: MD5 of "OfflinePlayer:<name>" with version/variant bits."""
    h = bytearray(hashlib.md5(f"OfflinePlayer:{name}".encode("utf-8")).digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    return str(uuid.UUID(bytes=bytes(h)))


def load_matrix(path):
    cases = json.loads(pathlib.Path(path).read_text(encoding="utf-8"))["cases"]
    labels = set()
    for case in cases:
        if not LABEL_RE.fullmatch(case["label"]):
            raise ValueError(f"bad label {case['label']!r}")
        if case["label"] in labels:
            raise ValueError(f"duplicate label {case['label']!r}")
        labels.add(case["label"])
        if type(case.get("strict_release_evidence", False)) is not bool:
            raise ValueError(f"bad strict_release_evidence for {case['label']}")
        if type(case["protocol"]) is not int:
            raise ValueError(f"bad protocol for {case['label']}")
    return cases


def free_loopback_port():
    with contextlib.closing(socket.socket()) as s:
        s.bind((LOOPBACK, 0))
        return s.getsockname()[1]


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def fill_argv(template, values):
    out = []
    for token in template:
        for key, value in values.items():
            token = token.replace(f"@{key}@", str(value))
        out.append(token)
    return out


def check_loopback(argv):
    for token in argv:
        m = HOST_PORT_RE.fullmatch(token)
        if m and m.group(1) != LOOPBACK:
            raise UsageError(f"non-loopback target {token!r}; only {LOOPBACK} is allowed")
        if "://" in token:
            raise UsageError(f"URL-like argument {token!r} is not allowed")


def resolve_executable(name):
    """A path with a separator is taken relative to the invocation directory; a bare name is looked up on PATH."""
    if "/" in name or "\\" in name:
        p = pathlib.Path(name).expanduser().resolve()
        if not p.is_file():
            raise UsageError(f"Java executable not found: {p}")
        return str(p)
    found = shutil.which(name)
    if found is None:
        raise UsageError(f"Java executable {name!r} not found on PATH")
    return str(pathlib.Path(found).resolve())


def jar_path(case, opts):
    if case["label"] in opts["jar_overrides"]:
        return opts["jar_overrides"][case["label"]]
    if opts["jar_dir"] is None:
        return None
    return opts["jar_dir"] / case["label"] / "server.jar"


def write_world_files(world, port, offline):
    (world / "whitelist.json").write_text(
        json.dumps([{"uuid": offline, "name": PROBE_NAME}]), encoding="utf-8"
    )
    (world / "server.properties").write_text(
        f"server-ip={LOOPBACK}\nserver-port={port}\nonline-mode=false\nwhite-list=true\n"
        "enforce-whitelist=true\nenforce-secure-profile=false\nlevel-type=minecraft:flat\n"
        "level-seed=42\nview-distance=3\nsimulation-distance=3\nspawn-protection=0\n"
        "enable-query=false\nenable-rcon=false\nmax-players=1\nsync-chunk-writes=false\n",
        encoding="utf-8",
    )


def run_probe(argv, cwd, timeout):
    try:
        return subprocess.run(argv, cwd=cwd, capture_output=True, text=True, timeout=timeout, shell=False)
    except subprocess.TimeoutExpired as e:
        out = e.stdout.decode(errors="replace") if isinstance(e.stdout, bytes) else (e.stdout or "")
        return subprocess.CompletedProcess(argv, 124, out + "\n[timeout]", "")


def strict_probe_evidence(stdout):
    """Positive evidence from the ordinary protocol_probe output; a batch marker alone is not enough."""
    counts = {}
    for packet, count in re.findall(
        r"^(login|player_position|level_chunk_with_light)[ \t]+(\d+)[ \t]*$",
        stdout, re.MULTILINE,
    ):
        counts[packet] = int(count)
    # Both registry kinds are needed to interpret dimensions and chunks. Require nonempty entries.
    registries = {name: int(n) for name, n in re.findall(
        r"^registry (minecraft:[a-z0-9_/]+) \((\d+) entries\)$", stdout, re.MULTILINE,
    )}
    return {
        "profile_login": f"logged in as {PROBE_NAME} {offline_uuid(PROBE_NAME)}" in stdout.splitlines(),
        "dimension_registry": registries.get("minecraft:dimension_type", 0) > 0,
        "biome_registry": registries.get("minecraft:worldgen/biome", 0) > 0,
        "play_login": counts.get("login", 0) > 0 and bool(re.search(r"^login: entity .+$", stdout, re.MULTILINE)),
        "position": counts.get("player_position", 0) > 0 and bool(re.search(r"^position .+ teleport \d+$", stdout, re.MULTILINE)),
        "chunk": counts.get("level_chunk_with_light", 0) > 0,
    }


def strict_server_release(log_text, label):
    # A protocol group is not release evidence: e.g. 1.20.3 and 1.20.4 share 765.
    starts = re.findall(r"Starting minecraft server version (\S+)[ \t]*$", log_text, re.MULTILINE)
    return starts == [label]


def run_case(case, opts):
    label = case["label"]
    strict = case.get("strict_release_evidence", False)
    result = {"label": label, "protocol": case["protocol"], "status": "blocked", "reason": None,
              "strict_release_evidence": strict}
    jar = jar_path(case, opts)
    if jar is None or not jar.is_file():
        result["reason"] = f"server JAR not found: {jar}"
        return result
    if not opts["owner_accepts_eula"]:
        result["reason"] = "EULA not accepted by owner (pass --owner-accepts-eula after reading it)"
        return result
    if opts["probe_argv"][0] == "cargo" and not (opts["repo_root"] / "Cargo.toml").is_file():
        result["reason"] = f"probe needs Cargo.toml in the repository root {opts['repo_root']}"
        return result
    result["jar_sha256"] = sha256(jar)
    result["jar_bytes"] = jar.stat().st_size

    port = free_loopback_port()
    offline = offline_uuid(PROBE_NAME)
    case_dir = opts["workdir"] / label
    case_dir.mkdir(parents=True, exist_ok=True)
    world = pathlib.Path(tempfile.mkdtemp(prefix=f"{label}-", dir=case_dir))
    (world / "eula.txt").write_text("eula=true\n", encoding="utf-8")
    write_world_files(world, port, offline)
    log = case_dir / f"{label}-server.log"
    values = {"PORT": port, "PROTOCOL": case["protocol"], "LABEL": label, "USERNAME": PROBE_NAME}

    checks = {"offline_uuid": offline, "port": port}
    with log.open("wb") as out:
        server = subprocess.Popen(
            [opts["java"], "-Xms256m", "-Xmx1200m", "-jar", str(jar), "nogui"],
            cwd=world, stdin=subprocess.PIPE, stdout=out, stderr=subprocess.STDOUT, text=True, shell=False,
        )
        try:
            until = time.monotonic() + opts["start_timeout"]
            started = False
            while time.monotonic() < until:
                if "Done (" in log.read_text(errors="replace"):
                    started = True
                    break
                if server.poll() is not None:
                    break
                time.sleep(0.2)
            checks["started"] = started
            if not started:
                result["status"] = "fail"
                result["reason"] = f"server did not reach 'Done' (see {log})"
                return result

            probes = []
            for template in [opts["probe_argv"]]:
                argv = fill_argv(template, values)
                if case["protocol"] != CURRENT_PROTOCOL:
                    argv += ["--server-protocol", str(case["protocol"])]
                check_loopback(argv)
                run = run_probe(argv, opts["repo_root"], opts["probe_timeout"])
                decode_errors = len(re.findall(r"decode error", run.stdout + "\n" + run.stderr,
                                               re.IGNORECASE))
                batches = [int(m) for m in re.findall(r"^(\d+) chunk batches$", run.stdout, re.MULTILINE)]
                evidence = {"argv": argv, "cwd": str(opts["repo_root"]), "rc": run.returncode,
                            "decode_errors": decode_errors, "chunk_batches": batches[-1] if batches else None,
                            "tail": run.stdout[-1500:]}
                if strict:
                    evidence["positive"] = strict_probe_evidence(run.stdout)
                    probe_log = world / "protocol-probe.log"
                    probe_log.write_text(run.stdout + "\n--- stderr ---\n" + run.stderr, encoding="utf-8")
                    evidence["output_log"] = str(probe_log)
                probes.append(evidence)
            checks["probes"] = probes
            checks["probes_ok"] = all(p["rc"] == 0 for p in probes)
            checks["probe_decode_errors"] = sum(p["decode_errors"] for p in probes)
            checks["chunks_ok"] = all(p["chunk_batches"] is not None and p["chunk_batches"] >= 1 for p in probes)

            server_text = log.read_text(errors="replace")
            checks["joined"] = f"{PROBE_NAME} joined the game" in server_text
            if strict:
                checks["release_matches"] = strict_server_release(server_text, label)
                checks["positive_evidence_ok"] = all(all(p["positive"].values()) for p in probes)

            if opts["movement_probe_argv"]:
                argv = fill_argv(opts["movement_probe_argv"], values)
                check_loopback(argv)
                movement = run_probe(argv, opts["repo_root"], opts["probe_timeout"])
                checks["movement_probe_rc"] = movement.returncode
                checks["movement_probe_tail"] = movement.stdout[-1500:]
                if movement.returncode == 0:
                    server.stdin.write("save-all flush\n")
                    server.stdin.flush()
                    time.sleep(2)
        finally:
            if server.poll() is None:
                try:
                    server.stdin.write("stop\n")
                    server.stdin.flush()
                    server.wait(timeout=opts["stop_timeout"])
                    clean = True
                except (subprocess.TimeoutExpired, BrokenPipeError, OSError):
                    clean = False
                    server.kill()
                    server.wait()
            else:
                clean = server.returncode == 0
            with contextlib.suppress(OSError):
                server.stdin.close()
            checks["stopped_cleanly"] = clean

    errors = [line for line in log.read_text(errors="replace").splitlines() if ERROR_RE.search(line)]
    checks["error_lines"] = len(errors)
    checks["error_sample"] = errors[:5]
    result["checks"] = checks
    result["log"] = str(log)

    failed = []
    if not checks.get("probes_ok"):
        failed.append("probe")
    if checks.get("probe_decode_errors"):
        failed.append("decode")
    if not checks.get("chunks_ok"):
        failed.append("chunks")
    if not checks.get("joined"):
        failed.append("join")
    if not checks.get("stopped_cleanly"):
        failed.append("stop")
    if strict and not checks.get("release_matches"):
        failed.append("release")
    if strict and not checks.get("positive_evidence_ok"):
        failed.append("positive-evidence")
    if opts["movement_probe_argv"] and checks.get("movement_probe_rc") != 0:
        failed.append("movement")
    result["status"] = "fail" if failed else "pass"
    result["reason"] = ", ".join(failed) if failed else None
    return result


def build_parser():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--matrix", default=str(DEFAULT_MATRIX))
    p.add_argument("--only", action="append", default=[], help="run only this label (repeatable)")
    p.add_argument("--jar-dir", help="directory holding <label>/server.jar")
    p.add_argument("--jar", action="append", default=[], metavar="LABEL=PATH", help="override one JAR path")
    p.add_argument("--java", default="java", help="Java 25 executable: a path, or a name looked up on PATH")
    p.add_argument("--workdir", required=True, help="output directory, e.g. .local/loopback-matrix")
    p.add_argument("--repo-root", default=str(DEFAULT_REPO_ROOT), help="cwd for probe commands")
    p.add_argument("--owner-accepts-eula", action="store_true",
                   help="set only by the owner, after reading the Minecraft EULA")
    p.add_argument("--probe-arg", action="append", default=None,
                   help="one token of the probe argv (repeatable). Placeholders: @PORT@ @PROTOCOL@ @LABEL@. "
                        "Default: cargo run … protocol_probe 127.0.0.1:@PORT@ 5")
    p.add_argument("--movement-probe-arg", action="append", default=[],
                   help="optional probe argv for a movement check, same placeholders (repeatable)")
    p.add_argument("--start-timeout", type=int, default=180)
    p.add_argument("--probe-timeout", type=int, default=120)
    p.add_argument("--stop-timeout", type=int, default=30)
    return p


def main(argv=None):
    args = build_parser().parse_args(argv)
    try:
        if args.start_timeout < 1 or args.probe_timeout < 1 or args.stop_timeout < 1:
            raise UsageError("timeouts must be positive")
        opts = {
            "owner_accepts_eula": args.owner_accepts_eula,
            "start_timeout": args.start_timeout,
            "probe_timeout": args.probe_timeout,
            "stop_timeout": args.stop_timeout,
            "repo_root": pathlib.Path(args.repo_root).expanduser().resolve(),
            "workdir": pathlib.Path(args.workdir).expanduser().resolve(),
            "jar_dir": pathlib.Path(args.jar_dir).expanduser().resolve() if args.jar_dir else None,
            "java": resolve_executable(args.java),
            "jar_overrides": {},
            "probe_argv": list(args.probe_arg) if args.probe_arg else list(DEFAULT_PROBE_ARGV),
            "movement_probe_argv": list(args.movement_probe_arg),
        }
        if not opts["repo_root"].is_dir():
            raise UsageError(f"repo root is not a directory: {opts['repo_root']}")
        for item in args.jar:
            label, sep, path = item.partition("=")
            if not sep or not label or not path:
                raise UsageError(f"bad --jar {item!r}; expected LABEL=PATH")
            opts["jar_overrides"][label] = pathlib.Path(path).expanduser().resolve()
        if not NAME_RE.fullmatch(PROBE_NAME):
            raise UsageError("internal: probe name")
        check_loopback(fill_argv(opts["probe_argv"], {"PORT": 1, "PROTOCOL": 1, "LABEL": "x"}))
        check_loopback(fill_argv(opts["movement_probe_argv"], {"PORT": 1, "PROTOCOL": 1, "LABEL": "x"}))
        cases = load_matrix(args.matrix)
    except (UsageError, ValueError, OSError, json.JSONDecodeError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    if args.only:
        cases = [c for c in cases if c["label"] in args.only]
        if not cases:
            print("error: no matching cases", file=sys.stderr)
            return 1

    results = []
    for case in cases:
        try:
            results.append(run_case(case, opts))
        except UsageError as e:
            results.append({"label": case["label"], "protocol": case["protocol"], "status": "fail",
                            "reason": f"usage: {e}"})
    opts["workdir"].mkdir(parents=True, exist_ok=True)
    out = opts["workdir"] / "results.json"
    out.write_text(json.dumps({"results": results}, indent=2), encoding="utf-8")

    for r in results:
        print(f"{r['label']:>10}  protocol {r['protocol']:<4}  {r['status']:<8} {r.get('reason') or ''}")
    print(f"results: {out}")
    if any(r["status"] == "fail" for r in results):
        return 1
    if any(r["status"] == "blocked" for r in results):
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
