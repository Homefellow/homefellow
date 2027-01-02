"""Exercise Rust edit selection and transcript checks without invoking Cargo."""
import contextlib
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rust_focus


class RustFocus(unittest.TestCase):
    def test_no_mapping_can_silently_lose_its_input_after_a_rename(self):
        for source, cases in rust_focus.BY_SOURCE.items():
            with self.subTest(source=source):
                self.assertEqual(rust_focus.select("crates/core/src/" + source), cases)
                rust_focus.command(cases)

    def test_only_present_regular_sources_in_the_core_tree(self):
        path = "crates/core/src/contacts_csv.rs"
        self.assertIn("contacts_csv::tests::writing_quotes_what_needs_it_and_defuses_formulas",
                      rust_focus.select(path))
        self.assertFalse(rust_focus.select("crates/other/src/contacts_csv.rs"))
        self.assertFalse(rust_focus.select("crates/core/src/tests/contacts.rs"))
        with tempfile.TemporaryDirectory() as tmp, contextlib.chdir(tmp):
            self.assertFalse(rust_focus.select(path))
            Path(path).parent.mkdir(parents=True)
            Path("other.rs").touch()
            Path(path).symlink_to(Path("other.rs").resolve())
            self.assertFalse(rust_focus.select(path))

    def test_distinct_exact_cases_and_only_the_required_features(self):
        default = rust_focus.select("crates/core/src/agenda.rs")
        agent = rust_focus.select("crates/core/src/ask/engine.rs")
        self.assertNotIn("--features", rust_focus.command(default))
        cmd = rust_focus.command([*default, *agent])
        self.assertEqual(cmd[:cmd.index("--")], [
            "cargo", "test", "--locked", "-p", "homefellow-core", "--features", "agent", "--lib"])
        self.assertEqual(cmd[cmd.index("--"):], [
            "--", "--exact", "--format=pretty", "--color=never", *sorted([*default, *agent])])
        for bad in ([], ["--ignored"], ["unknown::case"], list(default) * 2):
            with self.assertRaises(ValueError):
                rust_focus.command(bad)

    def test_no_success_with_missing_ignored_or_substituted_results(self):
        one, two = rust_focus.select("crates/core/src/photos.rs")
        cases = [one, two]
        good = (f"\nrunning 2 tests\ntest {two} ... ok\ntest {one} ... ok\n\n"
                "test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 515 filtered out; finished in 0.02s\n")
        self.assertTrue(rust_focus.passed(good, cases))
        for bad in ("", good + good, good.replace(one, two), good.replace(two, "other"),
                    good.replace("2 tests", "0 tests"), good.replace("2 passed", "1 passed"),
                    good.replace("0 ignored", "1 ignored"), good.replace("0 failed", "1 failed"),
                    good.replace("... ok", "... ignored"), good.replace("... ok", "... FAILED"),
                    good.split("test result:")[0]):
            with self.subTest(transcript=bad):
                self.assertFalse(rust_focus.passed(bad, cases))
        self.assertFalse(rust_focus.passed(good, []))
        self.assertFalse(rust_focus.passed(good.replace(one, two), [two, two]))
        self.assertFalse(rust_focus.passed(good.replace(one, "other"), ["other", two]))


if __name__ == "__main__":
    unittest.main()
