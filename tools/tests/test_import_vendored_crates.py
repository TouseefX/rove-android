import hashlib
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest

spec = importlib.util.spec_from_file_location('bulk_vendor', Path(__file__).parents[1] / 'import-vendored-crates.py')
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class ImportTests(unittest.TestCase):
    def make_crate(self, root):
        crate = root / 'foo'
        crate.mkdir()
        manifest = b'[package]\nname="foo"\nversion="1.2.3"\n'
        (crate / 'Cargo.toml').write_bytes(manifest)
        (crate / 'BUILD.bazel').write_text('not part of upstream package')
        metadata = {'files': {'Cargo.toml': hashlib.sha256(manifest).hexdigest()}, 'package': 'abc'}
        (crate / '.cargo-checksum.json').write_text(json.dumps(metadata))
        return crate, metadata

    def test_import_and_extra_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            crate, metadata = self.make_crate(root)
            key, checked = module.inspect(crate, {('foo', '1.2.3'): 'abc'})
            dest = root / 'vendor'
            dest.mkdir()
            self.assertTrue(module.copy_verified(crate, key, checked, dest))
            self.assertFalse(module.copy_verified(crate, key, checked, dest))
            self.assertFalse((dest / 'foo-1.2.3' / 'BUILD.bazel').exists())
            self.assertEqual(json.loads((dest / 'foo-1.2.3' / '.cargo-checksum.json').read_text()), metadata)

    def test_mismatch_and_traversal(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            crate, metadata = self.make_crate(root)
            with self.assertRaises(ValueError):
                module.inspect(crate, {('foo', '1.2.3'): 'different'})
            metadata['files']['../outside'] = 'x'
            (crate / '.cargo-checksum.json').write_text(json.dumps(metadata))
            with self.assertRaises(ValueError):
                module.inspect(crate, {('foo', '1.2.3'): 'abc'})

    def test_symlink_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            crate, metadata = self.make_crate(root)
            (root / 'other').write_text('outside')
            (crate / 'link').symlink_to(root / 'other')
            metadata['files']['link'] = hashlib.sha256(b'outside').hexdigest()
            (crate / '.cargo-checksum.json').write_text(json.dumps(metadata))
            with self.assertRaises(ValueError):
                module.inspect(crate, {('foo', '1.2.3'): 'abc'})

    def test_modified_file_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            crate, _ = self.make_crate(root)
            (crate / 'Cargo.toml').write_text('[package]\nname="foo"\nversion="1.2.3"\n#modified\n')
            with self.assertRaises(ValueError):
                module.inspect(crate, {('foo', '1.2.3'): 'abc'})


if __name__ == '__main__':
    unittest.main()
