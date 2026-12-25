#!/usr/bin/env python3
"""Run installed JNI and provider tests on one empty, dedicated Android emulator."""
import argparse
from contextlib import ExitStack
import hashlib
import json
import os
from pathlib import Path
import re
import tempfile

from fixtures import ci_run, held_mailbox, mailbox
from upgrade import PACKAGE, run


ROOT = Path(__file__).resolve().parents[2]
APP = ROOT / "apps/android/app"
REQUIRED = {"theDoorAnswersInJson", "twoCopiesKeepInStep", "aSharedDeviceShowsTheFamilyScreen",
            "aVisitSurvivesActivityRecreationBeforeTheCallback",
            "cancelAndReopenToChooseTheMovedAppointmentByDay",
            "everyColourChoiceHasAnAccessibleNameAndSelection",
            "motionFollowsTheSystemWhileTheSameScreenKeepsFocus",
            "closingCopyDrainsNativeQueuesAndRetiresEveryView", "saveDuringMailboxWait",
            "aNewerStoreIsPreservedAndOnlyConfirmedDamageRetiresTheTestAlias",
            "reviewAskItemsAfterReturningFromTheFamilyScreen", "coldStartOnTheMainThreadDoesNotNeedRetry",
            "reviewedApplianceUndoAndBookmarkWhenJoMovesTheCoffeeMaker",
            "movingOutRechecksTheReviewedDeviceAndReturnsTheRestorableWords",
            "freshWorkersUseTheSameCopyAfterChangingPerson"}


def expected():
    tests = set()
    for path in (APP / "src/androidTest").rglob("*.kt"):
        for name in re.findall(r"@Test\s+fun (\w+)\(", path.read_text()):
            tests.add(path.stem + "/" + name)
    if not REQUIRED <= {test.split("/")[1] for test in tests}:
        raise ValueError("Missing installed coverage")
    return tests


def read_results(raw):
    results = []
    fields = {}
    for line in raw.splitlines():
        if line.startswith("INSTRUMENTATION_STATUS: "):
            key, _, value = line[24:].partition("=")
            fields[key] = value
        if line.startswith("INSTRUMENTATION_STATUS_CODE: "):
            code = int(line.split()[-1])
            if code != 1:
                name = fields["class"].split(".")[-1] + "/" + fields["test"]
                results.append((name, "Passed" if code == 0 else f"code {code}"))
            fields = {}
    return results


def validate(results):
    tests = expected()
    passed = {name for name, status in results if status == "Passed"}
    if tests != passed or len(passed) != len(results):
        raise ValueError(f"Missing, skipped, duplicated or unexpected instrumentation: {tests ^ passed}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("profile", choices=("phone", "tablet"))
    parser.add_argument("--avd", required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--revision", required=True)
    args = parser.parse_args()
    context = ci_run(args.revision)
    serial = os.environ["ANDROID_SERIAL"]
    if not re.fullmatch("emulator-[0-9]+", serial) or not args.avd.startswith("hf_"):
        parser.error("Use a dedicated hf_ test emulator")

    def adb(*command, **kwargs):
        return run("adb", "-s", serial, *command, **kwargs).decode().strip()

    if adb("emu", "avd", "name").splitlines()[0] != args.avd:
        parser.error("Wrong destination")
    if adb("shell", "pm", "path", PACKAGE, check=False):
        parser.error("Refusing to replace an existing install")
    size = adb("shell", "wm", "size").split()[-1]
    density = int(adb("shell", "wm", "density").split()[-1])
    tablet = min(map(int, size.split("x"))) * 160 / density >= 600
    if tablet != (args.profile == "tablet"):
        parser.error("Wrong screen size")
    abi = adb("shell", "getprop", "ro.product.cpu.abi")
    sdk = int(adb("shell", "getprop", "ro.build.version.sdk"))
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    builds = {}
    for apk in ("debug/app-debug.apk", "androidTest/debug/app-debug-androidTest.apk"):
        path = APP / "build/outputs/apk" / apk
        builds[apk] = hashlib.sha256(path.read_bytes()).hexdigest()
        if "Success" not in adb("install", path, timeout=180):
            raise RuntimeError("Unable to install " + apk)
    # Android can report boot complete while still dispatching startup and
    # package broadcasts. Let those finish before the first cold launch.
    if sdk >= 36:
        adb("shell", "am", "wait-for-broadcast-barrier", timeout=120)
    print(f"Starting {args.profile} instrumentation on API {sdk}, {size} at {density} dpi", flush=True)
    with ExitStack() as stack:
        settings = ["-e", "disposable", "true"]
        tmp = Path(stack.enter_context(tempfile.TemporaryDirectory()))
        for key in ("mailbox", "editorMailbox", "heldMailbox", "askReview"):
            if key == "askReview":
                port = os.environ["HF_TEST_ASK_PORT"]
            else:
                start = held_mailbox if key == "heldMailbox" else mailbox
                address = stack.enter_context(start(target / "debug/homefellow-mailbox", tmp / key))
                port = address.split(":")[-1]
            adb("reverse", "tcp:" + port, "tcp:" + port)
            stack.callback(adb, "reverse", "--remove", "tcp:" + port)
            settings.extend(["-e", key, "http://127.0.0.1:" + port])
        raw = adb("shell", "am", "instrument", "-w", "-r", *settings,
                  PACKAGE + ".test/androidx.test.runner.AndroidJUnitRunner", timeout=900)
    print(raw)
    results = read_results(raw)
    complete = "INSTRUMENTATION_CODE: -1" in raw and f"OK ({len(results)} tests)" in raw
    receipt = dict(revision=args.revision, profile="android-" + args.profile, builds=builds,
                   run=context, abi=abi, sdk=sdk, complete=complete,
                   destination=args.avd, size=size, density=density, tests=results)
    args.output.write_text(json.dumps(receipt, indent=2))
    if context != ci_run(args.revision):
        raise ValueError("Test checkout changed during execution")
    if not complete:
        # Keep system reasons for a pre-test crash without dumping device logs.
        exits = adb("shell", "dumpsys", "activity", "exit-info", PACKAGE, check=False)
        reasons = re.findall(r"\b(?:reason|subreason)=\d+\([A-Z_ ]+\)", exits)
        raise RuntimeError(f"Instrumentation stopped after {len(results)} tests. Exit reasons: {reasons[:6]}")
    validate(results)
    print("Verified", len(results), "installed Android tests")


if __name__ == "__main__":
    main()
