#!/usr/bin/env python3
"""Check the install requirements and native dependencies of the built APK."""
import argparse
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
from zipfile import ZipFile


def check_manifest(badging):
    if not re.search(r"uses-gl-es: '0x0*30000'", badging):
        raise SystemExit("the APK must declare OpenGL ES 3.0")
    if re.search(r"uses-feature: name='android\.hardware\.vulkan\.", badging):
        raise SystemExit("the APK requires Vulkan for installation")
    if "uses-feature-not-required: name='android.hardware.vulkan.version'" not in badging:
        raise SystemExit("missing optional Vulkan version feature")


def check_native(apk):
    # A direct ELF dependency can prevent Android from opening the activity
    # library even if wgpu was configured to create a GL-only instance.
    with ZipFile(apk) as archive, tempfile.TemporaryDirectory() as work:
        libraries = [n for n in archive.namelist() if n.startswith("lib/") and n.endswith(".so")]
        if not any(n.endswith(("/libsunrise_android.so", "/libhorizon_android.so")) for n in libraries):
            raise SystemExit("missing Starling Android library")
        candidate = Path(work) / "library.so"
        for name in libraries:
            with archive.open(name) as source, candidate.open("wb") as target:
                shutil.copyfileobj(source, target)
            dynamic = subprocess.check_output(["readelf", "-dW", candidate], text=True)
            if re.search(r"\(NEEDED\).*\[libvulkan\.so(?:\.\d+)*\]", dynamic):
                raise SystemExit(f"{name} links directly to the Vulkan loader")
    return len(libraries)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("apk", type=Path)
    parser.add_argument("--aapt", type=Path, default=Path(os.environ.get("ANDROID_HOME", ".")) /
                        "build-tools/35.0.0/aapt")
    args = parser.parse_args()
    badging = subprocess.check_output([args.aapt, "dump", "badging", args.apk], text=True)
    check_manifest(badging)
    count = check_native(args.apk)
    print(f"OpenGL ES 3.0, Vulkan optional, {count} native libraries checked")


if __name__ == "__main__":
    main()
