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
IOS_SHARDS = {f"{profile}-{shard}" for profile in NATIVE["ios"] for shard in apple_tests.SHARDS}
APKS = {"debug/app-debug.apk", "androidTest/debug/app-debug-androidTest.apk"}


def read(path, revision, context):
    receipt = json.loads(path.read_text(encoding="utf-8"))
    if not context or receipt["revision"] != revision or receipt["run"] != context:
        raise ValueError(f"Stale receipt {path.name}")
    return receipt


def installed(profile, record, shard=None):
    if record["profile"] != profile or record.get("shard") != shard:
        raise ValueError(f"Wrong profile or shard for {profile}")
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
        if shard:
            apple_tests.validate_shard(shard, tests)
        else:
            apple_tests.validate(profile, tests, False, record.get("inventory"))


def ios_profiles(records):
    """Check each job's provenance before auditing the union against Xcode."""
    if any(record["builds"] != records["phone-rest"]["builds"] for record in records.values()):
        raise ValueError("The iOS jobs tested different app binaries")
    profiles = {}
    for profile in NATIVE["ios"]:
        shards = {key: records[f"{profile}-{key}"] for key in apple_tests.SHARDS}
        for key, record in shards.items():
            installed(profile, record, key)
        tests = [case for record in shards.values() for case in record["tests"]]
        apple_tests.validate(profile, tests, False, shards["rest"]["inventory"])
        profiles[profile] = dict(tests)
    return profiles


def native(area, records, split_ios=False):
    expected = IOS_SHARDS if area == "ios" and split_ios else set(NATIVE[area])
    if set(records) != expected:
        raise ValueError(f"Missing or unexpected device receipts for {area}")
    if area != "ios" or not split_ios:
        for profile in expected:
            installed(profile, records[profile])
    if len({r["destination"] for r in records.values()}) != len(expected):
        raise ValueError(f"Duplicate destination for {area}")
    if area == "android" and records["android-phone"]["builds"] != records["android-tablet"]["builds"]:
        raise ValueError("Android phone and tablet must install the same APKs")
    if area == "ios":
        # These are the same suites. A phone-only or tablet-only case must
        # actually run on the other destination.
        profiles = ios_profiles(records) if split_ios else {key: dict(r["tests"]) for key, r in records.items()}
        small, large = profiles["phone"], profiles["tablet"]
        if small.keys() != large.keys() or any("Passed" not in (small[k], large[k]) for k in small):
            raise ValueError("Incomplete complementary iOS test coverage")


def verify(folder, selected, revision, context, full=False, split_ios=False):
    if not context:
        raise ValueError("Missing CI run context")
    groups = {area: set(profiles) for area, profiles in NATIVE.items() if area in selected}
    if split_ios and "ios" in groups:
        groups["ios"] = IOS_SHARDS
    if "browser" in selected:
        groups.update({"browser-" + key: {key} for key in browser_receipts.suites(full)})
    prefix = "receipt-" + context["attempt"] + "-"

    def receipt(area, key):
        # Android keys already include the platform. Each mobile job owns one artifact.
        group = {"ios": f"ios-{key}", "android": key}.get(area, area)
        return f"{prefix}{group}/{key}.json"

    expected = {receipt(area, key) for area, keys in groups.items() for key in keys}
    actual = {path.relative_to(folder).as_posix() for path in folder.rglob("*") if not path.is_dir()}
    if actual != expected:
        raise ValueError(f"Missing or unexpected receipt files: {sorted(actual ^ expected)}")
    browser = {}
    for area, keys in groups.items():
        records = {name: read(folder / receipt(area, name), revision, context) for name in keys}
        if area in NATIVE:
            native(area, records, split_ios)
        else:
            browser.update(records)
    if "browser" in selected:
        browser_receipts.verify(browser, full)
