"""Offline PR planner rehearsals in a disposable Git fixture."""
from contextlib import chdir
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import shadow


UI = Path("apps/ios/UITests/HouseholdEntryUITests.swift")
MAC = Path("apps/macos/Screens/MacChoresView.swift")
ANDROID = Path("apps/android/app/src/test/java/org/homefellow/app/NativeWireTest.kt")


class ShadowTests(unittest.TestCase):
    def setUp(self):
        fixture = tempfile.TemporaryDirectory()
        self.addCleanup(fixture.cleanup)
        self.enterContext(chdir(fixture.name))
        # Never inherit an outer checkout's index, object store or hooks.
        self.enterContext(patch.dict(os.environ, dict(
            PATH=os.environ["PATH"], HOME=fixture.name, GIT_CONFIG_NOSYSTEM="1",
        ), clear=True))
        shadow.git("init", "-q")
        for path in shadow.REVIEWED:
            target = Path(path)
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes((shadow.ROOT / path).read_bytes())
        for path in (UI, MAC, ANDROID):
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("before")
        self.base = self.save("base")
        # Keep these tests independent of drift in the reviewed manifest
        # hashes. Verify the fallback on a modified project separately.
        ids = {p: shadow.git("rev-parse", "HEAD:" + p).decode().strip() for p in shadow.REVIEWED}
        self.enterContext(patch.object(shadow, "REVIEWED", ids))

    def save(self, message):
        shadow.git("add", "-A")
        shadow.git("-c", "user.email=test@example.invalid", "-c", "user.name=Test",
                   "commit", "-qm", message)
        return shadow.commit("HEAD")

    def test_apple_project_and_browser_consumers(self):
        UI.write_text("after")
        self.assertEqual(shadow.plan(self.base)["would_omit"], ["macos"])
        MAC.write_text("after")
        self.assertEqual(shadow.plan(self.base)["would_omit"], [])
        mixed = shadow.plan(self.base, self.save("mixed"))
        self.assertIn("browser", mixed["proposed"])
        for path in ("apps/ios/Core/Nested/One.swift", "apps/ios/Tests/DevicePairTests.swift",
                     "apps/ios/Screens/Setup/CopyWords.swift", "apps/apple/Sources/Shared.swift",
                     "apps/ios/Config/mystery.swift", "apps/ios/project.yml"):
            with self.subTest(path=path):
                live = shadow.ci.consumers(path)
                self.assertEqual(shadow.candidate([path], self.base, live, True)[0], live)

    def test_android_test_excludes_browser_but_main_retains_it(self):
        ANDROID.write_text("after")
        self.assertEqual(shadow.plan(self.base)["would_omit"], ["browser", "browser-build"])
        main = str(ANDROID).replace("/test/", "/main/")
        live = shadow.ci.consumers(main)
        self.assertEqual(shadow.candidate([main], self.base, live, True)[0], live)

    def test_new_deleted_moved_symlink_and_mixed_guard_paths_are_conservative(self):
        UI.write_text("after")
        extra = MAC.with_name("New.swift")
        extra.write_text("new")
        self.assertFalse(shadow.plan(self.base)["would_omit"])
        extra.unlink()
        UI.rename(extra)
        self.assertFalse(shadow.plan(self.base, self.save("move"))["would_omit"])
        extra.unlink()
        self.assertFalse(shadow.plan(self.base)["would_omit"])
        UI.symlink_to(MAC.resolve())
        self.assertFalse(shadow.plan(self.base, self.save("link"))["would_omit"])
        UI.unlink()
        UI.write_text("after")
        Path("AGENTS.md").write_text("guide")
        self.assertEqual(shadow.plan(self.base)["proposed"], sorted(shadow.ci.ALL))

    def test_mode_changes_and_unknown_inputs_keep_the_full_decision(self):
        UI.write_text("after")
        UI.chmod(0o755)
        self.assertFalse(shadow.plan(self.base)["would_omit"])
        UI.chmod(0o644)
        Path("unknown").write_text("new input")
        plan = shadow.plan(self.base, self.save("additional input"))
        self.assertEqual(plan["proposed"], sorted(shadow.ci.ALL))

    def test_unreviewed_project_blocks_later_inference(self):
        Path(shadow.MAC).write_text("sources: [../ios/UITests]")
        base = self.save("new dependencies")
        UI.write_text("after")
        plan = shadow.plan(base)
        self.assertIn("unreviewed", plan["reason"])
        self.assertEqual(plan["production"], plan["proposed"])

    def test_replay_uses_committed_inputs_only(self):
        UI.write_text("after")
        self.save("Merge pull request #1 from owner/first")
        MAC.write_text("after")
        second = self.save("Chores fix (#2)")
        UI.unlink()
        result = shadow.history(second)
        self.assertEqual(result["changed_plans"], 2)
        self.assertEqual(result["omissions_by_job"], {"macos": 1, "ios": 1, "ios-build": 1})

    def test_missed_failure_incomplete_evidence_and_wrong_revision(self):
        MAC.write_text("after")
        plan = shadow.plan(self.base, self.save("Chores"))
        record = dict(base=self.base, head=plan["head"], needs={
            "changes": dict(result="success", outputs=shadow.ci.outputs(plan["production"])),
            "ios-build": dict(result="failure"), "ios": dict(result="skipped"),
        })
        self.assertEqual(shadow.compare(plan, record),
                         dict(missed_failures=["ios-build"], unobserved=["ios"], passed=[]))
        record["needs"]["ios-build"]["result"] = "success"
        del record["needs"]["ios"]
        self.assertEqual(shadow.compare(plan, record),
                         dict(missed_failures=[], unobserved=["ios"], passed=["ios-build"]))
        for outcome in ("cancelled", "skipped", None):
            record["needs"]["ios-build"]["result"] = outcome
            self.assertEqual(shadow.compare(plan, record)["unobserved"], ["ios", "ios-build"])
        with self.assertRaises(ValueError):
            shadow.compare(plan, dict(record, head=self.base))
        record["needs"]["changes"]["outputs"] = {}
        with self.assertRaises(ValueError):
            shadow.compare(plan, record)


if __name__ == "__main__":
    unittest.main()
