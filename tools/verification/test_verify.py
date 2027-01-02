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
from test_mac_focus import MacFocusTests
from test_rust_focus import RustFocus


class Verification(unittest.TestCase):
    def setUp(self):
        self.enterContext(contextlib.redirect_stdout(io.StringIO()))
        self.hints = self.enterContext(patch.object(verify.learn, "recommend", return_value=[]))

    def test_android_edit_selects_the_matching_jvm_class_once(self):
        root = "apps/android/app/src/"
        plan = verify.plan([root + "main/java/org/homefellow/app/family/Undo.kt",
                            root + "test/java/org/homefellow/app/family/UndoTest.kt",
                            root + "main/java/org/homefellow/app/core/WireShape.kt",
                            root + "main/java/org/homefellow/app/missing/Undo.kt"])
        self.assertEqual(plan["unmapped"], [root + "main/java/org/homefellow/app/missing/Undo.kt"])
        self.assertEqual([j["name"] for j in plan["jobs"]], ["android-jvm", "android", "guards"])
        job = plan["jobs"][0]
        self.assertEqual(verify.commands(job, None),
                         [["scripts/test.sh", "android", "--tests", "org.homefellow.app.family.UndoTest"]])
        self.assertIn("replyMustReverseTheRequestedChange", job["cases"])

    def test_latest_edit_gets_priority_without_dropping_prior_checks(self):
        earlier, latest = "crates/core/src/calendar/crud.rs", "crates/core/src/schema.rs"
        report = verify.plan([earlier, latest])
        active = verify.prioritize(report, [latest], "HEAD")
        self.assertEqual([j["name"] for j in report["jobs"]], ["schema", "booking"])
        self.assertFalse(verify.timely(report["jobs"][1], [], active, True))
        self.assertTrue(verify.timely(report["jobs"][0], [], active, True))
        report = verify.plan(["apps/web/ui/labControls.tsx", "apps/web/tests/selections.spec.ts"])
        active = verify.prioritize(report, ["apps/web/tests/selections.spec.ts"], "HEAD")
        browser, = report["jobs"]
        build, first, full = verify.commands(browser, None)
        self.assertFalse(verify.timely(browser, build, active, False))
        self.assertFalse(verify.timely(browser, first, active, False))
        self.assertTrue(verify.timely(browser, full, active, True))

    def test_rust_review_adds_exact_replay_and_rejects_false_success(self):
        path = "crates/core/src/contacts_csv.rs"
        rust, = verify.plan([path])["jobs"]
        self.assertEqual(rust["name"], "rust-core")
        case = rust["cases"][0]
        self.hints.return_value = [dict(runner="rust", test=case)]
        job = verify.plan(["apps/web/ui/labControls.tsx"])["jobs"][0]
        self.assertEqual(verify.commands(job, None), verify.learn.replay_commands(self.hints.return_value[0]))
        self.assertEqual(job, dict(name="rust-core", cases=[case]))
        cmd = [sys.executable, "-c", "print('running 0 tests')"]
        self.assertEqual(verify.run_command(cmd, job, lambda: False), "incomplete")
        with patch.object(verify.subprocess, "Popen", side_effect=FileNotFoundError("cargo")):
            self.assertEqual(verify.run_command(cmd, job, lambda: False), "incomplete")

    def test_wrapped_checks_with_missing_cargo_give_no_feedback(self):
        with patch.dict(os.environ, PATH=""):
            for name in ("schema", "booking"):
                with self.subTest(name=name):
                    job = dict(name=name)
                    cmd, = verify.commands(job, None)
                    self.assertEqual(verify.run_command(cmd, job, lambda: False), "incomplete")

    def test_mac_partial_rule_is_early_feedback_only(self):
        path = "apps/macos/App/MacRouter.swift"
        report = verify.plan([path])
        self.assertEqual(report["unmapped"], [path])
        mac, guards = report["jobs"]
        self.assertEqual(mac["name"], "mac-portable")
        self.assertEqual(guards["name"], "guards")
        cmd = [sys.executable, "-c", "raise SystemExit(2)"]
        self.assertEqual(verify.run_command(cmd, mac, lambda: False), "incomplete")
        with patch.object(verify, "run_command", return_value="passed"):
            self.assertEqual(verify.execute(report, None, lambda: False), "incomplete")

    def test_unrecognized_android_test_keeps_shortcut_and_gap(self):
        path = "apps/android/app/src/test/java/org/homefellow/app/core/NativeWireTest.kt"
        original = Path(path).read_text()
        for extra in ["@Ignore @Test fun later()", "@Test fun `lost case`()"]:
            with patch.object(Path, "read_text", return_value=original + "\n    " + extra + " {}"):
                plan = verify.plan([path])
            self.assertEqual(plan["unmapped"], [path])
            self.assertEqual([j["name"] for j in plan["jobs"]], ["android", "guards"])

    def test_android_only_accepts_fresh_complete_class_results(self):
        job = dict(name="android-jvm", suite="Example", cases=["a", "b"])
        xml = ('<testsuite name="Example" tests="2" skipped="0" errors="0" failures="0">'
               '<testcase classname="Example" name="a"/><testcase classname="Example" name="b"/></testsuite>')
        with tempfile.TemporaryDirectory() as tmp:
            report = Path(tmp) / "TEST-Example.xml"
            report.write_text(xml)
            self.assertTrue(verify.jvm_passed(report, None, job))
            before = report.read_bytes()
            report.chmod(0o400)
            self.assertFalse(verify.jvm_passed(report, before, job))
            report.chmod(0o600)
            for bad in [xml.replace('"b"', '"a"'), xml.replace('skipped="0"', 'skipped="1"'),
                        xml.replace('Example', 'Other'), xml.replace('"b"/>', '"b"><failure/></testcase>'),
                        xml.replace('tests="2"', 'tests="1"'), '']:
                report.write_text(bad)
                self.assertFalse(verify.jvm_passed(report, None, job))

    def test_changed_specs_and_fresh_build(self):
        paths = ["apps/web/tests/selections.spec.ts", "apps/web/ui/labSession.ts",
                 "apps/web/tests/sample-reset.spec.ts"]
        jobs = verify.plan(paths)["jobs"]
        self.assertEqual(len(jobs), 1)
        build, first, test = verify.commands(jobs[0], None)
        self.assertIn("Preview collapses from the keyboard", first[-1])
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

    def test_quick_journeys_keep_existing_specs_and_cannot_clear_other_gaps(self):
        paths = ["apps/web/ui/labSession.ts", "apps/web/ui/labControls.tsx", "apps/web/ui/viewport.ts",
                 "apps/web/ui/unmapped.ts", "crates/core/src/family_lists.rs"]
        plan = verify.plan(paths)
        self.assertEqual(plan["unmapped"], ["apps/web/ui/unmapped.ts"])
        self.assertEqual([job["name"] for job in plan["jobs"]],
                         ["grocery-sync", "grocery-trip", "browser", "guards"])
        browser = plan["jobs"][2]
        self.assertEqual(browser["specs"], ["sample-reset.spec.ts"])
        self.assertEqual([case.split(" › ")[0] for case in browser["journeys"]],
                         ["keyboard.spec.ts", "preview.spec.ts"])
        self.assertIn("Preview collapses from the keyboard", browser["journeys"][1])
        self.assertIn("above the keyboard", browser["journeys"][0])
        with patch.object(verify, "run_command", return_value="passed"):
            self.assertEqual(verify.execute(plan, None, lambda: False), "incomplete")

    def test_invalid_selection_marks_watcher_incomplete_then_recovers(self):
        args = SimpleNamespace(watch=True, plan=False, ios_runner=None)
        broken = ("head", "editing", ["tools/verification/journeys.json"])
        fixed = ("head", "saved", ["apps/web/ui/viewport.ts"])
        good = Path("tools/verification/journeys.json").read_bytes()
        for invalid in [b"{", b"[]", b'{"viewport.ts":null}', b'{"bad":"line\\nbreak"}']:
            with patch.object(Path, "read_bytes", side_effect=[invalid, good]), \
                    patch.object(verify, "snapshot", side_effect=[broken, broken, fixed, fixed, fixed]), \
                    patch.object(verify.time, "sleep"), patch.object(verify, "metrics", return_value=None), \
                    patch.object(verify, "execute", return_value="passed"), patch.object(verify, "publish") as status:
                with self.assertRaises(StopIteration):
                    verify.loop(args, "base", None, Path("."))
                self.assertEqual([c.args[3] for c in status.call_args_list],
                                 ["waiting", "incomplete", "waiting", "passed"])

    def test_journey_sources_and_specs_exist_and_empty_browser_jobs_fail(self):
        mapping = json.loads(Path("tools/verification/journeys.json").read_bytes())
        self.assertIn("Cancel or crop", mapping["fitPicture.tsx"])
        for source, test in mapping.items():
            path = Path("apps/web/ui") / source
            self.assertTrue(path.is_file() and not path.is_symlink(), source)
            spec, title = test.split(" › ", 1)
            self.assertRegex(spec, r"^[a-z0-9-]+\.spec\.ts$")
            self.assertTrue(title and (Path("apps/web/tests") / spec).is_file(), test)
        with self.assertRaises(ValueError):
            verify.commands(dict(name="browser", specs=[]), None)

    def test_removed_or_linked_ui_files_stay_incomplete(self):
        paths = ["apps/web/ui/labControls.tsx", "apps/web/ui/viewport.ts"]
        with patch.object(Path, "is_symlink", return_value=True):
            report = verify.plan(paths)
        self.assertEqual(sorted(report["unmapped"]), paths)
        browser, = [job for job in report["jobs"] if job["name"] == "browser"]
        self.assertEqual(browser, dict(name="browser", specs=["sample-reset.spec.ts"]))

    def test_early_browser_feedback_does_not_approve_a_later_failure(self):
        plan = verify.plan(["apps/web/ui/labControls.tsx"])
        for outcomes, status in [(["passed", "passed", "failed"], "failed"),
                                 (["passed", "failed"], "failed"),
                                 (["passed", "passed", "superseded"], "superseded")]:
            with patch.object(verify, "metrics") as metrics, \
                    patch.object(verify, "run_command", side_effect=outcomes) as run:
                result = verify.execute(plan, None, lambda: False, observed=0)
                self.assertEqual(result, status)
                self.assertEqual(run.call_count, len(outcomes))
                metrics.return_value.feedback.assert_called_once()
                self.assertEqual(metrics.return_value.feedback.call_args.args[1], outcomes[1])

    def test_watcher_retains_failed_job_only_on_the_current_revision(self):
        args = SimpleNamespace(watch=False, plan=False, ios_runner=None)
        first = ("head", "digest", ["crates/core/src/family_lists.rs"])
        for final, expected in [(first, "grocery-trip"), (("head", "other", []), None)]:
            with tempfile.TemporaryDirectory() as tmp, patch.object(verify, "metrics", return_value=None), \
                    patch.object(verify, "snapshot", side_effect=[first, first, first, final]), \
                    patch.object(verify, "run_command", side_effect=["passed", "failed"]):
                verify.loop(args, "base", None, Path(tmp))
                record = json.loads((Path(tmp) / "homefellow-verify.json").read_text())
                self.assertEqual(record["job"], expected)
                self.assertEqual(record["status"], "failed" if expected else "superseded")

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
