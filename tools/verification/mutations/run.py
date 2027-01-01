#!/usr/bin/env python3
"""Require specific regressions to trip their own assertions in a disposable source copy."""
import argparse
from dataclasses import dataclass
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tools/harness"))
import ios_proof
sys.path.pop(0)


@dataclass(frozen=True)
class Mutation:
    name: str
    path: str
    original: str
    changed: str
    test: str
    source: str
    assertion: str
    panic: str = ""  # Rust only. XCTest uses the file, line and assertion kind from xcresult.


UNDO = Mutation(
    "early-undo", "crates/core/src/apply.rs",
    "if undo_counts(u.as_ref(), e.as_ref()) {",
    "if false && undo_counts(u.as_ref(), e.as_ref()) {",
    "tests::promises::an_undo_that_arrives_before_its_entry_waits_for_it",
    "crates/core/src/tests/promises.rs", 'assert!(w.row(2, "todo", &todo).is_none());',
    'assertion failed: w.row(2, "todo", &todo).is_none()',
)
SETTING = 'set_setting(&tx, &format!("{SHOWN}{key}"), shown.word())?;'
RETRY = Mutation(
    "late-retry", "crates/core/src/sending.rs",
    'return Ok(Some(saved));\n        }\n        ' + SETTING,
    SETTING + '\n            tx.commit()?;\n            return Ok(Some(saved));\n        }\n        ' + SETTING,
    "tests::sending::replaying_calendar_sharing_does_not_undo_a_newer_choice",
    "crates/core/src/tests/sending.rs", 'assert_eq!(store.shown_as(key).unwrap(), ShownAs::Off);',
    'assertion `left == right` failed\n  left: Everything\n right: Off',
)
PREVIEW = Mutation(
    "previous-person", "apps/ios/Core/Preview/PreviewRunner.swift",
    "added: ItemAdder(person: chosenPerson ?? sam, screen: nil,",
    "added: ItemAdder(person: sam, screen: nil,",
    "HomefellowTests/HouseholdRouteMountedTests/testChangingDevicePersonDropsCachedDetailAndHistoryAcrossTabs",
    "apps/ios/Tests/HouseholdRouteMountedTests.swift",
    "XCTAssertEqual(after.toGet.first?.added?.person, other.id)",
)


def snapshot(root, ios):
    """Also works on exported sources. Copy with fresh mtimes for Cargo's warm rebuild checks."""
    inputs = ["rust-toolchain.toml", "Cargo.toml", "Cargo.lock", "crates", "vendor", "assets"]
    if ios:
        inputs += ["apps/ios", "apps/apple/Sources", "scripts/build_paths.py"]
    ignored = shutil.ignore_patterns("target", ".git", "build", "Generated", "*.xcodeproj",
                                     "Local.xcconfig", "__pycache__")
    for name in inputs:
        src, dest = ROOT / name, root / name
        if src.resolve() != src:
            raise ios_proof.ProofError("unsafe-source")
        dest.parent.mkdir(parents=True, exist_ok=True)
        if src.is_dir():
            shutil.copytree(src, dest, symlinks=True, copy_function=shutil.copy, ignore=ignored)
        else:
            shutil.copy(src, dest)
    if any(p.is_symlink() for p in root.rglob("*")):
        raise ios_proof.ProofError("unsafe-source")


def assertion_line(root, case):
    lines = (root / case.source).read_text().splitlines()
    matches = [i for i, line in enumerate(lines, 1) if line.strip() == case.assertion]
    if len(matches) != 1 or (root / case.path).read_text().count(case.original) != 1:
        raise ios_proof.ProofError("stale-recipe")
    return matches[0]


def classify_rust(case, line, code, text):
    # Cargo can exit 101 on a compile error too. Require a single libtest execution
    # and check the panic's source location and values, without publishing child output.
    name = re.escape(case.test)
    tests = re.findall(r"^test (\S+) \.\.\. (\w+)$", text, re.M)
    summaries = re.findall(r"^test result: (.+)$", text, re.M)
    if code and not tests:
        return "build-or-runner-error"
    if text.count("running 1 test\n") != 1 or len(summaries) != 1:
        return "missing-or-ambiguous"
    counts = "0 ignored; 0 measured; "
    if (code == 0 and tests == [(case.test, "ok")]
            and summaries[0].startswith("ok. 1 passed; 0 failed; " + counts)):
        return "passed"
    panic = (rf"^thread '{name}'(?: \(\d+\))? panicked at {re.escape(case.source)}:{line}:\d+:\n"
             rf"{re.escape(case.panic)}$")
    if (code == 101 and tests == [(case.test, "FAILED")]
            and summaries[0].startswith("FAILED. 0 passed; 1 failed; " + counts)
            and text.count(" panicked at ") == 1 and re.search(panic, text, re.M)):
        return "assertion"
    return "unexpected-failure"


def execute(root, cargo, case, line, jobs, mutant):
    if case == PREVIEW:
        source = Path(case.source)
        args = argparse.Namespace(jobs=jobs, source=[source], profile="phone", test=case.test)
        return ios_proof.run(root, cargo, args, mutant, {}, required_assertion=(source.name, line))
    env = {k: os.environ[k] for k in ("PATH", "HOME", "USER", "TMPDIR", "CARGO_HOME", "RUSTUP_HOME")
           if k in os.environ}
    proc = subprocess.run(
        ["cargo", "test", "--frozen", "--target-dir", cargo, "--color", "never", "-j", str(jobs),
         "-p", "homefellow-core", "--lib", "--", "--exact", case.test],
        cwd=root, env=dict(env, RUSTUP_AUTO_INSTALL="0"), capture_output=True, text=True, timeout=600)
    return classify_rust(case, line, proc.returncode, proc.stdout)


def verify(args, report):
    cases = [PREVIEW] if args.ios else [UNDO, RETRY]
    cache = "mutations-ios" if args.ios else "mutations-rust"
    with ios_proof.workspace(args.warm, cache_name=cache) as work:
        root = work.resolve() / "source"
        cargo = work.parent / "cargo" if args.warm else work / "cargo"
        snapshot(root, args.ios)
        lines = {c: assertion_line(root, c) for c in cases}
        # Check all baselines on the unmodified build before changing one input at a time.
        for case in cases:
            result = execute(root, cargo, case, lines[case], args.jobs, False)
            report[case.name] = {"test": case.test, "baseline": result}
            if result != "passed":
                return 2
        status = 0
        for case in cases:
            path = root / case.path
            source = path.read_text()
            path.write_text(source.replace(case.original, case.changed))
            try:
                result = execute(root, cargo, case, lines[case], args.jobs, True)
            finally:
                path.write_text(source)
            report[case.name]["mutation"] = {"passed": "survived", "assertion": "caught"}.get(result, result)
            if result == "passed":
                status = 1
            elif result != "assertion":
                return 2
        return status


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ios", action="store_true", help="Run the preview author check instead of Rust")
    parser.add_argument("--warm", action="store_true", help="Retain private Cargo outputs between runs")
    parser.add_argument("--jobs", type=int, default=3)
    args = parser.parse_args()
    if args.jobs < 1:
        parser.error("--jobs must be positive")
    if args.ios:
        for tool in ("xcodegen", "xcodebuild", "xcrun"):
            if not shutil.which(tool):
                print(json.dumps({"error": "missing-" + tool}))
                return 2
    # Xcode diagnostics and simulator logs can contain private information.
    start = time.monotonic()
    report = {}
    status = 2
    with os.fdopen(os.dup(1), "w") as output, open(os.devnull, "w") as quiet:
        os.dup2(quiet.fileno(), 1)
        os.dup2(quiet.fileno(), 2)
        try:
            status = verify(args, report)
        except ios_proof.ProofError as error:
            report["error"] = str(error)
        except (OSError, subprocess.SubprocessError, ValueError, KeyError, IndexError, RuntimeError):
            report["error"] = "infrastructure-error"
        report["seconds"] = round(time.monotonic() - start, 2)
        print(json.dumps(report, sort_keys=True), file=output)
    return status


if __name__ == "__main__":
    sys.exit(main())
