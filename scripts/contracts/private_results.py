"""Check Linux build and test receipts before the private controller reports success."""
import hashlib
import json
import re

import histories

RUST_STEPS = frozenset("""
    workspace ask-ffi household cli-build operator bench submission ordinary mailbox collect
    clippy clippy-agent no-default open-versions ask-local wasm mailbox-clippy mailbox-tests
    wake-clippy wake-hooks wake-tests relay-clippy
""".split())
TESTS = {"workspace", "ask-ffi", "open-versions", "mailbox-tests", "wake-tests", "ordinary", "mailbox"}


def identity(record, revision, run):
    if record["revision"] != revision or record["run"] != run:
        raise ValueError("Unexpected revision, tree, run or attempt")


def rust(folder, record, revision, run):
    identity(record, revision, run)
    if set(record["checks"]) != RUST_STEPS or record["seeds"] != 620:
        raise ValueError("Incomplete Rust plan")
    for name, check in record["checks"].items():
        log = folder / f"rust-{name}.log"
        with log.open("rb") as stream:
            digest = hashlib.file_digest(stream, "sha256").hexdigest()
        if check["exit"] != 0 or check["sha256"] != digest:
            raise ValueError(f"Failed Rust command or changed log for {name}")
        if name in TESTS and (type(check["passed"]) is not int or check["passed"] < 1):
            raise ValueError(f"No tests passed in {name}")
    for name, expected in (("ordinary", 3), ("mailbox", 1)):
        if record["checks"][name]["passed"] != expected:
            raise ValueError(f"Incomplete simulation group {name}")
    root = folder / "histories"
    histories.verify(root, dict(revision=revision, run=run["id"], attempt=run["attempt"]), split_mailbox=True)
    if record["histories"] != {path.name: json.loads(path.read_bytes()) for path in root.iterdir()}:
        raise ValueError("Rust results differ from the verified history receipts")


def arm(record, revision, run):
    identity(record, revision, run)
    builds, tasks = record["abi"], record["gradle"]
    if (set(builds) != {"arm64-v8a", "armeabi-v7a"} or len(set(builds.values())) != 2
            or set(tasks) != {"testDebugUnitTest", "lintDebug", "assembleRelease"}):
        raise ValueError("Incomplete Android build or task plan")
    tests, lint, apk = tasks["testDebugUnitTest"], tasks["lintDebug"], tasks["assembleRelease"]
    if (type(tests["passed"]) is not int or tests["passed"] < 1 or tests["skipped"] or tests["failed"]
            or lint["errors"] != 0 or apk["unsigned"] is not True or apk["verified"] is not True):
        raise ValueError("Expected passing JVM tests, clean lint and a verified unsigned APK")
    for digest in (*builds.values(), tests["inventory"], lint["sha256"], apk["sha256"]):
        if not re.fullmatch("[0-9a-f]{64}", digest):
            raise ValueError("Missing Android manifest or artifact digest")
