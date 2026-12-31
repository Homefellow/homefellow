# Development, Nightly and production

For testing on a device that already has Homefellow, choose **Homefellow Dev**
or **Homefellow Nightly**. Check the installed identifier before enrolling.
Older internal packages and ordinary platform debug builds can still use the
stable identifier. A build label alone does not isolate a household.

| Channel | Installed name | App identifier | Invitation scheme | Household service |
| --- | --- | --- | --- | --- |
| development | Homefellow Dev | `org.homefellow.app.dev` | `homefellow-dev` | Empty by default, or an explicit local mailbox |
| staging | Homefellow Nightly | `org.homefellow.app.staging` | `homefellow-staging` | Staging mailbox and wake configuration |
| production | Homefellow | `org.homefellow.app` | `homefellow` | Release defaults and supported self-hosted enrollment |

The [channel list](../config/release-channels.json) is checked against the
platform inspectors. The [build command](../scripts/channel.py) reads the
staging origins from the two Worker configurations. It checks storage,
analytics, rate limit namespaces, push topics, and the binding between the
services. All three can read the same published model files. Keep real
contacts, calendars, photos, recovery words and invitations out of test
households. Device account access can expose real data across installations.

Use the browser preview or a Dev build with disposable local services for
local work. Standard builds can use project-hosted downloads and relays.
Nightly targets project staging. Hosting an invitation page alone leaves
creation and recovery defaults unchanged. For independent distribution,
[configure your own services and app identities](independent-builds.md).

### Which services can a build use?

| Action | What to expect |
| --- | --- |
| Create or recover a household | Android’s standard release defaults to `mailbox.homefellow.org`. Check the mailbox supplied to an Apple build. A self-hosted invite selects a mailbox for that join. It does not change creation or recovery defaults. |
| Share an invite | QR and paste work without the [optional static site](../services/links/README.md). For web links, the host, app identity and signing certificate must match. Keep the full link private. |
| Pair nearby | Normal builds can fall back to `relay.homefellow.org`. Apple Dev and Nightly use invite links instead. Android Dev and Nightly pair directly. A [hub tunnel](home-node.md#away-from-home) has its own relay setting. |
| Download Ask or voice files | An isolated household can still use project downloads. The [independent profile](independent-builds.md#choose-services) disables catalog downloads with `models: null`. A model server chosen in the app is a separate destination. |
| Try the browser | Built-in examples use a fictional household. Replaying an Ask turn does not run a model. Trying a live model can download large files. |

## Build from the repository root

Use Python 3.11 or newer, the [Apple prerequisites](../apps/apple/README.md)
or the [Android prerequisites](../apps/android/README.md). Build one channel
at a time in a checkout. The native toolchains reuse generated files.
Inspect the resolved settings before installing anything.

```sh
python3 -IB scripts/channel.py plan development
python3 -IB scripts/channel.py plan staging
python3 -IB scripts/channel.py build development android
python3 -IB scripts/channel.py build staging ios
python3 -IB scripts/channel.py build staging macos
python3 -IB scripts/channel.py build staging android
```

Set `HF_MAILBOX_ADDRESS` to the local test server's origin before building
Dev. The common command accepts localhost, loopback IPv4 or a private LAN
IPv4 address. An empty address disables enrollment. Unset the variable
when changing channels. Staging rejects conflicting service overrides.
The app checks enrollment destinations again for invites and recovery.

- `ios` targets simulators. `iphone` requires an installed matching provisioning
  profile and push entitlement for the configured relay. A preview omits
  Share, iCloud backup and associated domains. Mac previews omit Sparkle.
  Earlier Apple Dev builds used another Keychain group. Keep a cold copy and
  recovery material before replacing one. The older device harness shares
  the Dev identifier.
- Android Nightly uses a release build. Without a separate staging keystore it
  is unsigned and cannot be installed. Keep the same dedicated test signer for
  upgrades. The common preview command uses the current minute since the Unix
  epoch as its Android version code. Set a larger `HF_VERSION_CODE` for another
  build within the same minute. Android does not register for wake delivery. A configured relay
  address alone proves no delivery.
- The browser lab runs local fictional data. Use separate browser profiles for
  independent trials. It does not join these native staging households.

Use `--archive /absolute/new/folder` on a clean checkout to retain a local
APK or zipped app and a SHA-256 build record. Only use `--reuse-core` for
Android libraries built from that same revision in the same job. Treat
the simulator and unsigned archives as test output. There is no automatic
upload to an app store, App Shelf or a Mac feed.

## Choose the shortest check that answers the question

| When | Command or workflow | Evidence |
| --- | --- | --- |
| Editing | `scripts/test.sh focus --path PATH` | Lists affected jobs and small checks. Add `--run` for a suggested check. |
| A shared change | `scripts/test-household.sh quick` | Three independent command-line clients, photos, lost reply, retry, Family Screen, two authors and Undo |
| Pull request or merge group | CI | Mandatory fast checks, affected platforms and the quick household run with the Rust job. Native installed suites and browser smoke journeys have separate receipts. |
| Before a candidate | Manually dispatch CI on the exact commit | All client jobs, ordinary browser suite, staged package records, extended household, recovery and restart |
| Manual or opt-in daily at 03:47 UTC | Nightly | Full CI, local Worker checks, random histories and growth tests. |
| Before shipping | [Strict preflight](releases.md) | Exact release artifacts, physical devices, old clients, account integrations and reviewed evidence |

Run Nightly manually to check the full workflow on a new repository.
Set the Actions variable `HF_NIGHTLY_ENABLED` to `true` to also run it
daily. Otherwise scheduled jobs skip and provide no qualification evidence.
This setting has no effect on push, PR, merge queue or Dependabot activity.

During development, use `scripts/test.sh focus` to see which checks apply to
the current edits. Use `--run guards` for the offline contract checks.
Open a PR when the change is ready for the affected platforms. Updating the
same PR cancels its previous workflow. Pushes, other PRs and Nightly keep
their own runs.

When retrying a run with client jobs, choose **Re-run all jobs**. Build
artifacts and receipts include the attempt number. Retrying only the failed
jobs can leave CI Status without the other clients’ results for that attempt.

Every PR and merge group runs Detect Changed Areas, Fast Gate, public
submission validation and CI Status. The planner and verifier compare the
actual PR merge with its expected parents. For a queue they check the
event head, ref and ancestry and compare the entire group with its base.
A stale head or missing queue base fails. Edits confined to existing regular
text files at these paths need only those four jobs.

- The root README, contributor and agent guides, including `CLAUDE.md`
- `.github/PULL_REQUEST_TEMPLATE.md` and `services/links/README.md`
- `docs/environments.md`, `docs/qualification.md`, `docs/releases.md` and `docs/rules.md`
- The individual decision and research notes [listed in the planner](../scripts/contracts/ci.py)

Local `focus` checks the base revision and working files for these edits.
Fast Gate checks the Android build and workflow pins and repository hygiene.
CI Status repeats selection on the checked-out merge and checks each result,
including required skips. Mixing those guides with any other input, adding,
removing or renaming a guide, changing its mode, or an unknown input selects all jobs. Other Markdown can be a test input.
For example, browser parity reads the product and architecture guides.

On protected main, only the guides in `MAIN_GUIDES` qualify for this path.
Decision and research notes run the full matrix on push.
The public non-fork repository, ref, ordinary push flags,
before and after revisions and checked-out merge must agree. The first
parent must be the previous main tip and the merge tree must match the
second parent. All other pushes, manual runs and Nightly client runs keep
all jobs. A green guide check covers that documentation change only. Resolve
earlier code failures independently and obtain full evidence on the exact
candidate before promotion or release.

After verifying a main push, CI Status records the selected jobs and
their results in `integration-checks-<attempt>/integration.json`. The record
includes the exact revision, tree, run ID and attempt. When private workers
cover platform jobs, the record also lists their areas and receipt digest.
Guide-only runs record their platform skips. Check the workflow conclusion,
expected jobs and run identity before using the record. Full qualification
uses separate `verified-jobs-<attempt>` records and the candidate artifacts.

### Private workers for trusted PRs and merges

Push normally. All Actions jobs, including CI Status, stay on GitHub-hosted
runners. **Private verification** can accept results from a separately
installed controller on the first attempt for a same-repository PR into
main or its protected merge into main.
It makes outbound requests only. No public workflow can send it commands.
Keep [the controller policy](../scripts/contracts/private_pr.py) and the
installed copy under separate review. Changes to the workflow or verification
interfaces use hosted workers until the operator reviews and pins them locally.

The controller checks the numeric repository, PR author, original and current
run actors, and GitHub’s branch activity back to creation. For an open PR
it fetches the current merge ref and checks both parents, including the
current main tip.
Agents pushing under the owner's account qualify. A different bot needs
explicit approval by numeric account ID in both copies of the policy.
A Git author string, PR label or bot suffix grants no access.

For main, the controller checks the merger, the original PR and its branch
history, and GitHub's recorded PR merge from the previous main commit.
The exact commit must be in main's history with both expected parents and
the same tree as the up-to-date PR head. A later merge can start while
this commit is still testing. Each code merge gets fresh checks on **all
platforms**, including the iOS and macOS Debug and Release builds and
checks for debug features in Release. A PR result cannot cover a main push.

Forks, unverifiable histories, reruns, merge groups, other pushes and candidates
use the hosted path. The controller has 45 seconds to reserve the selected Apple
checks, Linux checks, or both. Unreserved checks run on GitHub immediately
after that decision. Once reserved, a failure or lost result blocks the
attempt. Use **Re-run all jobs** to get a fresh hosted run.

Each host works on one revision at a time. The controller admits up to three runs,
with room for one waiting run on the Mac and two on Linux. A new PR revision
supersedes older work on the same PR. As soon as a host finishes, it can
start its next run even if the other host is still busy. Linux work shares
a CPU budget and needs enough memory, shared memory and disk space.
If Cargo cannot resolve the locked dependencies for offline jobs before
acceptance, Linux checks stay hosted.

- The Mac uses one incremental simulator build, six disposable clones of
  blank devices and a separate macOS test build. A trusted developer can
  start the simulator build and boot the clones before pushing. Reuse
  requires the same source tree, build inputs, tools and intact products.
  Every attempt runs fresh tests against its own merge.
- Android builds one APK pair for fresh phone and tablet emulators. A
  separate checkout builds both ARM libraries and the Kotlin bindings,
  runs JVM tests and lint, and verifies the unsigned release APK. Gradle
  can reuse lint analysis when its inputs match. Each run regenerates the
  report and checks the results.
- Rust runs the workspace, feature matrix, service and household checks.
  The controller checks each command log and all 620 simulation seeds.
- The browser worker runs the WASI checks, lists the cases and tests
  the same bundle in Chromium and WebKit, including invitation links.
  The smoke journeys run concurrently across engines when at least three
  CPU slots are available.

The controller checks the device inventories, allowed skips, build digests,
destinations and [Linux results](../scripts/contracts/private_results.py).
It retains the raw receipts privately and posts their SHA-256 digest as a
[commit status](https://docs.github.com/en/rest/commits/statuses) on the
tested merge. The context binds the event, run, attempt and exact worker set.
CI Status independently checks the publisher, context, merge, push history,
worker count and digest. It trusts the controller to verify the private
receipts. Change detection, Fast Gate, submission checks and CI Status
always run on GitHub. Private results never qualify a build for release.

### Hosted platform jobs

On hosted PRs and main pushes the [iPhone and iPad suites](clients.md#installed-checks)
share one Debug build. Each size uses two hosted Macs, one for household entry
and one for the rest of the tests. Each worker boots one fresh simulator.
CI Status compares the combined results for each size with Xcode’s full
test plan. Other events run the whole suite on one worker per size.
The build job checks Release outside PRs and verifies staging on
scheduled and manual runs. Up to three browser groups can run concurrently.

The Rust workspace and Clippy jobs run alongside two history workers.
One runs the 300-seed mailbox test and the other runs the remaining 320
seeds. CI Status checks both groups, their run identity and every seed.
Same-repository PRs can reuse Cargo dependencies and the UniFFI generator.
Keys distinguish jobs, runner images, toolchains and locked dependencies.
Both Cargo and native keys include the job's build scripts, workflow
settings, shared steps and host setup. They omit independent jobs and
the separate Android emulator setup. Changes to the installed Android
test matrix, for example, leave the iOS simulator build key intact.
On a miss, the job cleans workspace outputs from each profile and target
before saving. A PR can populate its own merge ref. Only hosted jobs on
main pushes seed shared entries. Private workers keep their caches local.
Forks, merge groups, pushes and release rehearsals never restore these caches.

Clean builds on main also seed the native library caches for same-repository
PRs. Each Android ABI has a separate entry. ARM64 supplies the Kotlin
bindings for both ARM architectures. The iOS simulator and Mac entries
include their Swift bindings and test mailbox. On a simulator cache miss,
PRs can use the fully optimized library from main. If both lookups miss,
the PR compiles with optimization level 1 under a separate key. The Mac
PR job builds its Debug app once with the disposable test identity and
checks the key store in that tested bundle.

Native keys also cover build settings and tracked files by default,
including embedded data. Exceptions include Swift, Kotlin, selected
display resources, reviewed guides and test-only code. Before saving,
CI checks Cargo’s dependency files for references to excluded paths.
On an exact hit, CI verifies the expected file list and digests
before installing anything. Missing or damaged entries trigger a build.
App assets, app packages, test bundles and results are built or collected
again on every run.

Android ARM64 and ARMv7 compile in parallel. The JVM, lint and unsigned
Release jobs each check both artifacts against the revision, run, attempt,
NDK, Rust toolchain and build job digests before using them. Release APK
verification and the isolated staging check stay with Release assembly.

Android emulator builds and installed tests use separate disposable Linux runners. The install
job checks both APKs against the build job’s manifest for that attempt.
The final CI decision requires both jobs and the phone and tablet results.
CI Android tablet tests use a 1280 × 800 display at 160 dpi to keep the
same 1280 × 800 dp layout with less software rendering. Local tablet runs
use 2560 × 1600 at 320 dpi. Both wait for queued installation broadcasts
on API 36 and check the emulator is offline before the app opens.

GitHub Actions runs the 20 browser smoke journeys serially. Full verification
also runs six browser groups in separate Linux jobs. Groups that contain only
WebKit tests use three Playwright workers. The other groups use four.
CI skips trace recording.
Local runs use two workers and keep failure traces.
The case inventory, per-test deadlines, required results and retry checks
are the same. To reproduce that smoke configuration after building the client,
run `GITHUB_ACTIONS=true npm run test:smoke` from `apps/web`.

`scripts/test-household.sh extended` runs the household first without a hub,
then with a restarting hub and a scripted Ask calendar change. It also exercises
offline reopening and source-loss recovery. With a reviewed earlier binary
supply both values from its retained release record.

```sh
HF_PREVIOUS_CLI="$previous" HF_PREVIOUS_SHA256="$previous_sha256" \
  scripts/test-household.sh extended
```

A wrong or identical binary fails the check. Without a previous binary, the
same-build exercise provides no evidence of an upgrade. Full manual CI and
Nightly require the [first-release controls](upgrade-fixtures.md) for the
declared initial version. The historical rehearsal needs its own reviewed
plan and source ancestry. Retain the actual artifacts for installed checks.

In manual and scheduled CI the tablet job also runs
`apps/android/scripts/test-installed.sh --mixed` on a new disposable tablet
emulator with a debug APK and a separate CLI peer.
It installs over the offline household twice, replays a save and checks file
bytes, pending edits and both authors' Undo. Locally, set both
`HF_ANDROID_PREVIOUS_APK` and `HF_ANDROID_PREVIOUS_SHA256` to exercise an
earlier debug APK signed with the same key. Without them this is a reinstall
control. Keep this test on a dedicated emulator. It uses the debug command
receiver, which is absent from distributed builds.

## Inspect CI timing and failures

Keep job data, logs and reports in a private directory outside Git. To sample
recent completed CI runs with GitHub CLI and jq, use the source
repository and collect every attempt, including attempts before a rerun.

```sh
sample=$(mktemp -d)
api='repos/{owner}/{repo}/actions'
gh api "$api/workflows/ci.yml/runs?status=completed&per_page=20" > "$sample/runs.json"
jq -r '.workflow_runs[] | .id as $id | range(1; .run_attempt+1) | "\($id) \(.)"' \
    "$sample/runs.json" | while read -r id attempt; do
  gh api "$api/runs/$id/attempts/$attempt/jobs?per_page=100" \
    > "$sample/jobs-$id-$attempt.json" || exit 1
done
python3 -IB scripts/contracts/ci_report.py "$sample"
python3 -IB scripts/contracts/ci_report.py "$sample" --json > "$sample/report.json"
```

Optionally put the extracted client receipts for each attempt under
`receipts/ID-ATTEMPT/` in the sample and raw failed job logs at
`failure-JOBID.log`. Run the report again to see skipped and duplicate
cases and recurring failures. Logs can identify individual XCTest, Android
and Playwright failures when the upload step never ran. Absent results are
unknown. A repeated step or case name alone cannot establish a common cause.

Elapsed time ends at CI Status. It starts at workflow creation for the
first attempt, at rerun start for the latest retry or at first job creation
if an earlier retry lacks a start time. The first failure uses failed step
completion or, without a failed step, job completion. The JSON separates
job creation, queue and execution, including individual setup, build and
test steps. A combined step can include all three. Parallel jobs overlap.
Use the last dependency and CI Status times to locate the delay. Later
sections follow the existing lines.

The first failed job is the earliest failed upstream job to complete,
which is when its check turns red. The report gives how much later CI
Status finished. Costs are grouped by runner pool from the requested
labels: queue is time waiting for a runner and execution is runner
occupancy. No billing rates are applied. Retries show each attempt's
status and execution, the wait before the rerun and the jobs that
failed and then passed. A pass after a retry does not show the cause.
Incomplete lists missing snapshots, estimated starts, jobs that never
completed, missing labels or logs and jobs from an earlier attempt,
which are not charged. This
diagnostic report has no role in merge or release approval.

## Qualify a device set

1. Run the [guided handoff](../tools/harness/README.md#guided-native-handoff)
   on dedicated lab devices against a disposable local service. Record exact
   builds and whether each target is simulated or physical. The automatic
   household rehearsal uses separate processes and the real core. Native
   jobs run separately. A passing CI run alone cannot establish end-to-end
   interoperability between installed Apple and Android apps.
2. Install all three identities side by side on each supported test platform.
   Use different fictional homes. Try same-channel and wrong-channel links and
   restores. Record the actual service, file root, notification identity and
   expected private views. Upgrade, reset and remove the test apps in turn.
   Reopen the stable app and check its household, keys, links and update settings.
3. Repeat with the oldest and previous supported binaries, leave one peer
   behind, interrupt an offline update and restore onto a replacement. Compare
   file bytes, ownership and pending changes. Preserve the originals. A reader
   can change SQLite sidecars even when refusing a newer database.
4. On an iPhone or iPad check that Hide Similar keeps the best picture from
   each burst and unrelated pictures. Use the photo curation test on device
   and review the result with a real album of test images. Simulator Vision
   feature prints can group visibly different images. The simulator checks
   selection with known groups and verifies the winners of the groups Vision
   returned. It cannot establish grouping quality on hardware.
5. Verify locked-device wake, real account access, model memory and accessibility
   on hardware. Record missing capabilities as open. Check that a failed build,
   missing receipt or interrupted delivery leaves the prior working build available.

## Hosted checks and delivery

Require **CI Status** from GitHub Actions on main and every supported
maintenance branch. Start with up-to-date pull requests. Test a fork PR,
a stale base, an intentionally failing job and a missing result. Confirm that
two individually passing changes cannot land together if their combination
fails. If enabling a merge queue, also test a group with multiple changes
before relying on it. Review workflow and verifier changes independently.
A workflow in a PR can itself change. Keep runner access, private data, signing,
delivery and privileged benchmark judging outside the public project.

The read-only workflows use disposable Ubuntu 24.04 and Apple silicon
macOS 26 jobs. Checkouts discard credentials. The [setup script](../scripts/ci-host.sh)
prepares job-local tools and uses the repository Rust pin. Linux jobs use
Node 24, LLVM 18 for WASI, the Android 37.2 SDK, JDK 17, KVM and an API 36
Google APIs x86_64 image as applicable. Apple jobs require Xcode 26.6,
XcodeGen, OpenSSL 3 and an installed iOS runtime. A missing tool, device
or receipt fails the required job.

The browser bundle and Android test APKs travel as same-run, attempt-specific
artifacts. Consumers verify their build identity and digests. Keep only
synthetic test data in public jobs. APK handoffs expire after one day and
browser handoffs after three. Receipts last three days on PRs and fourteen
days on other runs. A manual dispatch collects the checked inputs in
[a portable candidate artifact](qualification.md#collect-and-review).
Use **Actions → CI → Run workflow** for the exact candidate revision.
A full run also verifies the simulator, Mac and unsigned Android staging
records against the channel, identity, settings, revision and run attempt.
It publishes no staging package. Live model hosting checks require a
separate authorized operations run.

For a signed internal release, use a trusted build machine, the passing source
revision and separate test profiles. Verify every signed package again. Retain
a versioned set with hashes, notes and the previous working set before replacing
a link. Keep the current link unchanged until the whole set passes and
[authorization covers delivery](../AGENTS.md#scope-of-authorization) to
that destination.
Check the package ID and signer. The [iOS release script](../apps/ios/README.md#a-build-for-real-phones)
uses the production identity. Never substitute it for a
missing preview build. Rolling back a link does not downgrade stored data.
Prefer a forward fix when the installed data format has changed.

For production, follow [releases](releases.md) including the
[maintenance branch rule](releases.md#patching-a-shipped-release).
Check older clients against service changes before rolling them out. A tag
does not authorize signing, publication or a service deployment.
