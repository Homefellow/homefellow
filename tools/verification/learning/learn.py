"""Suggest regression checks from deliberately confirmed local failures. Never run tests."""
import argparse
from collections import Counter, defaultdict
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import secrets
import stat
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "scripts/contracts"))
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import focus
import rust_focus

KINDS = ("regression", "test", "flake")
REASONS = ("product", "assertion", "fixture", "timing")
RUNNERS = {"rust": (1, 101), "xctest": (1, 65), "playwright": (1,)}
REVISION = re.compile("[a-f0-9]{64}")
RUST = {test: name for name, (_, _, tests) in focus.RUST.items() for test in tests}
RUST.update({
    "tests::promises::an_undo_that_arrives_before_its_entry_waits_for_it": "mutations",
    "tests::sending::replaying_calendar_sharing_does_not_undo_a_newer_choice": "mutations",
})
for case in rust_focus.CASES:
    RUST.setdefault(case, "rust-core")
TARGETS = {"HomefellowTests": "Tests", "HomefellowUITests": "UITests"}
XC = re.compile(r"Test Case '-\[(Homefellow(?:UI)?Tests)\.(\w+) (test\w+)\]' "
                r"(started|passed|failed|skipped)(?: \([0-9.]+ seconds?\))?\.")
WEB = re.compile(r"(apps/web/tests/[a-z0-9][a-z0-9-]*\.spec\.ts)@(chromium|webkit)#([0-9a-f]{20}-[0-9a-f]{20})")
SUMMARY = re.compile(r"test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored; "
                     r"0 measured; \d+ filtered out; finished in [\d.]+s")
ANSI = re.compile(r"\x1b\[[0-9;]*m")


def source_path(path):
    if not isinstance(path, str) or not re.fullmatch(r"(?:apps|assets|crates|services|tools|scripts)/[\w./-]{1,240}", path):
        return False
    file = ROOT / path
    return file.relative_to(ROOT).as_posix() == path and file.resolve() == file and file.is_file()


def replay(case):
    """Map an identifier to a current test. Do not turn log strings into shell commands."""
    if case in RUST:
        return "rust", case
    spec = WEB.fullmatch(case)
    if spec and source_path(spec[1]):
        return "playwright", spec[1]
    swift = re.fullmatch(r"(Homefellow(?:UI)?Tests)/([A-Za-z0-9_]+)/([A-Za-z0-9_]+)", case)
    if swift:
        target, suite, method = swift.groups()
        file = f"apps/ios/{TARGETS[target]}/{suite}.swift"
        if source_path(file):
            code = (ROOT / file).read_text()
            if re.findall(r"\bclass (\w+)\s*:\s*XCTestCase\b", code) == [suite] and re.search(
                rf"^\s*func {method}\(\)", code, re.M
            ) and method.startswith("test"):
                return "xctest", case
    return None


def browser(suites, runs, totals):
    for suite in suites:
        browser(suite.get("suites", []), runs, totals)
        for spec in suite["specs"]:
            for test in spec["tests"]:
                totals[test["status"]] += 1
                case = f"apps/web/tests/{spec['file']}@{test['projectName']}#{spec['id']}"
                results = test["results"]
                state = "ambiguous"
                if test["expectedStatus"] == "passed" and len(results) == 1 and results[0]["retry"] == 0:
                    status = results[0]["status"]
                    if status == "passed" and test["status"] == "expected":
                        state = "passed"
                    elif status in ("failed", "timedOut") and test["status"] == "unexpected":
                        state = "timeout" if status == "timedOut" else "failed"
                runs[case].append(state)


def unique_fields(pairs):
    result = dict(pairs)
    if len(result) != len(pairs):
        raise ValueError("Duplicate JSON field")
    return result


def results(path, signals=None, *, strict=False, runner=None, success=None):
    """Return a single outcome for each case. Never collapse a retry to a clean pass."""
    runs = defaultdict(list)
    with path.open(errors="replace") as log:
        if runner == "playwright" or (not runner and path.suffix == ".json"):
            report = json.load(log, object_pairs_hook=unique_fields)
            if report["errors"]:
                raise ValueError("Playwright reported a runner error")
            totals = Counter()
            browser(report["suites"], runs, totals)
            if strict and any(report["stats"][key] != totals[key] for key in ("expected", "unexpected", "flaky", "skipped")):
                raise ValueError("Mismatched Playwright summary")
            if success is not None and (totals["flaky"] or bool(totals["unexpected"]) == success):
                raise ValueError("Ambiguous Playwright result")
            if success and any(states != ["passed"] for states in runs.values()):
                raise ValueError("Incomplete Playwright repair evidence")
        else:
            current = None
            batch = Counter()
            pending = set()
            count = None
            finished = False
            for raw in log:
                line = ANSI.sub("", raw).strip()
                if strict and runner != "xctest" and (start := re.fullmatch(r"running (\d+) tests?", line)):
                    if count is not None or finished or batch:
                        raise ValueError("Multiple Rust attempts")
                    count = int(start[1])
                rust = re.fullmatch(r"test (\S+) \.\.\. (FAILED|ok|ignored(?:, .*)?)", line)
                if rust:
                    state = rust[2].split(",", 1)[0]
                    batch[state] += 1
                    if rust[1] in RUST:
                        runs[rust[1]].append({"FAILED": "failed", "ok": "passed", "ignored": "ambiguous"}[state])
                summary = SUMMARY.fullmatch(line)
                if strict and summary:
                    counts = [batch[state] for state in ("ok", "FAILED", "ignored")]
                    if counts != list(map(int, summary.groups()[1:])) or bool(counts[1]) != (summary[1] == "FAILED"):
                        raise ValueError("Mismatched Rust test summary")
                    if success and counts[1]:
                        raise ValueError("Another test failed during repair verification")
                    if count is not None and sum(counts) != count:
                        raise ValueError("Incomplete Rust results")
                    if runner:
                        if runner != "rust" or count is None or success == bool(counts[1]) or finished:
                            raise ValueError("Incomplete Rust run")
                        finished = True
                    count = None
                    batch.clear()
                xc = XC.fullmatch(line)
                if xc:
                    case = "/".join(xc.groups()[:3])
                    runs[case].append(xc[4])
                    pending.add(case)
                    current = case if xc[4] == "started" else None
                elif strict and (end := re.fullmatch(r"\*\* TEST(?: EXECUTE)? (SUCCEEDED|FAILED) \*\*", line)):
                    if success and end[1] != "SUCCEEDED":
                        raise ValueError("Another test failed during repair verification")
                    if runner:
                        if runner != "xctest" or success != (end[1] == "SUCCEEDED"):
                            raise ValueError("Mismatched XCTest run")
                        finished = True
                    for case in pending:
                        if success and runs[case] not in (["started", "passed"], ["started", "skipped"]):
                            raise ValueError("Inconsistent XCTest repair evidence")
                        expected = "passed" if end[1] == "SUCCEEDED" else "failed"
                        if runs[case] != ["started", expected]:
                            runs[case].append("ambiguous")
                    pending.clear()
                elif current and signals is not None:
                    if "Update NavigationAuthority bound path tried to update multiple times per frame" in line:
                        signals[current] = "navigation-updates-in-one-frame"
                    elif ": error: -[" in line and " failed" in line:
                        signals.setdefault(current, "assertion")
            if strict and (batch or pending or count is not None or (runner and not finished)):
                raise ValueError("Incomplete runner summary")
    outcomes = {}
    for case, states in runs.items():
        unique = len(states) == 1 or (len(states) == 2 and states[0] == "started")
        outcomes[case] = states[-1] if unique else "ambiguous"
    return outcomes


def inspect(log):
    failures = []
    signals = {}
    for case, outcome in results(log, signals).items():
        if outcome not in ("failed", "timeout"):
            continue
        identified = replay(case)
        if identified:
            runner, test = identified
            entry = dict(case=case, runner=runner, test=test, outcome=outcome)
            if runner == "rust":
                entry["check"] = RUST[test]
            if case in signals:
                entry["signal"] = signals[case]
            failures.append(entry)
    return failures


def directory(state, create=False):
    if state is None:
        home = Path(os.environ.get("XDG_STATE_HOME") or Path.home() / ".local/state")
        state = home / "homefellow/learning"
    path = Path(state).absolute()
    if path.is_symlink() or path.resolve().is_relative_to(ROOT):
        raise ValueError("Store hints outside the checkout in a private directory")
    if create:
        path.mkdir(mode=0o700, parents=True, exist_ok=True)
    if path.exists():
        private(path, stat.S_ISDIR)
    return path


def private(path, expected):
    info = path.lstat()
    if not expected(info.st_mode) or info.st_uid != os.getuid() or info.st_mode & 0o077:
        raise ValueError("Expected private, owner-only local state")


def confirm(before, after, case, paths, kind, *, state=None):
    if not replay(case) or kind not in KINDS or not paths or not all(map(source_path, paths)):
        raise ValueError("Select a supported test, a cause and existing repository source paths")
    if (results(before, strict=True).get(case) not in ("failed", "timeout")
            or results(after, strict=True, success=True).get(case) != "passed"):
        raise ValueError("Expected one failure and one clean pass for that exact case")
    folder = directory(state, create=True)
    # A repeated import overwrites one association instead of inflating a failure count.
    for path in paths:
        name = hashlib.sha256(f"{path}\0{case}".encode()).hexdigest()
        with tempfile.NamedTemporaryFile(dir=folder, mode="w", delete=False) as temp:
            json.dump(dict(path=path, case=case, kind=kind), temp)
        os.replace(temp.name, folder / f"{name}.json")


def source_id(root):
    """Identify checked-out bytes independently of HEAD, the index and the PR base."""
    root = Path(root).resolve()
    listed = subprocess.run(["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
                            cwd=root, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    if listed.returncode:
        raise ValueError("Cannot identify local sources")
    digest = hashlib.sha256()
    directories = set()
    for name in sorted(set(listed.stdout.split(b"\0")) - {b""}):
        path = root / os.fsdecode(name)
        if path.parent not in directories:
            if path.parent.resolve() != path.parent:
                raise ValueError("Linked source directory")
            directories.add(path.parent)
        try:
            info = path.lstat()
        except FileNotFoundError:
            continue  # Deleted files also disappear from the listing on commit.
        if stat.S_ISLNK(info.st_mode):
            content = b"link" + hashlib.sha256(os.fsencode(os.readlink(path))).digest()
        elif stat.S_ISREG(info.st_mode):
            # Same-size edits can share timestamps. Approval depends on the bytes.
            with path.open("rb") as file:
                content = b"file" + hashlib.file_digest(file, "sha256").digest()
        else:
            raise ValueError("Unsupported source entry")
        digest.update(name + b"\0" + content)
    return digest.hexdigest()


# One transaction for all failures in a run, or a repair and its approved
# mappings. Records stay private, separate from the original per-path hints.
def read_inbox(folder):
    ledger = folder / "inbox-v1"
    if not ledger.exists():
        return []
    private(ledger, stat.S_ISREG)
    rows = json.loads(ledger.read_bytes(), object_pairs_hook=unique_fields)
    if not isinstance(rows, list):
        raise ValueError("Invalid inbox")
    fields = {"id", "scope", "case", "before", "after", "before_source", "after_source",
              "outcome", "kind", "reason", "paths"}
    seen = set()
    for row in rows:
        if (not isinstance(row, dict) or row.keys() != fields
                or not all(isinstance(row[k], str) for k in ("id", "scope", "case", "before"))
                or not re.fullmatch("[a-f0-9]{16}", row["id"]) or row["id"] in seen
                or not REVISION.fullmatch(row["scope"]) or not REVISION.fullmatch(row["before"])
                or row["outcome"] not in ("failed", "timeout")
                or row["after"] is not None and (not isinstance(row["after"], str)
                                                  or not REVISION.fullmatch(row["after"])
                                                  or row["after"] == row["before"])
                or not isinstance(row["paths"], list) or not all(isinstance(p, str) for p in row["paths"])):
            raise ValueError("Invalid inbox record")
        seen.add(row["id"])
        before, after = row["before_source"], row["after_source"]
        if (any(s is not None and (not isinstance(s, str) or not REVISION.fullmatch(s)) for s in (before, after))
                or (after is not None) != (before is not None and row["after"] is not None)
                or after is not None and before == after):
            raise ValueError("Inconsistent source evidence")
        if row["kind"] is not None or row["reason"] is not None or row["paths"]:
            if row["kind"] not in KINDS or row["reason"] not in REASONS or not row["after"] or not row["paths"]:
                raise ValueError("Incomplete inbox resolution")
    return rows


def update(state, change, current):
    if state is None and (os.getenv("CI") or os.getenv("GITHUB_ACTIONS")):
        return []
    folder = directory(state, create=True)
    with os.fdopen(os.open(folder / "inbox.lock", os.O_RDWR | os.O_CREAT | os.O_NOFOLLOW, 0o600), "rb+") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        rows = read_inbox(folder)
        edited = change(rows)
        if not edited:
            return []
        with tempfile.NamedTemporaryFile(dir=folder, mode="w", delete=False) as temp:
            json.dump(rows, temp)
            temp.flush()
            os.fsync(temp.fileno())
        try:
            if not current():
                return []
            os.replace(temp.name, folder / "inbox-v1")
        finally:
            Path(temp.name).unlink(missing_ok=True)
    return [summary(row) for row in edited]


def scope():
    # Two worktrees can be exercising different fixes for the same case.
    return hashlib.sha256(os.fsencode(ROOT)).hexdigest()


def summary(row):
    status = "resolved" if row["kind"] else ("recheck" if row["after"] else "open")
    result = {k: row[k] for k in ("id", "before", "after", "kind", "reason", "outcome")}
    result["status"] = status
    target = replay(row["case"])
    if not target:
        result["next"] = "Check renamed or removed test against the reviewed source."
        return result
    runner, test = target
    result.update(runner=runner, case=row["case"], test=test)
    result["next"] = {
        "open": "Reproduce on the original build. Add a failing behavior check and verify the fix on a new revision.",
        "recheck": "Review both runs, confirm the cause and select source paths with resolve.",
        "resolved": "Recheck the behavior when editing an approved path.",
    }[status]
    return result


def inbox(*, state=None, include_resolved=False):
    return [summary(row) for row in read_inbox(directory(state))
            if row["scope"] == scope() and (include_resolved or not row["kind"])]


def observe(log, *, runner, exit_code, revision, source=None, expected=(), current=lambda: True, state=None):
    """Observe completed local attempts. Never classify, close or prioritize a failure automatically."""
    if (runner not in RUNNERS or type(exit_code) is not int or not REVISION.fullmatch(revision)
            or source is not None and (not isinstance(source, str) or not REVISION.fullmatch(source))
            or exit_code not in (0, *RUNNERS[runner])):
        raise ValueError("Expected a completed, identified verification run")
    if not current():
        return []
    try:
        path = Path(log)
        if path.is_symlink() or not path.is_file():
            raise ValueError
        outcomes = results(path, strict=True, runner=runner, success=exit_code == 0)
        wanted = set(expected)
        if runner == "playwright" and wanted and all(s.endswith(".spec.ts") for s in wanted):
            engines = defaultdict(set)
            for case in outcomes:
                match = WEB.fullmatch(case)
                if not match:
                    raise ValueError
                engines[Path(match[1]).name, match[3]].add(match[2])
            if {file for file, _ in engines} != {Path(s).name for s in wanted}:
                raise ValueError
            # Keep failures even if the other engine never finished. A
            # spec-level repair needs the same cases in both browsers.
            if not exit_code and any(pair != {"chromium", "webkit"} for pair in engines.values()):
                raise ValueError
        elif wanted and set(outcomes) != wanted:
            raise ValueError
        if not exit_code and wanted and any(v != "passed" for v in outcomes.values()):
            raise ValueError
    except (OSError, AttributeError, TypeError, KeyError, RuntimeError, ValueError):
        raise ValueError("Incomplete, unexpected or ambiguous test results") from None

    def record(rows):
        # Manual imports cannot resolve or overwrite an observed local run.
        opened = {r["case"]: r for r in rows if r["scope"] == scope() and not r["kind"]
                  and (r["before_source"] is None) == (source is None)}
        changed = []
        for case, outcome in outcomes.items():
            item = opened.get(case)
            if exit_code == 0:
                if (item and outcome == "passed" and item["before"] != revision and replay(case)
                        and (source is None or item["before_source"] != source)):
                    item.update(after=revision, after_source=source)
                    changed.append(item)
            elif outcome in ("failed", "timeout") and (target := replay(case)) and target[0] == runner:
                if not item:
                    item = dict(id=secrets.token_hex(8), case=case, scope=scope(), kind=None, reason=None, paths=[])
                    rows.append(item)
                item.update(before=revision, after=None, before_source=source, after_source=None, outcome=outcome)
                changed.append(item)
        return changed

    if not exit_code and not (directory(state) / "inbox-v1").exists():
        return []
    return update(state, record, current)


def resolve(incident, *, revision, kind, reason, paths, state=None):
    if kind not in KINDS or reason not in REASONS or not paths or not all(map(source_path, paths)):
        raise ValueError("Choose a cause and existing source paths")

    def approve(rows):
        for row in rows:
            if (row["scope"] == scope() and row["id"] == incident and not row["kind"]
                    and row["after"] and row["after"] == revision and replay(row["case"])):
                if row["after_source"] is not None and row["after_source"] != source_id(ROOT):
                    raise ValueError("Source changed since the successful check")
                row.update(kind=kind, reason=reason, paths=sorted(set(paths)))
                return [row]
        raise ValueError("No matching unresolved repair evidence")

    return update(state, approve, lambda: True)


def recommend(paths, *, state=None):
    """Return reviewed hints only. Invalid records raise ValueError. Deleted targets are ignored."""
    if state is None and (os.getenv("CI") or os.getenv("GITHUB_ACTIONS")):
        return []
    matches = {}
    wanted = set(map(str, paths))

    def consider(path, case, kind):
        if path in wanted and source_path(path):
            identified = replay(case)
            if identified:
                runner, test = identified
                matches[(path, case)] = dict(runner=runner, test=test, kind=kind, path=path)

    try:
        folder = directory(state)
        for file in folder.glob("*.json"):
            private(file, stat.S_ISREG)
            if file.stat().st_size > 4096:
                raise ValueError
            record = json.loads(file.read_bytes())
            if (not isinstance(record, dict) or record.keys() != {"path", "case", "kind"}
                    or not all(isinstance(v, str) for v in record.values()) or record["kind"] not in KINDS):
                raise ValueError
            consider(**record)
        for row in read_inbox(folder):
            if row["kind"]:
                for path in row["paths"]:
                    consider(path, row["case"], row["kind"])
    except (OSError, TypeError, RuntimeError, ValueError) as error:
        raise ValueError("Check local learning directory permissions and hint files") from error
    return sorted(matches.values(), key=lambda m: (KINDS.index(m["kind"]), m["test"], m["path"]))


def replay_commands(row):
    """Print argument lists from reviewed recipes. Never evaluate the original output."""
    test = row["test"]
    if row["runner"] == "rust":
        if RUST[test] == "rust-core":
            return [rust_focus.command([test])]
        return focus.COMMANDS[RUST[test]]
    if row["runner"] == "playwright":
        return [["npm", "--prefix", "apps/web", "run", "build"],
                ["npm", "--prefix", "apps/web", "run", "test:smoke", "--", "files", Path(test).name]]
    return [["xcodebuild", "test", "-project", "apps/ios/Homefellow.xcodeproj", "-scheme", "Homefellow",
             "-derivedDataPath", "apps/ios/build", "-destination", "platform=iOS Simulator,id=<UDID>",
             "-parallel-testing-enabled", "NO", "-only-testing:" + test]]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--state", type=Path, help="Private directory outside the repository")
    commands = parser.add_subparsers(dest="action", required=True)
    scan = commands.add_parser("inspect")
    scan.add_argument("log", type=Path)
    scan.add_argument("--replay", action="store_true", help="Include the supported reproduction commands")
    record = commands.add_parser("observe", help="Record one completed local run without approving it")
    record.add_argument("log", type=Path)
    record.add_argument("--runner", choices=RUNNERS, required=True)
    record.add_argument("--exit-code", type=int, required=True)
    record.add_argument("--revision", required=True)
    record.add_argument("--expected", action="append", default=[])
    pending = commands.add_parser("inbox", help="List unresolved local failures for this checkout")
    pending.add_argument("--all", action="store_true", help="Also show manually resolved cases")
    pending.add_argument("--replay", action="store_true", help="Include the supported reproduction commands")
    review = commands.add_parser("resolve")
    review.add_argument("id")
    review.add_argument("--revision", required=True)
    review.add_argument("--kind", required=True, choices=KINDS)
    review.add_argument("--reason", required=True, choices=REASONS)
    review.add_argument("--path", action="append", required=True)
    save = commands.add_parser("confirm")
    save.add_argument("before", type=Path)
    save.add_argument("after", type=Path)
    save.add_argument("--kind", required=True, choices=KINDS)
    save.add_argument("--test", required=True, help="case field from inspect")
    save.add_argument("--path", action="append", required=True)
    suggest = commands.add_parser("suggest")
    suggest.add_argument("paths", nargs="+")
    suggest.add_argument("--replay", action="store_true", help="Print suggested argument lists only")
    args = parser.parse_args()
    try:
        if args.action == "inspect":
            rows = inspect(args.log)
            if not rows:
                print("No supported unambiguous failure. This is not a pass.", file=sys.stderr)
                return 1
        elif args.action == "confirm":
            confirm(args.before, args.after, args.test, args.path, args.kind, state=args.state)
            rows = recommend(args.path, state=args.state)
        elif args.action == "observe":
            rows = observe(args.log, runner=args.runner, exit_code=args.exit_code,
                           revision=args.revision, expected=args.expected, state=args.state)
            if not rows:
                print("No eligible local evidence recorded.", file=sys.stderr)
                return 1
        elif args.action == "inbox":
            rows = inbox(state=args.state, include_resolved=args.all)
        elif args.action == "resolve":
            rows = resolve(args.id, kind=args.kind, reason=args.reason, paths=args.path,
                           revision=args.revision, state=args.state)
            if not rows:
                return 1
        else:
            rows = recommend(args.paths, state=args.state)
        if getattr(args, "replay", False):
            for row in rows:
                if "runner" in row:
                    row["replay"] = replay_commands(row)
        print(json.dumps(rows, indent=2))
        return 0
    except (AttributeError, KeyError, OSError, RuntimeError, TypeError, ValueError):
        print("Check evidence, exact selector, outcome pair, paths and private state.", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
