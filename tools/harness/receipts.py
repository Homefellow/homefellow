"""Compare downloaded outcomes with this test tree, including both device sizes."""
import json
import re

import android_tests
import apple_tests
import browser_receipts

NATIVE = {
    "android": ("android-phone", "android-tablet"),
    "ios": ("phone", "tablet"),
    "macos": ("mac",),
}
APKS = {"debug/app-debug.apk", "androidTest/debug/app-debug-androidTest.apk"}


def read(path, revision, context):
    receipt = json.loads(path.read_text(encoding="utf-8"))
    if not context or receipt["revision"] != revision or receipt["run"] != context:
        raise ValueError(f"Stale receipt {path.name}")
    return receipt


def installed(profile, record):
    if record["profile"] != profile:
        raise ValueError(f"Wrong profile for {profile}")
    files = record["builds"]
    if not files or not all(re.fullmatch("[0-9a-f]{64}", digest) for digest in files.values()):
        raise ValueError(f"Missing app digest for {profile}")
    dest = record["destination"]
    tests = record["tests"]
    if profile.startswith("android-"):
        w, h = map(int, record["size"].split("x"))
        density = record["density"]
        if (set(files) != APKS or record["complete"] is not True or not dest.startswith("hf_")
                or record["abi"] != "x86_64" or record["sdk"] != 36 or min(w, h, density) <= 0
                or (min(w, h) * 160 >= density * 600) != (profile == "android-tablet")):
            raise ValueError(f"Wrong emulator, APKs or incomplete instrumentation for {profile}")
        android_tests.validate(tests)
    else:
        if ("Homefellow" not in files or record["focused"] is not False or record["exit"] != 0):
            raise ValueError(f"Missing or incomplete Apple app tests for {profile}")
        if profile == "mac":
            if (not record["system"].startswith("macOS ") or not record["model"]
                    or dest != "platform=macOS,arch=" + record["model"]):
                raise ValueError("Wrong Mac destination")
        elif (record.get("reduced_motion") is not False or not record["system"].startswith("iOS ")
              or not record["model"].startswith("iPad " if profile == "tablet" else "iPhone ")
              or not re.fullmatch(r"platform=iOS Simulator,id=[\w-]+", dest)):
            raise ValueError(f"Wrong simulator for {profile}")
        apple_tests.validate(profile, tests, False, record.get("inventory"))


def native(area, records):
    expected = NATIVE[area]
    if set(records) != set(expected):
        raise ValueError(f"Missing or unexpected device receipts for {area}")
    for profile in expected:
        installed(profile, records[profile])
    if len({r["destination"] for r in records.values()}) != len(expected):
        raise ValueError(f"Duplicate destination for {area}")
    if area == "android" and records["android-phone"]["builds"] != records["android-tablet"]["builds"]:
        raise ValueError("Android phone and tablet must install the same APKs")
    if area == "ios":
        # These are the same suites. A phone-only or tablet-only case must
        # actually run on the other destination.
        small, large = (dict(records[key]["tests"]) for key in expected)
        if small.keys() != large.keys() or any("Passed" not in (small[k], large[k]) for k in small):
            raise ValueError("Incomplete complementary iOS test coverage")


def verify(folder, selected, revision, context, full=False, *, shared_ios_build=False):
    if not context:
        raise ValueError("Missing CI run context")
    groups = {area: set(profiles) for area, profiles in NATIVE.items() if area in selected}
    if "browser" in selected:
        groups.update({"browser-" + key: {key} for key in browser_receipts.suites(full)})
    prefix = "receipt-" + context["attempt"] + "-"

    def receipt(area, key):
        # Each mobile Apple job owns one artifact. Validate the pair together below.
        group = f"ios-{key}" if area == "ios" else area
        return f"{prefix}{group}/{key}.json"

    expected = {receipt(area, key) for area, keys in groups.items() for key in keys}
    actual = {path.relative_to(folder).as_posix() for path in folder.rglob("*") if not path.is_dir()}
    if actual != expected:
        raise ValueError(f"Missing or unexpected receipt files: {sorted(actual ^ expected)}")
    browser = {}
    for area, keys in groups.items():
        records = {name: read(folder / receipt(area, name), revision, context) for name in keys}
        if area in NATIVE:
            native(area, records)
            if area == "ios" and shared_ios_build and records["phone"]["builds"] != records["tablet"]["builds"]:
                raise ValueError("The iOS jobs tested different app binaries")
        else:
            browser.update(records)
    if "browser" in selected:
        browser_receipts.verify(browser, full)
