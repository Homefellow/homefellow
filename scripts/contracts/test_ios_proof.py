"""Offline checks for the local iOS proof, including Git, build and result boundaries."""
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools/harness"))
import ios_proof
sys.path.pop(0)

TEST = "HomefellowTests/RegressionTests/testDraft"
SOURCE = Path("apps/ios/Tests/RegressionTests.swift")
SWIFT = """import XCTest
final class RegressionTests: XCTestCase {
    func testDraft() {
        XCTAssertEqual(draft, "new")
    }
}
"""
SOURCES = {SOURCE.name: SWIFT.splitlines()}
FAILURE = 'XCTAssertEqual failed: ("old") is not equal to ("new") - private example'


def evidence(failed):
    """Subset of the two xcresulttool get test-results JSON views."""
    target, case = TEST.split("/", 1)
    case += "()"
    result = "Failed" if failed else "Passed"
    test = dict(nodeType="Test Case", nodeIdentifier=case, name="testDraft()", result=result,
                nodeIdentifierURL=f"test://com.apple.xcode/Homefellow/{target}/{case[:-2]}")
    suite = dict(nodeType="Test Suite", name="RegressionTests", result=result, children=[test])
    bundle = dict(nodeType="Unit test bundle", name=target, result=result, children=[suite])
    tree = dict(testNodes=[dict(nodeType="Test Plan", name="Homefellow", result=result, children=[bundle])])
    summary = dict(totalTestCount=1, passedTests=int(not failed), failedTests=int(failed),
                   expectedFailures=0, skippedTests=0, result=result, testFailures=[])
    if failed:
        test["children"] = [dict(nodeType="Failure Message", result=result,
                                 name=f"RegressionTests.swift:4: {FAILURE}")]
        summary["testFailures"].append(dict(targetName=target, testIdentifierString=case, failureText=FAILURE))
    return tree, summary, test


class Results(unittest.TestCase):
    def test_require_one_exact_execution_and_consistent_exit_and_summary(self):
        tree, summary, case = evidence(False)

        def result(code=0):
            return ios_proof.classify(TEST, SOURCES, code, tree, summary)

        self.assertEqual(result(), "passed")
        self.assertEqual(result(65), "infrastructure-error")
        for field, value in (("totalTestCount", 0), ("failedTests", 1), ("skippedTests", 1),
                             ("expectedFailures", 1), ("result", "Failed"), ("testFailures", [{}])):
            with self.subTest(field=field):
                self.assertEqual(ios_proof.classify(TEST, SOURCES, 0, tree, {**summary, field: value}),
                                 "ambiguous-result")
        case["children"] = [dict(nodeType="Test Case Run")]
        self.assertEqual(result(), "ambiguous-result")
        case.pop("children")
        case["result"] = "Skipped"
        self.assertEqual(result(), "skipped")
        case["result"] = "Expected Failure"
        self.assertEqual(result(), "expected-failure")
        tree["testNodes"].append(case)
        self.assertEqual(result(), "ambiguous-result")
        tree["testNodes"].clear()
        self.assertEqual(result(), "missing-test")

    def test_an_unrelated_assertion_or_crash_is_not_a_regression(self):
        tree, summary, case = evidence(True)

        def result(code=65):
            return ios_proof.classify(TEST, SOURCES, code, tree, summary)

        self.assertEqual(result(), "assertion")
        case["nodeIdentifierURL"] += "()"
        self.assertEqual(result(), "assertion")
        for code in (0, 1, -9, 70):
            self.assertEqual(result(code), "infrastructure-error")
        case["children"].append(dict(nodeType="Failure Message", name="Runner crashed"))
        self.assertEqual(result(), "non-assertion")
        case["children"].pop()
        for location in ("Other.swift:4", "RegressionTests.swift:2", "RegressionTests.swift:84"):
            case["children"][0]["name"] = f"{location}: {FAILURE}"
            self.assertEqual(result(), "wrong-source")
        for message in ("Test timeout", "Runner crashed", "RegressionTests.swift:4: caught error " + FAILURE):
            with self.subTest(message=message):
                case["children"][0]["name"] = message
                self.assertEqual(result(), "non-assertion")
        tree, summary, case = evidence(True)
        summary["testFailures"][0]["failureText"] = "Unexpected exit"
        self.assertEqual(result(), "non-assertion")
        summary["testFailures"][0]["targetName"] = "HomefellowUITests"
        self.assertEqual(result(), "wrong-test")
        tree, summary, case = evidence(True)
        case["nodeIdentifierURL"] = case["nodeIdentifierURL"].replace("HomefellowTests", "HomefellowUITests")
        self.assertEqual(result(), "wrong-test")
        case["nodeIdentifier"] = "OtherTests/testDraft()"
        self.assertEqual(result(), "wrong-test")

    def test_targeted_mutations_require_the_exact_assertion_even_in_the_same_test(self):
        tree, summary, case = evidence(True)
        sources = {SOURCE.name: [*SOURCES[SOURCE.name], 'XCTAssertEqual(other, "new")']}

        def result():
            return ios_proof.classify(TEST, sources, 65, tree, summary, required_assertion=(SOURCE.name, 4))

        self.assertEqual(result(), "assertion")
        case["children"][0]["name"] = f"RegressionTests.swift:7: {FAILURE}"
        self.assertEqual(result(), "wrong-assertion")

    def test_bare_failed_message_requires_an_explicit_xctfail_on_that_line(self):
        tree, summary, case = evidence(True)
        case["children"][0]["name"] = "RegressionTests.swift:4: failed - example"
        summary["testFailures"][0]["failureText"] = "failed - example"
        self.assertEqual(ios_proof.classify(TEST, SOURCES, 65, tree, summary), "wrong-source")
        source = {SOURCE.name: ["", "", "", 'XCTFail("example")']}
        self.assertEqual(ios_proof.classify(TEST, source, 65, tree, summary), "assertion")

    def test_structured_xcode_locations_validate_every_issue_even_if_summary_has_one(self):
        tree, summary, case = evidence(True)
        path = str(Path("/work") / SOURCE)
        location = dict(filePath=path, lineNumber=4)
        message = "XCTAssertEqualWithAccuracy failed: extra lines"
        case["children"] = [
            dict(nodeType="Failure Message", name=message + size, sourceLocation=location.copy())
            for size in (" normal", " large")
        ]
        summary["testFailures"][0]["failureText"] = message + " normal"
        lines = ["", "", "", "XCTAssertEqual(long, short, accuracy: 1)"]

        def result():
            return ios_proof.classify(TEST, {SOURCE.name: lines}, 65, tree, summary, source_paths={path})

        self.assertEqual(result(), "assertion")
        second = case["children"][1]
        for field, value in (("filePath", "/other/" + SOURCE.name), ("lineNumber", 0),
                             ("lineNumber", True), ("lineNumber", 3), ("lineNumber", 5)):
            with self.subTest(field=field, value=value), patch.dict(second["sourceLocation"], {field: value}):
                self.assertEqual(result(), "wrong-source")
        with patch.dict(second, name="Runner crashed"):
            self.assertEqual(result(), "non-assertion")
        with patch.dict(summary["testFailures"][0], failureText=second["name"]):
            self.assertEqual(result(), "non-assertion")
        lines[3] = "XCTAssertEqual(long, short)"
        self.assertEqual(result(), "wrong-source")

    def test_overlay_cannot_replace_app_code_or_cross_targets(self):
        for path in ("apps/ios/Tests/Helper.swift", "apps/ios/Screens/Home/FlowTests.swift"):
            file = Path(path)
            base = {}
            ios_proof.overlay(TEST, [file], base, {file: "test"})
            self.assertEqual(base, {file: "test"})
        for path in ("apps/ios/Screens/Home/Flow.swift", "apps/ios/App/App.swift",
                     "apps/ios/UITests/Case.swift", "apps/ios/Tests/../App/App.swift", "apps/ios/Tests/x.sh"):
            file = Path(path)
            with self.subTest(path=path), self.assertRaises(ios_proof.ProofError):
                ios_proof.overlay(TEST, [file], {}, {file: "app"})
        with self.assertRaisesRegex(ios_proof.ProofError, "ambiguous-source"):
            ios_proof.overlay(TEST, [SOURCE], {SOURCE.parent / "Other" / SOURCE.name: "copy"}, {SOURCE: "test"})
        for selector in ("Suite/testMethod", TEST + "()", TEST + "/other", "-skip-testing:all"):
            with self.assertRaises(ios_proof.ProofError):
                ios_proof.overlay(selector, [SOURCE], {}, {SOURCE: "test"})


# A fake Apple toolchain with per-bundle evidence. No SDK, simulator or network.
TOOLS = """#!/bin/sh
set -eu
here=$(dirname "$0")
echo "private example" >&2
echo "$(basename "$0") $*" >> "$here/calls"
case "$(basename "$0") $1" in
  "xcrun simctl")
    case "$2" in
      list) echo '{"runtimes":[{"name":"iOS 26","version":"26.0","isAvailable":true,"identifier":"ios","supportedDeviceTypes":[{"name":"iPhone 17","identifier":"phone"}]}]}' ;;
      create) echo fake ;;
    esac ;;
  "xcodebuild -quiet")
    test "$CARGO_BUILD_JOBS:$CARGO_NET_OFFLINE" = 2:true
    test -z "${TEST_RUNNER_HF_TEST_MAILBOX:-}"
    cmp Tests/RegressionTests.swift "$here/source"
    test "$(cat Tests/Helper.swift)" = helper
    test ! -e Config/Local.xcconfig
    cat App.swift > built ;;
  "xcodebuild test-without-building")
    while test "$1" != "-resultBundlePath"; do shift; done
    mkdir "$2"
    cp built "$2/leg"
    test "$(cat built)" = new || exit 65 ;;
  "xcrun xcresulttool")
    cat "$here/$(cat "$6/leg")-$4.json" ;;
  "xcodegen generate") : ;;
  *) exit 1 ;;
esac
"""


class Command(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.repo = Path(tmp.name, "test repo")
        self.tools = Path(tmp.name, "tools")
        self.repo.mkdir()
        self.tools.mkdir()
        self.env = dict(PATH=str(self.tools) + os.pathsep + os.environ["PATH"], HOME=tmp.name,
                        TEST_RUNNER_HF_TEST_MAILBOX="private example", GIT_CONFIG_NOSYSTEM="1")
        for cmd in ("xcrun", "xcodebuild", "xcodegen"):
            tool = self.tools / cmd
            tool.write_text(TOOLS)
            tool.chmod(0o700)
        for leg in ("old", "new"):
            tree, summary, _ = evidence(leg == "old")
            for key, data in (("tests", tree), ("summary", summary)):
                (self.tools / f"{leg}-{key}.json").write_text(json.dumps(data))
        (self.tools / "source").write_text(SWIFT)
        self.git("init", "-q")
        self.write("apps/ios/scripts/build-ffi.sh", """set -eu
mkdir -p "$CARGO_TARGET_DIR"
echo ffi >> "$CARGO_TARGET_DIR/runs"
""")
        self.write("apps/ios/scripts/check-key-store.sh", "exit 0")
        self.write("apps/ios/App.swift", "old")
        self.write(SOURCE, "old test")
        self.save()
        self.write("apps/ios/App.swift", "new")
        self.write(SOURCE, SWIFT)
        self.write("apps/ios/Tests/Helper.swift", "helper")
        self.save()
        self.write(SOURCE, "private example")
        self.write("apps/ios/Config/Local.xcconfig", "private example")

    def git(self, *args):
        return subprocess.check_output(["git", "-c", "user.name=Test", "-c", "user.email=test@example.org", *args],
                                       cwd=self.repo, env=self.env)

    def write(self, file, data):
        path = self.repo / file
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(data)

    def save(self):
        self.git("add", ".")
        self.git("commit", "-qm", "fixture")

    def proof(self, *args, expected=2):
        proc = subprocess.run([sys.executable, "-IB", ROOT / "scripts/prove-ios.py", "--base", "HEAD^",
                               "--test", TEST, "--source", SOURCE, "--source", "apps/ios/Tests/Helper.swift",
                               "--jobs", "2", *args], cwd=self.repo, env=self.env, capture_output=True, text=True)
        self.assertEqual(proc.returncode, expected, proc.stdout)
        self.assertEqual(proc.stderr, "")
        self.assertNotIn("private example", proc.stdout)
        self.assertNotIn(str(self.repo), proc.stdout)
        return json.loads(proc.stdout)

    def test_real_commits_same_candidate_sources_and_incremental_rebuild(self):
        before = self.git("status", "--porcelain")
        for _ in range(2):
            report = self.proof("--warm", expected=0)
            self.assertTrue(report["proved"])
            self.assertEqual(report["sources"][str(SOURCE)], sha256(SWIFT.encode()).hexdigest())
            self.assertEqual(report["base"]["result"], "assertion")
            self.assertEqual(report["candidate"]["result"], "passed")
        calls = (self.tools / "calls").read_text()
        self.assertEqual(calls.count("build-for-testing"), 4)
        self.assertEqual(calls.count("test-without-building"), 4)
        self.assertEqual(calls.count("-only-testing:" + TEST), 8)
        self.assertEqual(calls.count("-jobs 2"), 4)
        self.assertEqual(calls.count("-j2"), 4)
        self.assertEqual(calls.count("simctl delete fake"), 4)
        cache = self.repo / ".homefellow/ios-proof"
        self.assertEqual((cache / "cargo/runs").read_text().splitlines(), ["ffi", "ffi"])
        self.assertFalse((cache / "work").exists())
        self.assertEqual((self.repo / SOURCE).read_text(), "private example")
        self.assertEqual(before, self.git("status", "--porcelain", "--", "apps"))

    def test_success_on_both_sides_is_not_proof(self):
        tool = self.tools / "xcodebuild"
        tool.write_text(tool.read_text().replace("cat App.swift > built", "echo new > built"))
        report = self.proof(expected=1)
        self.assertFalse(report["proved"])
        for label in ("base", "candidate"):
            self.assertEqual(report[label]["result"], "passed")

    def test_non_swift_changes_require_separate_builds(self):
        self.write("Cargo.toml", "new native input")
        self.git("add", "Cargo.toml")
        self.git("commit", "-qm", "native fixture")
        tool = self.tools / "xcodebuild"
        tool.write_text(tool.read_text().replace("cat App.swift > built", "test ! -e built && cat App.swift > built"))
        report = self.proof("--base", "HEAD~2", expected=0)
        self.assertTrue(report["proved"])

    def test_missing_bundle_and_unavailable_simulator_are_inconclusive(self):
        (self.tools / "xcodebuild").write_text("#!/bin/sh\nexit 0\n")
        self.assertEqual(self.proof()["base"]["result"], "missing-result")
        (self.tools / "xcrun").write_text("#!/bin/sh\nexit 1\n")
        self.assertEqual(self.proof()["base"]["result"], "infrastructure-error")

    def test_stops_on_build_error_or_unreadable_evidence(self):
        (self.tools / "old-tests.json").write_text("private example")
        report = self.proof()
        self.assertEqual(report["base"]["result"], "invalid-result")
        self.assertNotIn("result", report["candidate"])
        (self.tools / "xcodegen").write_text("#!/bin/sh\nexit 65\n")
        base = self.proof()["base"]
        self.assertEqual((base["result"], base["build_step"], base["exit"]), ("build-error", "xcodegen", 65))

    def test_rejects_unrelated_test_source_and_symlinks_before_building(self):
        self.assertEqual(self.proof("--test", TEST.replace("Regression", "Other"))["error"], "method-not-in-source")
        self.assertEqual(self.proof("--base", "HEAD")["error"], "identical-revisions")
        (self.repo / ".homefellow").symlink_to(self.tools, target_is_directory=True)
        self.assertEqual(self.proof("--warm")["error"], "unsafe-cache")
        self.assertFalse((self.tools / "ios-proof").exists())
        self.assertFalse((self.tools / "calls").exists())

    def test_refuses_existing_user_data_and_concurrent_work(self):
        cache = self.repo / ".homefellow/ios-proof"
        cache.mkdir(mode=0o700, parents=True)
        sentinel = cache / "work/keep"
        self.write(sentinel, "keep")
        self.assertEqual(self.proof("--warm")["error"], "unsafe-cache")
        (cache / ".proof-cache-v1").touch()
        self.assertEqual(self.proof("--warm")["error"], "cache-busy")
        self.assertEqual(sentinel.read_text(), "keep")
        self.assertFalse((self.tools / "calls").exists())


if __name__ == "__main__":
    unittest.main()
