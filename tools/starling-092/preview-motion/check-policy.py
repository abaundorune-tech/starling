#!/usr/bin/env python3
"""Run the actual motion controller module, not a model of its arithmetic."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

gfx = Path(sys.argv[1]).resolve() / "crates/sunrise-client-render/src/gfx"
with tempfile.TemporaryDirectory(prefix="motion-policy-") as tmp:
    runner = Path(tmp)/"policy.rs"
    binary = Path(tmp)/"policy"
    runner.write_text("".join(
        f'#[path = {json.dumps(str(gfx/(name+".rs")), ensure_ascii=False)}] mod {name};\n'
        for name in ("motion_focus", "motion_probe")
    ))
    subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2024", "-A", "dead_code",
                    "--test", str(runner), "-o", str(binary)], check=True)
    listing = subprocess.check_output([str(binary), "--list"], text=True)
    if not all(f"{m}::tests::" in listing for m in ("motion_focus", "motion_probe")):
        raise SystemExit("Expected motion controller tests")
    subprocess.run([str(binary)], check=True)

