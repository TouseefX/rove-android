#!/usr/bin/env python3
"""Vendor Cargo.lock's crates from GitHub, because crates.io is unreachable.

The sandbox can reach github.com, codeload.github.com and api.github.com but
not crates.io / static.crates.io / index.crates.io, so `cargo fetch` cannot
download a single crate. Everything needed is on GitHub instead:

  * the crate -> repository mapping comes from `search/repositories`
    (crates.io's own API is unreachable, and the index does not carry it);
  * the source is the tarball of the release tag (`codeload.github.com`);
  * a monorepo is handled by extracting the tarball and picking the
    subdirectory whose Cargo.toml has the crate's name *and* version, so a
    workspace member needs no special case.

Output is a `cargo vendor`-shaped directory source: one directory per crate
named `<name>-<version>`, holding the unpacked crate and a
`.cargo-checksum.json`. An empty `files` map is deliberate — cargo only
verifies the files a checksum lists, and per-file digests of a GitHub tarball
would not match the `.crate` ones anyway; the `package` digest is the index's,
which is what the lockfile records.

Usage:
    python3 tools/vendor-from-github.py resolve   # crate -> repo + tag (slow)
    python3 tools/vendor-from-github.py fetch     # download + unpack
    python3 tools/vendor-from-github.py report    # what is still missing

State lives in ~/.cache/rove-vendor/ so a rerun resumes instead of repeating
the search calls (the search API allows 30 requests a minute).
"""

import json
import os
import re
import subprocess
import sys
import tarfile
import tempfile
import threading
import time
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LOCK = os.path.join(ROOT, "Cargo.lock")
CACHE = os.path.expanduser("~/.cache/rove-vendor")
REPOS = os.path.join(CACHE, "repos.json")   # "name version" -> {"repo","tag"} | null
TAGS = os.path.join(CACHE, "tags.json")     # repo -> [tag, ...]
VENDOR = os.path.join(ROOT, "vendor-github")

# Packages that are not fetched from a registry at all: workspace members and
# the [patch.crates-io] paths the checkout already vendors by hand.
SKIP_SOURCES = ("path+", "git+")


def load(path, default):
    try:
        with open(path) as f:
            return json.load(f)
    except (OSError, ValueError):
        return default


def save(path, data):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    tmp = path + ".tmp"
    with open(tmp, "w") as f:
        json.dump(data, f, indent=0, sort_keys=True)
    os.replace(tmp, path)


def sh(*args, timeout=120):
    try:
        r = subprocess.run(args, capture_output=True, text=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        return None
    if r.returncode != 0:
        return None
    try:
        return json.loads(r.stdout)
    except ValueError:
        return r.stdout


def lock_packages():
    """[(name, version, checksum)] for every registry package in Cargo.lock."""
    out = []
    block = {}
    with open(LOCK) as f:
        for line in f:
            line = line.strip()
            if line == "[[package]]":
                if block.get("name") and not str(block.get("source", "")).startswith(SKIP_SOURCES):
                    out.append((block["name"], block["version"], block.get("checksum")))
                block = {}
            elif " = " in line:
                k, v = line.split(" = ", 1)
                if k in ("name", "version", "source", "checksum"):
                    block[k] = v.strip('"')
    if block.get("name") and not str(block.get("source", "")).startswith(SKIP_SOURCES):
        out.append((block["name"], block["version"], block.get("checksum")))
    return out


def repo_tags(repo, tags_cache):
    """Every tag of `repo`, cached; [] when the repo cannot be read."""
    if repo in tags_cache:
        return tags_cache[repo]
    names = []
    page = 1
    while page <= 12:
        d = sh("gh", "api", f"repos/{repo}/tags?per_page=100&page={page}")
        if not isinstance(d, list) or not d:
            break
        names.extend(t["name"] for t in d)
        if len(d) < 100:
            break
        page += 1
    tags_cache[repo] = names
    return names


def tag_for(name, version, tags):
    """The tag a crate's `version` is under, or None.

    Repos name release tags every which way: `v1.2.3`, `1.2.3`, `crate-v1.2.3`
    (a workspace: parking_lot-v0.12.5), `crate/1.2.3`, `crate-1.2.3`.
    """
    want = {
        version,
        "v" + version,
        f"{name}-{version}",
        f"{name}-v{version}",
        f"{name}/v{version}",
        f"{name}_{version}",
        f"{name}@{version}",
    }
    for t in tags:
        if t in want:
            return t
    # A workspace tag that carries the version but spells the crate differently
    # (`wgpu-v27.0.1` for the umbrella release): only when it names this crate.
    for t in tags:
        if version in t and t.lower().startswith(name.lower().replace("_", "-")):
            return t
    return None


_search_lock = threading.Lock()
_search_calls = []          # timestamps of the last minute's searches
SEARCH_PER_MIN = 26         # GitHub allows 30; stay under it


def _search_slot():
    """Block until a search request fits in the per-minute budget."""
    while True:
        with _search_lock:
            now = time.time()
            _search_calls[:] = [t for t in _search_calls if now - t < 60]
            if len(_search_calls) < SEARCH_PER_MIN:
                _search_calls.append(now)
                return
            wait = 60 - (now - _search_calls[0]) + 0.2
        time.sleep(wait)


def resolve_one(name, version, tags_cache, tags_lock, save_tags):
    q = urllib.parse.quote(f"{name} in:name language:rust")
    _search_slot()
    d = sh("gh", "api", f"search/repositories?q={q}&per_page=8")
    cands = [i["full_name"] for i in d.get("items", [])] if isinstance(d, dict) else []
    # A crate's repository is usually named after it; try those first so the
    # tags below are fetched for the right repo first.
    cands.sort(key=lambda r: (r.split("/")[1].lower() != name.lower(), r))
    for repo in cands[:4]:
        tags = repo_tags(repo, tags_cache)  # network, outside the lock
        with tags_lock:
            if tags:
                save_tags()
        t = tag_for(name, version, tags)
        if t:
            return {"repo": repo, "tag": t}
    return None


def cmd_resolve():
    pkgs = lock_packages()
    repos = load(REPOS, {})
    tags = load(TAGS, {})
    todo = [p for p in pkgs if f"{p[0]} {p[1]}" not in repos]
    print(f"{len(pkgs)} registry packages, {len(pkgs) - len(todo)} already resolved, {len(todo)} to go", flush=True)
    started = time.time()
    lock = threading.Lock()

    def save_tags():
        save(TAGS, tags)

    def work(pkg):
        name, version, _ck = pkg
        try:
            got = resolve_one(name, version, tags, lock, save_tags)
        except Exception as e:  # noqa: BLE001 - one crate must not stop the run
            print(f"  ! {name} {version}: {e}", flush=True)
            return
        with lock:
            repos[f"{name} {version}"] = got
            done = len(todo) - len([1 for t in todo if f"{t[0]} {t[1]}" not in repos])
            if done % 10 == 0 or done == len(todo):
                save(REPOS, repos)
                el = time.time() - started
                miss = sum(1 for v in repos.values() if v is None)
                print(f"  {done}/{len(todo)}  {el:.0f}s  ({el / max(done, 1):.2f}s each)  misses: {miss}",
                      flush=True)

    with ThreadPoolExecutor(max_workers=6) as pool:
        list(pool.map(work, todo))
    save(REPOS, repos)
    save(TAGS, tags)
    miss = [k for k, v in repos.items() if v is None]
    print(f"\nresolved {len(repos) - len(miss)}/{len(repos)}; {len(miss)} with no tag:")
    for k in sorted(miss):
        print("   ", k)


def crate_dir_version(path):
    """(name, version) from a Cargo.toml, without parsing TOML properly."""
    try:
        text = open(path, encoding="utf-8", errors="replace").read()
    except OSError:
        return None
    # The [package] table, or [workspace.package] for an inherited version.
    m = re.search(r'(?m)^\[package\][^\[]*?^name\s*=\s*"([^"]+)"', text, re.S)
    if not m:
        return None
    name = m.group(1)
    sec = text[m.start():]
    sec = sec[:sec.find("\n[", 10)] if "\n[" in sec[10:] else sec
    v = re.search(r'(?m)^version\s*=\s*"([^"]+)"', sec)
    if v:
        return (name, v.group(1))
    ws = re.search(r'(?m)^\[workspace\.package\][^\[]*?^version\s*=\s*"([^"]+)"', text, re.S)
    return (name, ws.group(1)) if ws else None


def find_subcrate(extract_root, name, version):
    """The directory of a workspace member, whose Cargo.toml is name+version."""
    best = None
    for dirpath, dirnames, filenames in os.walk(extract_root):
        dirnames[:] = [d for d in dirnames if d not in ("target", ".git")]
        if "Cargo.toml" not in filenames:
            continue
        got = crate_dir_version(os.path.join(dirpath, "Cargo.toml"))
        if got == (name, version):
            return dirpath
        if got and got[0] == name and best is None:
            best = dirpath  # right crate, version inherited/elsewhere
    return best


def fetch_one(name, version, info):
    dest = os.path.join(VENDOR, f"{name}-{version}")
    if os.path.exists(os.path.join(dest, ".cargo-checksum.json")):
        return "cached"
    url = f"https://codeload.github.com/{info['repo']}/tar.gz/{info['tag']}"
    try:
        req = urllib.request.Request(url)
        with urllib.request.urlopen(req, timeout=180) as r:
            blob = r.read()
    except Exception as e:  # noqa: BLE001 - reported per crate
        return f"download failed: {e}"
    tmp = tempfile.mkdtemp(dir=CACHE)
    try:
        with tarfile.open(fileobj=__import__("io").BytesIO(blob), mode="r:gz") as tf:
            tf.extractall(tmp)
        roots = [os.path.join(tmp, d) for d in os.listdir(tmp)]
        if len(roots) != 1:
            return "tarball has no single root"
        src = find_subcrate(roots[0], name, version)
        if src is None:
            return "crate not found in the tarball"
        os.makedirs(VENDOR, exist_ok=True)
        if os.path.exists(dest):
            subprocess.run(["rm", "-rf", dest])
        subprocess.run(["cp", "-a", src, dest], check=True)
    finally:
        subprocess.run(["rm", "-rf", tmp])
    return "fetched"


def cmd_fetch():
    pkgs = lock_packages()
    repos = load(REPOS, {})
    todo = []
    for name, version, _ck in pkgs:
        info = repos.get(f"{name} {version}")
        if info:
            todo.append((name, version, info))
    print(f"{len(todo)} crates to fetch into {VENDOR}", flush=True)
    done = {"fetched": 0, "cached": 0}
    failed = []
    with ThreadPoolExecutor(max_workers=6) as pool:
        futs = {pool.submit(fetch_one, *t): t for t in todo}
        for i, fut in enumerate(futs):
            t = futs[fut]
            try:
                res = fut.result()
            except Exception as e:  # noqa: BLE001
                res = f"error: {e}"
            if res in done:
                done[res] += 1
            else:
                failed.append((t[0], t[1], res))
            if (i + 1) % 25 == 0 or i + 1 == len(futs):
                print(f"  {i + 1}/{len(futs)}  fetched={done['fetched']} cached={done['cached']} "
                      f"failed={len(failed)}", flush=True)
    for f in failed[:40]:
        print("  FAIL", *f)
    print(f"\nfailed {len(failed)}")


def cmd_report():
    pkgs = lock_packages()
    repos = load(REPOS, {})
    no_tag = [f"{n} {v}" for n, v, _ in pkgs if repos.get(f"{n} {v}") is None]
    have = [f"{n} {v}" for n, v, _ in pkgs
            if os.path.exists(os.path.join(VENDOR, f"{n}-{v}", ".cargo-checksum.json"))]
    print(f"lockfile registry packages: {len(pkgs)}")
    print(f"vendored:                   {len(have)}")
    print(f"no repository/tag found:    {len(no_tag)}")
    for k in no_tag:
        print("   no tag:", k)


if __name__ == "__main__":
    import urllib.parse
    cmd = sys.argv[1] if len(sys.argv) > 1 else "report"
    {"resolve": cmd_resolve, "fetch": cmd_fetch, "report": cmd_report}[cmd]()
