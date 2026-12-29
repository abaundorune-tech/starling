#!/usr/bin/env python3
"""Apply once to the generated 0.9.2 Preview, after fullscreen46."""
import pathlib
import subprocess
import sys

source = pathlib.Path(sys.argv[1]).resolve()
diff = pathlib.Path(__file__).resolve().with_name("profiles-soundpad.diff")
git = ["git", "-C", str(source), "apply", "--whitespace=nowarn"]
if subprocess.run([*git, "--reverse", "--check", str(diff)], stderr=subprocess.DEVNULL).returncode:
    subprocess.run([*git, "--check", str(diff)], check=True)
    subprocess.run([*git, str(diff)], check=True)
    print("Preview 46 profiles and Soundpad applied")
else:
    print("Preview 46 profiles and Soundpad already applied")
