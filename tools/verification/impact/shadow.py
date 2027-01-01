"""Compare candidate PR dependencies to the live selector. Never writes a CI decision."""
import argparse
from collections import Counter
from contextlib import redirect_stderr
import io
import json
import os
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "scripts/contracts"))
import ci

# These exact Git blobs have been reviewed for the simple paths below. A new
# XcodeGen include, directory or parity input requires another review. Never
# infer dependencies from a partial parse of an unfamiliar project.
MAC = "apps/macos/project.yml"
REVIEWED = {
    MAC: "178d7ca0856fe1809fbb1a8ad4bf829fe836505a",
    "apps/ios/project.yml": "f3dc53f599f81f7b4d7fb0aa96b616c0c4a69ab1",
    "apps/web/scripts/parity-ledger.mjs": "c32a1287c1bf6b2bcda0b2e899fef872972a3fbc",
    "apps/web/scripts/coverage.mjs": "06ca7ec112341ed8e30ef792f4deef8ef9ff8e1c",
}


def git(*args):
    return subprocess.check_output(["git", *args])


def commit(ref):
    return git("rev-parse", "--verify", "--end-of-options", ref + "^{commit}").decode().strip()


def changes(base, head):
    # A move appears as deletion + addition. Include new local files too.
    diff = git("diff", "--no-ext-diff", "--no-renames", "--ignore-submodules=none", "--raw", "-z",
               base, *([head] if head else []), "--")
    records = diff.split(b"\0")[:-1]
    paths = [os.fsdecode(p) for p in records[1::2]]
    regular = all(m.startswith(b":100644 100644 ") and m.endswith(b" M") for m in records[::2])
    if head is None:
        new = git("ls-files", "--others", "--exclude-standard", "-z").split(b"\0")[:-1]
        paths.extend(os.fsdecode(p) for p in new)
        regular = regular and not new
    return paths, regular


def candidate(paths, base, production, regular):
    if not paths or not regular:
        return production, "empty or structural change"
    if production == ci.ALL or not production:
        return production, "full plan or guides"

    # All changes must be regular file modifications. Once checked, the base
    # manifests also describe the candidate because edits to any of them fall
    # through to the production plan below.
    blobs = {}
    for row in git("ls-tree", "-z", base, "--", *REVIEWED).split(b"\0"):
        if row.startswith(b"100644 blob "):
            entry, path = row.split(b"\t", 1)
            blobs[path.decode()] = entry.split()[2].decode()
    if blobs != REVIEWED:
        return production, "unreviewed dependency manifests"
    mac = git("cat-file", "blob", base + ":" + MAC).decode()
    shared = re.findall(r"^ +- path: \.\./(ios/\S+)$", mac, re.M)
    if "ios/Core" not in shared:
        return production, "unknown macOS source layout"
    selected = set()
    for path in paths:
        # Both Apple roots feed the parity ledger. It only reads Android
        # production sources. The inventory check also reads Swift *Places.
        if re.fullmatch(r"apps/ios/(App|Core|Design|Screens|ShareExtension|Tests|UITests)/[\w./-]+\.swift", path):
            selected.update(("ios", "browser"))
            if any(path == "apps/" + p or path.startswith("apps/" + p + "/") for p in shared):
                selected.add("macos")
        elif re.fullmatch(r"apps/macos/(App|Design|Screens|Tests)/[\w./-]+\.swift", path):
            selected.update(("macos", "browser"))
        elif re.fullmatch(r"apps/android/app/src/(androidTest|test)/java/[\w./-]+\.kt", path):
            selected.add("android")
        else:
            return production, "outside reviewed source roots"
    if not selected <= production:
        return production, "selector changed"
    return selected, "reviewed source dependencies"


def plan(base, head=None):
    paths, regular = changes(base, head)
    # ci.select prints every changed path. Keep those out of shared reports.
    with redirect_stderr(io.StringIO()):
        production = ci.select(paths, base=base, head=head)
    proposed, reason = candidate(paths, base, production, regular)
    return dict(base=base, head=head, files=len(paths), reason=reason,
                production=sorted(production), proposed=sorted(proposed),
                would_omit=sorted(job for job, area in ci.JOBS.items() if area in production - proposed))


def compare(report, record):
    if not report["head"] or (record["base"], record["head"]) != (report["base"], report["head"]):
        raise ValueError("Results must match the tested base and head commits")
    needs = record["needs"]
    planner = needs["changes"]
    if planner["result"] != "success" or planner["outputs"] != ci.outputs(report["production"]):
        raise ValueError("Missing or mismatched production plan")
    missed, unknown, passed = [], [], []
    for job in report["would_omit"]:
        outcome = needs.get(job, {}).get("result")
        if outcome == "failure":
            missed.append(job)
        elif outcome == "success":
            passed.append(job)
        else:
            # Skipped jobs may have been delegated. A host-level result
            # does not identify the outcome of an individual job.
            unknown.append(job)
    return dict(missed_failures=missed, unobserved=unknown, passed=passed)


def history(tip):
    rows = []
    counts = Counter()
    for entry in git("log", "--first-parent", "--format=%H %P%x09%s", tip).splitlines():
        ids, _, title = entry.partition(b"\t")
        head, *parents = ids.decode().split()
        pr = re.search(rb"^Merge pull request #(\d+) |\(#(\d+)\)$", title)
        if parents and pr:
            row = plan(parents[0], head)
            counts.update(row["would_omit"])
            rows.append(dict(pr=int(pr[1] or pr[2]), **row))
    return dict(tip=tip, pull_requests=len(rows), changed_plans=sum(bool(r["would_omit"]) for r in rows),
                omissions_by_job=counts, plans=rows)


def main():
    os.chdir(ROOT)
    os.environ.update(GIT_NO_REPLACE_OBJECTS="1", GIT_NO_LAZY_FETCH="1")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", help="diff base, default HEAD")
    parser.add_argument("--head", help="tested commit, default working tree")
    parser.add_argument("--needs", help="compare a stored {base,head,needs} record, or - for PR job stdin")
    parser.add_argument("--history", metavar="TIP", help="replay first-parent PRs through this commit")
    args = parser.parse_args()
    if args.history:
        if args.base or args.head or args.needs:
            parser.error("--history is a standalone mode")
        report = history(commit(args.history))
    else:
        if args.head and not args.base:
            parser.error("--head requires --base")
        if args.needs and not args.head:
            parser.error("--needs requires --base and --head")
        report = plan(commit(args.base or "HEAD"), commit(args.head) if args.head else None)
        if args.needs:
            if args.needs == "-":
                record = dict(base=os.environ["PR_BASE"], head=os.environ["GITHUB_SHA"], needs=json.load(sys.stdin))
            else:
                record = json.loads(Path(args.needs).read_text())
            report["observed"] = compare(report, record)
    print(json.dumps(dict(advisory=True, **report), sort_keys=True))


if __name__ == "__main__":
    try:
        main()
    except (KeyError, OSError, TypeError, AttributeError, json.JSONDecodeError) as error:
        sys.exit(f"Invalid CI record or missing input ({type(error).__name__})")
    except subprocess.CalledProcessError:
        sys.exit("Git history unavailable. Check the requested revisions.")
    except ValueError as error:
        sys.exit(str(error))
