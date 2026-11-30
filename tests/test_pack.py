"""The packager refuses apps that the host would reject. Standard library only."""

from contextlib import redirect_stdout
import importlib.util
import io
import os
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest import mock
import zipfile

SCRIPT = Path(__file__).resolve().parents[1] / "skills/relic/scripts/pack.py"
spec = importlib.util.spec_from_file_location("relic_pack", SCRIPT)
packer = importlib.util.module_from_spec(spec)
spec.loader.exec_module(packer)


class LimitTests(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.source = Path(temp.name) / "site"
        self.source.mkdir()
        (self.source / "index.html").write_bytes(b"<!doctype html>")
        self.output = Path(temp.name) / "app.relic"

    def pack(self, name="Notes"):
        args = SimpleNamespace(source=self.source, output=self.output, id="notes", name=name, icon=None, summary_feed=False)
        with redirect_stdout(io.StringIO()):
            packer.pack(args)

    def assert_refused(self, message, name="Notes"):
        with self.assertRaisesRegex(ValueError, message):
            self.pack(name)
        self.assertFalse(self.output.exists(), "a refused build must not leave a package")

    def test_limits_match_the_host(self):
        host = (SCRIPT.parents[3] / "host/src/main.rs").read_text(encoding="utf-8")
        self.assertIn("const MAX_BYTES: u64 = 128 * 1024 * 1024;", host)
        self.assertIn("zip.len() > 8192", host)
        self.assertEqual((packer.MAX_BYTES, packer.MAX_MEMBERS), (128 * 1024 * 1024, 8192))

    def test_the_manifest_counts_toward_the_member_limit(self):
        for number in range(2):
            (self.source / f"{number}.txt").write_bytes(b"x")
        # Three web files and relic.json make four members.
        with mock.patch.object(packer, "MAX_MEMBERS", 4):
            self.pack()
        with zipfile.ZipFile(self.output) as archive:
            self.assertEqual(len(archive.infolist()), 4)
        self.output.unlink()
        with mock.patch.object(packer, "MAX_MEMBERS", 3):
            self.assert_refused("at most 2 web files")

    def test_too_much_unpacked_content_is_refused(self):
        (self.source / "data.bin").write_bytes(bytes(4096))
        with mock.patch.object(packer, "MAX_BYTES", 4096):
            self.assert_refused("128 MiB")

    def test_an_archive_that_outgrows_its_contents_is_refused(self):
        (self.source / "data.bin").write_bytes(os.urandom(4096))
        # The contents fit under this limit. ZIP headers and random data do not.
        with mock.patch.object(packer, "MAX_BYTES", 4250):
            self.assert_refused("128 MiB")

    def test_an_oversized_manifest_is_refused(self):
        self.assert_refused("shorter display name", name="n" * packer.MAX_MANIFEST_BYTES)


if __name__ == "__main__":
    unittest.main()
