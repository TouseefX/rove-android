import importlib.util
import hashlib
import io
import tarfile
from pathlib import Path
import tempfile
import unittest
from unittest import mock

spec = importlib.util.spec_from_file_location('bootstrap', Path(__file__).parents[1] / 'bootstrap-local-rust.py')
bootstrap = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bootstrap)


class BootstrapTests(unittest.TestCase):
    def test_candidate_directories_and_build_metadata(self):
        names = {'foo', 'bar-1.2.3', 'baz-2.0.1', 'unrelated'}
        packages = {('foo', '1.0.0'): 'a', ('bar', '1.2.3'): 'b',
                    ('baz', '2.0.1+build'): 'c'}
        self.assertEqual(bootstrap.candidate_dirnames(names, packages), ['bar-1.2.3', 'baz-2.0.1', 'foo'])

    def test_reject_archive_traversal(self):
        for path in ['../outside', '/tmp/outside', 'vendor/../../out', 'vendor\\outside']:
            with self.subTest(path=path), self.assertRaises(ValueError):
                bootstrap.checked_tar_name(path)
        self.assertEqual(bootstrap.checked_tar_name('vendor/foo/Cargo.toml').as_posix(), 'vendor/foo/Cargo.toml')

    def test_toolchain_members_restricted(self):
        self.assertEqual(bootstrap.npm_tool_path('cargo', Path('package/cargo/bin/cargo')), 'bin/cargo')
        self.assertIsNone(bootstrap.npm_tool_path('cargo', Path('package/bin/cargo')))
        self.assertEqual(bootstrap.npm_tool_path('rustc', Path('package/rustc/lib/librustc_driver.so')),
                         'lib/librustc_driver.so')
        self.assertIsNone(bootstrap.npm_tool_path('rustc', Path('package/rustc/bin/rust-gdb')))
        self.assertEqual(bootstrap.npm_tool_path('rustc', Path('package/rustc/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld')),
                         'lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld')

    def test_verified_bundle_restore_and_link_rejection(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            path = root / 'bundle.tar.gz'
            with tarfile.open(path, 'w:gz') as tf:
                info = tarfile.TarInfo('vendor/foo/Cargo.toml')
                contents = b'[package]\nname="foo"\nversion="1.0.0"\n'
                info.size = len(contents)
                tf.addfile(info, io.BytesIO(contents))
            before = bootstrap.BUNDLE_SHA256
            try:
                bootstrap.BUNDLE_SHA256 = hashlib.sha256(path.read_bytes()).hexdigest()
                bootstrap.restore_bundle(path, root / 'out')
                self.assertEqual((root / 'out/vendor/foo/Cargo.toml').read_bytes(), contents)
                with tarfile.open(path, 'w:gz') as tf:
                    link = tarfile.TarInfo('vendor/link')
                    link.type = tarfile.SYMTYPE
                    link.linkname = '../../outside'
                    tf.addfile(link)
                bootstrap.BUNDLE_SHA256 = hashlib.sha256(path.read_bytes()).hexdigest()
                with self.assertRaisesRegex(ValueError, 'unsupported archive member'):
                    bootstrap.restore_bundle(path, root / 'other')
            finally:
                bootstrap.BUNDLE_SHA256 = before

    def test_git_prefetch_tries_offline_before_network(self):
        ok = mock.Mock(returncode=0)
        with mock.patch.object(bootstrap.subprocess, 'run', return_value=ok) as run:
            bootstrap.prefetch_locked_git_sources(Path('/verified'))
        self.assertEqual(run.call_count, 1)
        self.assertIn('--offline', run.call_args.args[0])
        self.assertIn('--locked', run.call_args.args[0])

    def test_git_prefetch_falls_back_to_network(self):
        missing = mock.Mock(returncode=1)
        ok = mock.Mock(returncode=0)
        with mock.patch.object(bootstrap.subprocess, 'run', side_effect=[missing, ok]) as run:
            bootstrap.prefetch_locked_git_sources(Path('/verified'))
        self.assertEqual(run.call_count, 2)
        self.assertIn('--offline', run.call_args_list[0].args[0])
        self.assertNotIn('--offline', run.call_args_list[1].args[0])
        self.assertTrue(run.call_args_list[1].kwargs['check'])

    def test_invalid_bundle_digest_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'bundle.tar.gz'
            path.write_bytes(b'not an authentic local bundle')
            with self.assertRaisesRegex(ValueError, 'checksum mismatch'):
                bootstrap.restore_bundle(path, Path(tmp) / 'out')


if __name__ == '__main__':
    unittest.main()
