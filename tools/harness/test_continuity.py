#!/usr/bin/env python3
"""Offline controls for the historical household driver, including shallow PR checkouts."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import continuity as runner
import households as homes


class Admission(unittest.TestCase):
    def test_initial_needs_explicit_plan_and_no_predecessor(self):
        version = (runner.ROOT / "VERSION").read_text().strip()
        with tempfile.TemporaryDirectory() as tmp, patch.dict("os.environ", clear=True), \
                patch.object(runner, "git") as git:
            git.side_effect = ["false", ""]
            runner.first_release(version)
            for answers in (["true"], ["false", "v1.0.0"]):
                git.side_effect = answers
                with self.assertRaisesRegex(ValueError, "complete history"):
                    runner.first_release(version)
            with self.assertRaisesRegex(ValueError, "reviewed version"):
                runner.first_release("9.9.9")
            with self.assertRaisesRegex(ValueError, "HF_DEVELOPMENT_PLAN"):
                runner.baseline()
            for key in ("HF_PREVIOUS_CLI", "HF_PREVIOUS_SHA256", "HF_DEVELOPMENT_PLAN"):
                with patch.dict("os.environ", {key: ""}), self.assertRaisesRegex(ValueError, "predecessor"):
                    runner.first_release(version)
            file = Path(tmp) / "plan"
            plan = json.loads(runner.PLAN.read_text())
            with patch.object(runner, "PLAN", file):
                for change in (dict(development=None), dict(schema_one=""), dict(backup_one=""), dict(version=1)):
                    file.write_text(json.dumps(dict(plan, **change)))
                    with self.assertRaisesRegex(ValueError, "Unexpected"):
                        runner.first_release(version)
                file.write_text('{"version":1,"version":2}')
                with self.assertRaisesRegex(ValueError, "Duplicate"):
                    runner.first_release(version)

    def test_development_pin_must_match_tree_and_behavior(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(runner, "ancestor"), \
                patch.object(runner, "git", return_value="b" * 40):
            path = Path(tmp) / "plan"
            plan = json.loads(runner.PLAN.read_text())
            del plan["first_release"]
            pin = dict(revision="a" * 40, tree="b" * 40, behavior="before-reference-fixes")
            with patch.dict("os.environ", HF_DEVELOPMENT_PLAN=str(path)):
                for change in ({}, dict(tree="0" * 40), dict(behavior="other")):
                    path.write_text(json.dumps(dict(plan, version=1, development=dict(pin, **change))))
                    if not change:
                        self.assertEqual(runner.baseline(), pin)
                    else:
                        with self.assertRaisesRegex(ValueError, "Wrong development"):
                            runner.baseline()

    def test_empty_rust_selection_is_a_failure(self):
        with patch("subprocess.check_output", return_value="test result: ok. 0 passed"), patch("builtins.print"):
            with self.assertRaisesRegex(ValueError, "Missing frozen"):
                runner.format_tests()

    def test_stale_build_with_same_schema_but_different_rules_fails(self):
        with patch.object(runner, "Phone") as phone:
            phone.return_value.return_value = {"rules_version": 1001}
            db = phone.return_value.database.return_value.__enter__.return_value
            db.execute.return_value.fetchone.return_value = (5,)
            runner.verify_formats("candidate", dict(schema=5, rules=1001))
            for schema, rules in [(5, 1), (4, 1001)]:
                with self.subTest(schema=schema, rules=rules), self.assertRaisesRegex(ValueError, "differ"):
                    runner.verify_formats("candidate", dict(schema=schema, rules=rules))

    def test_previous_is_required_and_checked_against_the_plan(self):
        pin = {"revision": "1" * 40}
        with tempfile.TemporaryDirectory() as tmp, patch.object(runner, "baseline", return_value=pin):
            work = Path(tmp)
            with self.assertRaises(FileNotFoundError):
                runner.previous(work)
            binary = work / "target/debug/homefellow-cli"
            binary.parent.mkdir(parents=True)
            binary.write_bytes(b"development writer")
            for rev, digest in [("0" * 40, runner.digest(binary)), (pin["revision"], "0" * 64)]:
                (work / "previous").write_text(rev + "\n" + digest + "\n")
                with self.assertRaisesRegex(ValueError, "revision and SHA-256"):
                    runner.previous(work)

    def test_no_abbreviations_self_or_other_history(self):
        head = "a" * 40
        for revision in ("", "HEAD", head[:10], head):
            with self.assertRaisesRegex(ValueError, "earlier"):
                runner.ancestor(revision, head)
        other = "b" * 40
        with patch.object(runner, "git", return_value=other), patch("subprocess.run") as run:
            run.return_value.returncode = 1
            with self.assertRaisesRegex(ValueError, "earlier"):
                runner.ancestor(other, head)
            self.assertEqual(run.call_args.args[0][-3:], ["--is-ancestor", other, head])

    def test_two_names_for_one_binary_cannot_prove_an_upgrade(self):
        writer = dict(source=dict(revision="a" * 40), cli="d" * 64)
        with patch.object(runner, "read_record", return_value={"writer": writer}), \
                patch.object(runner, "ancestor"), self.assertRaisesRegex(ValueError, "Identical"):
            runner.checked_records(None, [("record", "previous")], dict(cli=writer["cli"], revision="b" * 40))

    def test_select_previous_oldest_and_both_sides_of_changes(self):
        def writer(schema=5, behavior="first"):
            return dict(source=dict(formats=dict(schema=schema)), behavior=behavior)
        with self.assertRaises(ValueError):
            runner.select([])
        self.assertEqual(runner.select([writer()]), [0])
        writers = [writer()] * 3 + [writer(6)] * 3 + [writer(6, "next")] * 3
        self.assertEqual(runner.select(writers), [0, 2, 3, 5, 6, 8])


class Archive(unittest.TestCase):
    def test_each_path_gets_a_fresh_copy_and_reopens_the_final_reader(self):
        paths = []

        def populate(folder):
            self.assertFalse(list(folder.iterdir()))
            paths.append([])

        def check(folder, binary, schema):
            paths[-1].append(binary)
            return dict(schema=schema)

        with patch.object(homes, "Phone") as phone:
            phone.return_value.return_value = {"hash": "same"}
            homes.compare(populate, check, [("middle", 4), ("previous", 5), ("candidate", 5)])
        self.assertEqual(paths, [["candidate", "candidate"], ["middle", "previous", "candidate", "candidate"]])

    def test_deduplication_corruption_and_disposable_restore(self):
        with tempfile.TemporaryDirectory() as tmp:
            store = Path(tmp)
            key = homes.put(store, b"store bytes")
            self.assertEqual(homes.put(store, b"store bytes"), key)
            self.assertEqual(len(list(store.iterdir())), 1)
            dest = store / "reader"
            dest.mkdir()
            record = {"files": {db: key for db in homes.DATABASES}, "identity": key}
            homes.restore(store, "empty", record, dest)
            (dest / "commands.sqlite").write_bytes(b"changed")
            self.assertEqual(homes.get(store, key), b"store bytes")
            (store / key).chmod(0o600)
            (store / key).write_bytes(b"wrong")
            with self.assertRaisesRegex(ValueError, "Changed object"):
                homes.put(store, b"store bytes")
            self.assertEqual((store / key).read_bytes(), b"wrong")

    def test_missing_sidecar_or_key_material_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            store = Path(tmp)
            key = homes.put(store, b"test")
            record = {"files": {db: key for db in homes.DATABASES}}
            with self.assertRaisesRegex(ValueError, "write-ahead log"):
                homes.restore(store, "interrupted", record, store)
            record["files"]["keys/identity"] = key
            with self.assertRaisesRegex(ValueError, "filename"):
                homes.restore(store, "empty", record, store)
            with self.assertRaisesRegex(ValueError, "SHA-256"):
                homes.get(store, "../wrong")

    def test_incomplete_images_cannot_pass_audit_even_for_an_unselected_patch(self):
        for missing in homes.DATABASES:
            case = dict(files={db: "a" * 64 for db in homes.DATABASES - {missing}}, identity="a" * 64)
            with self.assertRaisesRegex(ValueError, "database pair"):
                homes.validate("empty", case)
        case = dict(files={db: "a" * 64 for db in homes.DATABASES}, identity="a" * 64)
        with self.assertRaisesRegex(ValueError, "attachment"):
            homes.validate("lived-in", case)

    def test_wrong_format_claim_or_missing_fixture_fails(self):
        with tempfile.TemporaryDirectory() as tmp:
            store = Path(tmp)
            source = dict(revision="a" * 40, formats=dict(schema=5))
            writer = dict(source=source, cli=runner.digest(runner.PLAN), behavior="first", toolchain="test")
            key = homes.put(store, json.dumps(dict(version=1, kind="test-cli", writer=writer, cases={})).encode())
            with patch.object(runner, "source", return_value=source), self.assertRaisesRegex(ValueError, "Incomplete"):
                runner.read_record(store, key, runner.PLAN)
            source["formats"]["schema"] = 6
            with patch.object(runner, "source", return_value=source), self.assertRaisesRegex(ValueError, "Invalid"):
                runner.read_record(store, key, runner.PLAN)


if __name__ == "__main__":
    unittest.main()
