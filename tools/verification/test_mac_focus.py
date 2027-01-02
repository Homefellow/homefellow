"""Portable XCTest extraction must not approve unsupported Mac changes."""
from pathlib import Path
from subprocess import CompletedProcess
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mac_focus


class MacFocusTests(unittest.TestCase):
    def test_selected_sources_keep_the_actual_checks(self):
        program, methods = mac_focus.program()
        self.assertCountEqual(methods, [name for group in mac_focus.TESTS.values() for name in group])
        self.assertIn("XCTAssertFalse(shows(familyScreen: true)", program)
        self.assertIn("MacFront.cameBack(at: opened", program)
        self.assertNotIn("import SwiftUI", program)

    def test_mixed_file_requires_the_remaining_checks(self):
        file = "apps/macos/App/MacSetupRules.swift"
        source = Path(file).read_text()
        changed = source.replace("!cannotChange, !familyScreen,", "!cannotChange,")
        self.assertNotEqual(source, changed)
        previous = CompletedProcess([], 0, stdout=source.encode())
        self.assertEqual(mac_focus.scope(file, None), (True, False))
        with patch.object(mac_focus.subprocess, "run", return_value=previous):
            for after, expected in [(changed, (True, True)), (changed + "\n", (True, False)),
                                    (source + "\n", (False, False)), (source + source, (False, False))]:
                with self.subTest(expected=expected), patch.object(mac_focus, "read", return_value=after):
                    self.assertEqual(mac_focus.scope(file, "HEAD"), expected)

    def test_no_empty_unsupported_or_linked_selection(self):
        path = "apps/macos/App/MacFront.swift"
        self.assertEqual(mac_focus.scope(path, None), (True, True))
        with patch.object(Path, "is_file", return_value=False):
            self.assertEqual(mac_focus.scope(path, None), (False, False))
        with patch.object(Path, "resolve", return_value=Path("/other")):
            self.assertEqual(mac_focus.scope(path, None), (False, False))
        with self.assertRaises(ValueError):
            mac_focus.run([])
        with self.assertRaises(ValueError):
            mac_focus.run([path, "apps/macos/Screens/MacChoresView.swift"])

    def test_both_counts_and_identities_must_match(self):
        good = ("Test Case 'Portable.testOne' passed (0.008 seconds)\n"
                "Test Case 'Portable.testTwo' passed (0.006 seconds)\n"
                "Test Suite 'All tests' passed at 2027-01-01\n"
                "\t Executed 2 tests, with 0 failures (0 unexpected) in 0.014 seconds\n")
        expected = ["testOne", "testTwo"]
        self.assertTrue(mac_focus.passed(good, expected))
        for bad in ("", good + good, good.replace("testTwo", "testOne"),
                    good.replace("0 failures", "1 failure"), good.replace("2 tests", "12 tests"),
                    good.replace("passed", "skipped", 1), good.replace("All tests", "Some tests")):
            self.assertFalse(mac_focus.passed(bad, expected))
        self.assertFalse(mac_focus.passed(good, []))


if __name__ == "__main__":
    unittest.main()
