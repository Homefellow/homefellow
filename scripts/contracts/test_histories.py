"""A passing libtest process alone cannot certify seeded coverage."""
import json
from pathlib import Path
import tempfile
import unittest

import histories


class Coverage(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.run = dict(revision="a" * 40, run="13", attempt="2")
        self.receipts = {}
        for test, (first, count, devices) in histories.HISTORIES.items():
            seeds = list(range(first, first + count))
            half = count // 2
            parts = [dict(passed=values, failed=[], elapsed_ms=3)
                     for values in (seeds[:half], seeds[half:])]
            path = self.root / (test.replace("::", "-") + ".json")
            self.receipts[path] = dict(self.run, test=test, steps=150, devices=devices, parts=parts)
            path.write_text(json.dumps(self.receipts[path]))

    def test_exact_set_and_missing_case(self):
        self.assertEqual(sum(len(part["passed"]) for r in self.receipts.values()
                             for part in r["parts"]), 620)
        histories.verify(self.root, self.run)
        next(iter(self.receipts)).unlink()
        with self.assertRaises(ValueError):
            histories.verify(self.root, self.run)

    def test_join_keeps_the_two_workers_and_the_attempt_distinct(self):
        parts = self.root / "parts"
        ordinary = parts / "history-part-2-ordinary"
        mailbox = parts / "history-part-2-mailbox"
        ordinary.mkdir(parents=True)
        mailbox.mkdir()
        for path in self.receipts:
            path.rename((mailbox if "misbehaving" in path.name else ordinary) / path.name)
        with self.assertRaises(ValueError):
            histories.collect(parts, self.root / "stale", "1")
        duplicate = ordinary / next(mailbox.iterdir()).name
        duplicate.write_text("wrong worker")
        with self.assertRaises(ValueError):
            histories.collect(parts, self.root / "duplicate", "2")
        duplicate.unlink()
        histories.collect(parts, self.root / "complete", "2")
        histories.verify(self.root / "complete", self.run)
        with self.assertRaises(ValueError):
            histories.verify(self.root / "complete", self.run, split_mailbox=True)
        path = self.root / "complete" / duplicate.name
        receipt = json.loads(path.read_text())
        receipt["parts"] = [dict(passed=part["passed"][start:start+75], failed=[], elapsed_ms=1)
                            for part in receipt["parts"] for start in (0, 75)]
        path.write_text(json.dumps(receipt))
        histories.verify(self.root / "complete", self.run, split_mailbox=True)
        with self.assertRaises(ValueError):
            histories.verify(self.root / "complete", self.run)

    def test_balanced_run_must_still_cover_every_seed(self):
        for path, receipt in self.receipts.items():
            seeds = [seed for part in receipt["parts"] for seed in part["passed"]]
            size = len(seeds) // histories.LOCAL_WORKERS[receipt["test"]]
            receipt["parts"] = [dict(passed=seeds[i:i + size], failed=[], elapsed_ms=3)
                                for i in range(0, len(seeds), size)]
            path.write_text(json.dumps(receipt))
        histories.verify(self.root, self.run, balanced=True)
        with self.assertRaises(ValueError):
            histories.verify(self.root, self.run)
        receipt["parts"][-1]["passed"].pop()
        path.write_text(json.dumps(receipt))
        with self.assertRaises(ValueError):
            histories.verify(self.root, self.run, balanced=True)

    def test_wrong_input_or_incomplete_results(self):
        path, original = next(iter(self.receipts.items()))
        first, second = original["parts"]
        for changed in [dict(revision="b" * 40), dict(attempt="1"), dict(run="12"),
                        dict(steps=1), dict(devices=4), dict(parts=[first]),
                        dict(parts=[first, first]), dict(parts=[second, first]),
                        dict(parts=[dict(first, failed=[{"seed": 5000}]), second]),
                        dict(parts=[dict(first, passed=first["passed"][1:]), second])]:
            path.write_text(json.dumps(original | changed))
            with self.assertRaises(ValueError):
                histories.verify(self.root, self.run)
