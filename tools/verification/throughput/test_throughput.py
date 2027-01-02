"""Offline checks for daily timing and coverage reporting."""
from datetime import date, timedelta
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import throughput as t

DAY = date(2026, 12, 28)
START = t.midnight(DAY)


class Throughput(unittest.TestCase):
    def setUp(self):
        root = self.enterContext(tempfile.TemporaryDirectory())
        self.home = Path(root).resolve()
        self.state = self.home / "homefellow/throughput"
        self.enterContext(patch.dict(os.environ, {"XDG_STATE_HOME": str(self.home), "CI": "",
                                                 "HF_VERIFY_METRICS": "1"}, clear=False))
        self.clock = self.enterContext(patch.object(t.time, "time", return_value=START))

    def test_disabled_and_ci_collect_nothing(self):
        for flags in ({"HF_VERIFY_METRICS": ""}, {"CI": "true"}):
            with patch.dict(os.environ, flags):
                t.feedback(0.2, "passed", watch=False)
                t.queue(2, "apple")
        self.assertFalse(self.state.exists())

    def test_next_midnight_and_discarded_checks_are_excluded(self):
        t.feedback(4, "passed", watch=True)
        t.feedback(2, "failed", watch=True)
        t.feedback(500, "superseded", watch=True)
        t.feedback(50, "incomplete", watch=False)
        t.feedback(9, "passed", watch=False)
        t.finished("incomplete", watch=False)
        t.finished("superseded", watch=True)
        t.queue(13, "apple")
        self.clock.return_value = START + 86400
        t.feedback(630, "passed", watch=True)
        data = t.report(DAY, workers={"apple": [0.2, 0.4]})
        self.assertEqual(data["seconds"]["watch"], {"n": 2, "median_seconds": 3})
        self.assertEqual(data["seconds"]["once"]["median_seconds"], 9)
        self.assertEqual(data["seconds"]["apple"]["median_seconds"], 13)
        self.assertEqual(data["seconds"]["ci_apple"]["median_seconds"], 0.3)
        self.assertEqual(data["check_outcomes"], {"superseded": 1, "incomplete": 1})
        self.assertIsNone(data["merged"])
        self.assertIsNone(data["escaped"])
        self.assertIn("unknown", t.render(data))

    def test_timings_do_not_count_as_full_passes(self):
        t.feedback(5, "passed", watch=True)
        early = t.report(DAY)
        self.assertEqual(early["check_outcomes"], {})
        self.assertIn("Final local verification outcomes — unknown", t.render(early))
        t.finished("failed", watch=True)
        data = t.report(DAY)
        self.assertEqual(data["seconds"]["watch"]["median_seconds"], 5)
        self.assertEqual(data["check_outcomes"], {"failed": 1})

    def test_no_raw_identifiers_and_no_double_counting_across_days(self):
        t.record("qa", key="Rivera counterexample")
        self.clock.return_value += 86400
        t.record("qa", key="Rivera counterexample")
        t.record("escaped", key="Rivera counterexample")
        self.assertEqual(t.report(DAY)["defects_before_pr"], 1)
        later = t.report(DAY + timedelta(days=1))
        self.assertEqual(later["escaped"], 1)
        self.assertIsNone(later["defects_before_pr"])
        self.assertNotIn("Rivera", json.dumps(later))
        db = self.state / "observations.sqlite"
        self.assertNotIn(b"Rivera", db.read_bytes())
        self.assertEqual(db.stat().st_mode & 0o777, 0o600)
        for invalid in ("oops", "private details"):
            with self.assertRaises(ValueError):
                t.record("watch", outcome=invalid, seconds=1)
        for value in (-1, float("nan"), float("inf")):
            with self.assertRaises(ValueError):
                t.record("linux", seconds=value)

    def test_request_timing_requires_a_recorded_start(self):
        t.record("request", key=1, stamp=START - 50)
        t.record("request", key=2, stamp=START + 45)
        data = t.report(DAY, merges={1: (START, START + 150), 2: (START + 10, START + 60)})
        self.assertEqual(data["merged"], 2)
        self.assertEqual(data["seconds"]["request_to_merge"], {"n": 1, "median_seconds": 200})
        self.assertEqual(data["seconds"]["open_to_merge"], {"n": 2, "median_seconds": 100})

    def test_cancellations_and_incomplete_data_never_earn_a_pass(self):
        data = t.report(DAY, attempts=["success", "failure", "cancelled", None], first=["failure"])
        self.assertEqual(data["attempts"], dict(passed=1, failed=1, cancelled=1, unknown=1))
        self.assertIn("1/2 passed", t.render(data))
        self.assertEqual(data["first_pr"]["passed"], 0)

    def test_unsafe_directory_or_file_never_breaks_verification(self):
        self.state.mkdir(parents=True, mode=0o700)
        marker = self.state / "observations.sqlite"
        marker.symlink_to(self.home / "not-created")
        t.feedback(3, "passed", watch=True)
        self.assertFalse(marker.exists())
        marker.unlink()
        self.state.chmod(0o755)
        t.queue(2, "linux")
        self.assertFalse(marker.exists())
        with self.assertRaises(ValueError):
            t.report(DAY)


if __name__ == "__main__":
    unittest.main()
