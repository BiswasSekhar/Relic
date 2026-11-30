"""Exercise the real Mac download/setup scripts with a local GitHub release fixture.

Run after packaging: python3 tests/test_macos_installer.py --release dist/macos-release-v0.5.0
Uses temporary install prefixes and never registers or launches those test apps.
"""
import argparse
import functools
import hashlib
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import io
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile
import threading
import unittest

RELEASE = None


class QuietHandler(SimpleHTTPRequestHandler):
    def log_message(self, *_):
        pass


class MacInstallerTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if __import__('sys').platform != 'darwin':
            raise unittest.SkipTest('Native installer checks require macOS.')
        cls.temporary = tempfile.TemporaryDirectory(prefix='relic-installer-tests-')
        cls.root = Path(cls.temporary.name)
        cls.fixture = cls.root / 'release'
        shutil.copytree(RELEASE, cls.fixture)
        cls.server = ThreadingHTTPServer(('127.0.0.1', 0), functools.partial(QuietHandler, directory=str(cls.fixture)))
        cls.thread = threading.Thread(target=cls.server.serve_forever, daemon=True)
        cls.thread.start()
        cls.url = f'http://127.0.0.1:{cls.server.server_port}'
        cls.bootstrap = RELEASE / 'install-macos.sh'
        cls.original_archive = (cls.fixture / 'relic-macos-universal.tar.gz').read_bytes()
        cls.original_checksum = (cls.fixture / 'relic-macos-universal.tar.gz.sha256').read_bytes()

    @classmethod
    def tearDownClass(cls):
        cls.server.shutdown()
        cls.server.server_close()
        cls.thread.join()
        cls.temporary.cleanup()

    def setUp(self):
        (self.fixture / 'relic-macos-universal.tar.gz').write_bytes(self.original_archive)
        (self.fixture / 'relic-macos-universal.tar.gz.sha256').write_bytes(self.original_checksum)
        self.work = tempfile.TemporaryDirectory(prefix='case-', dir=self.root)
        self.prefix = Path(self.work.name) / 'Mac User'
        self.prefix.mkdir()
        self.addCleanup(self.work.cleanup)

    def install(self, *extra):
        # A clean stock-macOS PATH: no Homebrew, Rust, Node, or user Python.
        environment = {**os.environ, 'PATH': '/usr/bin:/bin:/usr/sbin:/sbin'}
        return subprocess.run(['/bin/bash', str(self.bootstrap), '--download-base', self.url,
                               '--prefix', str(self.prefix), '--no-open', '--no-register', *extra],
                              env=environment, text=True, capture_output=True, timeout=90)

    def archive(self, members):
        payload = self.fixture / 'relic-macos-universal.tar.gz'
        with tarfile.open(payload, 'w:gz') as tar:
            for info, data in members:
                tar.addfile(info, io.BytesIO(data) if data else None)
        digest = hashlib.sha256(payload.read_bytes()).hexdigest()
        (self.fixture / (payload.name + '.sha256')).write_text(f'{digest}  {payload.name}\n')

    def test_install_and_reinstall_back_up_edits_and_preserve_artifact_data(self):
        result = self.install()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        app = self.prefix / 'Applications/Relic.app'
        subprocess.run(['/usr/bin/codesign', '--verify', '--deep', '--strict', str(app)], check=True)
        self.assertEqual(set(subprocess.check_output(['/usr/bin/lipo', '-archs', str(app / 'Contents/MacOS/relic-opener')], text=True).split()), {'x86_64', 'arm64'})
        for folder in ['.claude', '.agents']:
            self.assertTrue((self.prefix / folder / 'skills/relic/SKILL.md').is_file())
        data = self.prefix / 'Library/Application Support/Relic/Apps/app-inkplate/user-data'
        data.parent.mkdir(parents=True)
        data.write_text('preserve installed artifact data')
        custom = self.prefix / '.claude/skills/relic/my-local-edit.txt'
        custom.write_text('preserve skill edits in backup')
        result = self.install()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(data.read_text(), 'preserve installed artifact data')
        self.assertFalse(custom.exists())
        backups = list((self.prefix / 'Library/Application Support/Relic/Backups').glob('setup-*/claude-relic/my-local-edit.txt'))
        self.assertEqual(len(backups), 1)
        self.assertEqual(backups[0].read_text(), 'preserve skill edits in backup')
        self.assertFalse(list((self.prefix / '.claude/skills').glob('relic.backup-*')))
        self.assertFalse((self.prefix / 'Library/Application Support/Relic/setup.lock').exists())

    def test_checksum_failure_changes_nothing(self):
        (self.fixture / 'relic-macos-universal.tar.gz.sha256').write_text('0' * 64 + '  relic-macos-universal.tar.gz\n')
        result = self.install()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('checksum mismatch', result.stderr)
        self.assertEqual(list(self.prefix.iterdir()), [])

    def test_archive_path_traversal_is_rejected_before_extraction(self):
        info = tarfile.TarInfo('../outside.txt')
        info.size = 4
        self.archive([(info, b'evil')])
        result = self.install()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('unsafe path', result.stderr)
        self.assertEqual(list(self.prefix.iterdir()), [])

    def test_archive_symlinks_are_rejected_before_extraction(self):
        info = tarfile.TarInfo('Relic.app')
        info.type = tarfile.SYMTYPE
        info.linkname = '/tmp'
        self.archive([(info, b'')])
        result = self.install()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('links or special files', result.stderr)
        self.assertEqual(list(self.prefix.iterdir()), [])

    def test_staging_failure_preserves_existing_app_and_skills(self):
        result = self.install()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        app = self.prefix / 'Applications/Relic.app'
        before = hashlib.sha256((app / 'Contents/MacOS/relic-opener').read_bytes()).hexdigest()
        bad_config = self.prefix / 'not-a-directory'
        bad_config.write_text('occupied')
        result = self.install('--claude-config', str(bad_config))
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(hashlib.sha256((app / 'Contents/MacOS/relic-opener').read_bytes()).hexdigest(), before)
        self.assertTrue((self.prefix / '.claude/skills/relic/SKILL.md').exists())
        self.assertEqual(bad_config.read_text(), 'occupied')
        self.assertFalse((self.prefix / 'Library/Application Support/Relic/setup.lock').exists())


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--release', type=Path, required=True)
    args = parser.parse_args()
    RELEASE = args.release.resolve(strict=True)
    unittest.main(argv=[__file__])
