#!/usr/bin/env python3
"""Check that the only changes to prepared Preview 35 are the reviewed deltas."""
from pathlib import Path
import hashlib
import json
import os
import stat
import sys


def require(value, message):
    if not value:
        raise SystemExit(message)


def inventory(root):
    files = {}
    for here, dirs, names in os.walk(root, followlinks=False):
        for entry in names + dirs:
            p = Path(here) / entry
            key = p.relative_to(root).as_posix()
            kind = p.lstat().st_mode
            if stat.S_ISLNK(kind):
                files[key] = "symlink:" + os.readlink(p)
            elif stat.S_ISREG(kind):
                with p.open("rb") as f:
                    digest = hashlib.file_digest(f, "sha256").hexdigest()
                files[key] = ("x:" if kind & 0o111 else "-:") + digest
            elif not stat.S_ISDIR(kind):
                raise SystemExit(f"Unexpected special file: {key}")
    return files


def delta(before, after):
    return {f: [before.get(f), after.get(f)]
            for f in sorted(before.keys() | after.keys()) if before.get(f) != after.get(f)}


def verify(a, b):
    gradle = "packaging/android/build_apk.py"
    source = (a / gradle).read_bytes()
    require(source.count(b"\nVERSION_CODE = 35\n") == 1, "Expected Preview 35 source")
    require((b / gradle).read_bytes() == source.replace(b"\nVERSION_CODE = 35\n", b"\nVERSION_CODE = 36\n"),
            "Only the Android version code may change in build_apk.py")
    changes = delta(inventory(a), inventory(b))
    allowed = json.loads(Path(__file__).with_name("changes.json").read_text(encoding="utf-8"))
    require(changes == allowed,
            "Delta mismatch: " + ", ".join(sorted(f for f in changes.keys() | allowed.keys()
                                                   if changes.get(f) != allowed.get(f))))
    for f, (base, new) in changes.items():
        require(new and new.startswith("-:") or (f == gradle and new and new.startswith("x:")),
                f"Executable or removed source: {f}")
        require(f == gradle or f.startswith("crates/") and f.endswith((".rs", ".wgsl", ".json")),
                f"Unexpected render overlay file: {f}")
    print(f"Preview 36: {len(changes)} exact changed files; Android manifest, Java, lockfile, "
          "notices, and all other source content preserved.")


if __name__ == "__main__":
    require(len(sys.argv) == 3, "Usage: verify-source.py PREVIEW35 EFFECTIVE_PREVIEW36")
    verify(Path(sys.argv[1]), Path(sys.argv[2]))

