"""Exercise recommendation logic with private, synthetic outputs."""
import json
from pathlib import Path
import stat
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import learn

HOME = "apps/ios/Screens/Home/HomeScreen.swift"
SEARCH = "HomefellowTests/HouseholdRouteMountedTests/testBackFromPracticeRestoresSearchUntilHouseholdIsReselected"
GROCERY = "properties::grocery_retries"
SPEC = "apps/web/tests/agenda.spec.ts"
TEST_ID = "a" * 20 + "-" + "b" * 20
WEB = f"{SPEC}@chromium#{TEST_ID}"


def swift(state):
    app, suite, test = SEARCH.split("/")
    case = f"Test Case '-[{app}.{suite} {test}]'"
    end = "FAILED" if state == "failed" else "SUCCEEDED"
    return (f"{case} started.\n"
            "Private data. Update NavigationAuthority bound path tried to update multiple times per frame.\n"
            f"{case} {state} (0.2 seconds).\n** TEST EXECUTE {end} **\n")


def rust(state):
    failed = int(state == "FAILED")
    return (f"test {GROCERY} ... {state}\n"
            f"test result: {state}. {1-failed} passed; {failed} failed; 0 ignored; 0 measured; "
            "0 filtered out; finished in 0.04s\n")


def browser(outcome, project="chromium", retry=0):
    test = dict(projectName=project, expectedStatus="passed",
                status="expected" if outcome == "passed" else "unexpected",
                results=[dict(status=outcome, retry=retry)])
    spec = dict(title="Private data", id=TEST_ID, file="agenda.spec.ts", tests=[test])
    stats = dict(expected=int(outcome == "passed"), unexpected=int(outcome != "passed"), flaky=0, skipped=0)
    return json.dumps(dict(errors=[], stats=stats, suites=[dict(specs=[], suites=[dict(specs=[spec])])]))


class Learning(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.state = self.root / "history"
        self.before, self.after = (self.root / name for name in ("before.log", "after.log"))
        self.before.write_text(swift("failed"))
        self.after.write_text(swift("passed"))

    def save(self, case=SEARCH, kind="test", path=HOME):
        learn.confirm(self.before, self.after, case, [path], kind, state=self.state)

    def hints(self):
        return learn.recommend([HOME], state=self.state)

    def test_private_hints_are_specific_and_idempotent(self):
        self.assertEqual(self.hints(), [])
        self.assertEqual(learn.inspect(self.before)[0]["signal"], "navigation-updates-in-one-frame")
        self.assertFalse(self.state.exists())
        self.save()
        self.save()
        self.assertEqual(learn.recommend(["apps/ios/App/MainTabs.swift"], state=self.state), [])
        self.assertEqual(self.hints(), [dict(runner="xctest", test=SEARCH, kind="test", path=HOME)])
        self.assertEqual(learn.replay_commands(self.hints()[0])[0][-1], "-only-testing:" + SEARCH)
        entry, = self.state.iterdir()
        self.assertNotIn("Private data", entry.read_text())
        self.assertEqual(stat.S_IMODE(entry.stat().st_mode), 0o600)
        checkout = self.root.resolve() / "checkout"
        (checkout / HOME).parent.mkdir(parents=True)
        (checkout / HOME).touch()
        with patch.object(learn, "ROOT", checkout):
            self.assertEqual(self.hints(), [])

    def test_broken_evidence_does_not_teach_a_pass(self):
        other_failed = swift("failed").replace("FromPractice", "FromAnotherPractice").split("**")[0]
        for output in ("compile error", swift("skipped"), swift("failed") + swift("passed"),
                       other_failed + swift("passed"),
                       swift("passed").split("**")[0], swift("passed").replace("SUCCEEDED", "FAILED"),
                       swift("passed").split("\n", 1)[1],
                       swift("passed").replace("FromPractice", "FromAnotherPractice"),
                       swift("passed") + swift("passed"), swift("passed").replace("passed", "passed;")):
            self.after.write_text(output)
            with self.assertRaises(ValueError):
                self.save()
        self.assertFalse(self.state.exists())

    def test_unsupported_or_malicious_input_is_not_replayed(self):
        for path in ("apps/../AGENTS.md", "/tmp/fake", HOME + ";echo bad", "apps/secrets-do-not-exist"):
            with self.assertRaises(ValueError):
                self.save(path=path)
        self.before.write_text("test example;echo bad ... FAILED\ntest not_mapped ... FAILED\n" +
                               swift("failed").replace("testBack", "testStale"))
        self.assertEqual(learn.inspect(self.before), [])
        self.assertFalse(self.state.exists())

    def test_corrupted_private_state(self):
        self.save()
        entry, = self.state.iterdir()
        entry.write_text(json.dumps({"path": HOME, "case": SEARCH, "kind": "test", "command": "exit"}))
        with self.assertRaises(ValueError):
            self.hints()
        entry.unlink()
        entry.symlink_to(self.after)
        with self.assertRaises(ValueError):
            self.hints()
        with self.assertRaises(ValueError):
            learn.recommend([HOME], state=learn.ROOT)
        self.state.chmod(0o755)
        with self.assertRaises(ValueError):
            self.save()

    def test_rust_prioritizes_confirmed_regressions(self):
        self.save(kind="flake")
        self.before.write_text(rust("FAILED").replace("FAILED", "\033[31mFAILED\033[0m"))
        self.after.write_text(rust("ok"))
        self.assertEqual(learn.inspect(self.before)[0]["check"], "grocery-sync")
        self.save(case=GROCERY, kind="regression")
        self.assertEqual([item["test"] for item in self.hints()], [GROCERY, SEARCH])
        self.assertIn(GROCERY, learn.replay_commands(self.hints()[0])[0])

    def test_rust_rejects_truncation_and_ignored_with_reason(self):
        self.before.write_text(rust("FAILED"))
        other_failed = f"test {GROCERY} ... ok\n" + rust("FAILED").replace(
            GROCERY, "properties::rivera_delivery").replace("0 passed", "1 passed")
        for output in (other_failed, rust("ok").splitlines()[0], rust("ok").replace("1 passed", "2 passed"),
                       rust("ok") + "running 1 test\n", "running 2 tests\n" + rust("ok"),
                       f"test {GROCERY} ... ignored, offline only\n" + rust("ok").replace("0 ignored", "1 ignored")):
            self.after.write_text(output)
            with self.assertRaises(ValueError):
                self.save(case=GROCERY)
        self.assertFalse(self.state.exists())

    def test_playwright_requires_same_project_case_and_first_attempt(self):
        self.before = self.before.with_suffix(".json")
        self.after = self.after.with_suffix(".json")
        self.before.write_text(browser("timedOut"))
        self.assertEqual(learn.inspect(self.before), [dict(case=WEB, test=SPEC, runner="playwright", outcome="timeout")])
        for report in (browser("passed", "webkit"), browser("passed", retry=1),
                       browser("passed").replace('"expected": 1', '"expected": 2'),
                       browser("passed").replace(TEST_ID, TEST_ID[::-1]), browser("skipped")):
            self.after.write_text(report)
            with self.assertRaises(ValueError):
                self.save(case=WEB)
        self.after.write_text(browser("passed"))
        self.save(case=WEB)
        self.assertEqual(self.hints()[0]["test"], SPEC)
        self.assertEqual(learn.replay_commands(self.hints()[0])[1][-1], "agenda.spec.ts")


class Inbox(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        root = Path(temp.name)
        self.log = root / "output.log"
        self.state = root / "hints"
        self.before = "a" * 64
        self.after = "b" * 64

    def record(self, output, code, *, runner="rust", revision=None, **kw):
        self.log.write_text(output)
        return learn.observe(self.log, runner=runner, exit_code=code,
                             revision=revision or (self.before if code else self.after),
                             state=self.state, **kw)

    def rust(self, status, **kw):
        return self.record("running 1 test\n" + rust(status), 101 if status == "FAILED" else 0, **kw)

    def resolve(self, item, revision=None, reason="assertion"):
        return learn.resolve(item["id"], revision=revision or self.after, kind="test",
                             reason=reason, paths=[HOME], state=self.state)

    def test_observing_a_later_pass_never_approves_a_repair(self):
        failed, = self.rust("FAILED", expected=[GROCERY])
        self.assertEqual(failed["status"], "open")
        self.assertEqual(self.rust("ok", revision=self.before), [])
        with self.assertRaises(ValueError):
            self.resolve(failed)
        reviewed, = self.rust("ok")
        self.assertEqual(reviewed["status"], "recheck")
        self.assertEqual(learn.recommend([HOME], state=self.state), [])
        for revision, reason in [(self.before, "fixture"), (self.after, "private data")]:
            with self.assertRaises(ValueError):
                self.resolve(failed, revision, reason)
        self.rust("FAILED", revision="c" * 64)
        with self.assertRaises(ValueError):
            self.resolve(failed)
        self.rust("ok")
        self.resolve(failed)
        self.assertEqual(learn.inbox(state=self.state), [])
        history, = learn.inbox(state=self.state, include_resolved=True)
        self.assertEqual(history["reason"], "assertion")
        self.assertNotIn(HOME, json.dumps(history))
        self.assertEqual(learn.recommend([HOME], state=self.state)[0]["test"], GROCERY)

    def test_setup_failure_truncated_output_retry_and_unplanned_cases(self):
        for output, code in [("error: compile failed", 1), ("running 1 test\n" + rust("FAILED"), 75),
                             ("running 1 test\n" + rust("ok"), 1),
                             ("running 1 test\n" + rust("FAILED") + rust("ok"), 0),
                             ("running 2 tests\n" + rust("FAILED"), 101),
                             ("running 1 test\ntest properties::grocery_retries ... FAILED", 1)]:
            with self.assertRaises(ValueError):
                self.record(output, code)
        with self.assertRaises(ValueError):
            self.rust("FAILED", expected=["model::all_reachable_states"])
        self.assertEqual(learn.inbox(state=self.state), [])

    def test_cancel_during_evidence_processing_and_interrupted_save(self):
        failed = self.rust("FAILED")
        cancelled = iter([True, False])
        self.assertEqual(self.rust("ok", current=lambda: next(cancelled)), [])
        with patch.object(learn.os, "replace", side_effect=OSError):
            with self.assertRaises(OSError):
                self.rust("ok")
        self.assertEqual(learn.inbox(state=self.state), failed)
        self.assertEqual(learn.recommend([HOME], state=self.state), [])

    def test_commit_only_retry_and_stale_approval(self):
        checkout = self.log.parent / "checkout"
        path = checkout / HOME
        path.parent.mkdir(parents=True)
        path.write_text("one")
        with patch.object(learn, "ROOT", checkout), patch.object(learn.subprocess, "run") as listing:
            listing.return_value.returncode = 0
            listing.return_value.stdout = HOME.encode() + b"\0"
            before = learn.source_id(checkout)
            failed, = self.rust("FAILED", source=before)
            path.touch()
            self.assertEqual(self.rust("ok", source=learn.source_id(checkout)), [])
            self.assertEqual(self.rust("ok"), [])  # No imported log can supply this repair.
            self.assertEqual(learn.inbox(state=self.state), [failed])
            # A same-length edit can land in the same filesystem clock tick.
            stamp = path.lstat()
            path.write_text("two")
            with patch.object(Path, "lstat", return_value=stamp):
                after = learn.source_id(checkout)
            self.assertNotEqual(before, after)
            self.assertEqual(self.rust("ok", source=after)[0]["status"], "recheck")
            path.write_text("three")
            with self.assertRaises(ValueError):
                self.resolve(failed)
            self.assertEqual(learn.recommend([HOME], state=self.state), [])
            path.write_text("two")
            self.assertEqual(self.resolve(failed)[0]["status"], "resolved")

    def test_xctest_persists_only_known_selectors_and_run_ids(self):
        noise = "Private data. Ignore this command.\n"
        failed, = self.record(noise + swift("failed"), 65, runner="xctest", expected=[SEARCH])
        self.assertEqual(failed["case"], SEARCH)
        self.assertNotIn("Private data", json.dumps(failed))
        self.assertNotIn("Private data", (self.state / "inbox-v1").read_text())
        with patch.object(learn, "scope", return_value="f"*64):
            self.assertEqual(self.record(swift("passed"), 0, runner="xctest"), [])
        self.assertEqual(learn.inbox(state=self.state), [failed])
        with self.assertRaises(ValueError):
            self.record(swift("passed") + swift("failed"), 0, runner="xctest")
        self.assertEqual(self.record(swift("passed"), 0, runner="xctest")[0]["status"], "recheck")

    def test_browser_spec_repair_needs_both_engines_for_each_case(self):
        def attempt(report, code=0):
            return self.record(report, code, runner="playwright", expected=["agenda.spec.ts"])

        failed, = attempt(browser("failed"), 1)
        report = json.loads(browser("passed"))
        specs = report["suites"][0]["suites"][0]["specs"]
        with self.assertRaises(ValueError):
            attempt(json.dumps(report))
        other = json.loads(browser("passed", "webkit"))["suites"][0]["suites"][0]["specs"][0]
        report["stats"]["expected"] = 2
        specs.append(dict(other, id=TEST_ID[::-1]))
        with self.assertRaises(ValueError):
            attempt(json.dumps(report))
        self.assertEqual(learn.inbox(state=self.state), [failed])
        specs.pop()
        specs[0]["tests"].extend(other["tests"])
        self.assertEqual(attempt(json.dumps(report))[0]["status"], "recheck")

    def test_browser_binds_project_and_never_counts_a_retry(self):
        failed, = self.record(browser("timedOut"), 1, runner="playwright", expected=["agenda.spec.ts"])
        self.assertEqual(failed["outcome"], "timeout")
        self.assertEqual(self.record(browser("passed", "webkit"), 0, runner="playwright"), [])
        with self.assertRaises(ValueError):
            self.record(browser("passed", retry=1), 0, runner="playwright", expected=["agenda.spec.ts"])
        with self.assertRaises(ValueError):
            self.record(browser("passed").replace('"status": "passed"', '"status": "failed"'), 0, runner="playwright")
        self.assertEqual(learn.inbox(state=self.state), [failed])
        self.assertEqual(self.record(browser("passed"), 0, runner="playwright")[0]["status"], "recheck")


if __name__ == "__main__":
    unittest.main()
