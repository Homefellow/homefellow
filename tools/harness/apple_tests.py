#!/usr/bin/env python3
"""Run after the platform build, on its Mac. Only the simulator created here is touched."""
import argparse
from contextlib import ExitStack, contextmanager
import hashlib
import json
import os
from pathlib import Path
import plistlib
import re
import subprocess
import tempfile
import uuid

from fixtures import ci_run, held_mailbox, mailbox

ROOT = Path(__file__).resolve().parents[2]
PAIR = "DevicePairTests"
HOUSEHOLD = "HouseholdEntryUITests"
SHARDS = ("household", "rest")
FOCUSED = (PAIR, "MaintenanceContractTests", "BackupDeliveryTests", "NativeWireTests", "BoardMotionTests")
REQUIRED = {
    "DevicePairTests/testSaveDuringMailboxWait()",
    "DevicePairTests/testMovingOutRechecksTheDeviceAndReturnsTheRestorableCode()",
    "DevicePairTests/testPortraitKeepsTheReviewedPageOwnerAndExplicitColour()",
    "DevicePairTests/testApplianceDatesAndReviewedUndoAcrossDevices()",
    "DevicePairTests/testRegistrationKeepsPrecisionAndOneRenewalAfterDelivery()",
    "DevicePairTests/testReviewedVisitsTasksAndSuppliesAcrossDevices()",
    "DevicePairTests/testReviewedAskItemsAfterReturningFromTheFamilyScreen()",
    "DevicePairTests/testFamilyScreenRevalidatesPersonalActionsAndOffersOnlyCurrentUndo()",
}
TAB_UNDO = "PhoneInteractionUITests/testTabBarRemainsLiveDuringUndo()"
WALL_APPS = "TodayLayoutUITests/testFamilyScreenPickerOnlyOffersWallApps()"
CAR = "HouseholdEntryUITests/testCarByRecognitionAndBackFromReview()"
MAC_VISIT = "MacVisitWindowTests/testReturnSavesOnlyTheFocusedWindow()"
VISIT = "HouseholdEntryUITests/testLargeTextVisitRetainsZeroWithTheKeyboardOpen()"
TABLET = "TodayLayoutUITests/testSharedTodayBoard()"
TYPING = "TodayLayoutUITests/testTypingOnTodayKeepsTheGroceryField()"
FILTER = "HouseholdEntryUITests/testUnknownFilterSizeStillOffersTheLocation()"
VEHICLE = "HouseholdEntryUITests/testVehicleLookupKeepsTheReadingWithItsVisitAndUndoesOnlyTheYear()"
APPLIANCE = "HouseholdEntryUITests/testFridgeCanChangeIntervalAndRemoveTheReminder()"
MAC_CARE = (
    "MacSetupTests/testEverySetupPageSaysItsOwnNameInOneSpot()",
    "MacSetupTests/testTheExampleWeekIsTheFamilysOwnNamesAColumnAPersonAndOneForEveryone()",
    "MacRoundSevenTests/testTheColumnsCrossFadeWithNoEmptyFrame()",
    "MacRoundSevenTests/testTheWiderArrangementWaitsForItsColumn()",
    "MacNativeControlsTests/testInitialsRemainLegibleOnTheWashOfEveryPersonColour()",
    "MacHomeTests/testAPhotoIsCutUnderTheCircle()",
    "MacHomeTests/testACarIsNamedAndDrawnByItsModelAndItsRegistrationSetsItsToDo()",
    "MacRoundThreeLayoutTests/testAddAgainUsesTheCoreChoicesInOrder()",
    "MacHomeTests/testAFurnaceSetsItsFilterToDoAsTheCoreReadsALength()",
    "MacHomeTests/testAFilterCodeIsIndependentOfAnOptionalSchedule()",
    "MacHomeTests/testSealedSmokeAlarmsAreTestedOnly()",
    "MacHomeTests/testApplianceChoicesKeepThePartSeparateFromItsRoom()",
)
MOBILE_CARE = (
    "SetupMotionTests/testThePeoplePageArrivesOverThePaintingAndLeavesOverTheWeek()",
    "AddVehicleTests/testTheRegistrationsMonthIsNeverPastAndCanBeCleared()",
    "AddVehicleTests/testACarIsOneChangeWithEverythingSaidOnAdded()",
    "AddVehicleTests/testReviewIsOnlySavedOnceOnExplicitSave()",
    "MaintenanceTests/testRegistrationPreviewsTheExistingRule()",
    "PolishLayoutTests/testAddAgainUsesTheCoreChoicesInOrder()",
    "AddApplianceTests/testCorrectingAnUnconfirmedAdditionUsesANewRequest()",
    "AddApplianceTests/testFailedAddKeepsTheDraftAndUsesOneTokenOnRetry()",
    "ListListenerAndModelTests/testListsChoresTodosAndNotesDecodeOptionalPrivateField()",
    "AddApplianceTests/testFilterChoicesKeepEveryIntervalAndDoNotCalculateTheDate()",
    "AddApplianceTests/testTheFilterAndBatteryRemindersAndWhatTheCoreReceives()",
    "AddApplianceTests/testChangingEquipmentTypeDropsOnlyInapplicableReminders()",
    "HouseholdCatalogTests/testWaterFilterIsOptionalAndDoesNotScheduleAnything()",
)


def simctl(*args):
    return subprocess.check_output(["xcrun", "simctl", *args], text=True, timeout=180).strip()


def boot(device):
    # A new runtime can spend several minutes migrating data on first boot.
    # Stream progress so a timeout shows which service was still starting.
    subprocess.run(["xcrun", "simctl", "bootstatus", device, "-b"], check=True, timeout=600)


@contextmanager
def simulator(profile, reduced=False):
    runtime = max((r for r in json.loads(simctl("list", "runtimes", "-j"))["runtimes"]
                   if r["isAvailable"] and r["name"].startswith("iOS ")),
                  key=lambda r: tuple(map(int, r["version"].split("."))))
    models = [d for d in runtime["supportedDeviceTypes"]
              if d["name"].startswith("iPad Pro 11-inch" if profile == "tablet" else "iPhone ")]
    model = next((d for d in models if d["name"] == "iPhone 17"), models[0])
    device = simctl("create", "HF-Test-" + uuid.uuid4().hex, model["identifier"], runtime["identifier"])
    try:
        print("Booting", profile, model["name"], runtime["name"], flush=True)
        boot(device)
        if reduced:
            # Only the simulator just created above. Verify the value via UIKit in the installed tests.
            simctl("spawn", device, "defaults", "write", "com.apple.Accessibility", "ReduceMotionEnabled", "-bool", "true")
            simctl("shutdown", device)
            boot(device)
        print(profile, model["name"], runtime["name"], "reduced motion" if reduced else "default", flush=True)
        # XCTest enables this for UI automation, but mounted XCTest cases run
        # first. SwiftUI scroll views otherwise report no accessible children.
        simctl("spawn", device, "defaults", "write", "com.apple.Accessibility",
               "ApplicationAccessibilityEnabled", "-bool", "true")
        yield "platform=iOS Simulator,id=" + device, model["name"], runtime["name"]
    finally:
        subprocess.run(["xcrun", "simctl", "shutdown", device], check=False, timeout=90)
        simctl("delete", device)


def cases(tree):
    for node in tree:
        if node["nodeType"] == "Test Case":
            yield node["nodeIdentifier"], node["result"]
        else:
            yield from cases(node.get("children", []))


def required(profile, *, focused=False):
    expected = set(REQUIRED)
    expected.add(MAC_VISIT if profile == "mac" else VISIT)
    expected.update(MAC_CARE if profile == "mac" else (*MOBILE_CARE, APPLIANCE, FILTER, VEHICLE))
    for suite in FOCUSED:
        source = (ROOT / f"apps/ios/Tests/{suite}.swift").read_text()
        expected.update(f"{suite}/{method}()" for method in re.findall(r"func (test\w+)\(", source))
    if profile != "mac":
        source = (ROOT / "apps/ios/Screens/Ask/AskSessionTests.swift").read_text()
        expected.add(TYPING)
        expected.update(f"AskSessionTests/{method}()" for method in re.findall(r"func (test\w+)\(", source))
        # A journey can disappear from both Xcode plans together when its
        # file loses target membership. Keep the two installed alert paths
        # mandatory on both sizes alongside the mounted tests.
        if not focused:
            expected.add(f"{HOUSEHOLD}/testAreaOpensAtBrandAndCloseRestoresKitchen()")
            expected.add(f"{HOUSEHOLD}/testBackToSearchCanResumeOrDiscardOnlyTheChangedDraft()")
            for path in (ROOT / "apps/ios/Tests").glob("*MountedTests.swift"):
                expected.update(f"{path.stem}/{method}()" for method in re.findall(r"func (test\w+)\(", path.read_text()))
    if profile == "phone":
        expected.update((CAR, TAB_UNDO))
    if profile == "tablet":
        expected.update((TABLET, WALL_APPS))
    return expected


def planned_tests(report):
    """Read the flat list from Xcode for the one scheme and destination under test."""
    plans = report["values"]
    if report["errors"] or len(plans) != 1 or plans[0]["disabledTests"]:
        raise ValueError("Xcode reported errors, disabled tests or an unexpected number of plans")
    return [test["identifier"] for test in plans[0]["enabledTests"]]


def validate_plan(profile, inventory, results):
    # Xcode prefixes the planned identifiers with the target. xcresult omits it.
    expected = {"HomefellowMacTests"} if profile == "mac" else {"HomefellowTests", "HomefellowUITests"}
    targets, planned = set(), set()
    if not isinstance(inventory, list):
        raise ValueError("Missing Apple test inventory")
    for item in inventory:
        if not isinstance(item, str) or not re.fullmatch(r"[^/]+/[^/]+/[^/]+", item):
            raise ValueError("Invalid Apple test identifier")
        target, name = item.split("/", 1)
        targets.add(target)
        planned.add(name)
    if targets != expected or len(planned) != len(inventory):
        raise ValueError("Wrong targets or duplicate Apple tests")
    actual = {name for name, _ in results}
    if planned != actual:
        raise ValueError(f"Missing or unexpected Apple results: {sorted(planned ^ actual)}")


def validate(profile, results, focused, inventory=None):
    expected = required(profile, focused=focused)
    names = {name for name, status in results if status == "Passed"}
    if len(dict(results)) != len(results) or expected - names:
        raise ValueError(f"Duplicate or missing required tests: {sorted(expected - names)}")
    minimum = 15 if focused else (480 if profile == "mac" else 650)
    if len(names) < minimum:
        raise ValueError(f"Only {len(names)} tests passed, expected at least {minimum}")
    # The two screen sizes share a test bundle. The complementary lane
    # must execute each size-specific UI test. Never allow missing pair tests.
    excluded = set()
    if not focused:
        validate_plan(profile, inventory, results)
        excluded = set((ROOT / "tools/harness" / f"skips-{profile}.txt").read_text().splitlines())
    for name, status in results:
        if status != "Passed" and (status != "Skipped" or name not in excluded):
            raise ValueError(f"{name}: {status}")


def validate_shard(shard, results):
    if not results or shard not in SHARDS:
        raise ValueError("Empty or unknown iOS shard")
    for name, _ in results:
        if name.startswith(HOUSEHOLD + "/") != (shard == "household"):
            raise ValueError(f"Unexpected test in {shard}: {name}")


def simulator_plan(products, env, *, record_video=True):
    """Keep Xcode's relative bundle paths, but use this worker's fixture ports."""
    plan, = products.glob("*.xctestrun")
    config = plistlib.loads(plan.read_bytes())
    if "TestConfigurations" in config:
        targets = [target for group in config["TestConfigurations"] for target in group["TestTargets"]]
    else:
        targets = [value for value in config.values() if isinstance(value, dict) and "TestBundlePath" in value]
    if len(targets) != 2:
        raise ValueError("Expected the simulator unit and UI targets")
    fixtures = {key.removeprefix("TEST_RUNNER_"): value for key, value in env.items()
                if key.startswith("TEST_RUNNER_HF_")}
    for target in targets:
        target.setdefault("EnvironmentVariables", {}).update(fixtures)
        if not record_video:
            # Disposable workers keep the text log and test outcomes. Avoid
            # encoding video for a bundle they discard, even on failure.
            # Leave explicit user attachments alone.
            target["PreferredScreenCaptureFormat"] = "screenshots"
            target["SystemAttachmentLifetime"] = "keepNever"
    plan.write_bytes(plistlib.dumps(config))
    return plan


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("profile", choices=["phone", "tablet", "mac"])
    parser.add_argument("--pairs", action="store_true")
    parser.add_argument("--shard", choices=("all", *SHARDS), default="all")
    parser.add_argument("--isolated-build", action="store_true",
                        help="Use disposable derived data for a concurrent simulator run")
    parser.add_argument("--reduced-motion", action="store_true", help="Use only in a disposable iOS simulator")
    parser.add_argument("--no-video", action="store_true",
                        help="Omit video, system attachments and sysdiagnose on disposable simulator shards")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--revision", required=True)
    args = parser.parse_args()
    context = ci_run(args.revision)
    profile = args.profile
    mac = profile == "mac"
    if args.shard != "all" and (mac or args.pairs or args.reduced_motion or args.isolated_build):
        parser.error("Shards require ordinary phone or tablet tests")
    if mac and args.reduced_motion:
        parser.error("--reduced-motion requires phone or tablet")
    target = "HomefellowMacTests" if mac else "HomefellowTests"
    app = ROOT / "apps" / ("macos" if mac else "ios")
    prebuilt = args.shard != "all"
    if args.no_video and not prebuilt:
        parser.error("--no-video requires a prebuilt simulator shard")
    derived = app / "build"
    cached_mailbox = prebuilt or (mac and os.environ.get("HF_NATIVE_HIT") == "true")
    binary = (derived / "homefellow-mailbox" if cached_mailbox else
              Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve() / "debug/homefellow-mailbox")
    with ExitStack() as stack:
        tmp = Path(stack.enter_context(tempfile.TemporaryDirectory()))
        env = dict(os.environ)
        # HouseholdEntryUITests launch local preview data and never pair devices.
        if args.shard != "household":
            if not cached_mailbox:
                subprocess.run(["cargo", "build", "--locked", "-p", "homefellow-mailbox"], cwd=ROOT, check=True)
            for key in ("HF_TEST_MAILBOX", "HF_TEST_SETUP_MAILBOX"):
                env["TEST_RUNNER_" + key] = stack.enter_context(mailbox(binary, tmp / key))
            env["TEST_RUNNER_HF_HELD_MAILBOX"] = stack.enter_context(held_mailbox(binary, tmp / "held"))
        env["TEST_RUNNER_HF_TEST_ASK_PORT"] = env["HF_TEST_ASK_PORT"]
        flags = []
        if mac:
            config = tmp / "Test.xcconfig"
            namespace = "org.homefellow.app.dev.test-" + uuid.uuid4().hex
            config.write_text(f"HF_ID_Homefellow = {namespace}\nHF_ID_HomefellowMacTests = {namespace}.tests\n"
                              "PRODUCT_BUNDLE_IDENTIFIER = $(HF_ID_$(TARGET_NAME))\n")
            flags.extend(["-xcconfig", str(config)])
            env["TEST_RUNNER_CFFIXED_USER_HOME"] = str(tmp)
            model = os.uname().machine
            system = "macOS " + subprocess.check_output(["sw_vers", "-productVersion"], text=True).strip()
            destination = "platform=macOS,arch=" + model
        else:
            env["TEST_RUNNER_HF_EXPECT_REDUCED_MOTION"] = "1" if args.reduced_motion else "0"
            if args.shard != "household":
                # Pair tests use the ten starts available on each mailbox per run.
                # Keep the full setup UI independent of both rate-limit windows.
                ui = stack.enter_context(mailbox(binary, tmp / "ui"))
                env["TEST_RUNNER_HF_SETUP_PORT"] = ui.split(":")[-1]
                # Exercise both onboarding routes, keeping the extra keyboard work on the phone.
                env["TEST_RUNNER_HF_SETUP_FAMILY"] = "1" if profile == "phone" else "0"
            # Start all mailboxes before first-boot migration puts the host under load.
            destination, model, system = stack.enter_context(simulator(profile, args.reduced_motion))
            env["TEST_RUNNER_HF_DISPOSABLE_NOTIFICATIONS"] = "1"
        if args.pairs:
            flags.extend(f"-only-testing:{target}/{suite}" for suite in FOCUSED)
            flags.extend(f"-only-testing:{target}/{case[:-2]}" for case in (MAC_CARE if mac else MOBILE_CARE))
            if mac:
                flags.append(f"-only-testing:{target}/" + MAC_VISIT[:-2])
            else:
                flags.append(f"-only-testing:{target}/AskSessionTests")
                flags.append("-only-testing:HomefellowUITests/" + VISIT[:-2])
                flags.append("-only-testing:HomefellowUITests/" + TYPING[:-2])
                flags.append("-only-testing:HomefellowUITests/" + APPLIANCE[:-2])
                flags.append("-only-testing:HomefellowUITests/" + FILTER[:-2])
                flags.append("-only-testing:HomefellowUITests/" + VEHICLE[:-2])
            if profile == "phone":
                flags.append("-only-testing:HomefellowUITests/" + CAR[:-2])
                flags.append("-only-testing:HomefellowUITests/" + TAB_UNDO[:-2])
            if profile == "tablet":
                flags.append("-only-testing:HomefellowUITests/" + TABLET[:-2])
                flags.append("-only-testing:HomefellowUITests/" + WALL_APPS[:-2])
        bundle = tmp / "Tests.xcresult"
        if args.isolated_build:
            derived = tmp / "DerivedData"
        options = ["-destination", destination, "-parallel-testing-enabled", "NO", *flags]
        # Filter execution only. Enumerate the entire unfiltered plan on the rest worker.
        selection = []
        if prebuilt:
            plan = simulator_plan(derived / "Build/Products", env, record_video=not args.no_video)
            options.extend(["-xctestrun", str(plan)])
            action = "only" if args.shard == "household" else "skip"
            selection.append(f"-{action}-testing:HomefellowUITests/{HOUSEHOLD}")
        else:
            options.extend(["-project", "Homefellow.xcodeproj", "-scheme", "Homefellow",
                            "-derivedDataPath", str(derived)])
        # Disposable shards delete the bundle after reading its test results.
        # Avoid collecting a simulator-wide sysdiagnose there. Keep the checker
        # warnings, test logs, xcresult, exit status and plan enumeration.
        diagnostics = ["-collect-test-diagnostics", "never"] if args.no_video else []
        result = subprocess.run([
            "xcodebuild", "test-without-building" if prebuilt else "test", *options, *selection, *diagnostics,
            "-resultBundlePath", str(bundle),
        ], cwd=app, env=env)
        tree = json.loads(subprocess.check_output([
            "xcrun", "xcresulttool", "get", "test-results", "tests", "--path", str(bundle)
        ]))
        results = list(cases(tree["testNodes"]))
        inventory = None
        if not args.pairs and args.shard != "household" and result.returncode == 0:
            # Query the just-built test bundles while this destination is still available.
            plan = tmp / "plan.json"
            subprocess.run([
                "xcodebuild", "test-without-building", *options, "-enumerate-tests",
                "-test-enumeration-style", "flat", "-test-enumeration-format", "json",
                "-test-enumeration-output-path", str(plan),
            ], cwd=app, env=env, check=True)
            inventory = planned_tests(json.loads(plan.read_text()))
        app_dir = derived / "Build/Products" / ("Debug" if mac else "Debug-iphonesimulator") / "Homefellow.app"
        if prebuilt:
            subprocess.run(["sh", str(app / "scripts/check-key-store.sh"), str(app_dir)], check=True)
        binary_dir = app_dir / "Contents/MacOS" if mac else app_dir
        builds = {f.name: hashlib.sha256(f.read_bytes()).hexdigest()
                  for f in binary_dir.glob("Homefellow*") if f.is_file()}
        if "Homefellow" not in builds:
            raise RuntimeError("Missing tested app binary")
        receipt = dict(builds=builds, revision=args.revision, profile=profile, focused=args.pairs,
                       run=context, model=model, system=system,
                       destination=destination, reduced_motion=args.reduced_motion if not mac else None,
                       tests=results, inventory=inventory, exit=result.returncode)
        if args.shard != "all":
            receipt["shard"] = args.shard
        args.output.write_text(json.dumps(receipt, indent=2))
        result.check_returncode()
        if context != ci_run(args.revision):
            raise ValueError("Test checkout changed during execution")
        if args.shard != "all":
            validate_shard(args.shard, results)
            print("Recorded", profile, args.shard, len(results), "outcomes for joint verification")
        else:
            validate(profile, results, args.pairs, inventory)
            print("Verified", profile, len(results), "outcomes including installed device pairs")


if __name__ == "__main__":
    main()
