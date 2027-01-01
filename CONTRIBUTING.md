# Contributing to Homefellow

Welcome! If you’re new here, try the [Riveras demo](README.md#try-it-with-the-riveras)
or start with the test below. A report that shows a problem on two simulated
devices can be as useful as a patch.

Use a dedicated branch and isolate parallel work in separate worktrees.
For design changes, consult the relevant sections of [the product guide](docs/product.md),
[architecture](docs/architecture.md) and [client map](docs/clients.md).
Use fictional data and loopback services.
Keep household exports, private prompts, tokens, signing files, personal
addresses and raw logs out of Git and public reports.

### Report a problem or suggest a change

Describe what you expected, what happened, and the smallest steps to
reproduce it. Include the version, platform, layout and device role.
For example, “On Sam’s phone, I added oat milk with sync paused.
After I resumed sync, Kitchen still showed the old list.” State whether
you used the preview or installed apps. Recreate screenshots with the
fictional Riveras and check the entire image for notifications and names.
Send sensitive reports [privately](SECURITY.md#reporting-a-vulnerability).

For a proposal, describe the family’s problem, who can see or change
the records, and what should happen offline and after Undo.

## Run a local household

On Linux or macOS with Python 3.11+, run `python3 scripts/local.py doctor`.
Use the Python commands with `--json` for one JSON object per event.
[Build the browser](apps/web/README.md#run-it) once, then run
`python3 scripts/local.py up`. With installed dependencies and a WASI
sysroot, the first launch can also build offline. Rebuild after source edits.
Keep the terminal open. Use Ctrl+C or `python3 scripts/local.py down` from
the same checkout. Optional shortcuts are `just doctor`, `just up` and `just down`.

For three real clients, use the Rust setup below, then run these commands
from the root. Keep the binaries in this checkout.

```sh
cargo build --locked --target-dir target -p homefellow-cli -p homefellow-mailbox
python3 scripts/local.py up household
```

Expect a pass after offline edits, a lost reply, retry and Undo. The exercise
exits and removes its temporary devices. Logs and saved ports live in
`.homefellow/`. Use fictional data and a fresh browser profile. Stopping
keeps the preview in that browser’s storage and any native mailbox on disk.
Run one preview per checkout. Use separate checkouts to run two together.
If the browser port is busy, free it to keep using the same preview household.
To start on a new origin, stop the launcher and remove `.homefellow/browser.port`.
The old household stays in the browser under the previous origin.

### Optional clients and services

- `up mailbox` runs just the Rust mailbox. Use `doctor android`, `doctor ios`
  or `doctor macos` before the corresponding `up` command. Each builds
  [Homefellow Dev](docs/environments.md) against that checkout’s loopback
  mailbox with the model base and wake URLs empty. Prepare SDKs and cached
  build dependencies first. Native previews use this checkout’s `target/` for
  Cargo, so the first build can recompile libraries built elsewhere.
  Builds use platform debug signing. No installation,
  simulator launch or forwarding is automatic. Use a disposable iOS simulator
  or Mac. For Android, use the printed `adb` commands with your test device
  serial and remove the reverse mapping afterwards. Leave optional downloads
  and integrations off. Native clients share the Dev app ID across checkouts.
- For a hub and scripted Ask, run `scripts/test-household.sh extended`.
  Check [independent hosting](docs/independent-builds.md) with
  `python3 -IB scripts/test_independent_native.py` and
  `python3 -IB tools/harness/independent.py target/debug`.
  [Mailbox](services/mailbox/README.md) and [wake](services/wake/README.md)
  Worker checks have separate prerequisites and can fetch build tools.

## First check from a fresh clone

Use Git, Bash, Python 3.11+, [Rust via rustup](rust-toolchain.toml) and a
native C/C++ build toolchain with a linker, CMake, pkg-config and Clang.
Run the commands at the root of a Git clone. Install the pinned toolchain
first because the offline contract check disables automatic installation.
The first Cargo build needs access to the locked dependencies. These checks
need no model weights, Apple account, website credentials or production service.

```sh
rustup toolchain install --no-update --no-self-update
scripts/check-contracts.sh
cargo test --locked -p homefellow-ffi --test maintenance \
  appliance_plans_match_all_editor_examples_without_making_a_change -- --exact
```

Expect **one** test to pass in the Cargo command. It checks 15 examples through Sam’s and Jo’s
devices. Zero executed tests means the name or build is wrong. To reproduce
a failure in a disposable copy, change just the first expected `2028-01-04`
to `2028-01-05` in [the examples](crates/ffi/tests/fixtures/appliance.json).
Rerun the command and look for “Unknown history”. Undo the edit and rerun
the test in that same copy. Keep the independent expectations in review.
Switching between copies that share a `CARGO_TARGET_DIR` can reuse a test
binary with the other copy’s examples.

## Change an appliance reminder

1. Describe the result for Sam and Jo, including refusal and Undo. Start
   with a failing expectation in [adding.rs](crates/core/src/tests/adding.rs)
   or [maintenance.rs](crates/ffi/tests/maintenance.rs). Use the
   [journeys](docs/journeys.md) to choose the device interactions to repeat.
2. Follow `plan_appliance` from [the index](crates/commands/operations.json)
   to [the handler](crates/commands/src/home.rs) and
   [the rule](crates/core/src/home/appliance.rs). Keep the decision there.
   The same plan is checked at `add_entity` before saving one group through
   the store. Preserve the original delivery ID on retry. Check access,
   stale choices, repeat delivery, the other device and Undo.
3. If the wire changes, update the [declaration](crates/commands/examples/contract/boundary/edits.rs)
   and [reference](docs/ffi.md). For a new operation, declare its route,
   effect, access and retry policy in [commands](crates/commands/README.md).
   Exercise old and malformed input independently. Follow the
   [compatibility rules](docs/compatibility.md) for persisted data and peers.
4. Format, regenerate in order and check the result. Inspect the generated
   diff. Keep declaration changes, checked outputs, tests and docs together.

```sh
cargo fmt --all
cargo run --locked -p homefellow-commands --example contract -- --write
python3 -IB scripts/contracts/clients.py --write
scripts/check-contracts.sh
cargo test --locked -p homefellow-commands
cargo test --locked -p homefellow-core --lib appliance_
cargo test --locked -p homefellow-ffi --test maintenance
```

5. A date-only rule change uses the existing typed calls. For a new field,
   test its absence and its value in the existing projection. Keep display,
   focus and draft state in the [Apple planner](apps/ios/Screens/Home/Add/AppliancePlanner.swift),
   [Android form](apps/android/app/src/main/java/org/homefellow/app/home/AppliancePlan.kt)
   and [browser entry](apps/web/ui/entry.ts). Use the existing session.
   Test the same dates, permission change and saved result on all affected
   clients. Add [simulation](crates/sim/README.md) coverage for sync changes.

### Check the actual requests before installing an app

For a change to `agenda`, `plan_appliance` or `save_service`, edit the
[handwritten exchanges](crates/ffi/tests/fixtures/exchanges.json) first.
Keep both a working example and malformed input and output. Include a
nested optional field with a value, so leaving a sender on an older name
fails even when omitting that field would be valid. Regenerate the contract
and clients as above. For a date-only change, update the shared expected
reply. The three sender tests compare their decoded date with that example,
and the Rust maintenance test compares it with the real plan.
Run these from the repository root.

```sh
cargo test --locked -p homefellow-ffi --test dispatch client_examples_keep_nested_request_names_and_refusals -- --exact
scripts/check-swift-requests.sh
scripts/test.sh focus --path crates/ffi/tests/fixtures/exchanges.json --run android
npm --prefix apps/web run test:requests
```

The first check rejects undeclared sender fields, including nested names.
The others compare the actual Swift, Kotlin and TypeScript writers and read
the example replies. They need Swift 6 on Linux or macOS, the Android JVM setup
and the browser dependencies respectively. None starts a device. The same
cases run in the Apple suites, Android JVM suite and browser `test:core`.
Continue with the installed, peer, restart and Undo checks.

## Select checks

Run `scripts/test.sh focus` (or `just focus`) for a dry run against HEAD.
It includes staged, unstaged and non-ignored new files. Use `--base COMMIT`
to include commits too. The same [selection rules](scripts/contracts/ci.py)
decide affected jobs in CI. CI uses the tested merge and its base. Unknown
paths or an empty diff select every job.

`--path` simulates an edit to one tracked file and can be repeated.
Use `--run` to execute one suggested example. The runner reports each command
and requires the exact named Rust tests to pass. Check the full PR impact
separately after a simulated change.

In a trusted checkout, try `scripts/test.sh verify --plan` for focused
checks, including changed Swift tests and browser specs. Use
`scripts/test.sh verify --watch` to run them after edits and cancel stale
work. The [verification guide](tools/verification/README.md) covers setup,
exit codes and checks that still need a device. Run the
[shared grocery trip](tools/verification/scenarios/README.md) across the
simulator, native clients and browser core with
`scripts/test.sh verify --path tools/verification/scenarios/groceries.json`.

```sh
scripts/test.sh focus --path crates/core/src/home/appliance.rs --run rule
scripts/test.sh focus --path crates/ffi/tests/fixtures/appliance.json --run adapter
scripts/test.sh focus --path crates/commands/src/home.rs --run contract
scripts/test.sh focus --path crates/core/src/ask/proposals.rs --run ask-review
scripts/test.sh focus --path crates/core/src/todos.rs --run booking
scripts/test.sh focus --path crates/core/src/sql.rs --run schema
scripts/test.sh focus --path crates/core/src/family_lists.rs --run grocery-sync
scripts/test.sh focus --path crates/core/src/apply.rs --run undo
scripts/test.sh focus --path crates/ffi/tests/fixtures/exchanges.json --run android
scripts/test.sh focus --path apps/apple/Sources/Values/Visit.swift --run apple
scripts/test.sh focus --path apps/web/ui/entry.ts --run entry
scripts/test.sh focus --path apps/web/ui/service.tsx --run visit
```

The Ask shortcut covers card dates, task inputs and Auto Add in Rust.
The booking shortcut exercises linking, replacement and retries through the
command interface. For changes to editors, also run the relevant client tests.

The [grocery check](crates/sim/README.md#replaying-grocery-actions) generates
offline edits on two devices and shortens failing sequences for replay.
The [Undo check](tools/verification/model/README.md) explores delivery orders
on three devices and replays representative histories against real stores.
Both run on Linux or macOS without an installed app.

When moving a journey out of installed tests, compare what it catches.
Run the relevant [known regressions](tools/verification/mutations/README.md)
with `--run mutations` for Rust or `--run preview-author` on an Apple silicon
Mac. Each uses an isolated copy. Keep device-specific coverage for gestures, the keyboard,
rotation, permissions and launches. The grocery example runs the same
[mounted editors](apps/ios/Tests/TodayMountedTests.swift) with a preview and
a [disposable Rust household](apps/ios/Tests/DevicePairTests.swift).

For [independent QA](tools/verification/qa/README.md), give a second agent
the requested behavior before sharing implementation details. Keep reports
private and check their source IDs after the last edit. For a fix, compare
the same steps before and after. Summarize the observed result and gaps in
the PR. A report alone cannot verify which build was exercised.

Both browser shortcuts run the locked build, start an isolated loopback
server and verify one journey in Chromium and WebKit. Follow the WASI and
browser setup below. An old bundle, a missing title or an extra retry fails.

The Android shortcut needs the Android SDK and Java. It rebuilds host bindings,
executes the JVM decoder against the independent exchanges and checks the
fresh Gradle XML. The Apple shortcut runs the two shared visit examples
with Swift Testing on Linux or macOS. Neither runs an app.

The appliance checks cover the calendar decision, grouped save and Undo, and
independent FFI examples. The schema check opens the V1 fixture and interrupts
upgrades. After a contract change run `--run guards` as well to check generated
clients. A focused result leaves peer, installed and upgrade checks outstanding.

`scripts/test.sh --help` lists prerequisites and coverage. [just](justfile)
is optional. A successful local command covers only the checks it ran.

| Change | Local checks and other evidence |
| --- | --- |
| Rust, protocol, commands | `scripts/test.sh dev` runs the main workspace except sim and near, scripted Ask, feature checks and guards. Use `scripts/test.sh full` for broader Rust, sim, near, service, formatting and lint coverage. Install `rustup target add wasm32-unknown-unknown` first. |
| Browser client | Follow the [browser setup](apps/web/README.md#run-it) for Node 24, WASI, the web target and the pinned wasm-bindgen CLI. Run `scripts/test.sh browser`, then `(cd apps/web && npx playwright install chromium webkit && npm run test:smoke)`. Run relevant full specs in both engines with `npm test -- service.spec.ts` there. |
| Android | With JDK 17 and Android SDK Platform 37.2 (target API 36), `scripts/test.sh android` generates Kotlin bindings from the host library and runs JVM tests. Follow [Android setup](apps/android/README.md) for the separate NDK build, lint, packaging and real JNI tests. |
| Apple | On a Mac with Xcode, XcodeGen and Rust targets, run `apps/ios/build.sh --debug-only` and `apps/macos/build.sh --debug-only`. Test shared values with `swift test --package-path apps/apple`. |
| Multi-device sync | Run `scripts/test-household.sh quick` or `scripts/test-household.sh extended`. See [development and Nightly builds](docs/environments.md) for installed tests and release checks. |
| Device behavior | Run the [installed checks](docs/clients.md#installed-checks) on phones, tablets and Mac. Record host, simulator or emulator separately. Verify real hardware and account interactions on dedicated test devices. |
| Standalone services | Run [mailbox](services/mailbox/README.md), [wake](services/wake/README.md) and [relay](services/relay/README.md) checks locally with test configuration. Exercise [home node](services/node/README.md) changes against disposable peers. |

`full` can skip ShellCheck, cargo-deny, relay checks, or Android JVM tests if their prerequisites are missing. Browser builds, Apple
builds, installed clients, worker integration and real model tests have
separate commands. State every missing or skipped check in the PR. See
[CI and scheduled coverage](docs/releases.md#12-ci--nightly-verification).

## Package dependencies

Run `python3 -IB scripts/contracts/dependencies.py` to check the five Cargo
workspaces offline. It reads metadata for every platform and feature.
The [dependency table](scripts/contracts/dependencies.py) distinguishes
runtime, build and test imports. Changes to it need the same review as the new
dependency. Keep the graph acyclic including tests. Device tests that exercise
an actual mailbox belong in [mailbox integration tests](crates/mailbox/tests)
or in [simulation](crates/sim). Faults in secure storage can be supplied at
the `KeyStore` boundary. Real clients disable default FFI features to exclude
simulator file keys.

The [hf-bench binary](bench/README.md) owns the evaluator and calls the same
Rust household API as other clients. Keep training inputs and held-out examples out of Git. The browser build checks every [bundle](apps/web/scripts/build.mjs),
including the offline worker and optional bundles, for runtime imports from the UI, npm dependencies
and shared runtime data. Keep publication, metrics and training code out of
those bundles. Run `(cd apps/web && npm run build && node --test scripts/ui-imports.test.mjs)`
after changing imports.

## Review ownership

The [ownership file](.github/CODEOWNERS) currently names one maintainer. These are review responsibilities. A change spanning
areas needs review of the affected contracts and clients.

| Area | Responsibility |
| --- | --- |
| `crates/` | Domain rules, storage and peer compatibility, command contracts, native bridge, service and CLI libraries |
| `apps/apple`, `apps/ios`, `apps/macos` | Shared Apple values and controls, Apple bindings, native interaction and installed tests |
| `apps/android`, `apps/web` | Android state, Compose, bindings and instrumentation, browser WASI adapter, UI and lab |
| `assets/`, `docs/` | Sources, rights, shared terms, design tokens and current product behavior |
| `services/` | Self-hosting, transport and node changes |
| `scripts/`, `.github/`, `tools/` | Generation, dependency pins, CI selection and evidence, harnesses and isolated developer tooling |
| `bench/`, `vendor/` | Evaluation fixtures, upstream patches, redistribution review and distribution inputs |

Dependabot covers the five Cargo roots, the browser npm root, Gradle and
workflows. Review the iroh, Worker and oi-kit pins together with their
consumers. Update both browser Ask engines with the matching model
manifests and caches. Regenerate voice packs with an ONNX runtime update.
Keep unrelated upgrades separate. When a working build needs coupled
updates, review the pins, lockfiles and affected consumers in one PR.

Keep each PR focused. Include the example that failed, what changed,
actual checks and remaining risks. See the [PR template](.github/PULL_REQUEST_TEMPLATE.md).
Keep private operational setup outside the repository. A change that
passes local checks still needs review. Publishing, signing and deployment
are separate from contributing a patch.

Code contributions are dual-licensed under [MIT](LICENSE-MIT) or
[Apache-2.0](LICENSE-APACHE). Identify the source and terms for third-party
materials. Follow the [Code of Conduct](CODE_OF_CONDUCT.md).
