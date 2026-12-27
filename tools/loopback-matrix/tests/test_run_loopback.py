"""Tests for run_loopback.py. Run from the repository root:

    python3 -m unittest discover -s tools/loopback-matrix/tests -v

Java, the probe and cargo are replaced by stub scripts, so these tests check the harness plumbing: working
directories, absolute paths, the EULA gate, argv handling, the offline identity and the exit codes. They do not
show that any vanilla server works.
"""

import contextlib
import hashlib
import json
import os
import pathlib
import re
import shutil
import stat
import sys
import tempfile
import unittest
import uuid

HERE = pathlib.Path(__file__).resolve().parent
TOOL = HERE.parent
sys.path.insert(0, str(TOOL))

import run_loopback as rl  # noqa: E402

REPO = TOOL.parent.parent

JAVA_STUB = r'''#!__PY__
import json, os, sys, time
mode = os.environ.get("STUB_MODE", "ok")
out = os.environ.get("STUB_OUT")
if out:
    whitelist = open("whitelist.json").read() if os.path.exists("whitelist.json") else None
    with open(out, "w") as f:
        json.dump({"cwd": os.getcwd(), "argv": sys.argv, "whitelist": whitelist,
                   "eula": os.path.exists("eula.txt")}, f)
if os.environ.get("STUB_RELEASE"):
    print("[Server thread/INFO]: Starting minecraft server version " + os.environ["STUB_RELEASE"], flush=True)
if mode != "nodone":
    print('Done (0.1s)! For help, type "help"', flush=True)
if mode != "nojoin":
    print("HorizonProbe joined the game", flush=True)
for line in sys.stdin:
    if line.strip() == "stop":
        if mode == "ignorestop":
            time.sleep(60)
        print("Stopping server", flush=True)
        sys.exit(0)
'''

PROBE_STUB = r'''#!__PY__
import json, os, sys
out = os.environ.get("PROBE_OUT")
if out:
    with open(out, "w") as f:
        json.dump({"cwd": os.getcwd(), "argv": sys.argv}, f)
print("login: Success")
print(os.environ.get("PROBE_EXTRA", ""))
if os.environ.get("PROBE_STDERR"):
    print(os.environ["PROBE_STDERR"], file=sys.stderr)
print(os.environ.get("PROBE_BATCHES", "3") + " chunk batches")
sys.exit(int(os.environ.get("PROBE_RC", "0")))
'''

CARGO_STUB = r'''#!__PY__
import json, os, sys
with open(os.environ["CARGO_OUT"], "w") as f:
    json.dump({"cwd": os.getcwd(), "argv": sys.argv[1:]}, f)
print("login: Success")
print("3 chunk batches")
sys.exit(0)
'''


def write_exec(path, body):
    path.write_text(body.replace("__PY__", sys.executable))
    path.chmod(path.stat().st_mode | stat.S_IEXEC)
    return path


class Base(unittest.TestCase):
    def setUp(self):
        self.tmp = pathlib.Path(tempfile.mkdtemp(prefix="loopback-test-")).resolve()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.java = write_exec(self.tmp / "java-stub", JAVA_STUB)
        self.probe = write_exec(self.tmp / "probe-stub", PROBE_STUB)
        self.repo = self.tmp / "repo"
        self.repo.mkdir()
        (self.repo / "Cargo.toml").write_text("[workspace]\n")
        self.jar_dir = self.tmp / "jars"
        self.workdir = self.tmp / "out"
        self.matrix = self.tmp / "matrix.json"
        self.matrix.write_text(json.dumps({"cases": [{"label": "stub-1", "protocol": 777}]}))
        self.java_out = self.tmp / "java.json"
        self.probe_out = self.tmp / "probe.json"
        self.env = {"STUB_OUT": str(self.java_out), "PROBE_OUT": str(self.probe_out)}

    def make_jar(self, label="stub-1", base=None):
        d = (base or self.jar_dir) / label
        d.mkdir(parents=True, exist_ok=True)
        (d / "server.jar").write_bytes(b"stub jar, not a server")
        return d / "server.jar"

    def cli(self, *extra, env=None, cwd=None):
        """Run main() with the stubs, returning its exit code. Restores env and cwd afterwards."""
        argv = [
            "--matrix", str(self.matrix),
            "--jar-dir", str(self.jar_dir),
            "--java", str(self.java),
            "--workdir", str(self.workdir),
            "--repo-root", str(self.repo),
            "--probe-arg", str(self.probe),
            "--probe-arg", "@PORT@",
            "--start-timeout", "10",
            "--probe-timeout", "20",
            "--stop-timeout", "3",
            *extra,
        ]
        saved_env = dict(os.environ)
        saved_cwd = os.getcwd()
        os.environ.update(self.env)
        os.environ.update(env or {})
        try:
            if cwd is not None:
                os.chdir(cwd)
            return rl.main(argv)
        finally:
            os.chdir(saved_cwd)
            os.environ.clear()
            os.environ.update(saved_env)

    def results(self):
        return json.loads((self.workdir / "results.json").read_text())["results"]

    def java_seen(self):
        return json.loads(self.java_out.read_text())

    def probe_seen(self):
        return json.loads(self.probe_out.read_text())


class ProtocolTable(unittest.TestCase):
    def test_every_matrix_protocol_is_in_the_adapter_table(self):
        adapter_dir = REPO / "crates" / "horizon-protocol" / "src" / "adapter"
        if not adapter_dir.is_dir():
            self.skipTest("repository adapter sources not present")
        found = set()
        for path in adapter_dir.glob("v*.rs"):
            for m in re.finditer(r"pub const PROTOCOL: i32 = (\d+);", path.read_text()):
                found.add(int(m.group(1)))
        version_rs = (REPO / "crates" / "horizon-core" / "src" / "version.rs").read_text()
        found.add(int(re.search(r"PROTOCOL_VERSION: i32 = (\d+);", version_rs).group(1)))
        cases = rl.load_matrix(TOOL / "matrix.json")
        for case in cases:
            self.assertIn(case["protocol"], found, case)
        self.assertEqual(len({c["protocol"] for c in cases}), len(cases), "one label per protocol")
        self.assertIn(rl.CURRENT_PROTOCOL, {c["protocol"] for c in cases})

    def test_probe_name_matches_the_repository_probe(self):
        src = REPO / "crates" / "horizon-protocol" / "examples" / "probe.rs"
        if not src.is_file():
            self.skipTest("repository probe not present")
        self.assertIn(f'let name = "{rl.PROBE_NAME}";', src.read_text())


class Identity(unittest.TestCase):
    def test_offline_uuid_is_md5_version3_like_the_repository_crypto(self):
        name = rl.PROBE_NAME
        digest = bytearray(hashlib.md5(f"OfflinePlayer:{name}".encode()).digest())
        # The same bit operations as crypto::offline_uuid (h[6] |= 0x30 on the high nibble, h[8] RFC variant).
        digest[6] = (digest[6] & 0x0F) | 0x30
        digest[8] = (digest[8] & 0x3F) | 0x80
        self.assertEqual(rl.offline_uuid(name), str(uuid.UUID(bytes=bytes(digest))))
        self.assertEqual(rl.offline_uuid(name)[14], "3")
        self.assertIn(rl.offline_uuid(name)[19], "89ab")

    def test_offline_uuid_is_not_the_namespace_uuid3_form(self):
        # Regression guard for the earlier harness, which used uuid3(NAMESPACE_OID, ...) and got a different UUID.
        wrong = str(uuid.uuid3(uuid.NAMESPACE_OID, "OfflinePlayer:" + rl.PROBE_NAME))
        self.assertNotEqual(rl.offline_uuid(rl.PROBE_NAME), wrong)


class Gates(Base):
    def test_no_eula_is_blocked_and_no_server_starts(self):
        self.make_jar()
        self.assertEqual(self.cli(), 2)
        r = self.results()[0]
        self.assertEqual(r["status"], "blocked")
        self.assertIn("EULA", r["reason"])
        self.assertFalse(self.java_out.exists(), "java must not start without owner consent")
        self.assertFalse(list(self.workdir.rglob("eula.txt")), "tool must not write eula.txt itself")

    def test_eula_gate_is_checked_before_a_relative_jar_is_used(self):
        base = self.tmp / "invoke"
        base.mkdir()
        self.make_jar(base=base / "jars")
        self.assertEqual(self.cli("--jar-dir", "jars", cwd=base), 2)
        self.assertFalse(self.java_out.exists())

    def test_eula_accepted_by_owner_writes_it_only_in_the_world_dir(self):
        self.make_jar()
        self.assertEqual(self.cli("--owner-accepts-eula"), 0)
        self.assertTrue(self.java_seen()["eula"])
        self.assertFalse((self.repo / "eula.txt").exists())

    def test_missing_jar_is_blocked(self):
        self.assertEqual(self.cli("--owner-accepts-eula"), 2)
        self.assertIn("not found", self.results()[0]["reason"])


class Paths(Base):
    def test_server_runs_in_its_world_and_the_probe_runs_in_the_repository_root(self):
        self.make_jar()
        self.assertEqual(self.cli("--owner-accepts-eula"), 0)
        java = self.java_seen()
        probe = self.probe_seen()
        self.assertEqual(pathlib.Path(probe["cwd"]).resolve(), self.repo.resolve())
        self.assertNotEqual(pathlib.Path(java["cwd"]).resolve(), self.repo.resolve())
        self.assertTrue(pathlib.Path(java["cwd"]).resolve().is_relative_to(self.workdir.resolve()))
        self.assertTrue((pathlib.Path(probe["cwd"]) / "Cargo.toml").is_file())

    def test_default_cargo_probe_runs_in_the_repository_root_with_absolute_argv(self):
        self.make_jar()
        bindir = self.tmp / "bin"
        bindir.mkdir()
        write_exec(bindir / "cargo", CARGO_STUB)
        cargo_out = self.tmp / "cargo.json"
        env = {"PATH": str(bindir) + os.pathsep + os.environ.get("PATH", ""),
               "CARGO_OUT": str(cargo_out)}
        # No --probe-arg here: the default argv is used.
        argv = ["--matrix", str(self.matrix), "--jar-dir", str(self.jar_dir), "--java", str(self.java),
                "--workdir", str(self.workdir), "--repo-root", str(self.repo), "--owner-accepts-eula",
                "--start-timeout", "10", "--stop-timeout", "3"]
        saved_env = dict(os.environ)
        os.environ.update(self.env)
        os.environ.update(env)
        try:
            self.assertEqual(rl.main(argv), 0)
        finally:
            os.environ.clear()
            os.environ.update(saved_env)
        cargo = json.loads(cargo_out.read_text())
        self.assertEqual(pathlib.Path(cargo["cwd"]).resolve(), self.repo.resolve())
        self.assertIn("protocol_probe", cargo["argv"])
        port = self.results()[0]["checks"]["port"]
        self.assertIn(f"127.0.0.1:{port}", cargo["argv"])

    def test_default_probe_is_refused_without_cargo_toml_in_the_repository_root(self):
        self.make_jar()
        (self.repo / "Cargo.toml").unlink()
        argv = ["--matrix", str(self.matrix), "--jar-dir", str(self.jar_dir), "--java", str(self.java),
                "--workdir", str(self.workdir), "--repo-root", str(self.repo), "--owner-accepts-eula"]
        saved = dict(os.environ)
        os.environ.update(self.env)
        try:
            self.assertEqual(rl.main(argv), 2)
        finally:
            os.environ.clear()
            os.environ.update(saved)
        self.assertIn("Cargo.toml", self.results()[0]["reason"])
        self.assertFalse(self.java_out.exists())

    def test_relative_jar_java_and_workdir_resolve_from_the_invocation_directory(self):
        invoke = self.tmp / "invoke"
        (invoke / "bin").mkdir(parents=True)
        shutil.copy(self.java, invoke / "bin" / "java-stub")
        self.make_jar(base=invoke / "jars")
        code = self.cli("--owner-accepts-eula", "--jar-dir", "jars", "--java", "bin/java-stub",
                        "--workdir", "out-rel", cwd=invoke)
        self.assertEqual(code, 0)
        self.assertTrue((invoke / "out-rel" / "results.json").is_file())
        java = self.java_seen()
        self.assertTrue(os.path.isabs(java["argv"][0]), java["argv"][0])
        self.assertEqual(pathlib.Path(java["argv"][0]).resolve(), (invoke / "bin" / "java-stub").resolve())
        rel = json.loads((invoke / "out-rel" / "results.json").read_text())["results"]
        self.assertEqual(rel[0]["status"], "pass", rel)

    def test_bare_java_name_is_resolved_on_path_to_an_absolute_path(self):
        self.make_jar()
        bindir = self.tmp / "bin2"
        bindir.mkdir()
        shutil.copy(self.java, bindir / "java")
        self.assertEqual(self.cli("--owner-accepts-eula", "--java", "java",
                                  env={"PATH": str(bindir)}), 0)
        self.assertTrue(os.path.isabs(self.java_seen()["argv"][0]))

    def test_missing_java_executable_is_a_usage_error(self):
        self.make_jar()
        self.assertEqual(self.cli("--owner-accepts-eula", "--java", str(self.tmp / "nope")), 1)


class Argv(Base):
    def test_shell_metacharacters_are_passed_literally_and_never_interpreted(self):
        self.make_jar()
        literal = "a;b$(echo hi)|c"
        self.assertEqual(self.cli("--owner-accepts-eula", "--probe-arg", literal), 0)
        self.assertIn(literal, self.probe_seen()["argv"])

    def test_non_loopback_target_is_refused_before_any_probe_runs(self):
        self.make_jar()
        self.assertEqual(self.cli("--owner-accepts-eula", "--probe-arg", "10.0.0.5:25565"), 1)
        self.assertFalse(self.probe_out.exists())

    def test_url_argument_is_refused(self):
        self.make_jar()
        self.assertEqual(self.cli("--owner-accepts-eula", "--probe-arg", "http://example.invalid/"), 1)

    def test_loopback_host_name_other_than_127_0_0_1_is_refused(self):
        self.make_jar()
        self.assertEqual(self.cli("--owner-accepts-eula", "--probe-arg", "localhost:25565"), 1)

    def test_protocol_flag_is_appended_only_for_older_servers(self):
        self.make_jar()
        self.assertEqual(self.cli("--owner-accepts-eula"), 0)
        self.assertNotIn("--server-protocol", self.probe_seen()["argv"])
        self.matrix.write_text(json.dumps({"cases": [{"label": "stub-1", "protocol": 766}]}))
        self.assertEqual(self.cli("--owner-accepts-eula"), 0)
        self.assertEqual(self.probe_seen()["argv"][-2:], ["--server-protocol", "766"])

    def test_bad_username_and_bad_jar_override_are_rejected(self):
        self.assertEqual(self.cli("--owner-accepts-eula", "--jar", "no-equals-sign"), 1)
        self.assertEqual(self.cli("--owner-accepts-eula", "--start-timeout", "0"), 1)

    def test_bad_label_in_matrix_raises(self):
        self.matrix.write_text(json.dumps({"cases": [{"label": "../evil", "protocol": 1}]}))
        with self.assertRaises(ValueError):
            rl.load_matrix(self.matrix)


class Plumbing(Base):
    def test_ok_stub_passes_and_records_hashes_and_whitelist(self):
        jar = self.make_jar()
        self.assertEqual(self.cli("--owner-accepts-eula"), 0)
        r = self.results()[0]
        self.assertEqual(r["status"], "pass", r)
        self.assertEqual(r["jar_sha256"], rl.sha256(jar))
        for key in ("started", "joined", "stopped_cleanly", "probes_ok"):
            self.assertTrue(r["checks"][key], key)
        whitelist = json.loads(self.java_seen()["whitelist"])
        self.assertEqual(whitelist, [{"uuid": rl.offline_uuid(rl.PROBE_NAME), "name": rl.PROBE_NAME}])

    def test_missing_join_marker_fails(self):
        self.make_jar()
        self.assertEqual(self.cli("--owner-accepts-eula", env={"STUB_MODE": "nojoin"}), 1)
        self.assertIn("join", self.results()[0]["reason"])

    def test_stop_timeout_is_reported_as_unclean_stop(self):
        self.make_jar()
        self.assertEqual(self.cli("--owner-accepts-eula", env={"STUB_MODE": "ignorestop"}), 1)
        self.assertFalse(self.results()[0]["checks"]["stopped_cleanly"])

    def test_no_done_marker_fails(self):
        self.make_jar()
        self.assertEqual(self.cli("--owner-accepts-eula", env={"STUB_MODE": "nodone"}), 1)
        self.assertIn("Done", self.results()[0]["reason"])

    def test_probe_decode_error_fails_even_with_exit_zero(self):
        self.make_jar()
        self.assertEqual(self.cli("--owner-accepts-eula",
                                  env={"PROBE_EXTRA": "configuration decode error in x: bad"}), 1)
        r = self.results()[0]
        self.assertIn("decode", r["reason"])
        self.assertEqual(r["checks"]["probe_decode_errors"], 1)

    def test_zero_chunk_batches_fails(self):
        self.make_jar()
        self.assertEqual(self.cli("--owner-accepts-eula", env={"PROBE_BATCHES": "0"}), 1)
        self.assertIn("chunks", self.results()[0]["reason"])

    def test_failing_probe_fails(self):
        self.make_jar()
        self.assertEqual(self.cli("--owner-accepts-eula", env={"PROBE_RC": "3"}), 1)
        self.assertIn("probe", self.results()[0]["reason"])

    def test_only_filter_selects_labels(self):
        self.make_jar()
        self.matrix.write_text(json.dumps({"cases": [
            {"label": "stub-1", "protocol": 777}, {"label": "other", "protocol": 776}]}))
        self.assertEqual(self.cli("--owner-accepts-eula", "--only", "stub-1"), 0)
        self.assertEqual([r["label"] for r in self.results()], ["stub-1"])

# These are process-output fixture assertions, NOT evidence of a Minecraft join.
STRICT_OUTPUT = f"""logged in as HorizonProbe {rl.offline_uuid(rl.PROBE_NAME)}
registry minecraft:dimension_type (4 entries)
registry minecraft:worldgen/biome (64 entries)
login: entity 7 in minecraft:overworld (dimension_fixture)
position [0.0, 64.0, 0.0] teleport 1
login                                 1
player_position                       1
level_chunk_with_light                4"""

class StrictReleaseMatrix(Base):
    def setUp(self):
        super().setUp()
        self.make_jar(label="1.20.3")
        self.matrix.write_text(json.dumps({"cases": [
            {"label": "1.20.3", "protocol": 765, "strict_release_evidence": True},
        ]}))
        self.env.update({"STUB_RELEASE": "1.20.3", "PROBE_EXTRA": STRICT_OUTPUT})

    def test_exact_five_releases_three_protocols_no_763(self):
        cases = rl.load_matrix(TOOL / "matrix-1.20.x.json")
        self.assertEqual([(c["label"], c["protocol"]) for c in cases],
                         [("1.20.2", 764), ("1.20.3", 765), ("1.20.4", 765),
                          ("1.20.5", 766), ("1.20.6", 766)])
        self.assertTrue(all(c["strict_release_evidence"] for c in cases))

    def test_duplicate_release_labels_fail(self):
        self.matrix.write_text(json.dumps({"cases": [
            {"label": "1.20.3", "protocol": 765}, {"label": "1.20.3", "protocol": 765},
        ]}))
        with self.assertRaisesRegex(ValueError, "duplicate label"):
            rl.load_matrix(self.matrix)

    def test_non_boolean_strict_flag_fails(self):
        self.matrix.write_text(json.dumps({"cases": [
            {"label": "1.20.3", "protocol": 765, "strict_release_evidence": "yes"},
        ]}))
        with self.assertRaisesRegex(ValueError, "strict_release_evidence"):
            rl.load_matrix(self.matrix)

    def test_all_markers_and_exact_release_pass_stub_only(self):
        self.assertEqual(self.cli("--owner-accepts-eula"), 0)
        r = self.results()[0]
        self.assertTrue(r["checks"]["release_matches"])
        self.assertTrue(all(r["checks"]["probes"][0]["positive"].values()))
        self.assertTrue(pathlib.Path(r["checks"]["probes"][0]["output_log"]).exists())
        self.assertEqual(self.probe_seen()["argv"][-2:], ["--server-protocol", "765"])

    def test_same_protocol_wrong_release_fails(self):
        self.assertEqual(self.cli("--owner-accepts-eula", env={"STUB_RELEASE": "1.20.4"}), 1)
        self.assertIn("release", self.results()[0]["reason"])

    def test_no_release_marker_fails(self):
        self.assertEqual(self.cli("--owner-accepts-eula", env={"STUB_RELEASE": ""}), 1)
        self.assertFalse(self.results()[0]["checks"]["release_matches"])

    def test_chunk_batch_only_is_not_a_join_pass(self):
        self.assertEqual(self.cli("--owner-accepts-eula", env={"PROBE_EXTRA": ""}), 1)
        self.assertIn("positive-evidence", self.results()[0]["reason"])

    def test_missing_position_marker_fails(self):
        self.assertEqual(self.cli("--owner-accepts-eula",
                                  env={"PROBE_EXTRA": STRICT_OUTPUT.replace("position [", "not position [")}), 1)
        evidence = self.results()[0]["checks"]["probes"][0]["positive"]
        self.assertFalse(evidence["position"])

    def test_empty_biome_registry_fails(self):
        self.assertEqual(self.cli("--owner-accepts-eula",
                                  env={"PROBE_EXTRA": STRICT_OUTPUT.replace("(64 entries)", "(0 entries)")}), 1)
        self.assertFalse(self.results()[0]["checks"]["probes"][0]["positive"]["biome_registry"])

    def test_stderr_decode_error_fails(self):
        self.assertEqual(self.cli("--owner-accepts-eula", env={"PROBE_STDERR": "decode error fixture"}), 1)
        self.assertIn("decode", self.results()[0]["reason"])

    def test_strict_case_remains_gated_without_owner_confirmation(self):
        self.assertEqual(self.cli(), 2)
        self.assertIn("EULA", self.results()[0]["reason"])
        self.assertFalse(self.java_out.exists())
        self.assertFalse(self.probe_out.exists())


if __name__ == "__main__":
    unittest.main()
