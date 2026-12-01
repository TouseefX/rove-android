#!/usr/bin/env python3
"""Summarize live section timing windows in Android logcat files.

Usage: python3 tools/probes/live-log-summary.py before.txt after.txt
Windows are the application's reported averages, not individual frame samples.
These scopes nest/overlap, include waits, and are not GPU timings; never add them.
Compare the same device, scene, camera and workload after warm-up.
"""

import argparse
import re
import statistics
import sys
from collections import defaultdict
from pathlib import Path

PREFIX = "Live: section wall ms/frame (nested, may include worker, not GPU):"
PAIR = re.compile(r"\b([a-zA-Z][a-zA-Z0-9_]*)=(-?\d+(?:\.\d+)?)\b")


def parse(lines):
    """Return each reported window; ignore unrelated and malformed log lines."""
    for line in lines:
        if PREFIX not in line:
            continue
        tail = line.split(PREFIX, 1)[1]
        fields = {key: float(value) for key, value in PAIR.findall(tail)}
        if "frame" in fields:
            yield fields


def summary(lines):
    windows = list(parse(lines))
    values = defaultdict(list)
    for window in windows:
        for key, value in window.items():
            values[key].append(value)
    return len(windows), {
        key: (len(v), statistics.median(v), max(v)) for key, v in values.items()
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("logs", nargs="+", type=Path)
    args = parser.parse_args()
    for path in args.logs:
        try:
            with path.open(encoding="utf-8", errors="replace") as f:
                count, result = summary(f)
        except OSError as exc:
            print(f"{path}: {exc}", file=sys.stderr)
            return 1
        print(f"\n{path}: {count} timing windows")
        if not count:
            print("  No live section timings found; capture a live session log.")
            continue
        print("  section                       windows  median ms  max ms")
        for key, (n, median, maximum) in sorted(result.items(), key=lambda item: (-item[1][1], item[0])):
            print(f"  {key:29} {n:7} {median:10.1f} {maximum:7.1f}")
    print("\nWindow averages, not per-frame percentiles. Scopes overlap; do not add. Not GPU time.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
