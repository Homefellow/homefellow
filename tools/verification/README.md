# Get feedback while editing

In a trusted development checkout, start from the [contributor setup](../../CONTRIBUTING.md#select-checks)
and Python 3.11 or later. Inspect the plan before opting into a long run.

```sh
scripts/test.sh verify --plan
scripts/test.sh verify --status
scripts/test.sh verify --watch
scripts/test.sh verify --path apps/web/tests/selections.spec.ts
scripts/test.sh verify --path tools/verification/scenarios/groceries.json
```

Use `just watch` for the same foreground loop. Stop it with Ctrl+C.
An owner-configured T3 project can launch the loop on worktree creation.
In that setup use the project verification terminal for live output.
The repository installs no hooks. Only one watcher can hold the worktree
lock. Use `--status` in the same worktree to check the recorded result
against the current checkout. A stopped watcher, a clean tree or work in
progress returns 2. A stale result returns 3. A current pass returns 0.

The comparison
starts at HEAD and stays there across commits. Pass `--base COMMIT` to
include earlier work. Without `--watch`, repeat `--path` to simulate a
specific set of tracked or new, non-ignored files. Omit it to check the
whole diff, including staged and unstaged changes.

After a short quiet period, the loop selects checks, runs them in order
and stops at the first failure. Checks for the latest stable edit get
priority. The loop keeps the other checks for the cumulative diff.
A change to HEAD, file names, modes or
contents cancels obsolete local processes and discards their results.
The next quiet version gets a fresh plan. A remote job can take longer to
release its simulator. Any unmapped path makes an otherwise passing plan
incomplete. Choose broader checks with `scripts/test.sh focus`.

Owner automation can opt into the [failure inbox](learning/README.md)
and [timing records](throughput/README.md) with `HF_VERIFY_LEARN=1` and
`HF_VERIFY_METRICS=1`. Check the inbox with
`python3 -IB tools/verification/learning/learn.py inbox --replay`.
Confirm the cause before recording a defect or changing a recommendation.
Use an existing trusted project launcher for device work. If it declines
the checkout, leave the trust decision to the owner.

| One-shot exit | Meaning |
| --- | --- |
| 0 | Selected checks passed or the requested dry run printed a plan |
| 1 | Failure or setup error |
| 2 | Incomplete selection, missing proof, unavailable helper or invalid options |
| 3 | Source changed during verification |

A local pass covers only the selected tests. Read the unmapped paths even
when other tests pass. Required CI still checks the complete PR. The
[dependency comparison](impact/README.md) can report proposed omissions
and missed failures without dropping a single job.

## How it selects work

- Run [focused checks](../../scripts/contracts/focus.py) for mapped Rust,
  Android, Swift package and web edits. Run [mutation experiments](mutations/README.md)
  explicitly. They build private variants.
- Other [mapped Rust core files](rust_focus.py) select exact unit tests in
  a single Cargo invocation. A missing, duplicate or ignored case leaves
  the check incomplete. Some Ask tests need the agent feature and a longer
  initial build. Try `scripts/test.sh verify --path crates/core/src/contacts_csv.rs`.
- On Linux, use `scripts/test.sh verify --path apps/macos/App/MacFront.swift`
  to run [portable Mac XCTest methods](mac_focus.py) with Docker and the
  locally cached Swift image. The container gets the selected Swift source
  on stdin with no checkout mount or network access. Some files mix SwiftUI
  and standalone rules. For these the watcher compares the declarations
  against the base. A change outside a selected rule, an explicit whole-file
  request for a mixed file or a missing image leaves the plan incomplete.
  UI rendering, integration and the full app still require native macOS checks.
- For Android JVM edits, look for a matching JUnit class in the same
  package. For example, editing `family/Undo.kt` or its `UndoTest.kt`
  runs the whole class once. Each method must appear in a fresh Gradle
  report. Confirm the tests exercise the changed behavior. A matching
  class name alone is only a suggestion. Installed UI still needs a device.
- A [mapped web UI edit](journeys.json) first runs a specific interaction on
  Chromium and WebKit. This gives early feedback while retaining the full
  specs for changed tests, existing mappings and reviewed failures. A
  missing, skipped or retried case cannot pass. When renaming tests, update
  the map and run `node tools/verification/journeys.mjs --check` from the
  repository root with web dependencies installed. That command only
  checks names. Use `scripts/test.sh verify --path apps/web/ui/labControls.tsx`
  to build and exercise a selection.
- When adding a mapping, check that the interaction actually reaches the
  edited component and asserts what the person should see. For example,
  exercise cropping and the saved picture for a photo fitting edit. A test
  that chooses a painted portrait can pass without ever opening the cropper.
  Try breaking the behavior in a disposable copy to check the selection.
- A changed browser spec runs on Chromium and WebKit after a fresh
  [web build](../../apps/web/README.md#run-it). A changed iOS test file
  selects its XCTest methods. Only edits confined to recognized method
  bodies can select fewer methods. Explicit file requests select the whole
  suite. Some screen edits select related mounted tests.
- A [confirmed failure](learning/README.md) can move a relevant check to
  the front or add one. Inspect the failure, then confirm the repaired case
  with a separate passing log. Raw logs stay private.
- The [shared grocery trip](scenarios/README.md) exercises SQLite, two
  native clients and the browser WebAssembly client. It needs cached Cargo
  dependencies, the browser build tools and a loopback mailbox.
- For behavior changes, check whether [independent QA](qa/README.md) already
  has the request. Verify the evidence on the same source before handoff.
  A fix needs the same failing exercise on the old revision and a pass on
  the candidate.

An owner's T3 installation can also alert the active implementation agent
when local verification or QA fails. Check the current result even when
there was no alert. The repository watcher runs independently of T3 and
never sends messages or starts agents.

## Optional iOS checks

Only in a trusted local checkout, supply `--ios-runner /absolute/path/to/ios.py`
to use a separately installed development helper outside the repository.
This opts into sending a snapshot of edits to tracked files to that helper's
build host. Commit new build inputs locally first. Without the helper, iOS
checks remain pending and other checks can still run. Never use this option
on an outside submission or on a CI worker.

The interface is `python3 -IBu /absolute/path/to/ios.py focus phone TARGET/SUITE/METHOD ... --snapshot`.
The device can also be `tablet`. The helper must check every requested
identifier, reject skips, duplicates and unexpected results, and release its
isolated device. The loop requires a successful exit and a single summary
of the form `Verified focused cases only {'Passed': 4} in ...` with the
requested count. A local check exercises each case on one supported device.
