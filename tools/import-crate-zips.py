#!/usr/bin/env python3
"""Import original crates.io archives from ZIP files into a local Cargo source.

Every .crate's SHA-256 is checked against Cargo.lock before extraction. ZIPs
may have any extension; their contents must be flat .crate filenames. The
source is replaced only after *all* lockfile archives have verified and safely
extracted. This script never downloads or runs crate code.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import shutil
import stat
import sys
import tarfile
import tempfile
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_ARCHIVES = ROOT / 'local-crate-archives'
DEFAULT_DEST = ROOT / '.cache' / 'rove-verified' / 'vendor'
MAX_CRATE = 512 * 1024 * 1024
MAX_UNPACKED_CRATE = 2 * 1024 * 1024 * 1024


def lock_packages(path):
    with path.open('rb') as f:
        lock = tomllib.load(f)
    packages = {}
    for p in lock['package']:
        if not p.get('source', '').startswith('registry+'):
            continue
        name, version, checksum = p['name'], p['version'], p['checksum']
        key = f'{name}-{version}.crate'
        if key in packages:
            raise ValueError(f'duplicate package filename in lockfile: {key}')
        packages[key] = (name, version, checksum)
    return packages


def inventory(paths, packages):
    seen = {}
    for path in paths:
        with zipfile.ZipFile(path) as archive:
            for info in archive.infolist():
                if info.is_dir():
                    raise ValueError(f'directory inside ZIP is not allowed: {info.filename}')
                filename = info.filename
                if '/' in filename or '\\' in filename or filename not in packages:
                    raise ValueError(f'unexpected ZIP entry: {filename}')
                mode = info.external_attr >> 16
                if stat.S_ISLNK(mode) or info.flag_bits & 1:
                    raise ValueError(f'unsafe ZIP entry: {filename}')
                if info.file_size > MAX_CRATE:
                    raise ValueError(f'crate exceeds size limit: {filename}')
                if filename in seen:
                    raise ValueError(f'duplicate ZIP entry: {filename}')
                seen[filename] = path
    missing = sorted(set(packages) - set(seen))
    if missing:
        raise ValueError(f'missing {len(missing)} locked packages: {", ".join(missing[:12])}')
    return seen


def safe_member_path(member, root_name):
    name = member.name
    if '\\' in name:
        raise ValueError(f'unsafe archive path: {name}')
    parts = PurePosixPath(name)
    if parts.is_absolute() or '..' in parts.parts or not parts.parts or parts.parts[0] != root_name:
        raise ValueError(f'archive path outside crate: {name}')
    return parts.parts[1:]


def extract_crate(source, pkg, destination):
    name, version, expected = pkg
    root_name = f'{name}-{version}'
    checksum = hashlib.sha256()
    with tempfile.SpooledTemporaryFile(max_size=8 * 1024 * 1024) as spool:
        while True:
            chunk = source.read(1024 * 1024)
            if not chunk:
                break
            checksum.update(chunk)
            spool.write(chunk)
        if checksum.hexdigest() != expected:
            raise ValueError(f'lockfile checksum mismatch: {root_name}')
        spool.seek(0)
        target = destination / root_name
        target.mkdir()
        hashes, seen, total = {}, set(), 0
        with tarfile.open(fileobj=spool, mode='r:gz') as tar:
            for member in tar:
                parts = safe_member_path(member, root_name)
                if not parts:
                    if member.isdir():
                        continue
                    raise ValueError(f'invalid root member: {member.name}')
                rel = PurePosixPath(*parts).as_posix()
                if rel == '.cargo-checksum.json' or rel in seen:
                    raise ValueError(f'duplicate or reserved member: {member.name}')
                seen.add(rel)
                output = target.joinpath(*parts)
                if member.isdir():
                    output.mkdir(parents=True, exist_ok=True)
                elif member.isfile():
                    total += member.size
                    if total > MAX_UNPACKED_CRATE:
                        raise ValueError(f'unpacked crate exceeds size limit: {root_name}')
                    output.parent.mkdir(parents=True, exist_ok=True)
                    src = tar.extractfile(member)
                    if src is None:
                        raise ValueError(f'cannot read archive member: {member.name}')
                    file_hash = hashlib.sha256()
                    with src, output.open('xb') as out:
                        while True:
                            data = src.read(1024 * 1024)
                            if not data:
                                break
                            file_hash.update(data)
                            out.write(data)
                    output.chmod(member.mode & 0o777)
                    hashes[rel] = file_hash.hexdigest()
                else:
                    raise ValueError(f'unsupported archive member: {member.name}')
        with (target / 'Cargo.toml').open('rb') as f:
            manifest = tomllib.load(f)['package']
        if (manifest['name'], manifest['version']) != (name, version):
            raise ValueError(f'crate manifest identity mismatch: {root_name}')
        (target / '.cargo-checksum.json').write_text(json.dumps({'files': hashes, 'package': expected}))


def import_zips(paths, packages, dest, workers=6):
    inventory(paths, packages)
    dest.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='.crate-import-', dir=dest.parent) as tmp:
        stage = Path(tmp) / 'vendor'
        stage.mkdir()
        def worker(path):
            count = 0
            with zipfile.ZipFile(path) as z:
                for info in z.infolist():
                    with z.open(info) as src:
                        extract_crate(src, packages[info.filename], stage)
                    count += 1
            print(f'{path.name}: verified and unpacked {count}', flush=True)
            return count
        with ThreadPoolExecutor(max_workers=min(workers, len(paths))) as pool:
            total = sum(pool.map(worker, paths))
        if total != len(packages):
            raise ValueError('not all packages were imported')
        # The caller controls dest. A failed import never touches existing data.
        backup = Path(tmp) / 'previous'
        if dest.exists():
            os.replace(dest, backup)
        try:
            os.replace(stage, dest)
        except OSError:
            if backup.exists():
                os.replace(backup, dest)
            raise
    return total


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--zip-dir', type=Path, default=DEFAULT_ARCHIVES)
    ap.add_argument('--dest', type=Path, default=DEFAULT_DEST)
    ap.add_argument('--lock', type=Path, default=ROOT / 'Cargo.lock')
    ap.add_argument('--workers', type=int, default=6)
    args = ap.parse_args()
    if args.workers < 1 or args.workers > 32:
        ap.error('--workers must be between 1 and 32')
    paths = sorted(p for p in args.zip_dir.iterdir() if p.is_file() and zipfile.is_zipfile(p))
    if not paths:
        raise ValueError(f'no ZIP files found in {args.zip_dir}')
    packages = lock_packages(args.lock)
    total = import_zips(paths, packages, args.dest, args.workers)
    print(f'Verified {total}/{len(packages)} original .crate files against Cargo.lock.')
    print(f'Cargo directory source: {args.dest}')


if __name__ == '__main__':
    try:
        main()
    except (OSError, ValueError, KeyError, tarfile.TarError, zipfile.BadZipFile, tomllib.TOMLDecodeError) as exc:
        print(f'import failed: {exc}', file=sys.stderr)
        sys.exit(1)
