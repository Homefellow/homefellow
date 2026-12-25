"""Offline checks for the synthetic example, curation and optional trainer entry points."""

import copy
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

from build_dpo_pairs import pair
from check_leakage import check_overlap
from checkpoint import fingerprint
from filter_sft import curate, encode, format_sft_record, prepare, sha256
from generate_train import run
from training import encode_with_assistant_mask, load_splits

HERE = Path(__file__).resolve().parent


class PipelineTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.out = self.root / "first"
        self.export = run(self.out)
        self.manifest = self.out / "data/manifest.json"
        self.digest = self.export["manifest_sha256"]
        self.teacher = (self.out / "teacher.jsonl").read_bytes()
        self.student = (self.out / "student.jsonl").read_bytes()
        self.sample = json.loads(self.teacher.splitlines()[0])

    def cli(self, name, *args, success=True):
        cmd = [sys.executable, "-BS", HERE / name, *args]
        result = subprocess.run(cmd, cwd=self.root, capture_output=True, text=True, timeout=15)
        self.assertEqual(result.returncode, 0 if success else 2, result.stderr)
        return result

    def test_deterministic_exports_without_network_or_model_processes(self):
        other = self.root / "other"
        with patch("socket.socket", side_effect=AssertionError), patch("subprocess.Popen", side_effect=AssertionError):
            report = run(other)
        self.assertEqual(report, self.export)
        self.assertIsNone(report["core_validation"])
        self.assertEqual(report["kind"], "synthetic-data-only")
        self.assertEqual(report["manifest_sha256"], sha256(self.manifest.read_bytes()))

        def files(folder):
            return {p.relative_to(folder): p.read_bytes() for p in folder.rglob("*") if p.is_file()}

        self.assertEqual(files(self.out), files(other))
        self.assertNotIn(str(self.root).encode(), (other / "export.json").read_bytes())
        self.assertNotEqual(run(self.root / "seed", seed=1)["manifest_sha256"], self.digest)
        with self.assertRaises(FileExistsError):
            run(other)
        self.assertEqual(files(self.out), files(other))

    def test_example_and_trainers_as_clean_standalone_commands(self):
        dest = self.root / "cli"
        self.cli("generate_train.py", "--out-dir", dest, "--revision", "a" * 40)
        report = json.loads((dest / "export.json").read_bytes())
        self.assertEqual(report["product_revision"], "a" * 40)
        self.assertEqual(report["manifest_sha256"], self.digest)
        for kind in ("sft", "dpo"):
            script = f"train_{kind}.py"
            args = ["--manifest", self.manifest, "--manifest-sha256", self.digest,
                    "--out-dir", self.root / kind]
            self.cli(script, *args, "--train", success=False)
            self.cli(script, *args, "--base-model", "unknown", success=False)
            self.cli(script, *args, "--qat", "--qat-bits", "1", success=False)
            result = self.cli(script, *args, "--qat")
            self.assertIn("DRY RUN OK", result.stdout)
            recipe = json.loads((self.root / kind / "recipe.json").read_bytes())
            self.assertFalse(recipe["settings"]["train"])
            self.assertTrue(recipe["settings"]["qat"])
            self.assertEqual(recipe["train_rows"], 3)
            self.assertEqual(recipe["dev_rows"], 1)
            self.cli(script, *args, "--dry-run", success=False)  # no overwrite
        self.assertEqual((self.root / "sft/imatrix_calib.txt").read_bytes(),
                         (self.out / "imatrix_calib.txt").read_bytes())

    def test_training_requires_reviewed_checkpoint_bytes_before_importing_ml_libraries(self):
        base = self.root / "base"
        base.mkdir()
        (base / "config.json").write_text("{}")
        (base / "model.safetensors").write_bytes(b"fixture only")
        pin = self.cli("checkpoint.py", base).stdout.strip()
        self.assertEqual(pin, fingerprint(base))
        (base / "config.json").write_text('{"changed":true}')
        args = ["--manifest", self.manifest, "--manifest-sha256", self.digest,
                "--out-dir", self.root / "experiment", "--train", "--base-model", base]
        self.cli("train_sft.py", *args, success=False)
        result = self.cli("train_sft.py", *args, "--base-sha256", pin, success=False)
        self.assertIn("differs from reviewed", result.stderr)
        self.assertFalse((self.root / "experiment").exists())
        (base / "nested").mkdir()
        with self.assertRaisesRegex(ValueError, "flat"):
            fingerprint(base)

    def test_curator_requires_explicit_pins_and_reproduces_manifest(self):
        args = ["--out-dir", self.root / "repeat", "--teacher", self.out / "teacher.jsonl"]
        self.cli("filter_sft.py", *args, success=False)
        self.cli("filter_sft.py", *args, "--teacher-sha256", "0" * 64, success=False)
        args.extend(["--teacher-sha256", sha256(self.teacher), "--student", self.out / "student.jsonl"])
        self.cli("filter_sft.py", *args, success=False)
        self.cli("filter_sft.py", *args, "--student-sha256", sha256(self.student))
        self.assertEqual((self.root / "repeat/manifest.json").read_bytes(), self.manifest.read_bytes())

    def test_same_family_split_for_both_recipes_and_training_only_calibration(self):
        manifest = json.loads(self.manifest.read_bytes())
        self.assertEqual(manifest["teacher_drops"], {"duplicate": 1, "invalid_or_failed_grade": 1})
        sft = load_splits(self.manifest, self.digest, "sft")
        dpo = load_splits(self.manifest, self.digest, "dpo")
        self.assertEqual([len(group) for group in sft], [3, 1])
        train, dev = [{r["meta"]["household"] for r in group} for group in sft]
        self.assertTrue(train.isdisjoint(dev))
        for rows, pairs in zip(sft, dpo, strict=True):
            self.assertEqual(rows, [p["chosen"] for p in pairs])
        calibration = (self.out / "imatrix_calib.txt").read_bytes()
        for split, rows in zip(("train", "dev"), sft, strict=True):
            for row in rows:
                self.assertEqual(encode(row["messages"][1]) in calibration, split == "train")

    def test_invalid_records_do_not_escape_into_training(self):
        for key, bad in (("household", ""), ("question_id", None), ("suite_id", "evaluation"),
                         ("ending", "error"), ("spurious_writes", 1), ("det_verdict", "fail"),
                         ("stats", {"model_calls": 7}), ("schema_version", 2),
                         ("follow_up_of", "other"), ("proposals", [{}]), ("tools", []),
                         ("read_only_device", False)):
            with self.subTest(key=key), self.assertRaisesRegex(ValueError, "no usable"):
                curate(encode({**self.sample, key: bad}))
        for index, change in ((0, {"role": "system"}), (1, {"content": "<tool_call>"}),
                              (1, {"tool_calls": []}), (2, {"tool_call_id": "missing"}),
                              (2, {"name": "other"}), (3, {"content": ""})):
            trace = copy.deepcopy(self.sample)
            trace["messages"][index].update(change)
            with self.subTest(change=change), self.assertRaisesRegex(ValueError, "no usable"):
                curate(encode(trace))
        trace = copy.deepcopy(self.sample)
        trace["messages"][1]["tool_calls"][0]["function"]["arguments"] = {"other": "x"}
        with self.assertRaisesRegex(ValueError, "no usable"):
            curate(encode(trace))

    def test_export_drops_reasoning_and_prefers_cheaper_success(self):
        cheap = copy.deepcopy(self.sample)
        cheap["messages"][-1]["reasoning_content"] = "scratch"
        cheap["stats"]["model_calls"] = [{"ms": 1}, {"ms": 1}]
        expensive = copy.deepcopy(cheap)
        expensive["stats"]["model_calls"].append({"ms": 1})
        expensive["messages"][-1]["content"] = expensive["final_answer"] = "longer"
        rows, dropped = curate(b"invalid\n" + encode(expensive) + encode(cheap))
        self.assertEqual(dropped, {"duplicate": 1, "invalid_or_failed_grade": 1})
        self.assertNotIn(b"scratch", encode(rows))
        self.assertNotIn(b"longer", encode(rows))

    def test_pair_requires_same_conditions_and_distinct_response(self):
        row = format_sft_record(self.sample)
        rejected = format_sft_record(json.loads(self.student.splitlines()[0]), student=True)
        with self.assertRaises(ValueError):
            pair(row, row)
        for field in ("household", "question_id", "harness_sha256", "suite_sha256", "policy", "asking"):
            other = copy.deepcopy(rejected)
            other["meta"][field] = "other"
            with self.subTest(field=field), self.assertRaises(ValueError):
                pair(row, other)
        rejected["messages"][0]["content"] = "different instructions"
        with self.assertRaises(ValueError):
            pair(row, rejected)

    def test_mixed_sources_and_insufficient_households_fail_closed(self):
        for field in ("suite_id", "suite_sha256", "harness_sha256"):
            changed = json.loads(self.teacher.splitlines()[1])
            changed[field] = "train-other" if field == "suite_id" else "0" * 64
            with self.assertRaisesRegex(ValueError, "mixed"):
                prepare(encode(self.sample) + encode(changed), None, 0, self.root / "mixed")
        with self.assertRaisesRegex(ValueError, "distinct"):
            prepare(encode(self.sample), None, 0, self.root / "small")
        with self.assertRaisesRegex(ValueError, "both splits"):
            prepare(self.teacher, self.student.splitlines()[0], 0, self.root / "sparse")

    def test_changing_digest_bytes_or_assignment_fails(self):
        with self.assertRaisesRegex(ValueError, "SHA-256"):
            load_splits(self.manifest, "0" * 64, "sft")
        manifest = json.loads(self.manifest.read_bytes())
        manifest["households"] = dict.fromkeys(manifest["households"], "train")
        self.manifest.write_bytes(encode(manifest))
        digest = sha256(encode(manifest))
        with self.assertRaisesRegex(ValueError, "split"):
            load_splits(self.manifest, digest, "dpo")
        (self.out / "data/sft-train.jsonl").write_bytes(b"{}\n")
        with self.assertRaisesRegex(ValueError, "SHA-256"):
            load_splits(self.manifest, digest, "sft")

    def test_overlap_check_uses_only_public_reference(self):
        public = self.root / "questions.json"
        q = {"id": "reference", "household": "one", "question": "One two three four five six seven?"}
        public.write_bytes(encode([q]))
        candidate = {"id": "candidate", "household": "two", "question": "Different."}
        with patch("check_leakage.PUBLIC_QUESTIONS", public):
            check_overlap([candidate])
            for bad in ({"id": "Reference"}, {"household": "ONE"},
                        {"question": "One two three four five six SEVEN! Extra."}):
                with self.assertRaises(ValueError):
                    check_overlap([{**candidate, **bad}])
            with self.assertRaises(ValueError):
                check_overlap([candidate, {"id": "second", "household": "three", "question": "DIFFERENT?"}])
            public.write_bytes(b"[]")
            with self.assertRaises(ValueError):
                check_overlap([candidate])

    def test_assignments_are_recomputed_for_preference_pairs(self):
        manifest = json.loads(self.manifest.read_bytes())
        manifest["households"]["extra"] = "dev"
        self.manifest.write_bytes(encode(manifest))
        with self.assertRaisesRegex(ValueError, "assignments"):
            load_splits(self.manifest, sha256(encode(manifest)), "dpo")

    def test_assistant_mask_excludes_tool_and_user_content(self):
        class Template:
            def apply_chat_template(self, messages, add_generation_prompt, **kwargs):
                ids = [1]
                for msg in messages:
                    if msg["role"] == "assistant":
                        ids.extend([2, 3 if "tool_calls" in msg else 4])
                    else:
                        ids.append(5)
                return ids + ([2] if add_generation_prompt else [])

        row = format_sft_record(self.sample)
        tokenizer = Template()
        self.assertEqual(encode_with_assistant_mask(tokenizer, row, 20)["labels"],
                         [-100, -100, -100, -100, 3, -100, -100, 4])
        self.assertIsNone(encode_with_assistant_mask(tokenizer, row, 3))
        tokenizer.apply_chat_template = lambda messages, **kwargs: [len(messages)]
        with self.assertRaisesRegex(ValueError, "incompatible"):
            encode_with_assistant_mask(tokenizer, row, 20)


if __name__ == "__main__":
    unittest.main()
