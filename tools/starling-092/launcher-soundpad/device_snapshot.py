#!/usr/bin/env python3
"""Read-only local Android inspection for an already-installed Starling preview."""
import argparse
import os
import re
import shlex
import subprocess
import sys


def command(adb, *args):
    return subprocess.run([*adb, "shell", shlex.join(args)],
                          check=True, text=True, capture_output=True, timeout=8).stdout


def parse_app_state(package, pkg_dump, acts, recent, services, processes, notifications):
    package_form = re.compile(r"(?<![\w.])" + re.escape(package) + r"(?=/|:|\s|\]|}|,|$)")
    app_line = lambda line: bool(package_form.search(line))
    version = re.search(r"\bversionCode=(\d+)", pkg_dump)
    return {
        "version_code": version[1] if version else "unavailable",
        "resumed": [
            line.strip() for line in acts.splitlines()
            if "resumed" in line.lower() and app_line(line)
        ],
        "activity_records": [
            match[1] for line in acts.splitlines()
            if (match := re.search(r"\bHist\s+#\d+:\s*(ActivityRecord\{[^}]+\})", line))
            and app_line(match[1])
        ],
        "recents": [
            match[1] for line in recent.splitlines()
            if (match := re.search(r"\bRecent\s+#\d+:\s*(Task\{[^}]+\})", line))
            and app_line(match[1])
        ],
        "processes": [line.strip() for line in processes.splitlines() if app_line(line)],
        "service_records": [
            match[0] for line in services.splitlines()
            if (match := re.search(r"ServiceRecord\{[^}]+}", line)) and app_line(match[0])
        ],
        "foreground_flags": [
            line.strip() for line in services.splitlines() if "isForeground=" in line
        ],
        "notifications": [
            line.strip() for line in notifications.splitlines()
            if re.search(r"\|" + re.escape(package) + r"\|", line)
        ],
    }


def self_test():
    package = "io.github.juanluci.starling.preview"
    out = parse_app_state(
        package, "versionCode=28 minSdk=26",
        f"mResumedActivity: ActivityRecord{{aaa u0 {package}/.GameActivity t1}}\n"
        f"* Hist #0: ActivityRecord{{aaa u0 {package}/.GameActivity t1}}\n"
        f"* Hist #1: ActivityRecord{{aaa u0 {package}.other/.GameActivity t1}}\n",
        f"* Recent #0: Task{{aaa #1 A=1000:{package}}}",
        f"* ServiceRecord{{bbb u0 {package}/.GameBackgroundService}}\n isForeground=true",
        f"  30 {package}\n  31 {package}:launcher\n  32 {package}.other",
        f"0|{package}|1|null|1000\n0|other.app|1|null|1000",
    )
    assert out["version_code"] == "28"
    assert len(out["resumed"]) == len(out["activity_records"]) == len(out["recents"]) == 1
    assert len(out["processes"]) == 2
    assert len(out["service_records"]) == len(out["foreground_flags"]) == len(out["notifications"]) == 1
    print("Synthetic activity/service/notification parser checks passed.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--adb", default=os.environ.get("ADB", "adb"))
    parser.add_argument("--serial")
    parser.add_argument("--package", default="io.github.juanluci.starling.preview")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return 0
    adb = [args.adb] + (["-s", args.serial] if args.serial else [])
    pkg = args.package
    try:
        if command(adb, "getprop", "sys.boot_completed").strip() != "1":
            print("INCONCLUSIVE: Android has not finished starting.", file=sys.stderr)
            return 2
        try:
            notifications = command(adb, "cmd", "notification", "list")
        except subprocess.SubprocessError:
            notifications = "[listing unavailable]"
        state = parse_app_state(
            pkg, command(adb, "dumpsys", "package", pkg),
            command(adb, "dumpsys", "activity", "activities"),
            command(adb, "dumpsys", "activity", "recents"),
            command(adb, "dumpsys", "activity", "services", pkg),
            command(adb, "ps", "-A", "-o", "PID,NAME"),
            notifications,
        )
        print(f"Package: {pkg}, version code: {state.pop('version_code')}")
        if notifications == "[listing unavailable]":
            print("Notification listing unavailable; inspect the shade manually.")
        for key, lines in state.items():
            print(f"{key}:")
            for line in lines:
                print(f"  {line}")
            if not lines:
                print("  (none observed)")
        print("Match with the visible UI and repeat after any restart or task transition.")
        return 0
    except (OSError, subprocess.SubprocessError) as err:
        print(f"INCONCLUSIVE: {err}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
