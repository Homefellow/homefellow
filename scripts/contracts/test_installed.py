"""Exercise missing or skipped required results without installing any app."""
from contextlib import contextmanager, nullcontext
from pathlib import Path
import plistlib
import re
import json
import tempfile
from unittest.mock import patch
import sys
import unittest

sys.path.insert(0, str(Path("tools/harness").resolve()))
import android_tests
import apple_tests
import receipts
from fixtures import LoopbackHTTPServer, ci_run


class Installed(unittest.TestCase):
    def test_loopback_fixtures_bind_independent_ports_without_reverse_dns(self):
        with patch("socket.getfqdn", side_effect=AssertionError("unexpected reverse lookup")):
            with LoopbackHTTPServer(None) as first, LoopbackHTTPServer(None) as second:
                for server in (first, second):
                    self.assertEqual(server.socket.getsockname(), ("127.0.0.1", server.server_port))
                self.assertNotEqual(first.server_port, second.server_port)

    def test_prebuilt_simulator_gets_only_the_workers_fixture_settings(self):
        with tempfile.TemporaryDirectory() as temp:
            products = Path(temp) / "shared"
            products.mkdir()
            path = products / "Homefellow.xctestrun"
            targets = [{"TestBundlePath": "__TESTROOT__/" + name, "EnvironmentVariables": {"OTHER": "1"},
                        "PreferredScreenCaptureFormat": "screenRecording", "SystemAttachmentLifetime": "deleteOnSuccess",
                        "UserAttachmentLifetime": "keepAlways"}
                       for name in ("Unit.xctest", "UI.xctest")]
            plan = {"TestConfigurations": [{"TestTargets": targets}]}
            path.write_bytes(plistlib.dumps(plan))
            env = {"TEST_RUNNER_HF_TEST_ASK_PORT": "12345", "HOME": "/unused"}
            result = apple_tests.simulator_plan(products, env)
            actual = plistlib.loads(result.read_bytes())["TestConfigurations"][0]["TestTargets"]
            for target, original in zip(actual, targets, strict=True):
                self.assertEqual(target, {**original, "EnvironmentVariables": {"OTHER": "1", "HF_TEST_ASK_PORT": "12345"}})
            result = apple_tests.simulator_plan(products, env, record_video=False)
            disposable = plistlib.loads(result.read_bytes())["TestConfigurations"][0]["TestTargets"]
            for target, original in zip(disposable, actual, strict=True):
                self.assertEqual(target, {**original, "PreferredScreenCaptureFormat": "screenshots",
                                          "SystemAttachmentLifetime": "keepNever"})
            targets.pop()
            path.write_bytes(plistlib.dumps(plan))
            with self.assertRaises(ValueError):
                apple_tests.simulator_plan(products, env)

    def test_mobile_mailboxes_must_be_ready_before_boot(self):
        @contextmanager
        def fixture(binary, directory):
            if directory.name == "ui":
                raise TimeoutError("UI mailbox unavailable")
            active.append(directory.name)
            try:
                yield "http://127.0.0.1:12345"
            finally:
                active.remove(directory.name)

        for profile in ("phone", "tablet"):
            active = []
            argv = ["apple_tests.py", profile, "--revision", "abc", "--output", "unused.json"]
            with (
                self.subTest(profile=profile),
                patch.object(sys, "argv", argv),
                patch.dict(apple_tests.os.environ, HF_TEST_ASK_PORT="12345"),
                patch.object(apple_tests, "ci_run"),
                patch.object(apple_tests.subprocess, "run"),
                patch.object(apple_tests, "mailbox", fixture),
                patch.object(apple_tests, "held_mailbox", fixture),
                patch.object(apple_tests, "simulator", return_value=nullcontext(("stub", "", ""))) as boot,
            ):
                with self.assertRaisesRegex(TimeoutError, "UI mailbox unavailable"):
                    apple_tests.main()
                self.assertEqual(active, [])
                boot.assert_not_called()

    def test_apple_pair_fixtures_fit_the_local_start_limit(self):
        source = Path("apps/ios/Tests/DevicePairTests.swift").read_text()
        calls = re.findall(r"await makePair\((.*?)\)", source, re.S)
        # The draft test also starts a home both with and without children.
        self.assertIn("for children in [false, true]", source)
        self.assertEqual(source.count("mailboxAddress(forSetup: true)"), 1)
        counts = {"primary": 0, "setup": 2, "held": 0}
        for call in calls:
            group = "held" if "heldMailbox:" in call else "setup" if "setupMailbox: true" in call else "primary"
            counts[group] += 1
        for group, count in counts.items():
            self.assertGreater(count, 0)
            self.assertLessEqual(count, 10, f"Split {group} fixtures across disposable mailboxes")

    def test_missing_mailbox_or_setup(self):
        results = []
        for suite in ["DevicePairTests", "MaintenanceContractTests", "BackupDeliveryTests",
                      "NativeWireTests", "BoardMotionTests"]:
            source = Path(f"apps/ios/Tests/{suite}.swift").read_text()
            results.extend((f"{suite}/{method}()", "Passed") for method in re.findall(r"func (test\w+)\(", source))
        common = list(results)
        mac = common + [(apple_tests.MAC_VISIT, "Passed")]
        with self.assertRaisesRegex(ValueError, "MacHomeTests"):
            apple_tests.validate("mac", mac, True)
        mac.extend((name, "Passed") for name in apple_tests.MAC_CARE)
        apple_tests.validate("mac", mac, True)
        with self.assertRaisesRegex(ValueError, "BoardMotionTests"):
            apple_tests.validate("mac", [r for r in mac if not r[0].startswith("BoardMotionTests/")], True)
        with self.assertRaises(ValueError):
            apple_tests.validate("mac", common, True)
        with self.assertRaises(ValueError):
            apple_tests.validate("phone", common, True)
        source = Path("apps/ios/Screens/Ask/AskSessionTests.swift").read_text()
        results.extend((f"AskSessionTests/{method}()", "Passed") for method in re.findall(r"func (test\w+)\(", source))
        with self.assertRaises(ValueError):
            apple_tests.validate("phone", results, True)
        results.append((apple_tests.VISIT, "Passed"))
        results.extend((name, "Passed") for name in apple_tests.MOBILE_CARE)
        with self.assertRaisesRegex(ValueError, "testFridge"):
            apple_tests.validate("phone", results, True)
        results.append((apple_tests.APPLIANCE, "Passed"))
        with self.assertRaisesRegex(ValueError, "testUnknownFilterSize"):
            apple_tests.validate("phone", results + [(apple_tests.CAR, "Passed")], True)
        results.append((apple_tests.FILTER, "Passed"))
        with self.assertRaisesRegex(ValueError, "testTypingOnTodayKeepsTheGroceryField"):
            apple_tests.validate("phone", results + [(apple_tests.CAR, "Passed")], True)
        results.append((apple_tests.TYPING, "Passed"))
        with self.assertRaisesRegex(ValueError, "testVehicleLookup"):
            apple_tests.validate("phone", results, True)
        results.append((apple_tests.VEHICLE, "Passed"))
        with self.assertRaisesRegex(ValueError, "testCarByRecognition"):
            apple_tests.validate("phone", results, True)
        phone = results + [(apple_tests.CAR, "Passed")]
        with self.assertRaisesRegex(ValueError, "testTabBarRemainsLive"):
            apple_tests.validate("phone", phone, True)
        phone.append((apple_tests.TAB_UNDO, "Passed"))
        apple_tests.validate("phone", phone, True)
        with self.assertRaises(ValueError):
            apple_tests.validate("phone", [(key, "Skipped") for key, _ in phone], True)
        tablet = results + [(apple_tests.TABLET, "Passed")]
        with self.assertRaisesRegex(ValueError, "testFamilyScreenPicker"):
            apple_tests.validate("tablet", tablet, True)
        apple_tests.validate("tablet", tablet + [(apple_tests.WALL_APPS, "Passed")], True)
        with self.assertRaises(ValueError):
            apple_tests.validate("mac", mac[1:], True)

    def test_installed_means_instrumentation(self):
        results = [(name, "Passed") for name in sorted(android_tests.expected())]
        android_tests.validate(results)
        for bad in ([], results[1:], results + results, [(name, "code -3") for name, _ in results]):
            with self.assertRaises(ValueError):
                android_tests.validate(bad)


class Evidence(unittest.TestCase):
    revision = "a" * 40
    attempt = {"id": "10", "attempt": "2", "tree": "b" * 40}

    def android(self, tablet):
        name = "tablet" if tablet else "phone"
        return dict(revision=self.revision, profile="android-" + name, run=self.attempt,
                    builds={path: "1" * 64 for path in receipts.APKS},
                    destination="hf_" + name, complete=True, sdk=36, abi="x86_64",
                    size="2560x1600" if tablet else "1080x2400", density=320 if tablet else 420,
                    tests=[[case, "Passed"] for case in sorted(android_tests.expected())])

    def test_wrong_run_missing_result_or_extra_file(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            def require():
                receipts.verify(root, {"android"}, self.revision, self.attempt)

            receipts.verify(root, set(), self.revision, self.attempt)
            with self.assertRaisesRegex(ValueError, "files"):
                require()
            phone, tablet = self.android(False), self.android(True)
            phone_dir = root / "receipt-2-android-phone"
            phone_dir.mkdir()
            (phone_dir / "android-phone.json").write_text(json.dumps(phone))
            with self.assertRaisesRegex(ValueError, "files"):
                require()
            folder = root / "receipt-2-android-tablet"
            folder.mkdir()
            path = folder / "android-tablet.json"
            for partial in ({"run": {**self.attempt, key: "3"}} for key in self.attempt):
                path.write_text(json.dumps({**tablet, **partial}))
                with self.assertRaisesRegex(ValueError, "Stale"):
                    require()
            for key, wrong in [("revision", "another"), ("abi", "wrong"), ("sdk", 21),
                               ("profile", "android-phone"), ("size", phone["size"]),
                               ("destination", phone["destination"]), ("complete", False),
                               ("tests", []), ("tests", tablet["tests"][1:]),
                               ("tests", tablet["tests"] * 2), ("builds", {}),
                               ("builds", {p: "2" * 64 for p in receipts.APKS})]:
                path.write_text(json.dumps({**tablet, key: wrong}))
                with self.subTest(field=key), self.assertRaises(ValueError):
                    require()
            path.write_text(json.dumps(tablet))
            require()
            (folder / "extra.json").write_text(json.dumps(tablet))
            with self.assertRaisesRegex(ValueError, "files"):
                require()

    def test_incomplete_xcode_plan(self):
        case = {"identifier": "HomefellowMacTests/Example/testWindow()"}
        group = {"enabledTests": [case], "disabledTests": []}
        plan = {"errors": [], "values": [group]}
        self.assertEqual(apple_tests.planned_tests(plan), [case["identifier"]])
        for bad in ({"errors": ["missing bundle"]}, {"values": []}, {"values": [group, group]},
                    {"values": [{**group, "disabledTests": [case]}]}):
            with self.subTest(change=bad), self.assertRaises(ValueError):
                apple_tests.planned_tests({**plan, **bad})

    def test_missing_method_even_when_mac_passes_the_minimum(self):
        extra = "VoiceSessionControllerTests/testClosingWhilePermissionIsOpenCannotStartCaptureLater()"
        cases = sorted(apple_tests.required("mac") | {extra} | {f"Example/test{i}()" for i in range(480)})
        record = dict(
            profile="mac", system="macOS fixture", model="arm64", focused=False, exit=0,
            destination="platform=macOS,arch=arm64", builds={"Homefellow": "1" * 64},
            tests=[[name, "Passed"] for name in cases],
            inventory=["HomefellowMacTests/" + name for name in cases],
        )
        receipts.installed("mac", record)
        for label, bad in [
            ("missing", None), ("empty", []), ("invalid", cases),
            ("omitted", record["inventory"][:-1]), ("duplicate", record["inventory"] * 2),
            ("other target", ["HomefellowTests/" + name for name in cases]),
        ]:
            with self.subTest(inventory=label), self.assertRaises(ValueError):
                receipts.installed("mac", {**record, "inventory": bad})
        without = [row for row in record["tests"] if row[0] != extra]
        with self.assertRaisesRegex(ValueError, "VoiceSessionControllerTests"):
            receipts.installed("mac", {**record, "tests": without})

    def ios_records(self):
        common = set.union(*(apple_tests.required(key) for key in ("phone", "tablet")))
        # Fill the suite to the real driver's minimum without treating this
        # validator test as evidence from a simulator.
        common.update(f"Example/test{i}()" for i in range(650))
        records = {}
        for profile in ("phone", "tablet"):
            skip = (Path("tools/harness") / f"skips-{profile}.txt").read_text().splitlines()[0]
            common.add(skip)
        for profile in ("phone", "tablet"):
            skips = (Path("tools/harness") / f"skips-{profile}.txt").read_text().splitlines()
            records[profile] = dict(
                profile=profile, reduced_motion=False, builds={"Homefellow": "1" * 64}, system="iOS 26.5",
                model="iPad Pro" if profile == "tablet" else "iPhone 17",
                destination="platform=iOS Simulator,id=" + profile, focused=False, exit=0,
                inventory=[("HomefellowUITests/" if "UITests/" in name else "HomefellowTests/") + name
                           for name in sorted(common)],
                tests=[[name, "Skipped" if name in skips else "Passed"] for name in sorted(common)],
            )
        return records

    def test_reject_missing_journeys_even_when_both_plans_agree(self):
        for target, missing in (
            ("HomefellowTests", "TodayMountedTests/testEditingKeepsTheGroceryColumnUntilTheWindowChangesWidth()"),
            ("HomefellowUITests", "HouseholdEntryUITests/testAreaOpensAtBrandAndCloseRestoresKitchen()"),
            ("HomefellowUITests", "HouseholdEntryUITests/testBackToSearchCanResumeOrDiscardOnlyTheChangedDraft()"),
        ):
            with self.subTest(missing=missing):
                records = self.ios_records()
                for record in records.values():
                    record["inventory"].remove(f"{target}/{missing}")
                    record["tests"].remove([missing, "Passed"])
                with self.assertRaisesRegex(ValueError, missing.split("(")[0]):
                    receipts.native("ios", records)

    def test_phone_and_tablet_must_cover_each_others_skips(self):
        records = self.ios_records()
        receipts.native("ios", records)
        # Both sizes can agree on an incomplete report.
        missing = {key: {**row, "tests": [case for case in row["tests"] if case[0] != "Example/test0()"]}
                   for key, row in records.items()}
        with self.assertRaisesRegex(ValueError, "Example/test0"):
            receipts.native("ios", missing)
        large = records["tablet"]
        for field, bad in (("tests", [r for r in large["tests"] if r[0] != apple_tests.TABLET]),
                           ("tests", [r for r in large["tests"] if r[0] != "Example/test0()"]),
                           ("model", "iPhone 17"), ("focused", True), ("exit", 1)):
            with self.subTest(field=field), self.assertRaises(ValueError):
                receipts.native("ios", dict(records, tablet={**large, field: bad}))

    def test_pr_requires_both_shards_and_the_unfiltered_plan_on_each_size(self):
        with tempfile.TemporaryDirectory() as temp:
            folder = Path(temp)
            records = {}
            for profile, record in self.ios_records().items():
                for shard in ("household", "rest"):
                    key = f"{profile}-{shard}"
                    path = folder / f"receipt-2-ios-{key}" / f"{key}.json"
                    path.parent.mkdir()
                    tests = [row for row in record["tests"]
                             if row[0].startswith("HouseholdEntryUITests/") == (shard == "household")]
                    data = dict(record, run=self.attempt, revision=self.revision, shard=shard, tests=tests,
                                destination=record["destination"] + shard,
                                inventory=record["inventory"] if shard == "rest" else None)
                    path.write_text(json.dumps(data))
                    records[key] = data

            receipts.verify(folder, {"ios"}, self.revision, self.attempt, split_ios=True)
            with self.assertRaisesRegex(ValueError, "files"):
                receipts.verify(folder, {"ios"}, self.revision, self.attempt, full=True)

            household = records["phone-household"]
            rest = records["phone-rest"]
            tests = household["tests"]
            for change in [
                dict(tests=[]), dict(tests=tests[:-1]), dict(tests=tests + tests[:1]),
                dict(tests=tests + rest["tests"][:1]), dict(shard="rest"), dict(exit=1),
                dict(builds={"Homefellow": "2" * 64}),
                dict(destination=rest["destination"]), dict(tests=[[tests[0][0], "Failed"], *tests[1:]]),
            ]:
                with self.subTest(fields=list(change)), self.assertRaises(ValueError):
                    receipts.native("ios", {**records, "phone-household": household | change}, split_ios=True)
            path = folder / "receipt-2-ios-phone-rest" / "phone-rest.json"
            path.write_text(json.dumps(dict(rest, inventory=rest["inventory"][:-1])))
            with self.assertRaisesRegex(ValueError, "Missing or unexpected Apple results"):
                receipts.verify(folder, {"ios"}, self.revision, self.attempt, split_ios=True)
            path.unlink()
            with self.assertRaisesRegex(ValueError, "files"):
                receipts.verify(folder, {"ios"}, self.revision, self.attempt, split_ios=True)

    def test_wrong_checkout_rejected_before_tests(self):
        with patch.dict("os.environ", GITHUB_SHA=self.revision, GITHUB_RUN_ID="10", GITHUB_RUN_ATTEMPT="2"):
            with self.assertRaisesRegex(ValueError, "revision"):
                ci_run("other")
            with patch("fixtures.subprocess.check_output", return_value="another\ntree\n"):
                with self.assertRaisesRegex(ValueError, "checkout"):
                    ci_run(self.revision)
