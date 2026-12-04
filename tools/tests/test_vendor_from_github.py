import importlib.util
import io
import os
from pathlib import Path
import tarfile
import tempfile
import unittest

spec = importlib.util.spec_from_file_location('vendor', Path(__file__).parents[1] / 'vendor-from-github.py')
vendor = importlib.util.module_from_spec(spec)
spec.loader.exec_module(vendor)


class VendorTests(unittest.TestCase):
    def test_inherited_version_and_wrong_version(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / 'Cargo.toml').write_text('[workspace]\n[workspace.package]\nversion = "1.2.3"\n')
            sub = root / 'member'
            sub.mkdir()
            (sub / 'Cargo.toml').write_text('[package]\nname = "example"\nversion.workspace = true\n')
            self.assertEqual(vendor.find_subcrate(tmp, 'example', '1.2.3'), str(sub))
            self.assertIsNone(vendor.find_subcrate(tmp, 'example', '9.9.9'))
            self.assertTrue(vendor.manifest_issues(sub / 'Cargo.toml'))

    def test_safe_archive_rejects_traversal_and_links(self):
        for name, kind in [('../outside', tarfile.REGTYPE), ('repo/link', tarfile.SYMTYPE)]:
            with self.subTest(name=name), tempfile.TemporaryDirectory() as tmp:
                blob = io.BytesIO()
                with tarfile.open(fileobj=blob, mode='w') as tf:
                    info = tarfile.TarInfo(name)
                    info.type = kind
                    info.linkname = '../../outside'
                    tf.addfile(info)
                blob.seek(0)
                with tarfile.open(fileobj=blob) as tf:
                    with self.assertRaises(ValueError):
                        vendor.extract_safely(tf, tmp)

    def test_registry_packages_only(self):
        self.assertTrue(all(checksum for _, _, checksum in vendor.lock_packages()))

    def test_workspace_manifest_detection(self):
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / 'Cargo.toml'
            p.write_text('[package]\nname="foo"\nversion="1.0.0"\n[dependencies]\nbar={path="../bar", version="1"}\n')
            self.assertTrue(vendor.manifest_issues(p))


if __name__ == '__main__':
    unittest.main()
