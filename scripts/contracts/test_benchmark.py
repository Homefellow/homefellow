"""The evaluator must use the binary Cargo selected for this workspace."""
import json
import os
from pathlib import Path
import runpy
from subprocess import CompletedProcess
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch


class Evaluator(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.bench = runpy.run_path("tools/bench.py")

    def test_two_packagings_keep_distinct_identities(self):
        read = self.bench["validate_submission_manifest"]
        historical = read(Path("bench/submissions/example.json"))
        native = read(Path("bench/submissions/homefellow-ask-2b-v1-native.json"))
        web = json.loads(Path("apps/web/ui/ask/release.json").read_text())
        models = json.loads(Path("assets/lists/models.json").read_text())["models"]
        spec = next(m for m in models if m["id"] == "homefellow-ask-2b")
        self.assertEqual(historical["gguf_sha256"], web["sha256"])
        self.assertTrue(historical["gguf_url"].endswith("/" + web["artifact"]))
        self.assertEqual(native["gguf_sha256"], spec["sha256"])
        self.assertTrue(native["gguf_url"].endswith("/" + spec["file"]))
        self.assertEqual(native["size_mb"], round(spec["bytes"] / 2**20, 1))
        for field in ("gguf_sha256", "id"):
            self.assertNotEqual(native[field], historical[field])
        with self.assertRaisesRegex(ValueError, "split GGUF"):
            self.bench["require_native_artifact"](web["sha256"])
        self.bench["require_native_artifact"](spec["sha256"])
        self.bench["require_native_artifact"]("b" * 64)

    def test_older_grader_can_exit_zero_after_a_runtime_failure(self):
        invoke = self.bench["invoke_model_run"]
        row = {"summary": {"budget": {"passed": True}}, "results": [{"ended": "answered"}]}
        with patch("subprocess.run") as run:
            for ended in ("error:ask_model_broken", "error:ask_no_model", "error:ask_unavailable"):
                row["results"][-1] = {"ended": ended}
                run.return_value = CompletedProcess([], 0, stdout=json.dumps(row))
                with self.assertRaisesRegex(RuntimeError, "runtime"):
                    invoke(self.bench["DEFAULT_SUITE"], model="fixture", bin_path=Path("fixture"))
            row["results"][-1] = {"ended": "answered", "verdict": "fail"}
            run.return_value = CompletedProcess([], 0, stdout=json.dumps(row))
            self.assertEqual(invoke(self.bench["DEFAULT_SUITE"], model="fixture", bin_path=Path("fixture")), row)

    def test_other_worktree_timestamp_cannot_replace_build_selection(self):
        build = self.bench["hf_bench_binary"]
        with TemporaryDirectory() as temp, patch.dict(os.environ, CARGO_TARGET_DIR=temp):
            wrong = Path(temp, "debug", "hf-bench")
            wrong.parent.mkdir()
            wrong.touch()
            os.utime(wrong, (2100000000, 2100000000))
            expected = Path(temp, "target-triple", "debug", "hf-bench")
            expected.parent.mkdir(parents=True)
            expected.touch()
            row = {"reason": "compiler-artifact", "target": {"name": "hf-bench"},
                   "executable": str(expected)}
            result = CompletedProcess([], 0, stdout=json.dumps(row))
            with patch("subprocess.run", return_value=result) as run:
                self.assertEqual(build(), expected)
                cmd = run.call_args.args[0]
                self.assertIn("--locked", cmd)
                self.assertIn("--message-format=json-render-diagnostics", cmd)
                self.assertTrue(run.call_args.kwargs["check"])

    def test_missing_binary_cannot_be_satisfied_by_another_executable(self):
        result = CompletedProcess([], 0, stdout=json.dumps({
            "reason": "compiler-artifact", "target": {"name": "other"},
            "executable": "other",
        }))
        with patch("subprocess.run", return_value=result) as run:
            with self.assertRaisesRegex(RuntimeError, "hf-bench"):
                self.bench["hf_bench_binary"](feature="agent-rustls")
            cmd = run.call_args.args[0]
            self.assertIn("--release", cmd)
            self.assertEqual(cmd[cmd.index("--features") + 1], "agent-rustls")


class LocalBenchmark(unittest.TestCase):
    def setUp(self):
        environment = runpy.run_path("tools/bench.py")
        self.publish = environment["publish_public_suite"]
        self.suite = environment["DEFAULT_SUITE"]
        self.target = Path(self.enterContext(TemporaryDirectory())) / "data/bundle.json"
        self.enterContext(patch.dict(self.publish.__globals__, BUNDLE_OUT=self.target))

    def test_private_suites_never_reach_the_export(self):
        private = self.publish.__globals__["PRIVATE_SUITES_DIR"] / "example"
        with self.assertRaisesRegex(ValueError, "private held-out"):
            self.publish(private)
        self.assertFalse(self.target.exists())

    def test_runtime_failure_never_enters_a_bundle(self):
        run = {"verified": True, "suite_sha256": "suite", "summary": {"budget": {"passed": True}},
               "results": [{"ended": "answered"}, {"ended": "error:ask_model_broken"}]}
        for allow in (False, True):
            payload = {"suite": {"suite_sha256": "suite", "questions": []}, "results": [run]}
            with patch.dict(self.publish.__globals__, build_bundle_payload=lambda *a, **kw: payload):
                self.publish(self.suite, allow_unverified=allow)
            self.assertEqual(json.loads(self.target.read_text())["results"], [])

    def test_export_only_writes_verified_matching_runs_and_public_examples(self):
        run = {"_file": "example.json", "verified": True, "suite_sha256": "suite",
               "summary": {"judge_errors": 0}, "harness": {"version": "original"},
               "model": {"id": "example", "hardware_tier": "phone", "size_mb": 1500},
               "results": [{"verdict": "pass"}]}
        payload = {"suite": {"suite_sha256": "suite", "questions": [{}, {"review_status": "cut"}]},
                   "results": [run, dict(run, verified=False), dict(run, suite_sha256="other")]}
        with patch.dict(self.publish.__globals__, build_bundle_payload=lambda *a, **kw: payload):
            self.publish(self.suite, split_transcripts=True)
        bundle = json.loads(self.target.read_text())
        self.assertEqual(bundle["suite"]["questions"], [{}])
        self.assertEqual(len(bundle["results"]), 1)
        recorded = bundle["results"][0]
        self.assertEqual(recorded["harness"], run["harness"])
        self.assertEqual(recorded["transcript_url"], "/bench/data/runs/example.json")
        transcript = self.target.parent / "runs/example.json"
        self.assertEqual(json.loads(transcript.read_text())["results"], run["results"])
