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
STAMP = re.compile(r"^(\d\d-\d\d \d\d:\d\d:\d\d)(?:\.\d+)?\b")


def parse(lines, since=None, until=None):
    """Return windows, deduplicating exported app/logcat copies when timestamped.

    Bounds use log timestamps (MM-DD HH:MM:SS), inclusive. Unstamped lines
    cannot be filtered or reliably deduplicated. Identical messages in the
    same second are counted once; the app emits at most one window per second.
    """
    seen = set()
    for line in lines:
        if PREFIX not in line:
            continue
        timestamp = STAMP.match(line)
        stamp = timestamp.group(1) if timestamp else None
        if (since or until) and (stamp is None or (since and stamp < since) or (until and stamp > until)):
            continue
        tail = line.split(PREFIX, 1)[1].strip()
        fields = {key: float(value) for key, value in PAIR.findall(tail)}
        if "frame" not in fields:
            continue
        if stamp is not None:
            identity = (stamp, tail)
            if identity in seen:
                continue
            seen.add(identity)
        yield fields


def summary(lines, since=None, until=None):
    windows = list(parse(lines, since, until))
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
    parser.add_argument("--since", help="inclusive log timestamp, e.g. '12-01 22:45:20'")
    parser.add_argument("--until", help="inclusive log timestamp, e.g. '12-01 22:47:00'")
    args = parser.parse_args()
    for bound in (args.since, args.until):
        if bound is not None and not re.fullmatch(r"\d\d-\d\d \d\d:\d\d:\d\d", bound):
            parser.error("timestamps must have format MM-DD HH:MM:SS")
    if args.since and args.until and args.since > args.until:
        parser.error("--since must not be after --until")
    for path in args.logs:
        try:
            with path.open(encoding="utf-8", errors="replace") as f:
                count, result = summary(f, args.since, args.until)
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
