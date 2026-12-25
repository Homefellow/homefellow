"""Exercise base-only public submission checks against real Git trees."""
from contextlib import chdir
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

import submissions


class Submissions(unittest.TestCase):
    def setUp(self):
        root = Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        self.trusted = root / "trusted"
        (self.trusted / "tools").mkdir(parents=True)
        shutil.copyfile("tools/bench.py", self.trusted / "tools/bench.py")
        (self.trusted / "bench/submissions").mkdir(parents=True)
        example = json.loads(Path("bench/submissions/example.json").read_text())
        shutil.copytree("bench/suites", self.trusted / "bench/suites")
        self.data = json.dumps(dict(example, id="sample"))
        repo = root / "checkout"
        repo.mkdir()
        self.enterContext(chdir(repo))
        submissions.git("init", "-q")
        self.sub = Path("bench/submissions")
        self.sub.mkdir(parents=True)
        self.existing = self.sub / "existing.json"
        self.existing.write_text("existing")
        submissions.git("add", str(self.existing))
        self.before = submissions.git("write-tree").decode().strip()

    def validate(self, queue=False):
        submissions.git("add", "--", "bench")
        after = submissions.git("write-tree").decode().strip()
        submissions.validate(self.before, after, self.trusted, queue=queue)

    def test_real_validator_and_queue_with_unrelated_inputs(self):
        self.validate()
        path = self.sub / "sample.json"
        path.write_text(self.data)
        Path("bench/ordinary").write_text("other")
        with self.assertRaisesRegex(ValueError, "separate"):
            self.validate()
        self.validate(queue=True)
        self.assertEqual((self.trusted / path).read_text(), self.data)

    def test_only_new_bounded_regular_files(self):
        path = self.sub / "sample.json"
        path.symlink_to(self.existing.name)
        with self.assertRaisesRegex(ValueError, "regular"):
            self.validate()
        path.unlink()
        path.write_text("a" * 16385)
        with self.assertRaisesRegex(ValueError, "Oversized"):
            self.validate()
        path.unlink()
        self.existing.write_text("changed")
        with self.assertRaisesRegex(ValueError, "regular"):
            self.validate(queue=True)

    def test_collision_checked_by_trusted_code(self):
        results = self.trusted / "bench/results"
        results.mkdir()
        (results / "sample.json").write_text("{}")
        (self.sub / "sample.json").write_text(self.data)
        with self.assertRaises(subprocess.CalledProcessError) as error:
            self.validate()
        self.assertIn(b"already exists", error.exception.stderr)
