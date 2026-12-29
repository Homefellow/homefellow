"""Exercise the timing report against offline GitHub and client records."""
import json
from pathlib import Path
import tempfile
import unittest

import ci_report


def stamp(seconds):
    return f"2026-01-01T00:00:{seconds:02d}Z"


def job(name, start, end, *, outcome="success", attempt=1, created=1, steps=None):
    return dict(id=start, run_id=12, run_attempt=attempt, head_sha="a"*40, name=name,
                created_at=stamp(created), started_at=stamp(start), completed_at=stamp(end),
                conclusion=outcome, steps=steps or [])


class Report(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.path = Path(tmp.name)
        run = dict(id=12, head_sha="a"*40, event="pull_request", run_attempt=2,
                   created_at=stamp(0), run_started_at=stamp(40), conclusion="success")
        self.write("runs.json", [run])
        self.failure = job("iOS", 6, 18, created=4, outcome="failure", steps=[
            dict(name="Install", conclusion="failure", started_at=stamp(8), completed_at=stamp(15)),
            dict(name="Upload", conclusion="skipped"),
        ])
        self.jobs(1, [self.failure, job("Rust", 4, 22),
                      job("Website", 7, 7, outcome="skipped"),
                      job("CI Status", 23, 24, created=22, outcome="failure")])
        self.jobs(2, [job("iOS", 44, 50, attempt=2, created=42),
                      job("CI Status", 51, 55, attempt=2, created=50)])

    def write(self, name, data):
        path = self.path / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps(data))

    def jobs(self, attempt, rows):
        self.write(f"jobs-12-{attempt}.json", dict(total_count=len(rows), jobs=rows))

    def test_parallel_jobs_and_unchanged_retry(self):
        first, retry = ci_report.report(self.path)["attempts"]
        self.assertEqual(first["status"], "failure")
        self.assertEqual(first["first_failure"], {"job": "iOS", "step": "Install", "at_s": 15})
        self.assertEqual(first["elapsed_s"], 24)
        self.assertEqual(first["last_dependency"], ["Rust"])
        self.assertEqual(first["jobs"]["iOS"]["queue_s"], 2)
        self.assertEqual(first["jobs"]["iOS"]["duration_s"], 12)
        self.assertEqual(first["jobs"]["iOS"]["steps"][0]["duration_s"], 7)
        self.assertEqual(first["jobs"]["iOS"]["steps"][1]["result"], "skipped")
        self.assertEqual(first["jobs"]["Website"], dict(result="skipped"))
        self.assertEqual(first["receipts"], {})
        self.assertEqual(retry["elapsed_s"], 15)
        self.assertEqual(retry["status"], "success")
        self.assertIsNone(retry["first_failure"])

    def test_case_and_step_recurrence_are_distinct(self):
        self.jobs(2, [dict(self.failure, run_attempt=2, created_at=stamp(41),
                           started_at=stamp(42), completed_at=stamp(53),
                           steps=[dict(self.failure["steps"][0], started_at=stamp(43), completed_at=stamp(51))])])
        for number in (1, 2):
            data = {"run": {"id": "12", "attempt": str(number)}, "profile": "phone"}
            tests = [["A", "Failed"], ["B", "Skipped"], ["C", "Passed"]]
            if number == 1:
                self.write("receipts/12-1/phone.json", dict(data, tests=tests))
            else:
                for shard, cases in (("household", tests[:1]), ("rest", tests[1:])):
                    self.write(f"receipts/12-2/phone-{shard}.json", dict(data, shard=shard, tests=cases))
        result = ci_report.report(self.path)
        self.assertEqual(result["repeated_failures"]["steps"], {"iOS / Install": ["12-1", "12-2"]})
        self.assertEqual(result["repeated_failures"]["cases"], {"phone / A": ["12-1", "12-2"]})
        self.assertEqual(result["attempts"][0]["receipts"]["phone"]["skipped"], ["B"])
        self.assertIsNone(result["attempts"][1]["status"])
        self.assertEqual(result["attempts"][1]["receipts"]["phone"]["skipped"], ["B"])

    def test_empty_and_nightly_with_unrelated_jobs(self):
        self.jobs(1, [])
        self.jobs(2, [job("clients / Fast Gate", 42, 44, attempt=2, created=41),
                      job("clients / CI Status", 45, 47, attempt=2, created=44),
                      job("Service", 43, 56, attempt=2, created=41)])
        first, retry = ci_report.report(self.path)["attempts"]
        self.assertEqual(first["error"], "no jobs recorded")
        self.assertEqual(retry["fast_gate_s"], 4)
        self.assertEqual(retry["elapsed_s"], 7)
        self.assertEqual(retry["last_dependency"], ["clients / Fast Gate"])

    def test_raw_logs_distinguish_execution_from_explicit_failure(self):
        log = self.path / "failure-6.log"
        log.write_text("\n".join(stamp(11) + " " + line for line in [
            "Test Case '-[UITests.Entry testName]' passed (0.4 seconds).",
            "Test Case '-[UITests.Entry testPrice]' failed (1.2 seconds).",
            "1) edit(org.homefellow.app.Editor)",
            "[1/2] [webkit] › tests/a.spec.ts:1:1 › ordinary",
            "  1) [webkit] › tests/a.spec.ts:2:1 › missing",
        ]))
        cases = ci_report.report(self.path)["attempts"][0]["jobs"]["iOS"]["logged_failures"]
        self.assertEqual([c["case"] for c in cases], [
            "apple / UITests.Entry/testPrice", "android / Editor/edit", "webkit / tests/a.spec.ts / missing",
        ])
        self.assertEqual({c["at_s"] for c in cases}, {11})

    def test_missing_attempt_and_cancelled_job_without_steps(self):
        (self.path / "jobs-12-1.json").unlink()
        self.jobs(2, [job("UI", 41, 52, created=41, attempt=2, outcome="cancelled")])
        first, retry = ci_report.report(self.path)["attempts"]
        self.assertIn("missing", first["error"])
        self.assertEqual(retry["jobs"]["UI"], dict(result="cancelled"))
        self.assertIsNone(retry["first_failure"])
        text = "\n".join(ci_report.summary(ci_report.report(self.path)))
        self.assertIn("missing job snapshot", text)
        self.assertIn("12-2", text)

    def test_do_not_accept_partial_mixed_or_duplicate_jobs(self):
        for rows in ([], [dict(self.failure, run_attempt=2)], [dict(self.failure, head_sha="b"*40)],
                     [dict(self.failure, run_id=13)], [self.failure, self.failure]):
            self.write("jobs-12-1.json", dict(total_count=max(1, len(rows)), jobs=rows))
            with self.subTest(rows=rows), self.assertRaises(ValueError):
                ci_report.report(self.path)

    def test_no_stale_receipts_and_do_not_count_a_retry_as_a_pass(self):
        data = dict(run={"id": "12", "attempt": "2"}, suite="smoke",
                    tests=[["journey", "failed"], ["journey", "passed"]])
        self.write("receipts/12-1/smoke.json", data)
        with self.assertRaises(ValueError):
            ci_report.report(self.path)
        data["run"]["attempt"] = "1"
        self.write("receipts/12-1/smoke.json", data)
        results = ci_report.report(self.path)["attempts"][0]["receipts"]["browser-smoke"]
        self.assertEqual(results["duplicates"], ["journey"])
        self.assertEqual(results["failed"], ["journey"])

    def test_first_red_job_platform_costs_and_retry(self):
        self.failure["labels"] = ["self-hosted", "macOS", "ARM64", "hf-apple"]
        self.jobs(1, [self.failure, job("Rust", 4, 22),
                      job("Website", 7, 7, outcome="skipped"),
                      job("CI Status", 23, 24, created=22, outcome="failure")])
        result = ci_report.report(self.path)
        first, retry = result["attempts"]
        self.assertEqual(first["first_failed_job"], {"job": "iOS", "at_s": 18})
        self.assertEqual(first["failure_lead_s"], 6)
        self.assertEqual(first["platforms"]["self-hosted hf-apple"],
                         dict(jobs=1, queue_s=2, max_queue_s=2, execution_s=12, failed=1))
        self.assertEqual(first["platforms"]["unknown"]["jobs"], 2)
        self.assertEqual((first["wait_s"], first["execution_s"]), (2 + 3 + 1, 12 + 18 + 1))
        self.assertIsNone(retry["first_failed_job"])
        self.assertEqual(result["platforms"]["unknown"]["jobs"], 4)
        self.assertEqual(result["first_failures"]["jobs"], {"iOS": 1})
        self.assertEqual(result["first_failures"]["lead_s"], dict(median=6, max=6))
        self.assertEqual(result["retries"], [dict(run="12", status=["failure", "success"],
                         execution_s=[31, 10], rerun_wait_s=[16], recovered=[["iOS"]])])
        text = "\n".join(ci_report.summary(result))
        self.assertIn("CI Status followed by median 6s, max 6s.", text)
        self.assertIn("Retry 12  status failure > success", text)

    def test_incomplete_samples_are_named(self):
        self.jobs(2, [job("iOS", 44, 50, attempt=2, created=30),
                      dict(job("CI Status", 51, 55, attempt=2, created=50), conclusion=None)])
        result = ci_report.report(self.path)
        reasons = {(item["id"], item["reason"]) for item in result["incomplete"]}
        self.assertLessEqual({("12-1", "iOS: no raw log"), ("12-1", "Rust: no runner labels"),
                              ("12-1", "CI Status: no failed step"),
                              ("12-2", "iOS: created before attempt start"),
                              ("12-2", "CI Status: not completed")}, reasons)
        self.assertEqual(result["attempts"][1]["platforms"]["unknown"]["jobs"], 1)
        (self.path / "jobs-12-2.json").unlink()
        self.assertIn({"id": "12-2", "reason": "missing job snapshot"},
                      ci_report.report(self.path)["incomplete"])
