"""Exercise the mutation runner without Cargo, Xcode or a simulator."""
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import run as mutations
sys.path.pop(0)


class Mutations(unittest.TestCase):
    def test_rust_recipes_still_target_one_edit_and_one_assertion(self):
        for case in (mutations.UNDO, mutations.RETRY):
            with self.subTest(name=case.name):
                mutations.assertion_line(mutations.ROOT, case)

    def test_preview_copy_targets_the_wrong_author_without_changing_local_sources(self):
        case = mutations.PREVIEW
        local = (mutations.ROOT / case.path).read_bytes()
        calls = []

        def ios_run(root, cargo, args, incremental, leg, *, required_assertion):
            self.assertEqual(args.test, case.test)
            self.assertEqual(required_assertion[0], Path(case.source).name)
            actual = (root / case.source).read_text().splitlines()[required_assertion[1] - 1]
            self.assertEqual(actual.strip(), case.assertion)
            text = (root / case.path).read_text()
            self.assertEqual(text, local.decode().replace(case.original, case.changed) if incremental else local.decode())
            self.assertEqual((mutations.ROOT / case.path).read_bytes(), local)
            calls.append(incremental)
            return "assertion" if incremental else "passed"

        with patch.object(mutations.ios_proof, "run", ios_run):
            self.assertEqual(mutations.verify(SimpleNamespace(ios=True, warm=False, jobs=2), {}), 0)
        self.assertEqual(calls, [False, True])

    def test_rust_failure_needs_the_exact_test_location_and_values(self):
        case = mutations.RETRY
        output = f"""
running 1 test
test {case.test} ... FAILED
thread '{case.test}' (7) panicked at {case.source}:73:1:
{case.panic}
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 12 filtered out; finished in 0.01s
"""
        self.assertEqual(mutations.classify_rust(case, 73, 101, output), "assertion")
        for fragment in (case.test, case.source, ":73:", "Everything", "1 failed", "running 1 test"):
            with self.subTest(fragment=fragment):
                edited = output.replace(fragment, "other")
                self.assertNotEqual(mutations.classify_rust(case, 73, 101, edited), "assertion")
        for code in (-9, 0, 1, 65):
            self.assertNotEqual(mutations.classify_rust(case, 73, code, output), "assertion")
        for text in ("could not compile", "running 0 tests", output * 2):
            self.assertNotEqual(mutations.classify_rust(case, 73, 101, text), "assertion")

    def test_surviving_mutant_and_incomplete_runs_do_not_pass(self):
        cases = [mutations.UNDO, mutations.RETRY]
        args = SimpleNamespace(ios=False, warm=False, jobs=2)

        def snapshot(root, _):
            for case in cases:
                for name, content in ((case.path, case.original), (case.source, case.assertion)):
                    (root / name).parent.mkdir(parents=True, exist_ok=True)
                    (root / name).write_text(content)

        def execute(root, cargo, case, line, jobs, mutant):
            for recipe in cases:
                expected = recipe.changed if mutant and recipe == case else recipe.original
                self.assertEqual((root / recipe.path).read_text(), expected)
            return next(responses)

        with patch.object(mutations, "snapshot", snapshot), patch.object(mutations, "execute", execute):
            for result, expected in [("passed", 1), ("assertion", 0), ("missing-or-ambiguous", 2)]:
                responses = iter(["passed", "passed", "assertion", result])
                self.assertEqual(mutations.verify(args, {}), expected)
            responses = iter(["assertion"])
            self.assertEqual(mutations.verify(args, {}), 2)

    def test_missing_or_ambiguous_edits_and_assertions_fail_closed(self):
        case = mutations.UNDO
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for count, lines in [(0, 1), (2, 1), (1, 0), (1, 2)]:
                for name, text in ((case.path, case.original * count), (case.source, (case.assertion + "\n") * lines)):
                    (root / name).parent.mkdir(parents=True, exist_ok=True)
                    (root / name).write_text(text)
                with self.assertRaisesRegex(mutations.ios_proof.ProofError, "stale-recipe"):
                    mutations.assertion_line(root, case)


if __name__ == "__main__":
    unittest.main()
