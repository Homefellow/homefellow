"""Editing one rule cannot silently select another or return zero results."""
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import ci
import focus


class Focus(unittest.TestCase):
    def test_rule_adapter_contract_and_schema_do_not_narrow_ci(self):
        for value, wanted in [
            ("crates/core/src/home/appliance.rs", {"rule", "adapter"}),
            ("crates/ffi/tests/fixtures/appliance.json", {"adapter"}),
            ("crates/commands/examples/contract/boundary/edits.rs", {"contract"}),
            ("crates/core/src/ask/proposals.rs", {"ask-review"}),
            ("crates/core/src/ask/proposals/review.rs", {"ask-review"}),
            ("crates/core/src/calendar/crud.rs", {"booking"}),
            ("crates/core/src/todos.rs", {"booking"}),
            ("crates/core/src/sql.rs", {"schema"}),
            ("crates/core/src/apply.rs", {"undo", "grocery-sync", "mutations"}),
            ("crates/sim/tests/all/properties.rs", {"grocery-sync"}),
            ("tools/verification/model/undo.rs", {"undo"}),
        ]:
            with self.subTest(value=value):
                self.assertTrue(wanted <= focus.suggestions([value]))
                self.assertEqual(ci.consumers(value), ci.ALL)
        self.assertEqual(focus.suggestions(["something/unknown"]), {"guards"})
        self.assertEqual(focus.suggestions([]), {"guards"})

    def test_grocery_edit_suggests_the_rust_check_and_keeps_apple_coverage(self):
        self.assertIn("preview-author", focus.suggestions(["apps/ios/Core/Preview/PreviewRunner.swift"]))
        path = "apps/ios/Tests/TodayMountedTests.swift"
        self.assertIn("grocery-sync", focus.suggestions([path]))
        self.assertEqual(ci.consumers(path), {"ios", "macos", "browser"})
        with patch.dict("os.environ", HF_GROCERY_TRACE=""):
            with self.assertRaisesRegex(ValueError, "HF_GROCERY_TRACE"):
                focus.run("grocery-sync")

    def test_cannot_request_irrelevant_work_or_untracked_misspelling(self):
        with self.assertRaisesRegex(ValueError, "not selected"):
            focus.choose(["assets/lists/appliance-care.json"], "schema")
        with self.assertRaisesRegex(ValueError, "not a tracked"):
            focus.inputs(["crates/core/src/home/apliance.rs"], None)

    def test_a_successful_runner_may_have_executed_no_matching_test(self):
        ok = "test abc ... ok\ntest result: ok. 1 passed; 0 failed; 0 ignored;"
        focus.rust_results(ok, ["abc"])
        for bad in ["test result: ok. 0 passed", ok.replace("abc", "def"),
                    ok.replace(" ... ok", " ... ignored"), ok + "\ntest abc ... ok",
                    ok.replace("0 ignored", "1 ignored")]:
            with self.subTest(value=bad), self.assertRaises(ValueError):
                focus.rust_results(bad, ["abc"])

    def test_changed_inputs_include_deletions_and_new_sources(self):
        with patch("focus.subprocess.check_output", side_effect=[
            b"deadbeef\n", b"apps/ios/a b.swift\0", b"apps/web/ui/new.ts\0",
        ]) as run:
            self.assertEqual(focus.inputs(None, focus.resolve("HEAD^")), ["apps/ios/a b.swift", "apps/web/ui/new.ts"])
            self.assertIn("--no-renames", run.call_args_list[1].args[0])
            self.assertIn("--others", run.call_args_list[2].args[0])

    def test_local_guide_estimate_requires_both_regular_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp, "AGENTS.md")
            with patch.object(ci, "Path", return_value=path):
                for value in (None, b"valid", b"bad\0", b"bad\xff"):
                    if value is not None:
                        path.write_bytes(value)
                    selected = ci.select(["AGENTS.md"], base="HEAD")
                    self.assertEqual(selected, set() if value == b"valid" else ci.ALL)
                path.write_text("guide")
                path.chmod(0o755)
                self.assertEqual(ci.select(["AGENTS.md"], base="HEAD"), ci.ALL)
                path.unlink()
                path.symlink_to(Path("AGENTS.md").resolve())
                self.assertEqual(ci.select(["AGENTS.md"], base="HEAD"), ci.ALL)

    def test_screen_rebuilds_before_the_two_engine_check(self):
        for name, screen in (("entry", "entry.ts"), ("visit", "service.tsx")):
            path = "apps/web/ui/" + screen
            self.assertIn(name, focus.suggestions([path]))
            self.assertEqual(ci.consumers(path), {"browser"})
            build, tests = focus.COMMANDS[name]
            self.assertEqual(build[-2:], ["run", "build"])
            self.assertEqual(tests[-3:], ["test:smoke", "--", name])

    def test_no_stale_or_skipped_jvm_result(self):
        with tempfile.TemporaryDirectory() as root:
            path = Path(root, "fresh.xml")
            with self.assertRaisesRegex(ValueError, "missing"):
                focus.android_results(path, None)
            xml = (f'<testsuite name="{focus.ANDROID}" tests="1" errors="0" failures="0" skipped="0">'
                   f'<testcase classname="{focus.ANDROID}" name="completeExchanges"/></testsuite>')
            path.write_text(xml)
            focus.android_results(path, None)
            with self.assertRaisesRegex(ValueError, "unchanged"):
                focus.android_results(path, focus.report_version(path))
            for wrong in [xml.replace("/>", "><skipped/></testcase>"),
                          xml.replace("completeExchanges", "anotherTest")]:
                path.write_text(wrong)
                with self.assertRaisesRegex(ValueError, "one successful"):
                    focus.android_results(path, None)

    def test_swift_testing_must_execute_both_examples(self):
        results = "".join(f"Test {name}() passed after 0.1s\n" for name in focus.APPLE_CASES)
        good = results + "Test run with 2 tests in 1 suite passed after 0.2s\n"
        focus.apple_results(good)
        for wrong in ["Executed 0 tests, with 0 failures", good.split("\n", 1)[1], results + good]:
            with self.assertRaisesRegex(ValueError, "Swift Testing"):
                focus.apple_results(wrong)
