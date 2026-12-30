"""Verify the decision offline. Fixtures here never stand in for a hosted or device result."""
import contextlib
import io
import json
import os
import runpy
import shutil
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path("scripts/lib").resolve()))
import release_evidence as gate


SOURCE = dict(version="1.0.0", revision="a" * 40, tree="b" * 40)
RUN = dict(id="13", attempt="2")


class Strict(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name).resolve()

    def test_cannot_waive_inputs(self):
        for args in [[], ["--skip-signing-check"], ["--skip-tests"], ["--allow-branch"], ["--allow-dirty"]]:
            with self.subTest(args=args):
                options = ["--strict", *args]
                if args:
                    options.extend(["--evidence", str(self.root / "index.json")])
                result = subprocess.run(["scripts/release-preflight.sh", *options],
                                        env={"PATH": os.environ["PATH"], "HOME": str(self.root)},
                                        text=True, capture_output=True, timeout=5)
                self.assertEqual(result.returncode, 64)
                self.assertIn("forbids advisory overrides", result.stderr)

    def test_exact_source_and_version(self):
        (self.root / "VERSION").write_text("1.0.0\n")
        notes = self.root / "CHANGELOG.md"
        notes.write_text("## [1.0.0] - 2026-01-01\n\n### Fixed\n- Backup\n")
        facts = {"branch": "main", "status": "", "ls-files": "H VERSION\0", "tag": "",
                 "HEAD": SOURCE["revision"], "HEAD^{tree}": SOURCE["tree"]}

        def git(cmd, *args):
            return facts[args[0] if cmd == "rev-parse" else cmd]

        with patch.object(gate, "ROOT", self.root), patch.object(gate, "git", git), patch.dict(os.environ, clear=True):
            self.assertEqual(gate.source(), SOURCE)
            for field, value in [("branch", "other"), ("status", "?? extra"), ("ls-files", "S VERSION\0"),
                                 ("ls-files", "h VERSION\0"), ("tag", "v1.0.0")]:
                with self.subTest(field=field), patch.dict(facts, {field: value}), self.assertRaises(ValueError):
                    gate.source()
            for flag in ("CODE_SIGNING_ALLOWED", "IOS_SHARE_PROFILE", "MACOS_PROVISION_PROFILE",
                         "MACOS_ALLOW_NO_ICLOUD", "IOS_ALLOW_MISSING_CAPABILITIES", "HF_VERSION_NAME"):
                with self.subTest(flag=flag), patch.dict(os.environ, {flag: "1"}), self.assertRaises(ValueError):
                    gate.source()
            for body in ("## [1.0.01]\n- Original\n", "## [1.0.0]\n\n## [0.1.0]\n- Older\n"):
                notes.write_text(body)
                with self.assertRaisesRegex(ValueError, "changelog"):
                    gate.source()

    def write(self, name, data):
        path = self.root / name
        path.parent.mkdir(exist_ok=True, parents=True)
        path.write_text(json.dumps(data))
        return dict(path=name, sha256=gate.digest(path))

    def test_integrity(self):
        ref = self.write("test.json", {"v": 1})
        self.assertEqual(gate.artifact(self.root, ref), self.root / "test.json")
        (self.root / "alias").symlink_to("test.json")
        for name in ("alias", "../test.json", "/test.json"):
            with self.assertRaises(ValueError):
                gate.artifact(self.root, dict(ref, path=name))
        (self.root / "test.json").write_text('{"v":1, "v":2}')
        with self.assertRaisesRegex(ValueError, "Duplicate"):
            gate.read(self.root / "test.json")
        with self.assertRaisesRegex(ValueError, "digest"):
            gate.artifact(self.root, ref)

    def test_complete_index_and_removed_device_result(self):
        packages = {name: self.write(name + ".fixture", name) for name in gate.packages.PACKAGES}
        identity = dict(SOURCE, run=RUN, browser="c" * 64,
                        packages={key: ref["sha256"] for key, ref in packages.items()})
        records = {}
        for name, (kind, tests) in gate.SUITES.items():
            records[name] = dict(candidate=identity, suite=name, kind=kind, operator="fixture",
                                 results=dict.fromkeys(tests, "passed"), environment="fixture",
                                 log=self.write(f"{name}.log", name))

        self.write("hosted/fixture.json", "download")
        files = gate.hosted_files(self.root / "hosted")

        def index():
            suites = {k: self.write(k + ".json", v) for k, v in records.items()}
            ref = self.write("index.json", dict(source=SOURCE, run=RUN, hosted=files, packages=packages, suites=suites))
            self.write("review.json", dict(decision="approved", reviewer="fixture", sha256=ref["sha256"]))
            gate.verify(self.root / "index.json", SOURCE)

        with patch.object(gate, "hosted", return_value=identity["browser"]), patch.object(gate.packages, "verify"):
            index()
            self.write("review.json", dict(decision="approved", reviewer="fixture", sha256="0" * 64))
            with self.assertRaisesRegex(ValueError, "approval"):
                gate.verify(self.root / "index.json", SOURCE)
            self.write("hosted/fixture.json", "changed")
            with self.assertRaisesRegex(ValueError, "Changed hosted files"):
                index()
            self.write("hosted/fixture.json", "download")
            iphone = records["iphone"]
            for change in [dict(kind="simulator"), dict(candidate=dict(identity, tree="d" * 40)),
                           dict(candidate=dict(identity, packages={})), dict(operator="")]:
                with patch.dict(iphone, change), self.assertRaises(ValueError):
                    index()
            with patch.dict(iphone["results"], {"file-handoff": "skipped"}), self.assertRaisesRegex(ValueError, "Incomplete"):
                index()
            del iphone["results"]["lock-keys"]
            with self.assertRaisesRegex(ValueError, "iphone results"):
                index()

    @patch.object(gate.packages, "browser")
    def test_required_hosted_files_are_from_one_attempt(self, browser):
        from test_browser_receipts import fixture

        context = dict(RUN, tree=SOURCE["tree"])
        common = dict(run=context, revision=SOURCE["revision"])
        jobs = {key: dict(result="success") for key in (*gate.ci.JOBS, "fast-gate", "submissions")}
        jobs["changes"] = dict(result="success", outputs=gate.ci.outputs(gate.ci.ALL))
        self.enterContext(patch.object(gate.continuity, "first_release"))
        self.enterContext(patch.object(gate.continuity, "source", return_value=dict(SOURCE, formats=dict(schema=5))))
        initial_file = "first-release-2/first.json"
        reader = dict(SOURCE, formats=dict(schema=5), cli="1" * 64, mailbox="2" * 64)
        snapshot = dict(snapshot="snapshot", schema=5)
        initial = dict(version=1, kind="first-release-cli", candidate=reader, predecessor=None,
                       run=context, plan=gate.digest(gate.continuity.PLAN), node="3" * 64,
                       passed=gate.continuity.FIRST_CHECKS,
                       schema_one=dict(direct=dict(snapshot, held=1, unsent=11)),
                       fixtures={"empty": dict(direct=dict(snapshot, members_after_setup_retry=1)),
                                 "interrupted": dict(direct=dict(snapshot, pending=1)),
                                 "lived-in": dict(direct=snapshot)})
        self.write(initial_file, initial)
        status = "verified-jobs-2/verified-jobs.json"
        self.write(status, dict(common, jobs=jobs))
        for test, (first, total, devices) in gate.histories.HISTORIES.items():
            parts = []
            for start in (first, first + total // 2):
                seeds = list(range(start, start + total // 2))
                parts.append(dict(passed=seeds, failed=[], elapsed_ms=1))
            self.write("histories-2/" + test.replace("::", "-") + ".json",
                       dict(test=test, revision=common["revision"], run=RUN["id"], attempt=RUN["attempt"],
                            devices=devices, steps=150, parts=parts))

        suites = fixture()
        for name, data in suites.items():
            self.write(f"receipts/receipt-2-browser-{name}/{name}.json", dict(common, **data))
        self.write("tested-web-2/client.json", dict(common, **suites["plan"]))
        for tablet in (True, False):
            profile = "android-tablet" if tablet else "android-phone"
            self.write(f"receipts/receipt-2-{profile}/{profile}.json", dict(
                common, profile=profile, builds={key: "a" * 64 for key in gate.receipts.APKS},
                complete=True, abi="x86_64", sdk=36, density=320, destination="hf_" + profile,
                size="2560x1600" if tablet else "1080x2400",
                tests=[[case, "Passed"] for case in sorted(gate.receipts.android_tests.expected())]))
        cases = {f"Fixture/test{i}()" for i in range(650)}
        for profile in ("mac", "phone", "tablet"):
            cases.update(gate.receipts.apple_tests.required(profile))
        for profile in ("mac", "phone", "tablet"):
            mac = profile == "mac"
            target = "HomefellowMacTests/" if mac else "HomefellowTests/"
            inventory = [("HomefellowUITests/" if not mac and "UITests/" in name else target) + name
                         for name in sorted(cases)]
            group = "macos" if mac else f"ios-{profile}"
            self.write(f"receipts/receipt-2-{group}/{profile}.json", dict(
                common, profile=profile, builds={"Homefellow": "1" * 64}, focused=False, exit=0,
                destination="platform=macOS,arch=arm64" if mac else f"platform=iOS Simulator,id={profile}",
                system="macOS fixture" if mac else "iOS fixture", reduced_motion=False,
                model={"mac": "arm64", "phone": "iPhone fixture", "tablet": "iPad fixture"}[profile],
                inventory=inventory, tests=[[case, "Passed"] for case in sorted(cases)]))

        def verify():
            # Keep synthetic seed counts out of real run logs.
            with contextlib.redirect_stdout(io.StringIO()):
                return gate.hosted(self.root, SOURCE, RUN)

        self.assertEqual(verify(), suites["plan"]["app"])
        browser.assert_called_once()
        for change in (dict(kind="development-cli"), dict(predecessor="previous"), dict(passed=[]),
                       dict(plan="a" * 64), dict(run=dict(context, attempt="3")),
                       dict(candidate=dict(reader, tree="a" * 40)), dict(fixtures={})):
            self.write(initial_file, dict(initial, **change))
            with self.assertRaisesRegex(ValueError, "first-release"):
                verify()
        (self.root / initial_file).unlink()
        with self.assertRaises(FileNotFoundError):
            verify()
        self.write(initial_file, initial)

        # The manual job must preserve the same files that strict qualification reads.
        collect = runpy.run_path("scripts/keep-ci-evidence.py")["collect"]
        with tempfile.TemporaryDirectory() as scratch:
            base = Path(scratch)
            (self.root / "staging").mkdir()
            temp = base / "temp"
            temp.mkdir()
            (temp / "verified-jobs.json").write_bytes((self.root / status).read_bytes())
            shutil.copytree(self.root / "first-release-2", temp / "first-release")
            shutil.copytree(self.root / "histories-2", temp / "histories")
            args = (base, SOURCE, RUN, self.root, temp, self.root / "tested-web-2")
            with contextlib.redirect_stdout(io.StringIO()):
                saved = collect(*args)
            self.assertEqual(saved, base / "13/2")
            self.assertEqual(json.loads((saved / "inputs.json").read_text())["hosted"],
                             gate.hosted_files(saved / "hosted"))
            with self.assertRaises(FileExistsError):
                collect(*args)
            with self.assertRaisesRegex(ValueError, "Different CI run"):
                collect(base, SOURCE, dict(RUN, id="14"), *args[3:])
            self.assertFalse((base / "14/2").exists())

        self.write(status, dict(common, jobs=jobs, run=dict(context, attempt="1")))
        with self.assertRaisesRegex(ValueError, "Different CI run"):
            verify()
        jobs["macos"]["result"] = "cancelled"
        self.write(status, dict(common, jobs=jobs))
        with self.assertRaisesRegex(ValueError, "cancelled"):
            verify()
        jobs["macos"]["result"] = "success"
        self.write(status, dict(common, jobs=jobs))
        phone = self.root / "receipts/receipt-2-ios-phone/phone.json"
        tablet = self.root / "receipts/receipt-2-ios-tablet/tablet.json"
        original = tablet.read_bytes()
        tablet.write_bytes(phone.read_bytes())
        with self.assertRaisesRegex(ValueError, "Wrong profile"):
            verify()
        tablet.write_bytes(original)
        tablet.rename(phone.with_name("tablet.json"))
        with self.assertRaisesRegex(ValueError, "receipt files"):
            verify()
        phone.with_name("tablet.json").unlink()
        with self.assertRaisesRegex(ValueError, "receipt files"):
            verify()
