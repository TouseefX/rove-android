import importlib.util
from pathlib import Path
import tempfile
import unittest
import zipfile
from unittest import mock

spec = importlib.util.spec_from_file_location('local_cargo', Path(__file__).parents[1] / 'local-cargo.py')
local = importlib.util.module_from_spec(spec)
spec.loader.exec_module(local)


class LocalCargoTests(unittest.TestCase):
    def test_runs_offline_in_workspace_with_absolute_vendor_path(self):
        with tempfile.TemporaryDirectory(prefix="path with spaces ") as tmp:
            root = Path(tmp)
            toolchain = root / '.cache/rove-toolchain'
            vendor = root / '.cache/rove-verified/vendor'
            (toolchain / 'bin').mkdir(parents=True)
            (toolchain / 'bin/cargo').touch()
            vendor.mkdir(parents=True)
            with mock.patch.multiple(local, ROOT=root, TOOLCHAIN=toolchain, VENDOR=vendor), \
                    mock.patch.object(local.subprocess, 'run') as run:
                run.return_value.returncode = 7
                self.assertEqual(local.main(['test', '-p', 'rustudio-core', '--lib']), 7)
                args, kwargs = run.call_args
                self.assertEqual(args[0][:3], [str(toolchain / 'bin/cargo'), '--offline', '--locked'])
                self.assertIn('source.verified.directory="' + str(vendor) + '"', args[0])
                self.assertEqual(args[0][-4:], ['test', '-p', 'rustudio-core', '--lib'])
                self.assertEqual(kwargs['cwd'], root)
                self.assertTrue(kwargs['env']['PATH'].startswith(str(toolchain / 'bin')))

    def test_missing_archives_fail_without_falling_back_to_github(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            with mock.patch.multiple(local, ROOT=root, TOOLCHAIN=root / 'toolchain', VENDOR=root / 'vendor'), \
                    mock.patch.object(local.subprocess, 'run') as run:
                with self.assertRaisesRegex(RuntimeError, 'six ZIPs'):
                    local.main(['check'])
                run.assert_not_called()

    def test_missing_vendor_runs_full_bootstrap_when_zip_exists(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp); vendor = root / 'vendor'
            archives = root / 'local-crate-archives'; archives.mkdir()
            with zipfile.ZipFile(archives / 'part.txt', 'w'):
                pass
            def run(args, **kwargs):
                if 'bootstrap-local-rust.py' in args[1]:
                    vendor.mkdir()
                return mock.Mock(returncode=0)
            with mock.patch.multiple(local, ROOT=root, TOOLCHAIN=root / 'toolchain', VENDOR=vendor), \
                    mock.patch.object(local.subprocess, 'run', side_effect=run) as proc:
                self.assertEqual(local.main(['test', '--lib']), 0)
                self.assertEqual(len(proc.call_args_list[0].args[0]), 2)
                self.assertEqual(proc.call_args_list[1].args[0][-2:], ['test', '--lib'])

    def test_toolchain_only_restore_if_vendor_already_exists(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp); vendor = root / 'vendor'; vendor.mkdir()
            with mock.patch.multiple(local, ROOT=root, TOOLCHAIN=root / 'toolchain', VENDOR=vendor), \
                    mock.patch.object(local.subprocess, 'run') as run:
                run.return_value.returncode = 0
                self.assertEqual(local.main(['check']), 0)
                self.assertEqual(run.call_args_list[0].args[0][-1], '--toolchain-only')
                self.assertEqual(run.call_args_list[1].args[0][-1], 'check')


if __name__ == '__main__':
    unittest.main()
