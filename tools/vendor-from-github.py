#!/usr/bin/env python3
"""Vendor Cargo.lock's crates from GitHub, because crates.io is unreachable.

The sandbox reaches github.com, codeload.github.com and api.github.com but not
crates.io / static.crates.io / index.crates.io / raw.githubusercontent.com
(SSL error), so `cargo fetch` cannot download a single crate. GitHub has
everything needed:

  1. crate -> repository: crates.io's API is unreachable and the registry
     index does not carry the repository field, so this comes from
     `search/repositories` (the one step with a rate limit: 30/min);
  2. tag: `git ls-remote --tags`, which has no API limit and can run wide;
  3. source: the release tarball from codeload.github.com, which is how the
     whole crate is read at once (raw.githubusercontent.com is not reachable,
     so fetching file by file is not an option).

A monorepo is handled by unpacking the tarball and taking the subdirectory
whose Cargo.toml carries the crate's name *and* version, so workspace members
such as the wgpu crates need no special case.

The result is a `cargo vendor`-shaped directory source with hashes for the
extracted files. The package checksum is copied from Cargo.lock only to meet
Cargo's directory-source format: it does NOT authenticate the GitHub archive
or prove it matches the published crate. GitHub release archives may have
workspace-inherited fields, missing generated files, or altered packaging;
this is experimental and requires independent review and build validation.

Usage:
    python3 tools/vendor-from-github.py resolve [--limit N]
    python3 tools/vendor-from-github.py fetch   [--limit N]
    python3 tools/vendor-from-github.py report
    cargo vendor status is `report`; state is in .rove-vendor-cache/.
"""

import io
import hashlib
import shutil
import json
import os
import re
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import threading
import time
import urllib.parse
import urllib.request
from concurrent.futures import ThreadPoolExecutor

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LOCK = os.path.join(ROOT, "Cargo.lock")
CACHE = os.path.join(ROOT, ".rove-vendor-cache")
REPOS = os.path.join(CACHE, "repos.json")     # "name version" -> {"repo","tag"} | None
TAGS = os.path.join(CACHE, "tags.json")       # repo -> [tag, ...]
VENDOR = os.path.join(ROOT, "vendor-github")

SEARCH_PER_MIN = 26       # GitHub allows 30; stay under
SEARCH_WORKERS = 6
TAG_WORKERS = 12
GET_WORKERS = 8


# --------------------------------------------------------------- plumbing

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


def gh_api(path, timeout=90):
    try:
        r = subprocess.run(["gh", "api", path], capture_output=True, text=True,
                           timeout=timeout)
    except subprocess.TimeoutExpired:
        return None
    if r.returncode != 0:
        return None
    try:
        return json.loads(r.stdout)
    except ValueError:
        return None


def http_code(url, timeout=20):
    try:
        req = urllib.request.Request(url, method="HEAD")
        return urllib.request.urlopen(req, timeout=timeout).status
    except Exception as e:  # noqa: BLE001
        return getattr(e, "code", 0)


def lock_packages():
    """[(name, version, checksum)] for every registry package in Cargo.lock."""
    out, block = [], {}

    def flush():
        if not block.get("name"):
            return
        if not str(block.get("source", "")).startswith("registry+"):
            return
        out.append((block["name"], block["version"], block.get("checksum")))

    with open(LOCK) as f:
        for line in f:
            line = line.strip()
            if line == "[[package]]":
                flush()
                block = {}
            elif " = " in line:
                k, v = line.split(" = ", 1)
                if k in ("name", "version", "source", "checksum"):
                    block[k] = v.strip('"')
    flush()
    return out


# ---------------------------------------------------------------- resolve

_search_lock = threading.Lock()
_search_times = []


def _search_slot():
    """Block until one more search request fits in the per-minute budget."""
    while True:
        with _search_lock:
            now = time.time()
            _search_times[:] = [t for t in _search_times if now - t < 60]
            if len(_search_times) < SEARCH_PER_MIN:
                _search_times.append(now)
                return
            wait = 60 - (now - _search_times[0]) + 0.2
        time.sleep(wait)


def repo_tags(repo):
    """Every tag of `repo` via `git ls-remote` (no API limit), cached."""
    try:
        r = subprocess.run(
            ["git", "ls-remote", "--tags", "--refs", f"https://github.com/{repo}.git"],
            capture_output=True, text=True, timeout=150)
    except subprocess.TimeoutExpired:
        return []
    if r.returncode != 0:
        return []
    return [ln.split("refs/tags/", 1)[1] for ln in r.stdout.splitlines() if "refs/tags/" in ln]


def tag_for(name, version, tags):
    """The release tag a crate's `version` lives under, or None.

    Repos spell tags every which way: `1.2.3`, `v1.2.3`, `crate-v1.2.3` (a
    workspace: parking_lot-v0.12.5, tokio-1.54.1), `crate/1.2.3`, `v1.2.3+meta`.
    """
    norm = name.lower().replace("_", "-")
    exact = {version, "v" + version, f"{name}-{version}", f"{name}-v{version}",
             f"{name}/v{version}", f"{name}_{version}", f"{name}@{version}"}
    for t in tags:
        if t in exact:
            return t
    # +build metadata on the version (ash 0.38.0+1.3.281, zstd-sys 2.2.0+zstd.1.6.0)
    plus = version.split("+")[0]
    for t in tags:
        if t in (plus, "v" + plus):
            return t
    # The crate's own tag inside a workspace, whatever the prefix: has to name
    # the crate, so `wgpu-hal` is not satisfied by `wgpu-v30.0.1`.
    for t in tags:
        tl = t.lower()
        if version in t and (tl.startswith(norm) or f"/{norm}" in tl or f"-{norm}-" in tl):
            return t
    # A bare version tag in a workspace repo whose release covers every member.
    for t in tags:
        if t in (version, "v" + version):
            return t
    # Liberal last resort, in the order that keeps a release from being missed:
    # repos tag workspace members with conventions nobody documents (`icu@2.4.0`,
    # `objc2-v0.6.5`, `accesskit-0.21.1`). Which member a tarball actually holds
    # is checked when it is unpacked, so a wrong guess costs one download, and a
    # missing tag costs the crate.
    for t in tags:
        if version not in t:
            continue
        tl = t.lower()
        if tl.startswith(("v" + version, version)):
            return t
        if norm.split("-")[0] in tl:
            return t
    for t in tags:
        if version in t:
            return t
    return None


def _search(query, per_page=8):
    """`search/repositories` with the per-minute budget honoured."""
    _search_slot()
    d = gh_api(f"search/repositories?q={urllib.parse.quote(query)}&per_page={per_page}")
    return [i["full_name"] for i in d.get("items", [])] if isinstance(d, dict) else []


def resolve_one(name, version, tags_cache, lock):
    tried = set()

    def try_candidates(candidates):
        candidates.sort(key=lambda r: r.split("/")[1].lower().replace("_", "-") !=
                        name.lower().replace("_", "-"))
        for repo in candidates[:8]:
            if repo in tried:
                continue
            tried.add(repo)
            with lock:
                have = repo in tags_cache
                tags = tags_cache.get(repo)
            if not have:
                tags = repo_tags(repo)
                with lock:
                    tags_cache[repo] = tags
                    save(TAGS, tags_cache)
            tag = tag_for(name, version, tags)
            if tag:
                return {"repo": repo, "tag": tag}
        return None

    # Try real tags from the first search before spending three more searches.
    # GitHub search omits forks by default; include them for renamed crates.
    for query in (f"{name} in:name language:rust fork:true",
                  f"{name} in:name fork:true",
                  f"{name}-rs in:name fork:true"):
        result = try_candidates(_search(query))
        if result:
            return result
    return None


def cmd_resolve(limit=None):
    pkgs = lock_packages()
    repos = load(REPOS, {})
    tags = load(TAGS, {})
    todo = [p for p in pkgs if f"{p[0]} {p[1]}" not in repos]
    if limit:
        todo = todo[:limit]
    print(f"{len(pkgs)} registry packages, {sum(bool(repos.get(f'{p[0]} {p[1]}')) for p in pkgs)} previously resolved, "
          f"{len(todo)} to process", flush=True)
    lock = threading.Lock()
    started = time.time()
    state = {"done": 0}

    def work(pkg):
        name, version, _ck = pkg
        try:
            got = resolve_one(name, version, tags, lock)
        except Exception as e:  # noqa: BLE001 - one crate must not stop the run
            print(f"  ! {name} {version}: {e}", flush=True)
            return
        with lock:
            repos[f"{name} {version}"] = got
            state["done"] += 1
            if state["done"] % 10 == 0 or state["done"] == len(todo):
                save(REPOS, repos)
                el = time.time() - started
                miss = sum(1 for v in repos.values() if v is None)
                print(f"  {state['done']}/{len(todo)}  {el:.0f}s  "
                      f"({el / state['done']:.2f}s each)  misses: {miss}", flush=True)

    with ThreadPoolExecutor(max_workers=SEARCH_WORKERS) as pool:
        list(pool.map(work, todo))
    save(REPOS, repos)
    miss = [k for k, v in repos.items() if v is None]
    print(f"\nresolved {len(repos) - len(miss)}/{len(repos)}; {len(miss)} with no tag")
    for k in sorted(miss)[:40]:
        print("   no tag:", k)


# ------------------------------------------------------------------ fetch

def crate_id_from_toml(path):
    """Read package identity, resolving an inherited workspace version."""
    try:
        with open(path, "rb") as f:
            data = tomllib.load(f)
        package = data.get("package", {})
        name = package.get("name")
        version = package.get("version")
        if isinstance(version, dict) and version.get("workspace") is True:
            directory = os.path.dirname(os.path.abspath(path))
            while True:
                manifest = os.path.join(directory, "Cargo.toml")
                try:
                    with open(manifest, "rb") as f:
                        workspace = tomllib.load(f).get("workspace", {})
                    version = workspace.get("package", {}).get("version")
                    if isinstance(version, str):
                        break
                except (OSError, tomllib.TOMLDecodeError):
                    pass
                parent = os.path.dirname(directory)
                if parent == directory:
                    return None
                directory = parent
        return (name, version) if isinstance(name, str) and isinstance(version, str) else None
    except (OSError, tomllib.TOMLDecodeError):
        return None


def find_subcrate(root, name, version):
    """Return only an exact package name and version match."""
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [d for d in dirnames if d != "target" and not d.startswith(".git")]
        if "Cargo.toml" in filenames and crate_id_from_toml(os.path.join(dirpath, "Cargo.toml")) == (name, version):
            return dirpath
    return None


def extract_safely(tf, destination):
    """Extract regular files and directories only; reject traversal and links.

    Compatible with Python versions that predate tarfile's data filter.
    """
    root = os.path.realpath(destination)
    for member in tf:
        path = os.path.realpath(os.path.join(root, member.name))
        if os.path.commonpath((root, path)) != root:
            raise ValueError(f"archive path escapes destination: {member.name}")
        if member.isdir():
            os.makedirs(path, exist_ok=True)
        elif member.isfile():
            os.makedirs(os.path.dirname(path), exist_ok=True)
            source = tf.extractfile(member)
            if source is None:
                raise ValueError(f"cannot read archive member: {member.name}")
            with source, open(path, "wb") as out:
                shutil.copyfileobj(source, out)
            os.chmod(path, member.mode & 0o777)
        else:
            raise ValueError(f"unsupported archive member: {member.name}")


def fetch_one(name, version, cksum, info):
    dest = os.path.join(VENDOR, f"{name}-{version}")
    if os.path.exists(os.path.join(dest, ".cargo-checksum.json")):
        return "cached"
    url = f"https://codeload.github.com/{info['repo']}/tar.gz/{info['tag']}"
    try:
        with urllib.request.urlopen(url, timeout=240) as r:
            blob = r.read()
    except Exception as e:  # noqa: BLE001
        return f"download failed ({info['tag']}): {e}"
    tmp = tempfile.mkdtemp(dir=CACHE)
    try:
        with tarfile.open(fileobj=io.BytesIO(blob), mode="r:gz") as tf:
            extract_safely(tf, tmp)
        roots = os.listdir(tmp)
        if len(roots) != 1:
            return "tarball has no single root"
        src = find_subcrate(os.path.join(tmp, roots[0]), name, version)
        if src is None:
            return "exact crate/version not in tarball"
        os.makedirs(VENDOR, exist_ok=True)
        if os.path.exists(dest):
            subprocess.run(["rm", "-rf", dest])
        subprocess.run(["cp", "-a", src, dest], check=True)
    finally:
        subprocess.run(["rm", "-rf", tmp])
    files = {}
    for directory, _, names in os.walk(dest):
        for filename in names:
            path = os.path.join(directory, filename)
            relative = os.path.relpath(path, dest).replace(os.sep, "/")
            if relative == ".cargo-checksum.json":
                continue
            with open(path, "rb") as source:
                files[relative] = hashlib.sha256(source.read()).hexdigest()
    with open(os.path.join(dest, ".cargo-checksum.json"), "w") as f:
        json.dump({"files": files, "package": cksum}, f)
    return "fetched"


def cmd_fetch(limit=None):
    pkgs = lock_packages()
    repos = load(REPOS, {})
    todo = []
    for name, version, ck in pkgs:
        info = repos.get(f"{name} {version}")
        if info:
            todo.append((name, version, ck, info))
    if limit:
        todo = todo[:limit]
    print(f"{len(todo)} crates to fetch into {VENDOR}", flush=True)
    print("WARNING: GitHub source is not the original crates.io archive; lockfile package checksums cannot be verified against it.", flush=True)
    ok = {"fetched": 0, "cached": 0}
    failed = []
    with ThreadPoolExecutor(max_workers=GET_WORKERS) as pool:
        futs = {pool.submit(fetch_one, *t): t for t in todo}
        for i, fut in enumerate(futs):
            t = futs[fut]
            try:
                res = fut.result()
            except Exception as e:  # noqa: BLE001
                res = f"error: {e}"
            if res in ok:
                ok[res] += 1
            else:
                failed.append((t[0], t[1], res))
            if (i + 1) % 25 == 0 or i + 1 == len(futs):
                print(f"  {i + 1}/{len(futs)}  fetched={ok['fetched']} "
                      f"cached={ok['cached']} failed={len(failed)}", flush=True)
    for f in failed[:60]:
        print("  FAIL", *f)
    print(f"\nfailed {len(failed)} of {len(todo)}")
    if failed:
        sys.exit(1)


def dedupe_hardlinks():
    """Hardlink identical files across vendored crates.

    A workspace tarball (wgpu, rapier, winit, tokio) is unpacked once per
    member, so the same source files otherwise sit on disk once per crate.
    """
    import hashlib
    seen, saved, n = {}, 0, 0
    for crate in sorted(os.listdir(VENDOR)):
        base = os.path.join(VENDOR, crate)
        for dirpath, _dirs, files in os.walk(base):
            for fn in files:
                p = os.path.join(dirpath, fn)
                try:
                    if os.path.islink(p) or os.path.getsize(p) < 512:
                        continue
                    h = hashlib.md5(open(p, "rb").read()).hexdigest()
                except OSError:
                    continue
                if h in seen:
                    try:
                        sz = os.path.getsize(p)
                        os.unlink(p)
                        os.link(seen[h], p)
                        saved += sz
                        n += 1
                    except OSError:
                        pass
                else:
                    seen[h] = p
    print(f"hardlinked {n} files, saved {saved / 1e6:.0f} MB")


def manifest_issues(path):
    """Flag source manifests that cannot stand alone as a directory crate."""
    try:
        with open(path, "rb") as f:
            data = tomllib.load(f)
    except (OSError, tomllib.TOMLDecodeError) as e:
        return [f"invalid Cargo.toml: {e}"]
    issues = []

    def visit(value, key=""):
        if isinstance(value, dict):
            if value.get("workspace") is True:
                issues.append(f"{key}: workspace inheritance")
            if "path" in value and any(part in ("dependencies", "dev-dependencies", "build-dependencies") for part in key.split(".")):
                issues.append(f"{key}: path dependency")
            for k, child in value.items():
                visit(child, f"{key}.{k}" if key else k)
        elif isinstance(value, list):
            for child in value:
                visit(child, key)

    visit(data)
    return issues


def cmd_report():
    pkgs = lock_packages()
    repos = load(REPOS, {})
    resolved = [f"{n} {v}" for n, v, _ in pkgs if repos.get(f"{n} {v}")]
    missing = [f"{n} {v}" for n, v, _ in pkgs if not repos.get(f"{n} {v}")]
    have = [(n, v) for n, v, _ in pkgs
            if os.path.exists(os.path.join(VENDOR, f"{n}-{v}", ".cargo-checksum.json"))]
    print(f"lockfile registry packages: {len(pkgs)}")
    print(f"repository/tag candidates:  {len(resolved)}")
    print(f"downloaded candidates:      {len(have)}")
    print(f"unresolved candidates:      {len(missing)}")
    incompatible = []
    for name, version in have:
        issues = manifest_issues(os.path.join(VENDOR, f"{name}-{version}", "Cargo.toml"))
        if issues:
            incompatible.append((name, version, issues))
    print(f"manifests needing repair:   {len(incompatible)}")
    for name, version, issues in incompatible:
        print(f"   {name} {version}: {', '.join(issues[:3])}")
    print("Downloaded candidates have NOT been verified against the original crates.io archives.")
    print("Manifest inspection is incomplete; a successful offline Cargo build is still required.")
    for k in missing:
        print("   unresolved:", k)
    if os.path.isdir(VENDOR):
        print(f"vendor size:                {subprocess.run(['du', '-sh', VENDOR], capture_output=True, text=True).stdout.split()[0]}")


def main():
    cmd = sys.argv[1] if len(sys.argv) > 1 else "report"
    limit = None
    if "--limit" in sys.argv:
        limit = int(sys.argv[sys.argv.index("--limit") + 1])
    if cmd == "resolve":
        cmd_resolve(limit)
    elif cmd == "fetch":
        cmd_fetch(limit)
    elif cmd == "dedupe":
        dedupe_hardlinks()
    elif cmd == "report":
        cmd_report()
    else:
        print(__doc__)
        sys.exit(2)


if __name__ == "__main__":
    main()
