#!/usr/bin/env python3
"""Run the isolated, non-production luaur compatibility probes.

Requires the local verified Cargo setup (tools/bootstrap-local-rust.py). Fetches
one pinned source archive, verifies its SHA-256, and builds outside the app's
Cargo workspace. No server bytecode is executed and this does not switch VMs.
"""
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile
import urllib.request

ROOT = Path(__file__).resolve().parents[2]
REV = 'cd667b6cf1bce8a03e82dfbaadc555ba804ada04'
SHA256 = '8607afea28af420004ebfe01c56e53811c5db7ccaac7f6203184425556655ff1'
DEST = ROOT / '.cache/luaur-current'
ARCHIVE = ROOT / '.cache/luaur-cd667b6c.tar.gz'


def main():
    toolchain = ROOT / '.cache/rove-toolchain'
    vendor = ROOT / '.cache/rove-verified/vendor'
    if not (toolchain / 'bin/cargo').is_file() or not vendor.is_dir():
        raise RuntimeError('run python3 tools/bootstrap-local-rust.py first')
    ARCHIVE.parent.mkdir(parents=True, exist_ok=True)
    if not ARCHIVE.exists() or hashlib.sha256(ARCHIVE.read_bytes()).hexdigest() != SHA256:
        url = f'https://codeload.github.com/TouseefX/luaur/tar.gz/{REV}'
        with urllib.request.urlopen(url, timeout=120) as response:
            data = response.read()
        if hashlib.sha256(data).hexdigest() != SHA256:
            raise RuntimeError('luaur archive hash mismatch')
        ARCHIVE.write_bytes(data)
    # Always extract a fresh verified copy; don't trust a previously modified cache.
    with tempfile.TemporaryDirectory(dir=ARCHIVE.parent) as temp:
        with tarfile.open(ARCHIVE, 'r:gz') as tf:
            members = tf.getmembers()
            prefix = f'luaur-{REV}/'
            for member in members:
                name = Path(member.name)
                if (not member.name.startswith(prefix) and member.name != prefix[:-1]) or name.is_absolute() or '..' in name.parts or not (member.isfile() or member.isdir()):
                    raise RuntimeError(f'unsafe archive member: {member.name}')
            # Only regular files and directories were accepted above. Extract
            # manually so this also works on Python versions without tar filters.
            for member in members:
                target = Path(temp) / member.name
                if member.isdir():
                    target.mkdir(parents=True, exist_ok=True)
                else:
                    target.parent.mkdir(parents=True, exist_ok=True)
                    with tf.extractfile(member) as source, target.open('wb') as output:
                        shutil.copyfileobj(source, output)
        if DEST.exists():
            shutil.rmtree(DEST)
        shutil.move(str(Path(temp) / prefix[:-1]), DEST)
    subprocess.run([sys.executable, str(ROOT / 'tools/luaur-probe/check_opcodes.py')],
                   cwd=ROOT, check=True)
    env = os.environ.copy()
    env['PATH'] = str(toolchain / 'bin') + os.pathsep + env.get('PATH', '')
    env['LD_LIBRARY_PATH'] = str(toolchain / 'lib') + os.pathsep + env.get('LD_LIBRARY_PATH', '')
    env['CARGO_TARGET_DIR'] = str(ROOT / '.cache/luaur-probe-target')
    command = [str(toolchain / 'bin/cargo'), '--offline',
               '--config', 'source.crates-io.replace-with="verified"',
               '--config', f'source.verified.directory="{vendor}"',
               'run', '--manifest-path', str(ROOT / 'tools/luaur-probe/Cargo.toml')]
    if (ROOT / 'tools/luaur-probe/Cargo.lock').is_file():
        command.insert(2, '--locked')
    if len(sys.argv) > 1:
        command.extend(['--', *sys.argv[1:]])
    return subprocess.run(command, cwd=ROOT, env=env).returncode


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (OSError, RuntimeError, tarfile.TarError, subprocess.CalledProcessError) as exc:
        print(f'luaur probe failed: {exc}', file=sys.stderr)
        sys.exit(1)
