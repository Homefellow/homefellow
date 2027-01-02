"""Local verification must not report an obsolete, empty or partial run as complete."""
import contextlib
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import verify


class Verification(unittest.TestCase):
    def setUp(self):
        self.enterContext(contextlib.redirect_stdout(io.StringIO()))
        self.hints = self.enterContext(patch.object(verify.learn, "recommend", return_value=[]))

    def test_changed_specs_and_fresh_build(self):
        paths = ["apps/web/tests/selections.spec.ts", "apps/web/ui/labSession.ts",
                 "apps/web/tests/sample-reset.spec.ts"]
        jobs = verify.plan(paths)["jobs"]
        self.assertEqual(len(jobs), 1)
        build, test = verify.commands(jobs[0], None)
        self.assertEqual(build[-2:], ["run", "build"])
        self.assertEqual(test[-3:], ["files", "sample-reset.spec.ts", "selections.spec.ts"])
        both = verify.plan(["apps/web/tests/entry.spec.ts", "apps/web/tests/service.spec.ts",
                            "apps/web/ui/entry.ts", "apps/web/ui/service.tsx"])
        self.assertEqual(both["jobs"], [dict(name="browser", specs=["entry.spec.ts", "service.spec.ts"])])
        for path in ["apps/web/tests/absent.spec.ts", "apps/web/tests/--config=a.spec.ts",
                     "apps/web/tests/selections.spec.ts\n", "unrecognized"]:
            report = verify.plan([path])
            self.assertEqual(report["jobs"], [{"name": "guards"}])
            self.assertEqual(report["unmapped"], [path])

    def test_learned_case_keeps_current_checks(self):
        name = "tests::adding::appliance_estimates_cover_every_interval_from_a_leap_year_month_end"
        self.hints.return_value = [dict(runner="rust", test=name)]
        jobs = verify.plan(["crates/core/src/family_lists.rs"])["jobs"]
        self.assertEqual([j["name"] for j in jobs], ["rule", "grocery-sync", "grocery-trip"])
        scenario = verify.plan(["tools/verification/scenarios/groceries.json"])
        self.assertEqual([j["name"] for j in scenario["jobs"]],
                         ["rule", "grocery-trip", "grocery-browser", "grocery-clients"])

    def test_only_body_edits_can_limit_the_swift_test_file(self):
        source = Path("apps/ios/Tests/TodayMountedTests.swift").read_text()
        names = [m[2] for m in verify.BODY.finditer(source)]
        self.assertGreater(len(names), 1)
        start = verify.BODY.search(source).start(3)
        changed = source[:start] + "        XCTAssertTrue(check())\n" + source[start:]
        self.assertEqual(verify.edited_tests(source, changed, names), names[:1])
        for candidate in [source, changed + "\n", changed.replace(names[0], "testRenamed"),
                          changed.replace("    func ", "  func ")]:
            self.assertEqual(verify.edited_tests(source, candidate, names), names)

    def test_routing_preserves_exact_cases_and_distinct_simulator_groups(self):
        files = ["apps/ios/UITests/HouseholdEntryUITests.swift", "apps/ios/UITests/TodayLayoutUITests.swift",
                 "apps/ios/Screens/Today/TodaySchedule.swift", "apps/ios/Tests/TodayMountedTests.swift"]
        jobs = [j for j in verify.plan(files)["jobs"] if "device" in j]
        names = [name for j in jobs for name in j["cases"]]
        self.assertEqual(len(names), len(set(names)))
        self.assertEqual(set(names), {case for file in files for case in verify.swift_cases(file)})
        self.assertEqual({j["device"] for j in jobs}, {"phone", "tablet"})
        for job in jobs:
            skips = Path(f"tools/harness/skips-{job['device']}.txt").read_text().splitlines()
            household = {"/HouseholdEntryUITests/" in c for c in job["cases"]}
            self.assertEqual(len(household), 1)
            self.assertFalse({c.split("/", 1)[1]+"()" for c in job["cases"]}.intersection(skips))
        self.assertTrue(any("/TodayMountedTests/" in name for name in names))
        self.assertEqual(verify.execute(dict(jobs=jobs, unmapped=[]), None, lambda: False), "incomplete")

    @patch.object(verify, "apple_inputs_present", return_value=True)
    def test_missing_simulator_evidence(self, available):
        job = dict(device="phone", cases=["HomefellowTests/Suite/testA"])
        for output in ["", "Verified focused cases only {'Passed': 2} in 1s"]:
            cmd = [sys.executable, "-c", f"print({output!r})"]
            self.assertEqual(verify.run_command(cmd, job, lambda: False), "incomplete")
        available.return_value = False
        with patch.object(subprocess, "Popen") as popen:
            self.assertEqual(verify.run_command(cmd, job, lambda: False), "incomplete")
            popen.assert_not_called()

    def test_negative_tests_alone_cannot_satisfy_the_shared_scenario(self):
        verify.focus.grocery_results("test_shared_scenario (__main__.Groceries.test_shared_scenario) ... ok\nOK\n")
        for invalid in ["test_wrong_author_is_rejected (__main__.Groceries.test_wrong_author_is_rejected) ... ok\nOK",
                        "test_shared_scenario (__main__.Groceries.test_shared_scenario) ... skipped\nOK (skipped=1)"]:
            with self.assertRaisesRegex(ValueError, "two-client"):
                verify.focus.grocery_results(invalid)

    def test_same_size_edit_at_same_mtime_supersedes_work(self):
        with tempfile.TemporaryDirectory() as tmp, contextlib.chdir(tmp), \
                patch.object(verify.focus, "resolve", return_value="abc"), \
                patch.object(verify.focus, "inputs", return_value=["example"]):
            f = Path("example")
            f.write_text("milk")
            previous = verify.snapshot("abc")
            st = f.stat()
            f.write_text("pear")
            os.utime(f, ns=(st.st_atime_ns, st.st_mtime_ns))
            self.assertNotEqual(verify.snapshot("abc"), previous)
            f.unlink()
            self.assertNotEqual(verify.snapshot("abc"), previous)

    def test_status_requires_live_watcher_and_same_source(self):
        base = "a" * 40
        version = (base, "digest", ["file"])
        with tempfile.TemporaryDirectory() as tmp, patch.object(verify.focus, "resolve", return_value=base), \
                patch.object(verify, "snapshot", return_value=version) as current:
            folder = Path(tmp)
            with verify.watch_lock(folder):
                with self.assertRaises(BlockingIOError), verify.watch_lock(folder):
                    self.fail("Two watchers admitted")
                self.assertEqual(verify.status(folder), 2)
                verify.publish(folder, base, version, "passed")
                self.assertEqual(verify.status(folder), 0)
                current.return_value = (base, "changed", ["file"])
                self.assertEqual(verify.status(folder), 3)
                current.return_value = (base, "clean", [])
                verify.publish(folder, base, current.return_value, "clean")
                self.assertEqual(verify.status(folder), 2)
                verify.publish(folder, base, current.return_value, "passed")
            self.assertEqual(verify.status(folder), 2)

    def test_partial_coverage_never_passes(self):
        file = "apps/ios/Tests/DevicePairTests.swift"
        with patch.object(verify, "swift_cases", return_value=[]):
            report = verify.plan([file, "AGENTS.md"])
        self.assertIn({"name": "grocery-sync"}, report["jobs"])
        self.assertEqual(report["unmapped"], [file, "AGENTS.md"])
        with patch.object(verify, "run_command", return_value="passed"):
            self.assertEqual(verify.execute(report, None, lambda: False), "incomplete")

    def test_busy_ios_or_failed_browser_build_gives_no_test_timing(self):
        ios = dict(name="ios-phone-rest", device="phone", cases=["Target/Suite/test"])
        browser = dict(name="browser", specs=["entry.spec.ts"])
        for job, result, expected in ((ios, "busy", "incomplete"), (browser, "failed", "failed")):
            with patch.object(verify, "metrics") as metrics, patch.object(verify, "run_command", return_value=result):
                status = verify.execute(dict(jobs=[job], unmapped=[]), "helper", lambda: False, observed=0)
                self.assertEqual(status, expected)
                metrics.return_value.feedback.assert_not_called()

    def test_final_metrics_record_supersession_and_failures_once(self):
        args = SimpleNamespace(watch=False, plan=False, ios_runner=None)
        version = ("head", "digest", ["file"])
        for result, final, code in (("passed", "superseded", 3), ("failed", "failed", 1)):
            last = ("head", "edited", ["file"]) if code == 3 else version
            with patch.object(verify, "snapshot", side_effect=[version, last]), \
                    patch.object(verify, "metrics") as metrics, patch.object(verify, "execute", return_value=result):
                self.assertEqual(verify.loop(args, "base", None), code)
                metrics.return_value.finished.assert_called_once_with(final, watch=False)

    def test_only_current_local_tests_can_submit_learning_evidence(self):
        cmd = [sys.executable, "-c", "raise SystemExit(1)"]
        job = dict(name="grocery-sync")
        with patch.dict(os.environ, {"HF_VERIFY_LEARN": "1", "CI": ""}), \
                patch.object(verify.learn, "observe", return_value=[]) as learn:
            self.assertEqual(verify.run_command(cmd, job, lambda: True, "rev", "stamp"), "superseded")
            os.environ["CI"] = "true"
            self.assertEqual(verify.run_command(cmd, job, lambda: False, "rev", "stamp"), "failed")
            learn.assert_not_called()
            os.environ["CI"] = ""
            self.assertEqual(verify.run_command(cmd, job, lambda: False, "rev", "stamp"), "failed")
            learn.assert_called_once()
            self.assertEqual(learn.call_args.kwargs["source"], "stamp")
            self.assertEqual(learn.call_args.kwargs["exit_code"], 1)
            self.assertFalse(learn.call_args.args[0].exists())

    def test_supersession_stops_live_process_and_discards_late_success(self):
        cmd = [sys.executable, "-c", "import time; time.sleep(15)"]
        with patch.object(verify, "cancel", wraps=verify.cancel) as cancelled:
            self.assertEqual(verify.run_command(cmd, {}, lambda: True), "superseded")
            child = cancelled.call_args.args[0]
            self.assertIsNotNone(child.poll())
        self.assertEqual(verify.run_command(["true"], {}, lambda: True), "superseded")
        self.assertEqual(verify.run_command(["false"], {}, lambda: False), "failed")
        self.assertEqual(verify.run_command(["true"], {}, lambda: False), "passed")

    def test_supported_failure_prints_a_replay_without_teaching_or_rerunning(self):
        output = io.StringIO()
        cmd = [sys.executable, "-c", "print('test properties::grocery_retries ... FAILED'); raise SystemExit(1)"]
        with contextlib.redirect_stdout(output), patch.object(verify.learn, "confirm") as confirm:
            result = verify.run_command(cmd, {"name": "grocery-sync"}, lambda: False)
            self.assertEqual(result, "failed")
            confirm.assert_not_called()
        row = json.loads(output.getvalue().splitlines()[-1])
        self.assertEqual(row["replay"], verify.focus.COMMANDS["grocery-sync"])


if __name__ == "__main__":
    unittest.main()
