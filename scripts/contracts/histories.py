"""Independently verify the complete history set from the simulation runner."""
import argparse
import json
import os
from pathlib import Path

# Keep these explicit. A shortened run or a changed Rust default must fail CI.
HISTORIES = {
    "review_q1::p10_": (5000, 200, 3),
    "review_q2::p_plain_": (70000, 60, 5),
    "review_q2::p_members_": (80000, 60, 5),
    "review_q2::p_a_misbehaving_": (90000, 300, 5),
}

# The large-host runner assigns more workers to the longest history.
LOCAL_WORKERS = {
    "review_q1::p10_": 4,
    "review_q2::p_plain_": 3,
    "review_q2::p_members_": 3,
    "review_q2::p_a_misbehaving_": 6,
}


def context():
    expected = dict(revision=os.getenv("GITHUB_SHA"), run=os.getenv("GITHUB_RUN_ID"),
                    attempt=os.getenv("GITHUB_RUN_ATTEMPT"))
    if any(expected.values()) and not all(expected.values()):
        raise ValueError("Incomplete history run identity")
    return expected


def collect(groups, root, attempt):
    # Keep the groups separate until their exact contents are checked. A
    # duplicate from another worker must never overwrite a missing result.
    assigned = {groups / f"history-part-{attempt}-{group}": set()
                for group in ("ordinary", "mailbox")}
    for test in HISTORIES:
        group = "mailbox" if test == "review_q2::p_a_misbehaving_" else "ordinary"
        assigned[groups / f"history-part-{attempt}-{group}"].add(test.replace("::", "-") + ".json")
    if set(groups.iterdir()) != set(assigned):
        raise ValueError("Expected both history groups from this attempt")
    root.mkdir()
    for folder, names in assigned.items():
        if {p.name for p in folder.iterdir()} != names:
            raise ValueError(f"Wrong histories in {folder.name}")
        for name in names:
            (folder / name).rename(root / name)


def verify(root, expected, *, balanced=False, split_mailbox=False):
    files = {test: root / (test.replace("::", "-") + ".json") for test in HISTORIES}
    if set(root.iterdir()) != set(files.values()):
        raise ValueError("Expected exactly four history receipts")
    for test, path in files.items():
        start, total, devices = HISTORIES[test]
        parts = LOCAL_WORKERS[test] if balanced else 2
        if split_mailbox and test == "review_q2::p_a_misbehaving_":
            parts = 4
        doc = json.loads(path.read_text())
        required = dict(expected, test=test, steps=150, devices=devices)
        if any(doc[key] != value for key, value in required.items()):
            raise ValueError("Wrong run or parameters for " + test)
        if len(doc["parts"]) != parts:
            raise ValueError("Wrong number of history parts for " + test)
        for i, part in enumerate(doc["parts"]):
            seeds = list(range(start + i * total // parts, start + (i + 1) * total // parts))
            elapsed = part["elapsed_ms"]
            if (part["failed"] != [] or part["passed"] != seeds
                    or any(type(seed) is not int for seed in part["passed"])
                    or type(elapsed) is not int or elapsed < 0):
                raise ValueError(f"Missing, failed or unexpected seed in {test} part {i + 1}")
            print(f"{test} {seeds[0]} through {seeds[-1]} ({len(seeds)} passed, {elapsed} ms)")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--collect", type=Path, help="Assemble this attempt's separate CI jobs")
    parser.add_argument("--balanced", action="store_true", help="Check the large-host worker counts")
    args = parser.parse_args()
    run = context()
    if args.collect:
        collect(args.collect, args.root, run["attempt"])
    event = os.getenv("GITHUB_EVENT_NAME")
    split = event == "pull_request" or (event == "push" and os.getenv("GITHUB_REF") == "refs/heads/main")
    verify(args.root, run, balanced=args.balanced, split_mailbox=args.collect is not None and split)
