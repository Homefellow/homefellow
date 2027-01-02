"""Exercise the CLI against disposable local sources and fictional notes."""
from contextlib import chdir, redirect_stderr, redirect_stdout
from io import BytesIO, StringIO
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

TOOL = Path(__file__).resolve().with_name("qa.py")
sys.path.insert(0, str(TOOL.parent))
import qa
sys.path.pop(0)

NOTES = dict(ask="Keep the correct author", setup="Fresh Rivera preview, phone, Sam then Jo",
             steps=["Switch to Jo", "Save oats", "Reopen Kitchen"],
             expected="Jo added oats", outcome="pass", observed="One row credited to Jo",
             gaps=["Tablet"])


class QA(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.scratch = Path(tmp.name)
        self.root = self.scratch / "source"
        self.root.mkdir()
        self.env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
        self.env.update(HOME=tmp.name, GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull)
        self.git("init", "-q", "--template=")
        self.app = self.root / "app"
        self.app.write_text("old")
        (self.root / ".gitignore").write_text("out/\n")
        self.git("add", ".")
        self.git("commit", "-qm", "fixture")
        self.result = self.scratch / "qa.json"
        self.before = self.scratch / "before.json"

    def git(self, *args):
        subprocess.run(["git", "-c", "user.name=QA", "-c", "user.email=qa@example.invalid",
                        *args], cwd=self.root, env=self.env, check=True)

    def cli(self, *args, data="", code=0):
        # Keep the real Git calls and parser, but start Python only once.
        output = StringIO()
        with chdir(self.root), patch.dict(os.environ, self.env, clear=True), \
                redirect_stdout(output), redirect_stderr(output):
            status = qa.main(list(map(str, args)), BytesIO(data.encode()))
        self.assertEqual(status, code, output.getvalue())
        return output.getvalue().strip()

    def capture(self, phase="feature", *, code=0, **edits):
        path = self.before if phase == "before" else self.result
        return self.cli("capture", phase, self.cli("start"), path,
                        data=json.dumps(NOTES | edits), code=code)

    def test_current_staged_unstaged_deleted_mode_and_head(self):
        self.app.write_text("one")
        self.git("add", "app")
        self.capture()
        self.assertIn("1 gap", self.cli("check", self.result))
        self.app.write_text("two")
        self.cli("check", self.result, code=2)
        self.git("add", "app")
        self.cli("check", self.result, code=2)
        self.app.unlink()
        self.cli("check", self.result, code=2)
        self.app.write_text("one")
        self.app.chmod(0o755)
        self.cli("check", self.result, code=2)
        self.app.chmod(0o644)
        self.git("add", "app")
        self.cli("check", self.result)
        self.git("commit", "-qm", "same files, new HEAD")
        self.cli("check", self.result, code=2)

    def test_untracked_contents_and_edit_during_qa(self):
        initial = self.cli("start")
        new = self.root / "another file"
        new.write_text("one")
        self.cli("capture", "feature", initial, self.result, data=json.dumps(NOTES), code=2)
        self.assertFalse(self.result.exists())
        self.capture()
        (self.root / "out").mkdir()
        (self.root / "out/bundle").write_text("ignored")
        self.cli("check", self.result)
        new.write_text("two")
        self.cli("check", self.result, code=2)
        new.unlink()
        self.cli("check", self.result, code=2)

    def test_fix_needs_matching_earlier_failure_on_different_files(self):
        self.capture("before", outcome="fail", observed="Sam credited")
        self.cli("check", self.before, code=1)
        self.capture("after")
        pair = ("check", self.result, "--before", self.before)
        self.cli(*pair, code=2)
        self.app.write_text("new")
        for edit in (dict(expected="Any author"), dict(steps=["Switch to Sam"]),
                     dict(ask="Other request"), dict(setup="Tablet"), dict(observed="Sam credited")):
            self.result.unlink()
            self.capture("after", **edit)
            self.cli(*pair, code=2)
        self.result.unlink()
        self.capture("after")
        self.cli("check", self.result, code=2)
        self.cli(*pair)
        self.app.write_text("yet another change")
        self.cli(*pair, code=2)

    def test_blocked_or_passing_baseline_is_not_a_reproduction(self):
        for outcome in ("pass", "blocked"):
            self.app.write_text("old")
            self.capture("before", outcome=outcome, observed="No reproduction")
            self.app.write_text("new")
            self.capture("after")
            self.cli("check", self.result, "--before", self.before, code=2)
            self.result.unlink()
            self.before.unlink()

    def test_unrelated_baseline_is_rejected(self):
        self.capture("before", outcome="fail", observed="Wrong author")
        self.git("switch", "-q", "--orphan", "unrelated")
        self.app.write_text("new")
        self.git("add", ".")
        self.git("commit", "-qm", "independent root")
        self.capture("after")
        self.assertIn("Unrelated", self.cli("check", self.result, "--before", self.before, code=2))

    def test_handoff_only_takes_the_request_and_client(self):
        ask = dict(ask="Keep the grocery on cancel", client="Browser, phone layout")
        request = ("brief", "fix", self.result)
        for extra in ("patch", "expected", "results"):
            self.cli(*request, data=json.dumps(ask | {extra: "spoiler"}), code=2)
        self.assertNotIn(ask["ask"], self.cli(*request, data=json.dumps(ask)))
        self.assertIn(ask["ask"], self.result.read_text())
        self.assertIn("Reproduce the bug", self.result.read_text())
        self.assertFalse(self.result.stat().st_mode & 0o077)
        self.cli(*request, data=json.dumps(ask), code=2)
        self.cli("brief", "feature", self.root / "brief", data=json.dumps(ask), code=2)

    def browser_fixture(self, state):
        # Unit tests exercise evidence handling without installing a browser.
        dist = self.root / "apps/web/dist"
        dist.mkdir(parents=True, exist_ok=True)
        (self.root / ".gitignore").write_text("apps/web/dist/\n")
        script = dist / "main.js"
        script.write_text(state)

        def run(image):
            image.write_bytes(b"fixture")
            return dict(app=qa.bundle(), version="123.4", state=state)

        return script, run

    def test_browser_fix_requires_matching_build_driver_and_media(self):
        _, fail = self.browser_fixture("stale")
        with patch.object(qa, "drive", fail):
            self.cli("browser", "before", self.before, code=1)
        self.app.write_text("new")
        self.git("add", ".")
        self.git("commit", "-qm", "fix")
        script, passed = self.browser_fixture("fresh")
        with patch.object(qa, "drive", passed):
            self.cli("browser", "after", self.result, "--before", self.before)
        pair = ("check", self.result, "--before", self.before)
        self.cli(*pair, "--require-browser")
        with patch.object(qa, "driver_id", return_value="other"):
            self.assertIn("driver", self.cli(*pair, code=2))
        script.write_text("different compilation")
        self.assertIn("build", self.cli(*pair, code=2))
        script.write_text("fresh")
        image = json.loads(self.result.read_text())["notes"]["media"][0]
        self.assertFalse((self.scratch / image).stat().st_mode & 0o077)
        (self.scratch / image).write_bytes(b"other")
        self.assertIn("media changed", self.cli(*pair, code=2))

    def test_unreproduced_stale_or_manual_browser_evidence_is_insufficient(self):
        script, passed = self.browser_fixture("fresh")
        with patch.object(qa, "drive", passed):
            self.cli("browser", "before", self.before, code=2)
        self.assertFalse(self.before.exists())
        with patch.object(qa, "drive", return_value=dict(app="other", version="123.4", state="fresh")):
            self.cli("browser", "feature", self.result, code=2)
        self.assertFalse(self.result.exists())
        self.capture("before", outcome="fail")
        self.cli("check", self.before, "--require-browser", code=2)
        with patch.object(qa, "drive", side_effect=AssertionError):
            self.cli("browser", "after", self.result, "--before", self.before, code=2)
        self.before.unlink()
        script.unlink()
        script.symlink_to(self.app)
        with patch.object(qa, "drive", passed):
            self.assertIn("link", self.cli("browser", "feature", self.result, code=2))

    def test_browser_fix_rejects_the_same_build_and_a_different_engine(self):
        _, fail = self.browser_fixture("stale")
        with patch.object(qa, "drive", fail):
            self.cli("browser", "before", self.before, code=1)
        self.app.write_text("new")
        script, passed = self.browser_fixture("fresh")
        pair = ("browser", "after", self.result, "--before", self.before)
        script.write_text("stale")
        with patch.object(qa, "drive", passed):
            self.assertIn("Same browser build", self.cli(*pair, code=2))
        self.assertFalse(self.result.exists())
        script.write_text("fresh")
        with patch.object(qa, "drive", lambda image: passed(image) | {"version": "124.5"}):
            self.assertIn("Different QA scenarios", self.cli(*pair, code=2))

    def test_incomplete_edited_and_inconclusive_reports(self):
        for edit in (dict(steps=[]), dict(expected=" "), dict(observed=None), dict(gaps="none"),
                     dict(outcome="skipped"), dict(outcome="blocked", gaps=[]),
                     dict(command="touch OOPS"), dict(media=["../clip.mov"])):
            self.capture(code=2, **edit)
        self.cli("capture", "feature", self.cli("start"), self.result,
                 data='{"outcome":"fail","outcome":"pass"}', code=2)
        self.capture(outcome="blocked", observed="No simulator")
        self.cli("check", self.result, code=1)
        self.result.unlink()
        self.capture(outcome="fail", observed="Sam credited")
        self.cli("check", self.result, code=1)
        record = json.loads(self.result.read_text())
        record["notes"]["outcome"] = "pass"
        self.result.write_text(json.dumps(record))
        self.cli("check", self.result, code=2)

    def test_private_outputs_inert_notes_and_local_media_only(self):
        self.git("config", "core.fsmonitor", "touch OOPS")
        self.git("config", "diff.external", "touch OOPS")
        secret = "private fixture $(touch OOPS)"
        media = self.scratch / "clip.mov"
        media.write_bytes(b"fixture")
        self.assertNotIn(secret, self.capture(observed=secret, media=[media.name]))
        self.assertNotIn(secret, self.cli("check", self.result))
        self.assertFalse((self.root / "OOPS").exists())
        self.assertFalse(self.result.stat().st_mode & 0o077)
        self.capture(code=2)  # No overwriting an earlier observation.
        media.write_bytes(b"changed")
        self.assertIn("media changed", self.cli("check", self.result, code=2))
        media.unlink()
        self.cli("check", self.result, code=2)
        media.symlink_to(self.result)
        self.cli("check", self.result, code=2)
        self.result = self.root / "report.json"
        self.capture(code=2)
        self.assertFalse(self.result.exists())
        (self.root / "link").symlink_to(media)
        self.cli("start", code=2)


if __name__ == "__main__":
    unittest.main()
