#!/usr/bin/env python3
"""Read-only on-device presentation smoke test for Starling's native launcher layer."""
import argparse
import math
import os
import shlex
import subprocess
import sys
import time

UNKNOWN_NS = (1 << 63) - 1


def parse_latency(output):
    """AOSP FrameTracker: refresh period, then desired / actual / ready timestamps."""
    lines = output.splitlines()
    if not lines or not lines[0].strip().isdigit():
        raise ValueError("SurfaceFlinger did not supply a refresh-period header")
    timestamps = set()
    for line in lines[1:]:
        cols = line.split()
        if len(cols) != 3 or not all(col.isdecimal() for col in cols):
            continue
        _, actual, _ = map(int, cols)
        if 0 < actual < UNKNOWN_NS:
            timestamps.add(actual)
    return int(lines[0].strip()), sorted(timestamps)


def compare(before, after):
    if not before or not after:
        raise ValueError("no valid presents: wrong layer, halted app, or unsupported OEM dump")
    if after[-1] < before[-1]:
        raise ValueError("frame history reset; repeat on the same live surface")
    return [stamp for stamp in after if stamp > before[-1]], after[0] > before[-1]


def percentile(samples, ratio):
    return sorted(samples)[math.ceil(len(samples) * ratio) - 1]


def shell(adb, *args):
    return subprocess.run(
        [*adb, "shell", shlex.join(args)],
        capture_output=True, check=True, text=True, timeout=8,
    ).stdout


def self_test():
    assert parse_latency(
        "16666667\n0 0 0\n20 31 22\n20 31 22\n60 9223372036854775807 70\n30 41 22\n"
    ) == (16666667, [31, 41])
    assert parse_latency("0\n0 0 0\n") == (0, [])
    assert compare([10, 20], [10, 20]) == ([], False)
    assert compare([10, 20], [20, 30]) == ([30], False)
    assert compare([10, 20], [30, 40]) == ([30, 40], True)
    for before, after in [([], []), ([10], []), ([20], [10])]:
        try:
            compare(before, after)
        except ValueError:
            pass
        else:
            raise AssertionError("an unsupported/reset surface should be inconclusive")
    assert percentile([30, 10, 20], 0.95) == 30
    print("Presentation parser self-tests passed.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["layers", "idle", "active", "self-test"])
    parser.add_argument("--adb", default=os.environ.get("ADB", "adb"))
    parser.add_argument("--serial", help="adb device serial (needed if multiple devices connected)")
    parser.add_argument("--match", default="io.github.juanluci.starling",
                        help="substring to filter layer names in layers mode")
    parser.add_argument("--layer", help="exact live buffer-layer name printed in layers mode")
    parser.add_argument("--seconds", type=float, help="sample duration (idle 10s; active 1.5s)")
    parser.add_argument("--idle-limit", type=int, default=2,
                        help="maximum allowed new idle presents (default 2)")
    args = parser.parse_args()
    if args.mode == "self-test":
        self_test()
        return 0
    adb = [args.adb] + (["-s", args.serial] if args.serial else [])
    duration = args.seconds if args.seconds is not None else (10.0 if args.mode == "idle" else 1.5)
    if not math.isfinite(duration) or duration <= 0 or args.idle_limit < 0:
        parser.error("sample duration must be positive and idle limit non-negative")
    try:
        def layers():
            return shell(adb, "dumpsys", "SurfaceFlinger", "--list").splitlines()

        if args.mode == "layers":
            matches = [name for name in layers() if args.match.lower() in name.lower()]
            if not matches:
                raise ValueError("no matching live layers; open the launcher and check its package ID")
            print("\n".join(matches))
            return 0
        if not args.layer:
            parser.error("--layer must identify the exact live native buffer layer (see layers)")
        if args.layer not in layers():
            raise ValueError("specified layer is not live")

        def latency():
            return parse_latency(shell(adb, "dumpsys", "SurfaceFlinger", "--latency", args.layer))

        _, base = latency()
        if not base:
            raise ValueError("no valid presents before sample; try the actual SurfaceView/BLAST layer")
        print(
            f"Sampling for {duration:g}s. "
            + ("Leave the foreground launcher untouched." if args.mode == "idle"
               else "Trigger one transition or scroll now."),
            flush=True,
        )
        time.sleep(duration)
        refresh, end = latency()
        if args.layer not in layers():
            raise ValueError("surface was replaced during the sample")
        newer, lost_overlap = compare(base, end)
        count = len(newer)
        qualifier = "at least " if lost_overlap else ""
        print(f"Observed {qualifier}{count} new presents.")
        if args.mode == "idle":
            if count > args.idle_limit:
                print(f"FAIL: idle budget is {args.idle_limit} new presents.")
                return 1
            if lost_overlap:
                raise ValueError("lost the overlapping frame history; idle result not conclusive")
            print("PASS: numerical idle budget met; confirm active sample works on the same layer.")
            return 0
        if not count:
            raise ValueError("no new presents: interaction was missed or this is not the active layer")
        gaps = [(b - a) / 1e6 for a, b in zip(newer, newer[1:])]
        if gaps:
            p50, p95 = (percentile(gaps, p) for p in (0.50, 0.95))
            print(f"Present intervals (ms): p50 {p50:.2f}, p95 {p95:.2f}, max {max(gaps):.2f}.")
        if refresh > 0:
            print(f"SurfaceFlinger report period: {refresh / 1e6:.2f} ms (not a jank label).")
        if lost_overlap:
            print("History may have wrapped; use a shorter interaction sample for precise counts.")
        return 0
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        print(f"INCONCLUSIVE: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
