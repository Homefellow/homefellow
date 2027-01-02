# Learn which test to run first

## Review failures from the edit loop

In a trusted local checkout, opt into observing focused runs. The verifier
still returns the actual test status. Stop the watcher with Ctrl-C.

```sh
HF_VERIFY_LEARN=1 python3 -IB tools/verification/verify.py --watch
```

From another terminal in the same checkout, review open cases. Replay
prints arguments for review. It never executes them.

```sh
learn=tools/verification/learning/learn.py
python3 -IB "$learn" inbox --replay
```

1. **open** means a supported case failed. Reproduce the failure on the
   original revision. Identify why the behavior was missed and add a
   regression check that fails for that reason. Run the same selection
   on the candidate with observation enabled.
2. **recheck** means that case passed in a separate clean run on another
   revision. For observed runs, source contents must also change. Touching
   files or committing identical bytes won't count. The failure stays open.
   A later failure replaces the proposed repair. Check the actual diff,
   test output and device or browser. For an observed browser spec, each
   reported case must pass on both Chromium and WebKit before recheck.
3. Approve only after review. Use the printed `id` and full `after`
   revision. Choose a reason from `product`, `assertion`, `fixture` or
   `timing`. Repeat `--path` for other files that should trigger the case.
   If the files changed after the observed pass, rerun the selection on
   the current revision before approving.

```sh
python3 -IB "$learn" resolve "$id" --revision "$after" --kind test \
  --reason timing --path apps/ios/Screens/Home/HomeScreen.swift
python3 -IB "$learn" inbox --all
```

Only **resolved** records influence recommendations. A subsequent
failure opens a new case. No timeout or retry automatically becomes a
flake. The default CI environment neither records nor consumes inbox data.

If an iOS helper provides only a summary, use the full local xcodebuild
log for the exact run. Give `observe` the original exit code and the
64-character revision from the matching verifier plan. Import both runs
in order. Imported logs don't include an independently measured source
digest, so review their revisions yourself. They cannot close or replace
cases observed by the verifier. Keep the raw logs private.

```sh
python3 -IB "$learn" observe "$log" --runner xctest \
  --exit-code "$code" --revision "$revision"
```

The other runners are `rust` and `playwright`. A successful import means
only that an observation was recorded. The command exits 1 if no eligible
case changed and 2 for invalid evidence. Failed setups without a named test,
interrupted runs and superseded snapshots provide no clean evidence.

## Review a pair of saved logs directly

When a defect escapes verification, reproduce it on the earlier code, fix
the gap in the test or rule, then exercise the same case on the candidate.
Keep each run’s output private. From the repository root, point `before`
and `after` at the complete logs from those runs.

For example, the practice search test once navigated back while the detail
page was still appearing. A cache hit was too early. After checking the
actual detail controls and navigating back, the same test passed. Record
that as a test repair and prioritize it on later Household screen edits.

```sh
learn=tools/verification/learning/learn.py
python3 -IB "$learn" inspect "$before" --replay
python3 -IB "$learn" confirm "$before" "$after" --kind test \
  --test HomefellowTests/HouseholdRouteMountedTests/testBackFromPracticeRestoresSearchUntilHouseholdIsReselected \
  --path apps/ios/Screens/Home/HomeScreen.swift \
  --path apps/ios/Tests/HouseholdRouteMountedTests.swift
python3 -IB "$learn" suggest --replay apps/ios/Screens/Home/HomeScreen.swift
```

Use the exact `case` from `inspect`. A reported signal such as multiple
navigation updates in one frame is a clue. Review the cause yourself.
Choose `regression` for a product error, `test` for a flawed test or fixture,
or `flake` for confirmed nondeterminism. Include only source paths whose
edits should trigger this check. Repair gaps by adding a failing example,
a [mutation](../mutations/README.md) or a [model rule](../model/README.md).
A flaky test remains a failure. Handle setup failures separately.

- XCTest accepts iOS xcodebuild output for a single XCTestCase class named
  after its file under Tests or UITests. Use complete serial logs, including
  the terminal xcodebuild result. The [Apple guide](../../../apps/apple/README.md)
  covers build and simulator setup. Replace `<UDID>` with the disposable
  simulator identifier before replay.
- Rust accepts ordinary Cargo libtest output with individual outcomes and
  summary counts. Supported selectors come from the
  [focused checks](../../../scripts/contracts/focus.py) and the two Rust
  mutation experiments. For example, `properties::grocery_retries` maps to
  `grocery-sync`. Replay includes the corresponding focused group.
- Playwright accepts the JSON reporter output saved as a `.json` file.
  Confirmation matches the spec, browser and test ID on a first attempt.
  Replay runs the whole spec on both engines. Titles and error text stay
  out of the recommendations.

The [edit loop](../README.md) prints replay commands for supported failures
in focused Rust output, local browser reports and any XCTest cases included
in the helper's output. If a device helper returns only a summary, run
`inspect` on the full test log from that device.

`inspect` only identifies candidates. It exits 1 if it finds no supported
failure. `confirm` requires a distinct failed and clean result for the
same test. Duplicates, skips, attempts with retries and incomplete runner
summaries cannot establish this pair. Invalid evidence exits 2. Inspect
the revisions and device configurations yourself. Local output cannot
authenticate a run or prove that a fix caused a pass.

## Local storage

The inbox retains test identifiers, outcomes, revision IDs and digests
of the checkout path and observed source contents. The verifier includes
tracked and nonignored untracked files. It pairs runs within one checkout.
It records no log text, test titles, shell commands or household data. Explicitly
reviewed hints include the selected source paths and classification and
can be used across local Homefellow checkouts. Keep all state private.

State is stored in owner-only files under
`${XDG_STATE_HOME:-$HOME/.local/state}/homefellow/learning`. Pass
`--state DIR` before a subcommand for an isolated private directory
outside the repo. The inbox uses a local file lock and atomic replacement
so interrupted writes preserve earlier evidence. With watchers stopped,
removing `inbox-v1` discards the local inbox and its approvals. Direct
`confirm` associations are separate JSON files.

[Continuous verification](../verify.py) reads local recommendations as
additional test candidates. They never remove checks. `suggest --replay`
prints argument lists from known recipes. This tool never runs a command
from a report, retries a failure or clears CI. Exercise the parser with
`python3 -IB tools/verification/learning/test_learn.py`.
