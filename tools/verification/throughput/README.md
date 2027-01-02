# Daily development feedback

In a trusted checkout, opt into local measurements while running the
[edit loop](../README.md). Run from the repository root with Python 3.11+.

```sh
HF_VERIFY_METRICS=1 scripts/test.sh verify --watch
```

The first useful result may arrive while other checks are still running.
Each timing starts when the watcher observes the edit and includes its
quiet period. A one-shot timing starts with that invocation. Only the
first passed or failed focused check contributes a timing. Look at final
outcomes separately. An early pass can still end in failure, an incomplete
plan or supersession. Queue time requires a launcher observing an actual
wait. None of these observations can approve a PR or replace test results.

The watcher also links the first focused verdict with the final outcome for
each distinct product snapshot that survives the quiet period. It counts
the first observation per worktree. Restarting the watcher, saving a test or
editing documentation alone cannot replace a missed observation. This
cohort uses the UTC day the edit was observed, even if it finishes later.
One-shot checks and CI do not enter it.

The 30-second numerator requires a focused result for a job selected by
the newest product edit, a final pass or failure, and no unmapped files.
An early pass can precede a failure. Checks can cover several files at once.
Review the actual assertion before drawing conclusions about relevance.
Missing final outcomes, superseded edits and incomplete plans remain in
the denominator. Missing samples during downtime cannot be reconstructed.
Worktrees are a proxy for tasks. No daily merge target follows from these
counts alone.

```sh
tracker=tools/verification/throughput/throughput.py
python3 -IB "$tracker" report
python3 -IB "$tracker" report --day 2026-12-29 --json
python3 -IB tools/verification/throughput/test_throughput.py
```

The report defaults to the previous UTC calendar day. The date of a
completed observation determines its day. The offline command only reads
local observations. A separate daily collector can supply PR, workflow
and worker data to `report()`. Merged PRs and CI runs started on a date
are different groups. Retries cannot replace the original attempt.
Unobserved measures stay unknown, including days without recorded defects.

## Record confirmed findings and request times

Use a stable opaque incident key without any identifying information.
The following fictional examples demonstrate the input format.

```sh
python3 -IB "$tracker" finding qa --key example-07
python3 -IB "$tracker" finding escaped --key example-18
python3 -IB "$tracker" request --pr 123 --at 2026-12-29T08:10:00Z
```

Record `qa` only for a confirmed defect caught before opening the PR and
`escaped` only for a confirmed regression found after merge. An interrupted
test or flaky fixture is insufficient. Record the actual request time after
a PR number is available. Leave it unknown if the start is missing.
The first record wins for a given kind and key, even across days.

Data stays in the owner-only directory
`${XDG_STATE_HOME:-$HOME/.local/state}/homefellow/throughput` outside Git.
It contains timestamps, durations, category and platform labels, dispositions,
and one-way digests for deduplication. No titles, source paths, household data or raw
runner output are needed. Measurements are best effort. A locked or
unsafe store leaves a gap and cannot change a test outcome.
