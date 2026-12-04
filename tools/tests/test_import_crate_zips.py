import hashlib
import importlib.util
import io
from pathlib import Path
import tarfile
import tempfile
import unittest
from unittest import mock
import zipfile

spec = importlib.util.spec_from_file_location('crate_zips', Path(__file__).parents[1] / 'import-crate-zips.py')
mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mod)


def make_crate(name='foo', version='1.2.3', malicious=False):
    data = io.BytesIO()
    with tarfile.open(fileobj=data, mode='w:gz') as tar:
        manifest = f'[package]\nname="{name}"\nversion="{version}"\n'.encode()
        entry = tarfile.TarInfo(f'{name}-{version}/Cargo.toml')
        entry.size = len(manifest)
        tar.addfile(entry, io.BytesIO(manifest))
        if malicious:
            link = tarfile.TarInfo(f'{name}-{version}/link')
            link.type = tarfile.SYMTYPE
            link.linkname = '../../outside'
            tar.addfile(link)
    return data.getvalue()


def make_zip(path, entries):
    with zipfile.ZipFile(path, 'w') as out:
        for name, blob in entries:
            out.writestr(name, blob)


class ImportArchiveTests(unittest.TestCase):
    def test_import_original_and_checksums(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp); blob = make_crate(); z = base / 'source.txt'
            sha = hashlib.sha256(blob).hexdigest()
            make_zip(z, [('foo-1.2.3.crate', blob)])
            pkg = {'foo-1.2.3.crate': ('foo', '1.2.3', sha)}
            dest = base / 'vendor'
            self.assertEqual(mod.import_zips([z], pkg, dest), 1)
            import json
            meta = json.loads((dest / 'foo-1.2.3/.cargo-checksum.json').read_text())
            self.assertEqual(meta['package'], sha)
            self.assertEqual(meta['files']['Cargo.toml'], hashlib.sha256((dest / 'foo-1.2.3/Cargo.toml').read_bytes()).hexdigest())

    def test_bad_checksum_preserves_previous_source(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp); z = base / 'source.zip'; make_zip(z, [('foo-1.2.3.crate', make_crate())])
            dest = base / 'vendor'; dest.mkdir(); (dest / 'sentinel').write_text('kept')
            with self.assertRaisesRegex(ValueError, 'checksum mismatch'):
                mod.import_zips([z], {'foo-1.2.3.crate': ('foo', '1.2.3', '0' * 64)}, dest)
            self.assertEqual((dest / 'sentinel').read_text(), 'kept')

    def test_failed_install_restores_previous_source(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp); blob = make_crate(); z = base / 'source.zip'
            make_zip(z, [('foo-1.2.3.crate', blob)])
            pkg = {'foo-1.2.3.crate': ('foo', '1.2.3', hashlib.sha256(blob).hexdigest())}
            dest = base / 'vendor'; dest.mkdir(); (dest / 'sentinel').write_text('kept')
            replace = mod.os.replace
            def fail_install(source, target):
                if Path(source).name == 'vendor' and Path(target) == dest:
                    raise OSError('simulated replacement failure')
                return replace(source, target)
            with mock.patch.object(mod.os, 'replace', side_effect=fail_install):
                with self.assertRaisesRegex(OSError, 'simulated'):
                    mod.import_zips([z], pkg, dest)
            self.assertEqual((dest / 'sentinel').read_text(), 'kept')

    def test_reject_unexpected_and_missing(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp); z = base / 'source.zip'; make_zip(z, [('../bad.crate', b'x')])
            with self.assertRaisesRegex(ValueError, 'unexpected'):
                mod.inventory([z], {'foo-1.2.3.crate': ('foo', '1.2.3', '0' * 64)})

    def test_reject_tar_traversal(self):
        for name in ('foo-1.2.3/../../escape', '/foo-1.2.3/file',
                     'other-1.0.0/file', r'foo-1.2.3\escape'):
            with self.subTest(name=name), self.assertRaises(ValueError):
                mod.safe_member_path(tarfile.TarInfo(name), 'foo-1.2.3')

    def test_reject_missing_package(self):
        with tempfile.TemporaryDirectory() as tmp:
            z = Path(tmp) / 'empty.zip'; make_zip(z, [])
            with self.assertRaisesRegex(ValueError, 'missing 1'):
                mod.inventory([z], {'foo-1.2.3.crate': ('foo', '1.2.3', '0' * 64)})

    def test_reject_tar_symlinks(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp); z = base / 'source.zip'; blob = make_crate(malicious=True)
            make_zip(z, [('foo-1.2.3.crate', blob)])
            pkg = {'foo-1.2.3.crate': ('foo', '1.2.3', hashlib.sha256(blob).hexdigest())}
            with self.assertRaisesRegex(ValueError, 'unsupported archive member'):
                mod.import_zips([z], pkg, base / 'vendor')

    def test_reject_duplicate_zip_entries(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp); a = base / 'a.zip'; b = base / 'b.zip'
            blob = make_crate(); make_zip(a, [('foo-1.2.3.crate', blob)]); make_zip(b, [('foo-1.2.3.crate', blob)])
            with self.assertRaisesRegex(ValueError, 'duplicate'):
                mod.inventory([a, b], {'foo-1.2.3.crate': ('foo', '1.2.3', hashlib.sha256(blob).hexdigest())})


if __name__ == '__main__':
    unittest.main()
