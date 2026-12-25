"""Exercise the real release policy in a disposable repository."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path("scripts/lib").resolve()))
import release_evidence as gate


class Maintenance(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.path = Path(temp.name)
        for context in (patch.object(gate, "ROOT", self.path), patch.dict(os.environ, {
                "PATH": os.environ["PATH"], "HOME": temp.name, "GIT_CONFIG_NOSYSTEM": "1"
        }, clear=True)):
            context.start()
            self.addCleanup(context.stop)
        gate.git("init", "-q", "-b", "main", ".")
        self.write_commit("1.0.0")

    def write_commit(self, version):
        (self.path / "VERSION").write_text(version + "\n")
        (self.path / "CHANGELOG.md").write_text(f"## [{version}]\n- Synthetic test release\n")
        gate.git("add", "VERSION", "CHANGELOG.md")
        gate.git("-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
                 "commit", "--allow-empty", "-qm", version)

    def test_parallel_maintenance_and_next_minor(self):
        gate.git("tag", "v1.0.0")
        self.write_commit("1.1.0")
        self.assertEqual(gate.source()["version"], "1.1.0")
        gate.git("switch", "-q", "-c", "release/1.0", "v1.0.0")
        self.write_commit("1.0.1")
        self.assertEqual(gate.source()["version"], "1.0.1")
        gate.git("tag", "v1.0.1")
        with self.assertRaises(ValueError):
            gate.source()
        self.write_commit("1.0.2")
        self.assertEqual(gate.source()["version"], "1.0.2")
        self.assertEqual(gate.git("show", "main:VERSION"), "1.1.0")

    def test_unshipped_wrong_or_stale_line(self):
        gate.git("switch", "-q", "-c", "release/1.0")
        for v in ("1.0.0", "1.1.1", "1.0.1"):
            self.write_commit(v)
            with self.assertRaises(ValueError, msg=v):
                gate.source()
        gate.git("tag", "v1.0.0", "main")
        gate.git("tag", "v1.0.3")
        with self.assertRaises(ValueError):
            gate.source()

    def test_tag_must_belong_to_this_line(self):
        gate.git("switch", "-q", "-c", "release/1.0")
        self.write_commit("1.0.1")
        gate.git("switch", "-q", "main")
        self.write_commit("0.9.9")
        self.write_commit("1.0.0")
        # A release tag on a different branch may point to a non-ancestor.
        gate.git("tag", "v1.0.0")
        gate.git("switch", "-q", "release/1.0")
        with self.assertRaises((ValueError, subprocess.CalledProcessError)):
            gate.source()

    def test_test_build_config_never_qualifies(self):
        with patch.dict(os.environ, HF_CHANNEL="staging"), self.assertRaises(ValueError):
            gate.source()
