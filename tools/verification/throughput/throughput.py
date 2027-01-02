"""Local, aggregate-only development feedback. No decisions about CI or merges."""
import argparse
from collections import Counter
from contextlib import closing
from datetime import date, datetime, timedelta, timezone
import hashlib
import json
import math
import os
from pathlib import Path
import sqlite3
import statistics
import time

UTC = timezone.utc
OUTCOMES = ("passed", "failed", "superseded", "incomplete")
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2] if HERE.name == "throughput" else HERE


def storage():
    state = Path(os.environ.get("XDG_STATE_HOME") or Path.home() / ".local/state")
    folder = state / "homefellow/throughput"
    if not folder.is_absolute() or folder.resolve() != folder or folder.is_relative_to(ROOT):
        raise ValueError("Expected a private state directory outside the checkout")
    folder.mkdir(parents=True, exist_ok=True, mode=0o700)
    if folder.stat().st_uid != os.getuid() or folder.stat().st_mode & 0o077:
        raise ValueError("Expected an owner-only state directory")
    return folder


def database():
    path = storage() / "observations.sqlite"
    if not path.exists():
        try:
            path.touch(mode=0o600, exist_ok=False)
        except FileExistsError:
            pass
    if (path.is_symlink() or not path.is_file() or path.stat().st_uid != os.getuid()
            or path.stat().st_mode & 0o077):
        raise ValueError("Expected an owner-only database")
    db = sqlite3.connect(path, timeout=0.2)
    try:
        db.execute("CREATE TABLE IF NOT EXISTS events "
                   "(stamp REAL, kind TEXT, seconds REAL, outcome TEXT, ref TEXT UNIQUE)")
    except sqlite3.Error:
        db.close()
        raise
    return db


def reference(kind, key):
    return hashlib.sha256(f"{kind}/{key}".encode()).hexdigest()


def record(kind, *, seconds=None, outcome=None, key=None, stamp=None):
    if kind not in {"watch", "once", "watch-result", "once-result", "apple", "linux", "qa", "escaped", "request"}:
        raise ValueError("Invalid observation")
    if kind in {"watch", "once"} and outcome not in OUTCOMES:
        raise ValueError("Invalid check outcome")
    if kind in {"watch-result", "once-result"}:
        if seconds is not None or key or outcome not in OUTCOMES:
            raise ValueError("Expected a final verification result")
    elif kind in {"qa", "escaped", "request"}:
        if not key or seconds is not None or outcome is not None:
            raise ValueError("Expected an incident key or PR number")
    elif (key or not isinstance(seconds, (float, int)) or not math.isfinite(seconds) or seconds < 0
          or (kind in {"apple", "linux"} and outcome is not None)):
        raise ValueError("Expected a nonnegative duration")
    with closing(database()) as db, db:
        db.execute("INSERT OR IGNORE INTO events VALUES (?, ?, ?, ?, ?)",
                   (time.time() if stamp is None else stamp, kind, seconds, outcome,
                    reference(kind, key) if key else None))


def observe(kind, seconds, outcome=None):
    if os.environ.get("HF_VERIFY_METRICS") == "1" and not os.environ.get("CI"):
        try:
            record(kind, seconds=seconds, outcome=outcome)
        except (OSError, sqlite3.Error, ValueError, OverflowError):
            pass  # A busy or inaccessible metrics store cannot fail a check.


def feedback(elapsed_seconds, outcome, *, watch):
    if outcome in ("passed", "failed"):
        observe("watch" if watch else "once", elapsed_seconds, outcome)


def finished(outcome, *, watch):
    observe("watch-result" if watch else "once-result", None, outcome)


def queue(elapsed_seconds, host):
    observe(host, elapsed_seconds)


def midnight(day):
    return datetime.combine(day, datetime.min.time(), tzinfo=UTC).timestamp()


def times(values):
    observed = [v for v in values if v is not None and math.isfinite(v) and v >= 0]
    return dict(n=len(observed), median_seconds=round(statistics.median(observed), 2) if observed else None)


def rate(outcomes):
    if outcomes is None:
        return None
    counts = Counter(outcomes)
    return dict(passed=counts["success"], failed=counts["failure"], cancelled=counts["cancelled"],
                unknown=sum(counts.values()) - counts["success"] - counts["failure"] - counts["cancelled"])


def report(day, *, merges=None, attempts=None, first=None, workers=None, sources=()):
    """Merges map PR numbers to (opened or None, merged) UTC timestamps."""
    start = midnight(day)
    with closing(database()) as db:
        rows = list(db.execute("SELECT kind, seconds, outcome FROM events WHERE stamp >= ? AND stamp < ?",
                               (start, start + 86400)))
        requests = dict(db.execute("SELECT ref, stamp FROM events WHERE kind = 'request'"))
    checks = Counter(result for kind, _, result in rows if kind in {"watch-result", "once-result"})
    totals = Counter(kind for kind, _, _ in rows)
    timing = {kind: times(s for k, s, result in rows if k == kind and result in (None, "passed", "failed"))
              for kind in ("watch", "once", "apple", "linux")}
    merged = merges or {}
    timing["open_to_merge"] = times(end - opened for opened, end in merged.values() if opened is not None)
    timing["request_to_merge"] = times(end - requests[ref] for number, (opened, end) in merged.items()
                                       if (ref := reference("request", number)) in requests
                                       and (opened is None or requests[ref] <= opened))
    for host in ("apple", "linux"):
        timing["ci_" + host] = times((workers or {}).get(host, ()))
    return dict(day=day.isoformat(), sources=list(sources), seconds=timing,
                merged=len(merged) if merges is not None else None, check_outcomes=dict(checks),
                attempts=rate(attempts), first_pr=rate(first), defects_before_pr=totals.get("qa"),
                escaped=totals.get("escaped"))


def render(data):
    def elapsed(key):
        sample = data["seconds"][key]
        if not sample["n"]:
            return "unknown"
        seconds = sample["median_seconds"]
        if seconds >= 3600:
            value = f"{seconds / 3600:.1f} h"
        else:
            value = f"{seconds:.2f} s" if seconds < 60 else f"{seconds / 60:.1f} min"
        return f"{value} (n={sample['n']})"

    def results(counts):
        if counts is None:
            return "unknown"
        decided = counts["passed"] + counts["failed"]
        fraction = f"{counts['passed']}/{decided} passed" if decided else "no decided results"
        return f"{fraction}, {counts['cancelled']} cancelled, {counts['unknown']} unknown"

    merged = data["merged"]
    check = data["check_outcomes"]
    final = ", ".join(f"{check.get(result, 0)} {result}" for result in OUTCOMES) if check else "unknown"
    lines = [
        f"# Development feedback for {data['day']} UTC", "",
        f"- Merged PRs — {merged if merged is not None else 'unknown'}",
        f"- First linked CI run of merged PRs — {results(data['first_pr'])}",
        f"- PR workflow runs started on this date, first attempt — {results(data['attempts'])}",
        f"- Confirmed defects caught before opening a PR — {data['defects_before_pr'] or 'unknown'}",
        f"- Confirmed escaped regressions — {data['escaped'] or 'unknown'}",
        f"- Final local verification outcomes — {final}",
        "", "| Timing | Median |", "| --- | --- |",
    ]
    for key, label in (("watch", "Edit observed to first check result"), ("once", "One-shot to first check result"),
                       ("apple", "Apple development queue"), ("linux", "Linux development queue"),
                       ("ci_apple", "Apple CI reservation to worker start"), ("ci_linux", "Linux CI reservation to worker start"),
                       ("open_to_merge", "PR opened to merge"), ("request_to_merge", "Request to merge")):
        lines.append(f"| {label} | {elapsed(key)} |")
    lines.extend(["", "Missing observations stay unknown. Cancelled runs and unknown results are outside the pass fraction."])
    return "\n".join(lines + data["sources"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="cmd", required=True)
    sample = commands.add_parser("report")
    sample.add_argument("--day", type=date.fromisoformat, default=datetime.now(UTC).date() - timedelta(days=1))
    sample.add_argument("--json", action="store_true")
    finding = commands.add_parser("finding")
    finding.add_argument("kind", choices=("qa", "escaped"))
    finding.add_argument("--key", required=True)
    request = commands.add_parser("request")
    request.add_argument("--pr", type=int, required=True)
    request.add_argument("--at", type=datetime.fromisoformat, required=True)
    args = parser.parse_args()
    if args.cmd == "report":
        data = report(args.day)
        print(json.dumps(data, indent=2) if args.json else render(data))
    elif args.cmd == "finding":
        record(args.kind, key=args.key)
    else:
        if args.pr < 1 or args.at.tzinfo is None or not 0 < args.at.timestamp() <= time.time():
            parser.error("Expected a PR number and a past timestamp with timezone")
        record("request", key=args.pr, stamp=args.at.timestamp())


if __name__ == "__main__":
    main()
