#!/usr/bin/env python3
"""Recreate the local Rust toolchain and crate directory source.

Run from any directory: python3 tools/bootstrap-local-rust.py
Use --rebuild-vendor to fetch pinned GitHub snapshots even if the local bundle
exists, or --vendor-only to skip installing the Linux x86-64 Rust toolchain.
See tools/README-bulk-vendor.md for the important source-integrity limitations.
"""
import argparse
import base64
from concurrent.futures import ThreadPoolExecutor, as_completed
import hashlib
import importlib.util
import json
import os
from pathlib import Path, PurePosixPath
import platform
import shutil
import subprocess
import sys
import tarfile
import tempfile
import urllib.request

ROOT = Path(__file__).resolve().parent.parent
CACHE = ROOT / '.cache' / 'rove-bulk'
STATE = ROOT / '.rove-vendor-cache'
BUNDLE = STATE / 'bulk-vendor-319.tar.gz'
BUNDLE_SHA256 = 'a74862079e2ad92b7efa56b1940ec92482ad9c848a0235ad6ae133df5631f4c5'
TOOLCHAIN = ROOT / '.cache' / 'rove-toolchain'
NPM_CACHE = ROOT / '.cache' / 'rove-npm-packages'
# Pinned npm registry integrity values protect against accidental changes to
# these third-party repackaged binaries, not against a malicious publisher.
NPM = {
    'rustc': ('rustc-1.99.0-x86_64-unknown-linux-gnu', '1.99.0',
              'ZmUWNQcmcITx7tK3KnQNYOzNAyVf0I3QV57Vh+4+Co0KJZkuQSEq4FbrMoBPIyZ09ZBRo7q1ePs6huVEdz0dgA=='),
    'cargo': ('cargo-1.99.0-x86_64-unknown-linux-gnu', '0.100.0',
              '5PTTWFPchz2LsA6rcOPgEYqjiQfH2KM205hZEgVuvDrudkiaXADTxMyU13UWSyb/JY5xrZmj54WW94k8c3strw=='),
    'rust-std': ('rust-std-1.99.0-x86_64-unknown-linux-gnu', '1.99.0-1',
                 '3Q8hK1a6Hbp8Q1uCIcrsdOkKBowItWGVopPUdMPc22ilzrSGyMjK+Tm6gmsemz2R2CVWQB5/yHc8VpKGU26qWw=='),
}
SOURCES = (
    ('mozilla-firefox/firefox', '650b3680e36f60000916857e80be330c2b6b4e81', 'third_party/rust'),
    ('chromium-full-mirror/chromiumos_third_party_rust_crates', '86f723c329c0c27e55d75ee56567ef751620a687', 'vendor'),
    ('chenhunghan/fuchsia-mirror', '48da5f014ea07bb72aefd7476b2a2ff0ad040f26', 'third_party/rust_crates/vendor'),
    ('CodeLinaro-mirror/la_platform_external_rust_android-crates-io', '5a35dba892863c34b659e63bef90f6fabf342edb', 'crates'),
    # Historic vendor snapshots keep exact versions later replaced upstream.
    ('chenhunghan/fuchsia-mirror', 'b9d16653f336ee0cc236d3ad837a59b7cc9dbf0f', 'third_party/rust_crates/vendor'),
    ('mozilla-firefox/firefox', '335e12ef5e58da1621cde3b45da9f32103df76db', 'third_party/rust'),
    ('mozilla-firefox/firefox', '1efbe2f75d8b32277a66c29b85b2c5061429cc08', 'third_party/rust'),
    ('mozilla-firefox/firefox', 'de0c982bf68fdc8f5b4f10b2a2a6f2e022b5defd', 'third_party/rust'),
    ('chromium-full-mirror/chromiumos_third_party_rust_crates', '1d62fb5460865f43f509adea4589dabdba14cae1', 'vendor'),
)

spec = importlib.util.spec_from_file_location('import_vendored', ROOT / 'tools/import-vendored-crates.py')
importer = importlib.util.module_from_spec(spec)
spec.loader.exec_module(importer)


def digest(path, algorithm):
    with path.open('rb') as f:
        return hashlib.file_digest(f, algorithm).digest()


def checked_tar_name(name):
    if '\\' in name:
        raise ValueError(f'unsafe archive path: {name}')
    path = PurePosixPath(name)
    if path.is_absolute() or '..' in path.parts:
        raise ValueError(f'unsafe archive path: {name}')
    return path


def extract_regular(tf, member, target):
    if not member.isfile():
        raise ValueError(f'unsupported archive member: {member.name}')
    target.parent.mkdir(parents=True, exist_ok=True)
    src = tf.extractfile(member)
    if src is None:
        raise ValueError(f'cannot read: {member.name}')
    with src, target.open('wb') as out:
        shutil.copyfileobj(src, out)
    target.chmod(member.mode & 0o777)


def restore_bundle(bundle, destination):
    if digest(bundle, 'sha256').hex() != BUNDLE_SHA256:
        raise ValueError('local bundle checksum mismatch; use --rebuild-vendor')
    destination.mkdir(parents=True, exist_ok=True)
    with tarfile.open(bundle, 'r:gz') as tf:
        for member in tf:
            name = checked_tar_name(member.name)
            if not name.parts or (name.parts[0] != 'vendor' and name.as_posix() != 'provenance.json'):
                raise ValueError(f'unexpected archive member: {member.name}')
            target = destination.joinpath(*name.parts)
            if member.isdir():
                target.mkdir(parents=True, exist_ok=True)
            else:
                extract_regular(tf, member, target)


def download_npm(name, package):
    package_name, version, expected = package
    NPM_CACHE.mkdir(parents=True, exist_ok=True)
    dest = NPM_CACHE / f'toolchain-bin-{name}-{version}.tgz'
    wanted = base64.b64decode(expected, validate=True)
    if dest.exists() and digest(dest, 'sha512') == wanted:
        return dest
    url = f'https://registry.npmjs.org/@toolchain-bin/{package_name}/-/{package_name}-{version}.tgz'
    tmp = dest.with_suffix('.part')
    try:
        with urllib.request.urlopen(url, timeout=120) as response, tmp.open('wb') as out:
            shutil.copyfileobj(response, out)
        if digest(tmp, 'sha512') != wanted:
            raise ValueError(f'{name} npm package checksum mismatch')
        tmp.replace(dest)
    finally:
        tmp.unlink(missing_ok=True)
    return dest


def npm_tool_path(name, path):
    s = path.as_posix()
    prefix = {'cargo': 'package/cargo/', 'rustc': 'package/rustc/',
              'rust-std': 'package/rust-std-x86_64-unknown-linux-gnu/'}[name]
    if not s.startswith(prefix):
        return None
    relative = s[len(prefix):]
    if name == 'cargo' and relative == 'bin/cargo':
        return relative
    if name == 'rustc' and (relative == 'bin/rustc' or
            (relative.startswith('lib/') and '/' not in relative[4:] and '.so' in relative) or
            relative.startswith('lib/rustlib/x86_64-unknown-linux-gnu/bin/')):
        return relative
    if name == 'rust-std' and relative.startswith('lib/rustlib/x86_64-unknown-linux-gnu/lib/'):
        return relative
    return None


def install_toolchain():
    if platform.system() != 'Linux' or platform.machine() not in ('x86_64', 'amd64'):
        raise RuntimeError('npm Rust toolchain installer supports Linux x86-64 only; use --vendor-only elsewhere')
    TOOLCHAIN.parent.mkdir(parents=True, exist_ok=True)
    env = {**os.environ, 'PATH': str(TOOLCHAIN / 'bin') + os.pathsep + os.environ.get('PATH', ''),
           'LD_LIBRARY_PATH': str(TOOLCHAIN / 'lib') + os.pathsep + os.environ.get('LD_LIBRARY_PATH', '')}
    try:
        cargo = subprocess.run([str(TOOLCHAIN / 'bin/cargo'), '--version'], env=env, capture_output=True, text=True, check=True)
        rustc = subprocess.run([str(TOOLCHAIN / 'bin/rustc'), '--version'], env=env, capture_output=True, text=True, check=True)
        if (cargo.stdout.startswith('cargo 1.99.0 (5f94df478 2026-08-27)') and
                rustc.stdout.startswith('rustc 1.99.0 (b940084d7 2026-09-28)') and
                list((TOOLCHAIN / 'lib/rustlib/x86_64-unknown-linux-gnu/lib').glob('libstd-*.rlib')) and
                (TOOLCHAIN / 'lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld').is_file()):
            print(f'toolchain already installed: {TOOLCHAIN}', flush=True)
            return
    except (OSError, subprocess.CalledProcessError):
        pass
    archives = {}
    with ThreadPoolExecutor(max_workers=3) as pool:
        futures = {pool.submit(download_npm, name, expected): name for name, expected in NPM.items()}
        for future in as_completed(futures):
            name = futures[future]
            archives[name] = future.result()
            print(f'toolchain: verified {name} npm archive', flush=True)
    with tempfile.TemporaryDirectory(prefix='rove-rust-', dir=TOOLCHAIN.parent) as tmp:
        install = Path(tmp) / 'toolchain'
        install.mkdir()
        for name, archive in archives.items():
            with tarfile.open(archive, 'r:gz') as tf:
                for member in tf:
                    path = checked_tar_name(member.name)
                    output = npm_tool_path(name, path)
                    if output and not member.isdir():
                        target = install / output
                        extract_regular(tf, member, target)
                        # npm strips executable modes from this publisher's tarballs.
                        if output.startswith('bin/') or output.startswith('lib/rustlib/x86_64-unknown-linux-gnu/bin/'):
                            target.chmod(target.stat().st_mode | 0o111)
        env = {**os.environ, 'PATH': str(install / 'bin') + os.pathsep + os.environ.get('PATH', ''),
               'LD_LIBRARY_PATH': str(install / 'lib') + os.pathsep + os.environ.get('LD_LIBRARY_PATH', '')}
        subprocess.run([str(install / 'bin/cargo'), '--version'], env=env, check=True)
        subprocess.run([str(install / 'bin/rustc'), '--version'], env=env, check=True)
        source = Path(tmp) / 'smoke.rs'
        source.write_text('fn main() { assert_eq!(6 * 7, 42); }\n')
        binary = Path(tmp) / 'smoke'
        subprocess.run([str(install / 'bin/rustc'), str(source), '-o', str(binary)], env=env, check=True)
        subprocess.run([str(binary)], env=env, check=True)
        if TOOLCHAIN.exists():
            shutil.rmtree(TOOLCHAIN)
        install.rename(TOOLCHAIN)
    print(f'toolchain ready: {TOOLCHAIN}', flush=True)


def git(repo, *args, input=None):
    return subprocess.run(['git', '-C', str(repo), *args], input=input, text=True,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=True).stdout


def candidate_dirnames(dirs, packages):
    candidates = set()
    for name, version in packages:
        candidates.update((name, f'{name}-{version}', f'{name}-{version.split("+")[0]}'))
    return sorted(candidates.intersection(dirs))


def prepare_source(source, workspace, packages):
    owner_repo, revision, subdir = source
    repo = workspace / (owner_repo.replace('/', '__') + '__' + revision[:12])
    repo.mkdir(parents=True)
    git(repo, 'init', '-q')
    git(repo, '-c', 'protocol.version=2', 'fetch', '-q', '--depth=1', '--filter=tree:0',
        f'https://github.com/{owner_repo}.git', revision)
    actual = git(repo, 'rev-parse', 'FETCH_HEAD').strip()
    if actual != revision:
        raise ValueError(f'{owner_repo}: unexpected revision {actual}')
    dirs = git(repo, 'ls-tree', '--name-only', f'FETCH_HEAD:{subdir}').splitlines()
    candidates = candidate_dirnames(dirs, packages)
    if not candidates:
        return source, repo, []
    git(repo, 'sparse-checkout', 'init', '--no-cone')
    sparse = ''.join(f'/{subdir}/{d}/Cargo.toml\n/{subdir}/{d}/.cargo-checksum.json\n' for d in candidates)
    git(repo, 'sparse-checkout', 'set', '--no-cone', '--stdin', input=sparse)
    git(repo, 'read-tree', '-mu', 'FETCH_HEAD')
    matched = []
    for d in candidates:
        path = repo / subdir / d
        try:
            with (path / 'Cargo.toml').open('rb') as f:
                pkg = importer.tomllib.load(f)['package']
            key = (pkg['name'], pkg['version'])
            with (path / '.cargo-checksum.json').open() as f:
                metadata = json.load(f)
            if key in packages and metadata.get('package') == packages[key]:
                matched.append(d)
        except (OSError, ValueError, KeyError, importer.tomllib.TOMLDecodeError):
            continue
    if matched:
        git(repo, 'sparse-checkout', 'set', '--no-cone', '--stdin',
            input=''.join(f'/{subdir}/{d}/\n' for d in matched))
        git(repo, 'read-tree', '-mu', 'FETCH_HEAD')
    return source, repo, matched


def rebuild_vendor():
    packages = importer.registry_packages(ROOT / 'Cargo.lock')
    CACHE.mkdir(parents=True, exist_ok=True)
    dest = CACHE / 'vendor'
    dest.mkdir(exist_ok=True)
    provenance = CACHE / 'provenance.json'
    for crate in dest.iterdir():
        if not crate.is_dir():
            continue
        try:
            got = importer.inspect(crate, packages)
            if got is not None:
                packages.pop(got[0], None)
        except (OSError, ValueError, KeyError, importer.tomllib.TOMLDecodeError):
            pass
    if not packages:
        print('All registry packages are already present.', flush=True)
        return []
    # Temporary Git repositories are outside the project's tracked tree and are
    # removed on completion; never alter the project's own branch or .git.
    with tempfile.TemporaryDirectory(prefix='rove-sources-', dir=ROOT / '.cache') as tmp:
        prepared = []
        failures = []
        with ThreadPoolExecutor(max_workers=min(6, len(SOURCES))) as pool:
            futures = {pool.submit(prepare_source, src, Path(tmp), packages): src for src in SOURCES}
            for future in as_completed(futures):
                src = futures[future]
                try:
                    source, repo, matched = future.result()
                except (OSError, ValueError, subprocess.CalledProcessError) as exc:
                    detail = exc.stderr if isinstance(exc, subprocess.CalledProcessError) and exc.stderr else str(exc)
                    failures.append((src[0], src[1], detail))
                    print(f'{src[0]}@{src[1]} failed: {detail}', file=sys.stderr, flush=True)
                    continue
                print(f'{source[0]}@{source[1][:12]}: {len(matched)} candidate crates', flush=True)
                prepared.append((source, repo, matched))
        # Fixed order produces the same conflict preference across runs.
        for source, repo, matched in sorted(prepared, key=lambda x: SOURCES.index(x[0])):
            if not matched:
                continue
            owner, revision, subdir = source
            proc = subprocess.run([sys.executable, str(ROOT / 'tools/import-vendored-crates.py'),
                '--source', str(repo / subdir), '--dest', str(dest), '--lock', str(ROOT / 'Cargo.lock'),
                '--source-label', f'github:{owner}@{revision}', '--provenance', str(provenance)], check=False)
            if proc.returncode:
                print(f'{owner}: some crates rejected; see diagnostics above', flush=True)
    return failures


def report():
    packages = importer.registry_packages(ROOT / 'Cargo.lock')
    found = set()
    vendor = CACHE / 'vendor'
    if vendor.exists():
        for crate in vendor.iterdir():
            try:
                got = importer.inspect(crate, packages)
                if got is not None:
                    found.add(got[0])
            except (OSError, ValueError, KeyError, importer.tomllib.TOMLDecodeError):
                pass
    missing = sorted(set(packages) - found)
    print(f'verified local metadata/files: {len(found)}/{len(packages)}; missing: {len(missing)}')
    print('Directory-source checksums do NOT authenticate original crates.io archives.')
    return missing


def prefetch_locked_git_sources(vendor_directory):
    """Populate Cargo's Git cache; try offline first, then fetch pinned revisions.

    Cargo resolves optional Git dependencies even for default builds. Registry
    packages still come from the already-verified directory, not the network.
    """
    env = {**os.environ, 'PATH': str(TOOLCHAIN / 'bin') + os.pathsep + os.environ.get('PATH', ''),
           'LD_LIBRARY_PATH': str(TOOLCHAIN / 'lib') + os.pathsep + os.environ.get('LD_LIBRARY_PATH', ''),
           'CARGO_NET_GIT_FETCH_WITH_CLI': 'true'}
    args = [str(TOOLCHAIN / 'bin/cargo'), '--locked',
            '--config', 'source.crates-io.replace-with="verified"',
            '--config', 'source.verified.directory=' + json.dumps(str(vendor_directory)), 'fetch']
    offline = subprocess.run([args[0], '--offline', *args[1:]], cwd=ROOT, env=env,
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    if offline.returncode == 0:
        print('Locked Git dependencies already available offline.', flush=True)
        return
    print('Fetching Cargo.lock Git dependencies from their pinned revisions.', flush=True)
    subprocess.run(args, cwd=ROOT, env=env, check=True)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    modes = ap.add_mutually_exclusive_group()
    modes.add_argument('--vendor-only', action='store_true')
    modes.add_argument('--toolchain-only', action='store_true')
    ap.add_argument('--rebuild-vendor', action='store_true')
    ap.add_argument('--allow-incomplete', action='store_true', help='exit successfully even if lockfile crates are missing')
    args = ap.parse_args()
    if not args.vendor_only:
        install_toolchain()
    if args.toolchain_only:
        print(f'export PATH="{TOOLCHAIN / "bin"}:$PATH"')
        print(f'export LD_LIBRARY_PATH="{TOOLCHAIN / "lib"}:${{LD_LIBRARY_PATH:-}}"')
        return 0
    archives = ROOT / 'local-crate-archives'
    failures = []
    if archives.is_dir() and any(p.is_file() for p in archives.iterdir()):
        # Always verify the original archives against the current lockfile.
        # The imported output is separate from the experimental GitHub copies.
        print('Original crate archives found; verifying and importing them.', flush=True)
        subprocess.run([sys.executable, str(ROOT / 'tools/import-crate-zips.py'),
                        '--zip-dir', str(archives)], check=True)
        missing = []
        vendor_directory = ROOT / '.cache/rove-verified/vendor'
    else:
        if args.rebuild_vendor:
            failures = rebuild_vendor()
        elif not (CACHE / 'vendor').is_dir():
            if BUNDLE.is_file():
                print('Restoring cached vendor bundle (verified SHA-256).', flush=True)
                restore_bundle(BUNDLE, CACHE)
            else:
                print('No local bundle; rebuilding from pinned GitHub snapshots.', flush=True)
                failures = rebuild_vendor()
        missing = report()
        vendor_directory = CACHE / 'vendor'
    print(f'vendor directory: {vendor_directory}')
    if not args.vendor_only and not missing:
        prefetch_locked_git_sources(vendor_directory)
    if not args.vendor_only:
        print(f'export PATH="{TOOLCHAIN / "bin"}:$PATH"')
        print(f'export LD_LIBRARY_PATH="{TOOLCHAIN / "lib"}:${{LD_LIBRARY_PATH:-}}"')
    print('See tools/README-bulk-vendor.md for offline Cargo commands and limitations.')
    if missing:
        print("Bootstrap is incomplete; offline Cargo cannot resolve the whole lockfile.", file=sys.stderr)
    if failures:
        print(f'{len(failures)} GitHub source snapshot(s) failed; retry with --rebuild-vendor.', file=sys.stderr)
        return 1
    return 2 if missing and not args.allow_incomplete else 0


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (OSError, ValueError, RuntimeError, subprocess.CalledProcessError) as exc:
        print(f'bootstrap failed: {exc}', file=sys.stderr)
        if isinstance(exc, subprocess.CalledProcessError) and exc.stderr:
            print(exc.stderr, file=sys.stderr)
        sys.exit(1)
