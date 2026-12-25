"""Exercise the final browser decision without treating a listing as a test run."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path("tools/harness").resolve()))
import browser_receipts as browser


def change_status(record, status):
    record["tests"][0][1] = status


def fixture():
    build = dict(node="v24", wasm="a" * 64, app="b" * 64, source="c" * 64)
    smoke = sorted(browser.named())
    optional = {f"{engine} | ask-speed | {title}" for engine in browser.ENGINES for title in browser.OPTIONAL}
    other = {f"{engine} | example | {i}" for engine in browser.ENGINES for i in range(browser.MINIMUM)}
    all_cases = sorted(set(smoke) | optional | other)
    result = {
        "plan": dict(build, suite="plan", inventory=all_cases),
        "smoke": dict(build, suite="smoke", duration=1, shard=None, tests=[[k, "passed"] for k in smoke]),
    }
    for i, name in enumerate(browser.SHARDS):
        part = all_cases[i::len(browser.SHARDS)]
        result[name] = dict(build, suite=name, duration=1,
                            shard=dict(current=i + 1, total=len(browser.SHARDS)),
                            tests=[[k, "skipped" if k in optional else "passed"] for k in part])
    return result


class Outcomes(unittest.TestCase):
    def test_exact_engines_selection_build_and_shard_union(self):
        valid = fixture()
        browser.verify(valid, True)
        pr = {k: valid[k] for k in ("plan", "smoke")}
        browser.verify(pr, False)
        with self.assertRaisesRegex(ValueError, "suites"):
            browser.verify(pr, True)
        for name in browser.suites(True):
            with self.subTest(name=name), self.assertRaisesRegex(ValueError, "suites"):
                browser.verify({k: v for k, v in valid.items() if k != name}, True)

    def test_wrong_identity_duplicate_and_skipped(self):
        valid = fixture()
        for bad in (
            lambda r: r["smoke"]["tests"].pop(),
            lambda r: change_status(r["smoke"], "skipped"),
            lambda r: r["plan"]["inventory"].pop(),
            lambda r: r["plan"]["inventory"].clear(),
            lambda r: r["plan"]["inventory"].append(r["plan"]["inventory"][0]),
            lambda r: r["1"]["tests"].append(r["1"]["tests"][0]),
            lambda r: r["1"]["tests"].append(r["2"]["tests"][0]),
            lambda r: r["2"]["tests"].clear(),
            lambda r: r["2"].update(duration=0),
            lambda r: r["3"]["tests"].pop(),
            lambda r: change_status(r["3"], "failed"),
            lambda r: r["4"].update(suite="3"),
            lambda r: r["4"].update(shard=r["5"]["shard"]),
            lambda r: r["5"].update(source="d" * 64),
            lambda r: r["5"].update(node="other"),
            lambda r: r["6"].update(wasm="d" * 64),
            lambda r: r["6"].update(app="d" * 64),
        ):
            trial = deepcopy(valid)
            bad(trial)
            with self.subTest(line=bad.__code__.co_firstlineno), self.assertRaises(ValueError):
                browser.verify(trial, True)
