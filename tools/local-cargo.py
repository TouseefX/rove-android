#!/usr/bin/env python3
"""Run Cargo offline with the restored toolchain and verified crate source.

Examples:
  python3 tools/local-cargo.py check -p rustudio-core
  python3 tools/local-cargo.py test -p rustudio-core -p rustudio-live --lib

If the toolchain or verified directory is missing, run the bootstrap first.
The six original ZIPs must be available in local-crate-archives/ after a reset.
"""
import json
import os
from pathlib import Path
import subprocess
import sys
import zipfile

ROOT = Path(__file__).resolve().parent.parent
TOOLCHAIN = ROOT / '.cache' / 'rove-toolchain'
VENDOR = ROOT / '.cache' / 'rove-verified' / 'vendor'


def main(args):
    if not args or args[0] in ('-h', '--help'):
        print(__doc__)
        return 0 if args else 2
    if not (TOOLCHAIN / 'bin' / 'cargo').is_file() or not VENDOR.is_dir():
        if not VENDOR.is_dir():
            archives = ROOT / 'local-crate-archives'
            if not archives.is_dir() or not any(p.is_file() and zipfile.is_zipfile(p) for p in archives.iterdir()):
                raise RuntimeError('verified crates are unavailable; put the six ZIPs in local-crate-archives/')
        print('Restoring the local toolchain and crate source first...', flush=True)
        command = [sys.executable, str(ROOT / 'tools' / 'bootstrap-local-rust.py')]
        if VENDOR.is_dir():
            command.append('--toolchain-only')
        subprocess.run(command, cwd=ROOT, check=True)
    if not VENDOR.is_dir():
        raise RuntimeError('verified crates are unavailable; put the six ZIPs in local-crate-archives/')
    env = os.environ.copy()
    env['PATH'] = str(TOOLCHAIN / 'bin') + os.pathsep + env.get('PATH', '')
    env['LD_LIBRARY_PATH'] = str(TOOLCHAIN / 'lib') + os.pathsep + env.get('LD_LIBRARY_PATH', '')
    cmd = [str(TOOLCHAIN / 'bin' / 'cargo'), '--offline', '--locked',
           '--config', 'source.crates-io.replace-with="verified"',
           '--config', 'source.verified.directory=' + json.dumps(str(VENDOR)), *args]
    return subprocess.run(cmd, cwd=ROOT, env=env).returncode


if __name__ == '__main__':
    try:
        sys.exit(main(sys.argv[1:]))
    except (OSError, RuntimeError, subprocess.CalledProcessError) as exc:
        print(f'local Cargo failed: {exc}', file=sys.stderr)
        sys.exit(1)
