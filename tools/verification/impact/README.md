# Rehearse narrower PR checks

Compare a proposed plan with the current [PR selector](../../../scripts/contracts/ci.py)
from the repository root. These commands only read local Git data. They leave
all CI checks, runner decisions, main integration and release evidence intact.

```sh
python3 -IB tools/verification/impact/shadow.py
python3 -IB tools/verification/impact/shadow.py --base "$base" --head "$tested_merge"
python3 -IB tools/verification/impact/shadow.py --history origin/main
python3 -IB tools/verification/impact/test_shadow.py
```

The first command includes staged, unstaged and non-ignored new files relative
to HEAD. For a PR use the base and the tested merge commit. History mode uses
each first-parent PR diff, including squash subjects ending in `(#number)`.
It applies the current rules to the available local history. It cannot tell
which jobs ran, how much time they took or whether they would have caught a bug.

## What the experiment predicts

* The Mac imports the iOS Core directory and selected iOS screens, app files
  and tests. Read these paths from the [Mac project](../../../apps/macos/project.yml).
  An edit to an existing iOS UI test could omit the Mac job. A change to
  `DevicePairTests.swift` needs both platforms. Mac-only Swift edits could
  omit the iOS build and tests.
* Keep browser checks for Apple edits. The [parity ledger](../../../apps/web/scripts/parity-ledger.mjs)
  includes both Apple roots, and the [screen inventory](../../../apps/web/scripts/coverage.mjs)
  reads Swift sources. Android parity uses the main app. Changes confined to
  existing Kotlin tests under `src/test/java` or `src/androidTest/java` could
  omit the browser build and tests.
* Keep the production plan for empty, unknown, structural, mode, shared
  infrastructure and unreviewed project changes. Review both Xcode projects
  and browser inputs before updating the reviewed Git blob IDs in
  [shadow.py](shadow.py). Use `git ls-tree HEAD -- path/to/file` to inspect an ID.

At local main `5a42897`, five of 14 historical PRs had candidate omissions.
PRs #23, #25, #27 and #28 omitted macOS in the simulation. PR #24 omitted
`ios-build` and `ios`. These are six logical jobs. Matrix size, queueing,
availability and dependencies determine the actual cost.

## Compare with observed failures

On a PR, the hosted CI Status job writes the advisory comparison to its
step summary after the required verification. It also tries to report a
failure on the same attempt. If the comparison itself fails or times out,
the step emits a warning. The required verification result still stands.

Use a private JSON record with the exact `base` and `head` commit IDs and the
`needs` object available to CI Status on that attempt. Keep only the job
`result` fields and `changes.outputs`. Omit raw logs and all other outputs.

```sh
python3 -IB tools/verification/impact/shadow.py --base "$base" --head "$tested_merge" --needs "$record"
```

Inside a PR workflow, `--needs -` reads just the `needs` object from standard
input and uses `PR_BASE` and `GITHUB_SHA` from the same job. The tool checks
the supplied IDs and compares the recorded selector outputs with the production
plan. It cannot authenticate a saved report.

Inspect `observed.missed_failures` for failed jobs that the candidate would
have dropped. Investigate every match, including flaky and infrastructure
failures. `observed.passed` counts only explicit successes. Missing, skipped,
cancelled and delegated jobs without individual outcomes remain
`observed.unobserved`. A comparison that finds a miss still exits zero.
Invalid inputs fail the comparison. Never use the exit code or report to
skip a job, approve a PR or satisfy CI Status.
