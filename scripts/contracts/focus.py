"""Explain the CI selection and optionally run one narrow edit check."""
import argparse
import os
from pathlib import Path
import re
import shlex
import subprocess
import sys
import time
import xml.etree.ElementTree as ET

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ci

ROOT = Path(__file__).resolve().parents[2]
RULE = {
    "assets/lists/appliance-care.json",
    "crates/core/src/home/appliance.rs",
    "crates/core/src/tests/adding.rs",
}
ADAPTER = {
    "crates/commands/src/home.rs",
    "crates/ffi/tests/fixtures/appliance.json",
    "crates/ffi/tests/maintenance.rs",
}
RUST = {
    "rule": ("core", ["--lib"], [
        "tests::adding::appliance_estimates_cover_every_interval_from_a_leap_year_month_end",
        "tests::adding::appliance_review_rechecks_date_parts_and_steps_then_saves_once_with_undo",
    ]),
    "adapter": ("ffi", ["--test", "maintenance"], [
        "appliance_plans_match_all_editor_examples_without_making_a_change",
    ]),
    "contract": ("commands", ["--test", "compiled"], [
        "the_offline_manifest_matches_the_compiler",
        "every_original_refusal_is_still_understood",
        "native_and_browser_writers_match_the_independent_export_fixture",
    ]),
    "ask-review": ("core", ["--features", "agent", "--lib"], [
        "ask::tests::reviewed_days_keep_the_last_visible_day_across_edits",
        "ask::tests::a_pending_all_day_addition_from_an_earlier_chat_shows_the_full_range",
        "ask::tests::task_additions_do_not_drop_a_person_or_truncate_a_due_date",
        "ask::tests::automatic_additions_never_include_calendar_events_even_with_an_override",
    ]),
    "booking": ("ffi", ["--features", "ask-agent", "--test", "screens"], [
        "booking_a_reviewed_round_adds_the_event_and_appointment_together",
        "ineffective_new_bookings_preserve_the_existing_round_and_calendar",
        "linking_a_moved_appointment_checks_the_selected_start_and_round",
    ]),
    "schema": ("core", ["--lib"], [
        "tests::v1_baseline::opens_frozen_v1_baseline_and_preserves_all_rows_and_rebuilds",
        "sql::tests::upgrade_survives_process_exit_at_each_boundary",
    ]),
    "grocery-sync": ("sim", ["--test", "all"], [
        "properties::grocery_retries",
    ]),
    "grocery-trip": ("sim", ["--test", "grocery_scenario"], ["shared_scenario"]),
    "undo": ("sim", ["--test", "undo_model"], [
        "model::all_reachable_states",
        "model::shortest_counterexamples",
        "store_matches_each_local_transition",
    ]),
}
ANDROID = "org.homefellow.app.core.NativeWireTest"
ANDROID_CASE = "completeExchanges"
REPORT = Path(f"apps/android/app/build/test-results/testDebugUnitTest/TEST-{ANDROID}.xml")
APPLE_CASES = {
    "editorsKeepIndependentNotesAndNeverInheritAReadingFromARepeat",
    "aChangeToTheDateOrWorkDropsTheSelection",
}
COMMANDS = {
    "android": [["scripts/test.sh", "android", "--tests", ANDROID + "." + ANDROID_CASE]],
    "apple": [["swift", "test", "--package-path", "apps/apple", "--filter", "VisitTests"]],
    "mutations": [["python3", "-IB", "tools/verification/mutations/run.py", "--warm"]],
    "grocery-clients": [
        ["cargo", "build", "--locked", "--offline", "-p", "homefellow-cli", "-p", "homefellow-mailbox"],
        ["python3", "-IB", "tools/verification/scenarios/groceries.py", "-v"],
    ],
    "grocery-browser": [
        ["npm", "--prefix", "apps/web", "run", "build"],
        ["node", "tools/verification/scenarios/browser.mjs"],
    ],
    "preview-author": [["python3", "-IB", "tools/verification/mutations/run.py", "--ios", "--warm"]],
    **{name: [["npm", "--prefix", "apps/web", "run", "build"],
              ["npm", "--prefix", "apps/web", "run", "test:smoke", "--", name]]
       for name in ("entry", "visit")},
    "guards": [["scripts/check-contracts.sh"]],
    **{name: [["cargo", "test", "--locked", "-p", "homefellow-" + package, *target,
               "--", "--exact", "--format=pretty", "--color=never", *tests]]
       for name, (package, target, tests) in RUST.items()},
}


def resolve(base):
    return subprocess.check_output([
        "git", "rev-parse", "--verify", "--end-of-options", (base or "HEAD") + "^{commit}",
    ]).decode().strip()


def inputs(paths, revision, *, include_new=False):
    if paths:
        options = ["--cached", "--others", "--exclude-standard"] if include_new else []
        names = subprocess.check_output(
            ["git", "--literal-pathspecs", "ls-files", *options, "-z", "--", *paths]
        )
        tracked = {os.fsdecode(p) for p in names.split(b"\0") if p}
        if set(paths) != tracked:
            problem = "unknown or ignored file" if include_new else "not a tracked file"
            raise ValueError(problem + " at the repository root: " + repr(set(paths) - tracked))
        return sorted(tracked)
    changed = ci.changed(revision)
    new = subprocess.check_output(["git", "ls-files", "--others", "--exclude-standard", "-z"])
    return sorted(set(changed) | {os.fsdecode(p) for p in new.split(b"\0") if p})


def suggestions(paths):
    # Edit shortcuts are additive. Only ci.select decides PR job coverage.
    checks = {"guards"}
    for path in paths:
        if path == "crates/ffi/tests/fixtures/exchanges.json" or (
            path.startswith("apps/android/app/src/")
            and path.endswith(("/WireModels.kt", "/WireShape.kt", "/NativeWireTest.kt"))
        ):
            checks.add("android")
        if path.startswith("apps/apple/") and path.endswith(
            ("/VisitTests.swift", "/Visit.swift", "/DateDraft.swift", "/ServiceForm.swift")
        ):
            checks.add("apple")
        if path in RULE or path in {"apps/web/ui/entry.ts", "apps/web/ui/applianceCare.ts",
                                    "apps/web/ui/additionActions.ts", "apps/web/tests/entry.spec.ts"}:
            checks.add("entry")
        if path in {"apps/web/ui/service.tsx", "apps/web/tests/service.spec.ts",
                    "apps/web/ui/contracts/serviceDelivery.ts", "apps/web/ui/contracts/serviceReceipt.ts"}:
            checks.add("visit")
        if path in {
            "crates/core/src/ask/proposals.rs", "crates/core/src/ask/proposals/review.rs",
            "crates/core/src/ask/setting.rs", "crates/core/src/ask/pending.rs", "crates/core/src/ask/tests.rs",
            "crates/ffi/tests/ask_cards.rs", "crates/commands/examples/contract/boundary/ask.rs",
        }:
            checks.add("ask-review")
        if path in {
            "crates/core/src/todos.rs", "crates/core/src/rounds.rs", "crates/core/src/calendar/crud.rs",
            "crates/core/src/tests/event_edits.rs", "crates/ffi/tests/screens.rs",
            "crates/sim/tests/all/family_features.rs",
        }:
            checks.add("booking")
        if path in RULE:
            checks.add("rule")
        if path in RULE | ADAPTER:
            checks.add("adapter")
        if path.startswith(("crates/commands/", "scripts/contracts/")) or path == "docs/ffi.md":
            checks.add("contract")
        if path in {"crates/core/src/sql.rs", "crates/core/src/schema.rs", "docs/schema.md",
                    "crates/core/src/tests/v1_baseline.rs"}:
            checks.add("schema")
        if path in {"crates/core/src/apply.rs", "crates/core/src/store.rs", "crates/core/src/sync.rs",
                    "crates/core/src/save.rs", "crates/protocol/src/winner.rs"}:
            checks.update(("grocery-sync", "undo"))
        if path in {"crates/core/src/family_lists.rs", "crates/sim/tests/all/properties.rs",
                    "apps/ios/Core/HomeStore.swift", "apps/ios/Tests/DevicePairTests.swift",
                    "apps/ios/Tests/TodayMountedTests.swift"}:
            checks.add("grocery-sync")
        if path in {"crates/core/src/family_lists.rs", "crates/sim/tests/grocery_scenario.rs",
                    "crates/core/src/sync.rs", "crates/core/src/apply.rs"}:
            checks.add("grocery-trip")
        if path in {"tools/verification/scenarios/groceries.json", "tools/verification/scenarios/groceries.py"}:
            checks.update(("grocery-trip", "grocery-clients"))
        if path in {"tools/verification/scenarios/groceries.json", "tools/verification/scenarios/browser.mjs"}:
            checks.add("grocery-browser")
        if path in {"crates/core/src/todos.rs", "crates/sim/tests/undo_model.rs",
                    "tools/verification/model/undo.rs"}:
            checks.add("undo")
        if path in {"crates/core/src/apply.rs", "crates/core/src/sending.rs", "crates/core/src/tests/promises.rs",
                    "crates/core/src/tests/sending.rs", "tools/verification/mutations/run.py"}:
            checks.add("mutations")
        if path in {"apps/ios/Core/Preview/PreviewRunner.swift", "apps/ios/Tests/HouseholdRouteMountedTests.swift",
                    "tools/verification/mutations/run.py", "tools/harness/ios_proof.py"}:
            checks.add("preview-author")
    return checks


def choose(paths, wanted):
    checks = suggestions(paths)
    if wanted and wanted not in checks:
        raise ValueError(f"{wanted!r} not selected for these inputs, available: {sorted(checks)}")
    return checks


def rust_results(output, names):
    actual = re.findall(r"^test (\S+) \.\.\. ok$", output, re.M)
    summary = f"test result: ok. {len(names)} passed; 0 failed; 0 ignored;"
    if not names or sorted(actual) != sorted(names) or summary not in output:
        raise ValueError(f"expected {names}, passed {actual}. Check renamed, ignored or filtered tests.")


def report_version(path):
    if path.is_file():
        stat = path.stat()
        return stat.st_ino, stat.st_mtime_ns, stat.st_ctime_ns
    return None


def android_results(path, previous):
    current = report_version(path)
    if current is None or current == previous:
        raise ValueError("missing or unchanged Gradle result, expected a fresh JVM test")
    root = ET.parse(path).getroot()
    cases = root.findall("testcase")
    if (root.get("name") != ANDROID or root.get("tests") != "1" or len(cases) != 1
            or cases[0].get("classname") != ANDROID
            or cases[0].get("name") != ANDROID_CASE or len(cases[0])
            or any(root.get(key) != "0" for key in ("skipped", "errors", "failures"))):
        raise ValueError(f"expected one successful {ANDROID}.{ANDROID_CASE}")


def apple_results(output):
    passed = re.findall(r"Test (\w+)\(\) passed after", output)
    if sorted(passed) != sorted(APPLE_CASES) or "Test run with 2 tests in 1 suite passed" not in output:
        raise ValueError(f"missing Swift Testing results for VisitTests: {passed}")


def grocery_results(output):
    passed = re.findall(r"^test_shared_scenario \(__main__\.Groceries\.test_shared_scenario\) \.\.\. ok$",
                        output, re.M)
    if len(passed) != 1 or not output.rstrip().endswith("\nOK"):
        raise ValueError("Expected the complete two-client grocery scenario to pass exactly once")


def run(name):
    if name == "grocery-sync" and "HF_GROCERY_TRACE" in os.environ:
        raise ValueError("Unset HF_GROCERY_TRACE for generation. Use the printed Cargo command for one replay.")
    start = time.monotonic()
    previous = report_version(REPORT) if name == "android" else None
    for cmd in COMMANDS[name]:
        print("Running", shlex.join(cmd), flush=True)
        lines = []
        with subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True) as child:
            for line in child.stdout:
                print(line, end="", flush=True)
                lines.append(line)
        if child.returncode:
            raise subprocess.CalledProcessError(child.returncode, cmd)
        if name in RUST:
            rust_results("".join(lines), RUST[name][2])
        elif name == "android":
            android_results(REPORT, previous)
        elif name == "apple":
            apple_results("".join(lines))
        elif name == "grocery-clients" and cmd == COMMANDS[name][-1]:
            grocery_results("".join(lines))
        elif name == "grocery-browser" and cmd == COMMANDS[name][-1]:
            if sum(line.startswith("PASS browser WASM · 7 checkpoints,") for line in lines) != 1:
                raise ValueError("Expected one complete browser grocery scenario")
    print(f"Passed {name} in {time.monotonic() - start:.2f}s. Other jobs have not run.")


def main():
    os.chdir(ROOT)
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--path", action="append", help="simulate one tracked file (repeatable)")
    mode.add_argument("--base", help="compare the working tree, including new files, to this commit (default HEAD)")
    parser.add_argument("--run", choices=sorted(COMMANDS), help="execute one suggested edit check")
    args = parser.parse_args()
    base = resolve(args.base)
    paths = inputs(args.path, base)
    selected = ci.select(paths, base=base)
    checks = choose(paths, args.run)
    print("CI always runs changes, submissions, fast-gate and ci-status. Selected jobs follow the paths above.")
    for job, area in ci.JOBS.items():
        print(job, "selected" if area in selected else "excluded (no affected input)")
    print("Focused checks available for these inputs")
    if checks == {"guards"}:
        print("No named shortcut. Check scripts/test.sh verify --plan for changed specs and Swift tests.")
    for check in sorted(checks):
        for cmd in COMMANDS[check]:
            print(f"  --run {check}    {shlex.join(cmd)}")
    print("Broader local checks include scripts/test.sh dev and scripts/test.sh full. See CONTRIBUTING.md.")
    if args.run:
        run(args.run)
    else:
        print("Dry run. No checks executed.")


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
