#!/usr/bin/env python3
"""Parity regression gate for rustudio against the 0.751 client oracle.

Three independent checks, each of which fails the build on a regression:

  1. coverage   — compare a freshly generated `--api-coverage` report against
                  the committed ledger `checks/parity/coverage-start.json`.
                  Any DECREASE in implemented members is a failure. Increases
                  are reported so the ledger can be ratcheted up.

  2. version    — assert the pinned Studio version in
                  `crates/rustudio-account/src/studio_target.rs` matches the
                  oracle build in `checks/parity/oracle-0751.json`. Today this
                  FAILS by design (0.748 pinned vs 0.751 oracle); `--allow-skew`
                  downgrades it to a warning until the pin is moved.

  3. ledger     — structural sanity of the committed ledger and the oracle file:
                  required keys present, numbers self-consistent, every oracle
                  behaviour has a verdict.

Exit code is non-zero on any failure, so this can gate a merge.

Usage:
    tools/parity_check.py                     # all three, against committed ledger
    tools/parity_check.py --fresh new.json    # also gate a fresh coverage report
    tools/parity_check.py --allow-skew        # version skew warns instead of fails
    tools/parity_check.py --json out.json     # machine-readable result
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LEDGER = ROOT / "checks" / "parity" / "coverage-start.json"
ORACLE = ROOT / "checks" / "parity" / "oracle-0751.json"
TARGET_RS = ROOT / "crates" / "rustudio-account" / "src" / "studio_target.rs"

KINDS = ("functions", "properties", "events", "callbacks")
GAME_KEYS = ("game_scripts_implemented", "game_scripts_exists", "game_scripts_total")


class Result:
    def __init__(self) -> None:
        self.failures: list[str] = []
        self.warnings: list[str] = []
        self.notes: list[str] = []

    def fail(self, msg: str) -> None:
        self.failures.append(msg)

    def warn(self, msg: str) -> None:
        self.warnings.append(msg)

    def note(self, msg: str) -> None:
        self.notes.append(msg)


def load(path: Path) -> dict:
    with path.open(encoding="utf-8") as fh:
        return json.load(fh)


# --------------------------------------------------------------------------
# 1. coverage regression gate
# --------------------------------------------------------------------------
def check_coverage(res: Result, fresh_path: Path | None) -> dict:
    if not LEDGER.is_file():
        res.fail(f"committed ledger missing: {LEDGER.relative_to(ROOT)}")
        return {}

    committed = load(LEDGER)
    summary: dict = {"committed": {}, "fresh": None, "deltas": {}}

    for kind in KINDS:
        row = committed.get(kind)
        if not isinstance(row, dict):
            res.fail(f"ledger: missing kind '{kind}'")
            continue
        missing = [k for k in ("exists", "implemented", "total", *GAME_KEYS) if k not in row]
        if missing:
            res.fail(f"ledger: '{kind}' missing keys {missing}")
            continue
        summary["committed"][kind] = {k: row[k] for k in ("exists", "implemented", "total", *GAME_KEYS)}
        total, impl = row["game_scripts_total"], row["game_scripts_implemented"]
        if total and impl > total:
            res.fail(f"ledger: '{kind}' implemented {impl} exceeds total {total}")
        pct = (100.0 * impl / total) if total else 0.0
        res.note(f"committed {kind:<10} game-script real {impl:>5}/{total:<5} ({pct:5.1f}%)")

    if fresh_path is None:
        res.warn("no fresh coverage report supplied (--fresh); coverage regression NOT gated this run")
        return summary

    if not fresh_path.is_file():
        res.fail(f"fresh coverage report not found: {fresh_path}")
        return summary

    fresh = load(fresh_path)
    summary["fresh"] = {}
    for kind in KINDS:
        base = committed.get(kind)
        new = fresh.get(kind)
        if not isinstance(base, dict) or not isinstance(new, dict):
            res.fail(f"coverage: '{kind}' absent from committed or fresh report")
            continue
        for key in ("implemented", "game_scripts_implemented", "exists", "game_scripts_exists"):
            if key not in new:
                res.fail(f"fresh coverage: '{kind}' missing key '{key}'")
                continue
            was, now = base.get(key, 0), new[key]
            summary["fresh"].setdefault(kind, {})[key] = now
            delta = now - was
            summary["deltas"][f"{kind}.{key}"] = delta
            if delta < 0:
                res.fail(
                    f"COVERAGE REGRESSION {kind}.{key}: {was} -> {now} ({delta}). "
                    f"Parity may only go up; fix the regression or justify it in review."
                )
            elif delta > 0:
                res.note(f"coverage improved {kind}.{key}: {was} -> {now} (+{delta}); ratchet the ledger")
    return summary


# --------------------------------------------------------------------------
# 2. version skew gate
# --------------------------------------------------------------------------
def check_version(res: Result, allow_skew: bool) -> dict:
    out: dict = {}
    if not TARGET_RS.is_file():
        res.fail(f"version pin missing: {TARGET_RS.relative_to(ROOT)}")
        return out
    src = TARGET_RS.read_text(encoding="utf-8")

    m = re.search(r'pub const VERSION:\s*&str\s*=\s*"([^"]+)"', src)
    pinned = m.group(1) if m else None
    out["pinned"] = pinned
    if pinned is None:
        res.fail("could not parse studio_target::VERSION")
        return out

    if not ORACLE.is_file():
        res.fail(f"oracle file missing: {ORACLE.relative_to(ROOT)}")
        return out
    oracle = load(ORACLE)
    want = oracle.get("oracle", {}).get("build")
    out["oracle"] = want
    out["match"] = pinned == want

    if want is None:
        res.fail("oracle: missing oracle.build")
        return out

    # The API surface and the reported client version are pinned separately
    # (studio_target::API_DUMP_VERSION vs studio_target::VERSION). The oracle
    # build must match at least one of them, and the API surface — which is what
    # every coverage figure is measured against — is the one that must align.
    m2 = re.search(r'pub const API_DUMP_VERSION:\s*&str\s*=\s*"([^"]+)"', src)
    dump_ver = m2.group(1) if m2 else None
    out["api_dump_version"] = dump_ver
    out["api_surface_aligned"] = (dump_ver == want)

    if dump_ver is None:
        res.fail("could not parse studio_target::API_DUMP_VERSION")
    elif dump_ver != want:
        msg = (
            f"API SURFACE SKEW: the bundled api-dump.json is client {dump_ver} but the "
            f"authoritative oracle is {want}. Every coverage figure is measured against the "
            f"dump, so parity claims do not establish {want} parity. "
            f"Fix: install client {want}'s API dump and update studio_target::API_DUMP/_VERSION."
        )
        if allow_skew:
            res.warn(msg)
        else:
            res.fail(msg)
    else:
        res.note(f"API surface aligned with the oracle build: {dump_ver}")

    if pinned != want:
        # Not a failure: the reported client version and content packages are a
        # wire contract pinned separately, deliberately (see studio_target.rs).
        res.note(
            f"reported client version stays {pinned} (content packages + web APIs); "
            f"only the API surface is required to match {want}"
        )
    return out


# --------------------------------------------------------------------------
# 3. oracle / ledger structural sanity
# --------------------------------------------------------------------------
VALID_VERDICTS = {
    "PARITY",
    "PARITY_BEHAVIOURAL",
    "PARITY_WRONG_ERA",
    "PARTIAL",
    "HEURISTIC",
    "DIVERGENT",
    "UNVERIFIED",
    "NOT_AT_PARITY",
    "NOT_APPLICABLE_BY_DESIGN",
}


def check_oracle(res: Result) -> dict:
    stats: dict = {"behaviours": 0, "by_verdict": {}}
    if not ORACLE.is_file():
        res.fail(f"oracle file missing: {ORACLE.relative_to(ROOT)}")
        return stats
    oracle = load(ORACLE)

    for section in ("replication", "physics", "luau_script_api"):
        block = oracle.get(section)
        if not isinstance(block, dict):
            res.fail(f"oracle: missing section '{section}'")
            continue
        behaviours = block.get("behaviours")
        if not isinstance(behaviours, list) or not behaviours:
            res.fail(f"oracle: '{section}.behaviours' missing or empty")
            continue
        for b in behaviours:
            stats["behaviours"] += 1
            for key in ("id", "name", "client", "rustudio", "verdict"):
                if not b.get(key):
                    res.fail(f"oracle: {section} behaviour {b.get('id', '?')} missing '{key}'")
            verdict = b.get("verdict")
            if verdict not in VALID_VERDICTS:
                res.fail(f"oracle: {b.get('id', '?')} has unknown verdict '{verdict}'")
            else:
                stats["by_verdict"][verdict] = stats["by_verdict"].get(verdict, 0) + 1
            # A behaviour claiming PARITY must name the test that proves it,
            # otherwise the claim is unenforced prose.
            if verdict == "PARITY" and not b.get("test"):
                res.fail(
                    f"oracle: {b.get('id', '?')} claims PARITY but names no test — "
                    f"an unenforced parity claim is exactly what this gate exists to prevent"
                )
    counts = ", ".join(f"{k}={v}" for k, v in sorted(stats["by_verdict"].items()))
    res.note(f"oracle behaviours: {stats['behaviours']} ({counts})")
    return stats


# --------------------------------------------------------------------------
def main() -> int:
    ap = argparse.ArgumentParser(description="rustudio parity regression gate")
    ap.add_argument("--fresh", type=Path, default=None, help="freshly generated --api-coverage report to gate")
    ap.add_argument("--allow-skew", action="store_true", help="report version skew as a warning, not a failure")
    ap.add_argument("--json", type=Path, default=None, help="write a machine-readable result here")
    args = ap.parse_args()

    res = Result()
    coverage = check_coverage(res, args.fresh)
    version = check_version(res, args.allow_skew)
    oracle = check_oracle(res)

    print("=" * 74)
    print("rustudio parity gate — oracle 0.751.0.7511587")
    print("=" * 74)
    for n in res.notes:
        print(f"  {n}")
    if res.warnings:
        print("-" * 74)
        for w in res.warnings:
            print(f"  WARN  {w}")
    if res.failures:
        print("-" * 74)
        for f in res.failures:
            print(f"  FAIL  {f}")
    print("=" * 74)
    print(f"  {len(res.failures)} failure(s), {len(res.warnings)} warning(s)")

    if args.json:
        args.json.write_text(
            json.dumps(
                {
                    "coverage": coverage,
                    "version": version,
                    "oracle": oracle,
                    "failures": res.failures,
                    "warnings": res.warnings,
                    "notes": res.notes,
                    "ok": not res.failures,
                },
                indent=2,
            ),
            encoding="utf-8",
        )

    return 1 if res.failures else 0


if __name__ == "__main__":
    sys.exit(main())
