"""A partial private run cannot replace hosted platform jobs."""
from copy import deepcopy
import hashlib
import json
from pathlib import Path
import tempfile
import unittest

import histories
import private_results as results


class LinuxReceipts(unittest.TestCase):
    revision = "a" * 40
    context = dict(id="17", attempt="1", tree="b" * 40)

    def test_android_requires_both_abis_fresh_tests_lint_and_verified_unsigned_apk(self):
        record = dict(revision=self.revision, run=self.context, abi={"arm64-v8a": "a" * 64, "armeabi-v7a": "b" * 64},
                      gradle=dict(testDebugUnitTest=dict(passed=5, skipped=0, failed=0, inventory="c" * 64),
                                  lintDebug=dict(errors=0, sha256="d" * 64),
                                  assembleRelease=dict(unsigned=True, verified=True, sha256="e" * 64)))
        results.arm(record, self.revision, self.context)
        for group, field, replacement in (("testDebugUnitTest", "passed", 0), ("testDebugUnitTest", "skipped", 1),
                                          ("lintDebug", "errors", 1), ("assembleRelease", "unsigned", False),
                                          ("assembleRelease", "verified", False), ("assembleRelease", "sha256", "")):
            changed = deepcopy(record)
            changed["gradle"][group][field] = replacement
            with self.assertRaises(ValueError, msg=field):
                results.arm(changed, self.revision, self.context)
        for change in (dict(abi={"arm64-v8a": "a" * 64}), dict(run=dict(self.context, tree="f" * 40))):
            with self.assertRaises(ValueError):
                results.arm(record | change, self.revision, self.context)

    def test_rust_requires_all_commands_original_logs_and_seed_receipts(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        folder = Path(temp.name)
        root = folder / "histories"
        root.mkdir()
        evidence = {}
        for test, (first, count, devices) in histories.HISTORIES.items():
            size = count // (4 if "misbehaving" in test else 2)
            parts = [dict(passed=list(range(start, start + size)), failed=[], elapsed_ms=1)
                     for start in range(first, first + count, size)]
            doc = dict(test=test, devices=devices, parts=parts, steps=150, revision=self.revision,
                       run=self.context["id"], attempt=self.context["attempt"])
            path = root / (test.replace("::", "-") + ".json")
            path.write_text(json.dumps(doc))
            evidence[path.name] = doc
        checks = {}
        for step in results.RUST_STEPS:
            content = step.encode()
            (folder / f"rust-{step}.log").write_bytes(content)
            checks[step] = dict(exit=0, passed=3 if step == "ordinary" else 1,
                                sha256=hashlib.sha256(content).hexdigest())
        record = dict(revision=self.revision, run=self.context, checks=checks, seeds=620, histories=evidence)
        results.rust(folder, record, self.revision, self.context)
        for change in (dict(run=dict(self.context, attempt="2")), dict(histories={}), dict(seeds=619),
                       dict(checks={k: v for k, v in checks.items() if k != "clippy-agent"})):
            with self.assertRaises(ValueError):
                results.rust(folder, record | change, self.revision, self.context)
        for step, change in (("wake-tests", dict(passed=0)), ("ordinary", dict(passed=2)),
                             ("operator", dict(exit=1)), ("workspace", dict(sha256="f" * 64))):
            changed = deepcopy(record)
            changed["checks"][step].update(change)
            with self.assertRaises(ValueError, msg=step):
                results.rust(folder, changed, self.revision, self.context)
        doc["parts"][0]["passed"].pop()
        path.write_text(json.dumps(doc))
        with self.assertRaises(ValueError):
            results.rust(folder, record, self.revision, self.context)
