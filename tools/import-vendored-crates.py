#!/usr/bin/env python3
"""Import already-vendored crates from a local checkout into a Cargo directory source.

Only lockfile identities/checksum metadata and file digests are checked; this
cannot authenticate the original .crate or detect a source that regenerated
both the code and its metadata. Imported third-party code needs review.
"""
import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import shutil
import sys
import tempfile
import tomllib


def registry_packages(lock):
    with open(lock, 'rb') as f:
        return {(p['name'], p['version']): p['checksum'] for p in tomllib.load(f)['package']
                if p.get('source', '').startswith('registry+') and 'checksum' in p}


def checked_file(root, rel):
    if not isinstance(rel, str) or not rel or '\\' in rel:
        raise ValueError('invalid file path')
    path = PurePosixPath(rel)
    if path.is_absolute() or any(p in ('.', '..') for p in path.parts):
        raise ValueError(f'unsafe path: {rel}')
    target = root.joinpath(*path.parts)
    for parent in [target, *target.parents]:
        if parent == root:
            break
        if parent.is_symlink():
            raise ValueError(f'symlink: {rel}')
    if not target.is_file():
        raise ValueError(f'missing file: {rel}')
    return target


def inspect(crate, packages):
    if crate.is_symlink():
        raise ValueError('crate directory is a symlink')
    with checked_file(crate, 'Cargo.toml').open('rb') as f:
        pkg = tomllib.load(f)['package']
    key = (pkg['name'], pkg['version'])
    if key not in packages:
        return None
    with checked_file(crate, '.cargo-checksum.json').open() as f:
        metadata = json.load(f)
    if metadata.get('package') != packages[key]:
        raise ValueError('lockfile checksum metadata differs')
    files = metadata.get('files')
    if not isinstance(files, dict) or 'Cargo.toml' not in files:
        raise ValueError('missing manifest file hash')
    for name, expected in files.items():
        path = checked_file(crate, name)
        with path.open('rb') as f:
            actual = hashlib.file_digest(f, 'sha256').hexdigest()
        if actual != expected:
            raise ValueError(f'file hash mismatch: {name}')
    return key, metadata


def copy_verified(crate, key, metadata, dest):
    target = dest / f'{key[0]}-{key[1]}'
    if target.exists():
        with (target / '.cargo-checksum.json').open() as f:
            current = json.load(f)
        if current != metadata:
            raise ValueError('existing package differs: refusing overwrite')
        return False
    with tempfile.TemporaryDirectory(prefix='.crate-', dir=dest) as tmp:
        staging = Path(tmp) / 'crate'
        staging.mkdir()
        for name in metadata['files']:
            source = checked_file(crate, name)
            output = staging.joinpath(*PurePosixPath(name).parts)
            output.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, output)
            shutil.copymode(source, output)
        shutil.copyfile(crate / '.cargo-checksum.json', staging / '.cargo-checksum.json')
        staging.rename(target)
    return True


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--source', type=Path, required=True, help='directory containing vendored crate directories')
    ap.add_argument('--dest', type=Path, required=True, help='Cargo directory source')
    ap.add_argument('--lock', type=Path, default=Path('Cargo.lock'))
    ap.add_argument('--source-label', required=True, help='source repository and revision, for the provenance log')
    ap.add_argument('--provenance', type=Path, required=True)
    args = ap.parse_args()
    packages = registry_packages(args.lock)
    args.dest.mkdir(parents=True, exist_ok=True)
    records = json.loads(args.provenance.read_text()) if args.provenance.exists() else {}
    counts = {'imported': 0, 'existing': 0, 'unmatched': 0, 'rejected': 0}
    for crate in sorted(args.source.iterdir()):
        if not crate.is_dir() or not (crate / 'Cargo.toml').is_file():
            continue
        try:
            found = inspect(crate, packages)
            if found is None:
                counts['unmatched'] += 1
                continue
            key, metadata = found
            imported = copy_verified(crate, key, metadata, args.dest)
            counts['imported' if imported else 'existing'] += 1
            if imported:
                records[f'{key[0]} {key[1]}'] = args.source_label
        except (OSError, ValueError, KeyError, tomllib.TOMLDecodeError) as e:
            counts['rejected'] += 1
            print(f'rejected {crate.name}: {e}', file=sys.stderr)
    args.provenance.parent.mkdir(parents=True, exist_ok=True)
    args.provenance.write_text(json.dumps(records, indent=2, sort_keys=True) + '\n')
    print(' '.join(f'{k}={v}' for k, v in counts.items()))
    print('Warning: directory-source hashes do not authenticate the original crates.io archives.')
    return 1 if counts['rejected'] else 0


if __name__ == '__main__':
    sys.exit(main())
