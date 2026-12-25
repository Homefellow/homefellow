#!/usr/bin/env python3
"""Record and exercise Homefellow test writers from the reviewed source line."""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
from fixtures import ci_run
from recovery import Phone, digest
import households as homes

PLAN = HERE / "upgrade-plan.json"
SCHEMA_ONE = ROOT / "crates/core/tests/fixtures/v1.0-baseline.sqlite"
BACKUP_ONE = ROOT / "crates/protocol/tests/fixtures/v1.0-backup.hfbackup"
DEBUG = Path(os.environ.get("CARGO_TARGET_DIR") or ROOT / "target").resolve() / "debug"
CLI = DEBUG / "homefellow-cli"
SERVER = DEBUG / "homefellow-mailbox"


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


def ancestor(earlier, later):
    if (not re.fullmatch("[a-f0-9]{40}", earlier) or earlier == later
            or git("rev-parse", earlier + "^{commit}") != earlier
            or subprocess.run(["git", "merge-base", "--is-ancestor", earlier, later], cwd=ROOT).returncode):
        raise ValueError("Expected a complete, strictly earlier source commit")


def unique(pairs):
    if len(pairs) != len(dict(pairs)):
        raise ValueError("Duplicate upgrade plan field")
    return dict(pairs)


def plan(path, version, field):
    data = json.loads(path.read_text(), object_pairs_hook=unique)
    if (set(data) != {"version", field, "schema_one", "backup_one"}
            or type(data["version"]) is not int or data["version"] != version
            or data["schema_one"] != digest(SCHEMA_ONE) or data["backup_one"] != digest(BACKUP_ONE)):
        raise ValueError("Unexpected upgrade plan or changed frozen format fixture")
    return data[field]


def first_release(version):
    if any(key in os.environ for key in ("HF_DEVELOPMENT_PLAN", "HF_PREVIOUS_CLI", "HF_PREVIOUS_SHA256")):
        raise ValueError("A configured predecessor precludes a first-release run")
    if plan(PLAN, 2, "first_release") != version:
        raise ValueError("First release is limited to the reviewed version")
    if git("rev-parse", "--is-shallow-repository") != "false" or git("tag", "--list", "v[0-9]*"):
        raise ValueError("First release requires complete history and no existing release tags")


def development_plan():
    if not os.environ.get("HF_DEVELOPMENT_PLAN"):
        raise ValueError("Set HF_DEVELOPMENT_PLAN to the reviewed development plan")
    return Path(os.environ["HF_DEVELOPMENT_PLAN"]).resolve(strict=True)


def baseline():
    writer = plan(development_plan(), 1, "development")
    if set(writer) != {"revision", "tree", "behavior"}:
        raise ValueError("Incomplete or unexpected development writer fields")
    rev = writer["revision"]
    ancestor(rev, git("rev-parse", "HEAD"))
    if git("rev-parse", rev + "^{tree}") != writer["tree"] or writer["behavior"] != "before-reference-fixes":
        raise ValueError("Wrong development writer tree or unsupported behavior boundary")
    return writer


def source(revision):
    def constant(path, symbol):
        line, = re.findall(rf"^pub const {symbol}: \w+ = (\d+);", git("show", revision + ":" + path), re.M)
        return int(line)

    formats = dict(schema=constant("crates/core/src/sql.rs", "SCHEMA_VERSION"),
                   rules=constant("crates/protocol/src/lib.rs", "RULES_VERSION"),
                   protocol=constant("crates/protocol/src/mailbox.rs", "PROTOCOL_VERSION"),
                   bundle=constant("crates/protocol/src/bundle.rs", "BUNDLE_FORMAT"),
                   backup=constant("crates/protocol/src/copy.rs", "COPY_FORMAT"),
                   journal_blob=git("rev-parse", revision + ":crates/commands/src/journal.rs"))
    return dict(revision=revision, tree=git("rev-parse", revision + "^{tree}"),
                version=git("show", revision + ":VERSION"), formats=formats)


def current():
    if git("status", "--porcelain", "--untracked-files=no"):
        raise ValueError("Historical results require a clean source tree")
    return source(git("rev-parse", "HEAD"))


def build():
    subprocess.run(["cargo", "build", "--locked", "-p", "homefellow-cli", "-p", "homefellow-mailbox",
                    "--features", "homefellow-ffi/ask-agent"], cwd=ROOT, check=True)


def verify_formats(binary, expected):
    """An executable from a warm Cargo cache can disagree with its checkout."""
    with tempfile.TemporaryDirectory(prefix="rivera-formats-") as tmp:
        phone = Phone(binary, Path(tmp) / "empty")
        status = phone("status")
        with phone.database() as db:
            schema, = db.execute("PRAGMA user_version").fetchone()
    actual = (schema, status["rules_version"])
    wanted = (expected["schema"], expected["rules"])
    if actual != wanted:
        raise ValueError(f"CLI schema and rules {actual} differ from source {wanted}. "
                         "Rebuild in a separate CARGO_TARGET_DIR.")


def previous(work):
    pin = baseline()
    revision, checksum = (work / "previous").read_text().splitlines()
    writer = work / "target/debug/homefellow-cli"
    if revision != pin["revision"] or digest(writer) != checksum:
        raise ValueError("Earlier build does not match its revision and SHA-256")
    origin = source(revision)
    verify_formats(writer, origin["formats"])
    return writer, dict(source=origin, cli=checksum, toolchain=(work / "rustc").read_text(),
                        behavior=pin["behavior"])


def save(store, writer, meta, artifacts):
    if ROOT in [store.resolve(), *store.resolve().parents]:
        raise ValueError("Keep the private archive outside the repository")
    store.mkdir(parents=True, exist_ok=True, mode=0o700)
    if not re.fullmatch(r"[a-z0-9][a-z0-9.-]*", meta["behavior"]):
        raise ValueError("Give this behavior boundary a short name")
    cases = homes.capture(store, writer, SERVER)
    record = dict(version=1, kind="test-cli", writer=meta, artifacts=artifacts, cases=cases)
    # Prove the archived images are complete with the original writer before indexing them.
    check_cases(store, record, [(writer, meta["source"]["formats"]["schema"])])
    return homes.put(store, (json.dumps(record, indent=2, sort_keys=True) + "\n").encode())


def check_cases(store, record, readers):
    if set(record["cases"]) != set(homes.CASES):
        raise ValueError("Missing or unexpected fixture")
    results = {}
    for name in homes.CASES:
        case = record["cases"][name]
        results[name] = homes.compare(
            lambda folder: homes.restore(store, name, case, folder),
            lambda folder, binary, schema: homes.check(folder, name, case, binary, schema),
            readers, setup_server=SERVER if name == "empty" else None)
    return results


def select(writers):
    """Oldest, previous and both sides of every supported transition, once each."""
    if not writers:
        raise ValueError("No supported writer")
    chosen = {0, len(writers) - 1}
    for i, (left, right) in enumerate(zip(writers, writers[1:])):
        if left["behavior"] != right["behavior"] or left["source"]["formats"] != right["source"]["formats"]:
            chosen.update((i, i + 1))
    return sorted(chosen)


def read_record(store, key, binary):
    record = json.loads(homes.get(store, key))
    meta = record["writer"]
    revision = meta["source"]["revision"]
    if (record["version"] != 1 or record["kind"] != "test-cli" or not meta["behavior"]
            or not meta["toolchain"].strip() or not re.fullmatch("[a-f0-9]{40}", revision)
            or meta["source"] != source(revision) or meta["cli"] != digest(binary)):
        raise ValueError("Invalid release record or changed writer")
    if set(record["cases"]) != set(homes.CASES):
        raise ValueError("Incomplete fixture set")
    for name, case in record["cases"].items():
        homes.validate(name, case)
        for blob in case["files"].values():
            homes.get(store, blob)
    return record


def checked_records(store, inputs, candidate):
    records = []
    for key, binary in inputs:
        record = read_record(store, key, binary)
        meta = record["writer"]
        revision = meta["source"]["revision"]
        ancestor(revision, candidate["revision"])
        if records:
            ancestor(records[-1]["writer"]["source"]["revision"], revision)
        if meta["cli"] == candidate["cli"]:
            raise ValueError("Identical earlier and candidate CLI")
        verify_formats(binary, meta["source"]["formats"])
        records.append(record)
    return records


def trial(store, inputs, candidate):
    records = checked_records(store, inputs, candidate)
    writers = [r["writer"] for r in records]
    steps = [(Path(path), meta["source"]["formats"]["schema"]) for (_, path), meta in zip(inputs, writers)]
    steps.append((CLI, candidate["formats"]["schema"]))
    results = {}
    for index in select(writers):
        key, _ = inputs[index]
        results[key] = check_cases(store, records[index], steps[index + 1:])
        print("PASS", key, "empty, lived-in and interrupted, through", len(steps) - index - 1, "reader(s)")
    return dict(writers=writers, order=[key for key, _ in inputs], results=results)


def candidate():
    origin = current()
    verify_formats(CLI, origin["formats"])
    return dict(**origin, cli=digest(CLI), mailbox=digest(SERVER))


FIRST_CHECKS = [
    "interrupted-send", "private-screen", "scripted-ask", "node-restart",
    "offline-restart", "jpeg", "replay", "undo", "source-loss-recovery",
    "keyless-refusal", "rejected-mismatched-journal", "schema-one",
    "frozen-backup", "future-rules-refusal",
]


def format_tests():
    for package, suite, case in (
        ("protocol", "v1_kat", "opens_and_verifies_frozen_v1_backup_fixture_offline_and_with_removed_maker"),
        ("ffi", "open_versions", "unsupported_rules_refuse_before_opening_the_journal"),
    ):
        result = subprocess.check_output(
            ["cargo", "test", "--locked", "--no-default-features", "-p", "homefellow-" + package,
             "--test", suite, "--", "--exact", case, "--format", "pretty", "--color", "never"],
            text=True, cwd=ROOT)
        print(result)
        if result.splitlines().count(f"test {case} ... ok") != 1:
            raise ValueError("Missing frozen format or refusal test: " + case)


def initial(receipt):
    if receipt.exists():
        raise ValueError("Choose a new first-release receipt path")
    origin = current()
    first_release(origin["version"])
    run = ci_run(origin["revision"])
    print("First release. No shipped predecessor. Testing independent copies of this build.", flush=True)
    format_tests()
    subprocess.run([ROOT / "scripts/test-household.sh", "extended"], cwd=ROOT, check=True)
    reader = candidate()
    schema = reader["formats"]["schema"]
    with tempfile.TemporaryDirectory(prefix="rivera-first-") as tmp:
        store = Path(tmp)
        cases = homes.capture(store, CLI, SERVER)
        homes.reject_mismatched_journal(store, cases, CLI, schema)
        results = check_cases(store, dict(cases=cases), [(CLI, schema)])
        frozen = homes.schema_one(SCHEMA_ONE, [(CLI, schema)])
    if origin != current() or reader != candidate():
        raise ValueError("Changed candidate during first-release tests")
    first_release(origin["version"])
    record = dict(version=1, kind="first-release-cli", predecessor=None, run=run,
                  plan=digest(PLAN), candidate=reader, node=digest(DEBUG / "homefellow-node"),
                  schema_one=frozen, fixtures=results, passed=FIRST_CHECKS)
    with receipt.open("x") as out:
        json.dump(record, out, indent=2, sort_keys=True)
    summary = "First-release CLI passed. No shipped predecessor, historical upgrade or signed install tested."
    print(summary)
    if "GITHUB_STEP_SUMMARY" in os.environ:
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a") as out:
            print(summary, file=out)


def historical(work):
    if (work / "upgrade.json").exists():
        raise ValueError("Keep the existing upgrade.json elsewhere before reusing the build")
    writer, meta = previous(work)
    revision = current()["revision"]
    run = ci_run(revision)
    subprocess.run([ROOT / "scripts/test-household.sh", "extended"], cwd=ROOT, check=True,
                   env=dict(os.environ, HF_PREVIOUS_CLI=str(writer), HF_PREVIOUS_SHA256=meta["cli"]))
    reader = candidate()
    if reader["revision"] != revision or digest(writer) != meta["cli"] or reader["cli"] == meta["cli"]:
        raise ValueError("Changed build or identical reader")
    subprocess.run([sys.executable, "-IB", HERE / "ontology.py", "--previous", writer,
                    "--candidate", CLI, "--mailbox", SERVER], check=True)
    with tempfile.TemporaryDirectory(prefix="rivera-archive-") as tmp:
        store = Path(tmp)
        key = save(store, writer, meta, {})
        homes.reject_mismatched_journal(store, json.loads(homes.get(store, key))["cases"],
                                        CLI, reader["formats"]["schema"])
        cases = trial(store, [(key, writer)], reader)
        frozen = homes.schema_one(SCHEMA_ONE, [(writer, meta["source"]["formats"]["schema"]),
                                                (CLI, reader["formats"]["schema"])])
    baseline()
    receipt = dict(version=1, kind="development-cli", revision=revision, run=run,
                   plan=digest(development_plan()), candidate=reader, node=digest(DEBUG / "homefellow-node"),
                   schema_one=dict(sha256=digest(SCHEMA_ONE), results=frozen),
                   fixtures=cases, peers=["previous", "candidate"],
                   passed=["interrupted-send", "private-screen", "scripted-ask", "node-restart",
                           "offline-upgrade", "jpeg", "replay", "undo", "source-loss-recovery",
                           "four-reference-pairings", "rejected-mismatched-journal"])
    with (work / "upgrade.json").open("x") as out:
        json.dump(receipt, out, indent=2, sort_keys=True)
    summary = (
        "### Historical household checks passed (development CLI)\n\n"
        f"- Earlier writer `{meta['source']['revision']}` · SHA-256 `{meta['cli']}`\n"
        f"- Candidate `{revision}` · SHA-256 `{reader['cli']}`\n"
        "- Schema one opened directly and through the earlier writer. "
        "Empty, lived-in and interrupted copies reopened. Mismatched journals were rejected.\n"
        "- Both peer versions, delivery retry, four relationship pairings, private views, "
        "photos, Ask, hub restart, recovery and Undo passed.\n"
        "- No signed install or distributed predecessor tested.\n")
    print(summary)
    if "GITHUB_STEP_SUMMARY" in os.environ:
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a") as out:
            out.write(summary)


def artifacts(pairs):
    hashes = {name: digest(Path(path)) for name, path in pairs}
    if len(hashes) != len(pairs):
        raise ValueError("Use distinct package labels")
    return hashes


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("baseline")
    commands.add_parser("first-release").add_argument("receipt", type=Path)
    commands.add_parser("historical").add_argument("work", type=Path)
    capture = commands.add_parser("capture")
    capture.add_argument("store", type=Path)
    source_choice = capture.add_mutually_exclusive_group(required=True)
    source_choice.add_argument("--previous", type=Path, help="reviewed development build directory")
    source_choice.add_argument("--behavior", help="behavior generation of this clean checkout")
    audit = commands.add_parser("audit")
    audit.add_argument("store", type=Path)
    audit.add_argument("--record", nargs=2, required=True, metavar=("SHA256", "CLI"))
    for command in (capture, audit):
        command.add_argument("--artifact", nargs=2, action="append", default=[], metavar=("LABEL", "PATH"))
    verify = commands.add_parser("verify")
    verify.add_argument("store", type=Path)
    verify.add_argument("--record", nargs=2, action="append", required=True, metavar=("SHA256", "CLI"))
    verify.add_argument("--receipt", type=Path, required=True)
    args = parser.parse_args()
    if not __debug__:
        parser.error("Enable assertions")
    if args.command == "baseline":
        print(baseline()["revision"])
    elif args.command == "first-release":
        initial(args.receipt)
    elif args.command == "historical":
        historical(args.work.resolve())
    elif args.command == "capture":
        current()
        build()
        if args.previous:
            writer, meta = previous(args.previous)
        else:
            writer = CLI
            tools = "".join(subprocess.check_output(cmd, text=True, cwd=ROOT)
                            for cmd in (["rustc", "-Vv"], ["cargo", "-V"]))
            origin = current()
            verify_formats(CLI, origin["formats"])
            meta = dict(source=origin, cli=digest(CLI), toolchain=tools, behavior=args.behavior)
        print(save(args.store, writer, meta, artifacts(args.artifact)))
    elif args.command == "audit":
        key, binary = args.record
        record = read_record(args.store, key, Path(binary))
        if artifacts(args.artifact) != record["artifacts"]:
            raise ValueError("Missing, changed or unexpected packages")
        print("PASS release record, writer, fixture and package hashes", key)
    else:
        current()
        build()
        reader = candidate()
        records = [(key, Path(path).resolve()) for key, path in args.record]
        report = trial(args.store, records, reader)
        for key, binary in records:
            if key in report["results"]:
                flags = ["--previous", binary, "--candidate", CLI, "--mailbox", SERVER]
                subprocess.run([sys.executable, "-IB", HERE / "upgrade.py", *flags, "--peer", binary], check=True)
                subprocess.run([sys.executable, "-IB", HERE / "recovery.py", *flags], check=True)
        with args.receipt.open("x") as out:
            json.dump(dict(version=1, kind="retained-cli", candidate=reader, fixtures=report,
                           passed=["previous-peer", "source-loss-recovery"]), out, indent=2, sort_keys=True)


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, TypeError, OSError, subprocess.CalledProcessError) as error:
        sys.exit(f"Household verification failed: {error}")
