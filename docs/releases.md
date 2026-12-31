# Releases & Deployment Runbook

This runbook is for maintainers with release or service authorization. For a
local change use the [contributor guide](../CONTRIBUTING.md). Keep credentials,
private host settings, actual provisioning profiles and operational incident
records outside Git. Review the exact candidate and its evidence before any
external action. A successful local preflight creates no tag or release.

This runbook covers the following components.

1. [Versioning & Pre-Release Contract Checks](#1-versioning--pre-release-contract-checks)
2. [iOS & iPadOS (`apps/ios`)](#2-ios--ipados-appsios)
3. [macOS Direct Distribution & Sparkle (`apps/macos`)](#3-macos-direct-distribution--sparkle-appsmacos)
4. [Android (`apps/android`)](#4-android-appsandroid)
5. [Home Node Packaging and Updates (`services/node`)](#5-home-node-packaging-and-updates-servicesnode)
6. [Store submissions](#6-store-submissions)
7. [Cloudflare Mailbox (`services/mailbox`)](#7-cloudflare-mailbox-servicesmailbox)
8. [Cloudflare Wake Relay (`services/wake`)](#8-cloudflare-wake-relay-serviceswake)
9. [Iroh Relay (`services/relay`)](#9-iroh-relay-servicesrelay)
10. [Service checks](#10-service-checks)
11. [Ask On-Device Models (`assets/lists/models.json`)](#11-ask-on-device-models-assetslistsmodelsjson)
12. [CI & Nightly Verification](#12-ci--nightly-verification)

All secrets (signing certificates, keystores, APNs `.p8` keys, Cloudflare tokens, App Shelf tokens) live **outside Git** and are passed via environment variables or protected local files (`chmod 600`).

> **Shortcut:** An optional root [`justfile`](../justfile) wraps common commands (`just --list`), while all underlying scripts stay standalone and executable without `just`.

---

See [development, Nightly and production](environments.md) before installing a
test build. Strict Apple checks compare the package mailbox with the production
default or the reviewed `HF_MAILBOX_ADDRESS` override. Staging defaults are rejected.

## 1. Versioning & Pre-Release Contract Checks

The root [`VERSION`](../VERSION) file is the single source of truth for the release version (`X.Y.Z`).

### Bumping the version

Before a bump, review the [first-release plan](upgrade-fixtures.md#first-release).
The bump script leaves its declared version unchanged. If the intended first
version changes, review that declaration separately and repeat the first-release
checks. After the first release tag, replace the plan and its CI and preflight
checks for the next build with required verification against retained writers.
Keep qualification blocked until those checks pass.

```sh
scripts/bump-version.sh 0.2.0          # updates the version files and runs scripts/check-contracts.sh
scripts/bump-version.sh --dry-run 0.2.0
```

`bump-version.sh` keeps these files synchronized:

- `VERSION`
- `Cargo.toml` (`[workspace.package].version`)
- `services/mailbox/Cargo.toml`
- `apps/web/Cargo.toml`
- `services/wake/Cargo.toml`
- `services/relay/check/Cargo.toml`
- `apps/ios/project.yml` (`MARKETING_VERSION`)
- `apps/macos/project.yml` (`MARKETING_VERSION`)
- `apps/android/app/build.gradle.kts` (`defaultVersionName`)
- `services/node/home-assistant-addon/config.yaml` (`version`)

After bumping, `bump-version.sh` refreshes all 5 `Cargo.lock` files offline (`Cargo.lock`, `apps/web/Cargo.lock`, `services/mailbox/Cargo.lock`, `services/wake/Cargo.lock`, and `services/relay/check/Cargo.lock`) and runs `scripts/check-contracts.sh`. Update `CHANGELOG.md`, then run advisory checks and collect the
[qualification evidence](qualification.md) for strict preflight.

```sh
rustup target add wasm32-unknown-unknown  # once per toolchain for the standalone mailbox check
scripts/release-preflight.sh           # advisory checks on clean main, including available local tools
scripts/test.sh dev                    # Rust development and offline guards
scripts/test.sh full                   # broader Rust checks and available local tools
scripts/test.sh browser                # separate browser build and core checks after apps/web setup
```

Advisory preflight can report success with a partial run, overrides or outstanding
release notes. Keep the individual warnings. Before a release decision use
`scripts/release-preflight.sh --strict --evidence "$QUALIFICATION_INDEX"` with
the absolute private index path. This requires a new version with a matching
changelog section on a clean release branch, approved evidence, complete jobs and checked
packages. It reruns both full local and browser tiers. Candidate review and
permission to distribute are separate decisions. The strict check verifies
the review record against the qualification index. It cannot grant authority
to act on a destination.

Use [the scope of authorization](../AGENTS.md#scope-of-authorization).
Production signing, tags, uploads, feed changes and deployments require
explicit owner authorization for the action and target. Check whether the
existing authorization covers them before asking. For staging, verify the
destination and run the service checks. A production-identity build still
uses production signing even if intended for internal testing.

`full` can skip ShellCheck, cargo-deny, relay, and Android JVM checks.
Record missing checks separately. For a complete local run on Linux use
`scripts/test.sh full --require-all`. It requires all conditional checks
and verifies all 620 seeds across four history suites. Each suite runs in two
partitions or four on hosts with at least 16 logical CPUs. The full local run
and CI run the workspace once with the rustls Ask agent. They also exercise
the Ask FFI in a build without the agent, where the expected refusals differ.
The dev tier still runs the standalone agent tests without a TLS backend.
With an existing debug build and at least 16 logical CPUs, the full tier runs
the workspace alongside the other checks. It waits for both and reruns the
Android JVM tests even if the compiled classes are current.
Unset simulation filters first. Set `HF_HISTORY_RECEIPTS`
to a new directory path to retain the four results. Installed apps, the browser
suite, worker integration and live models require separate runs. The CI workflow covers
pull requests, merge groups, pushes to `main` and `release/1.0` and manual dispatch. A tag alone
does not run that workflow. On manual dispatch CI Status exports
`verified-jobs-<attempt>/verified-jobs.json` after validating the planner,
job results and installed and browser receipts. The export omits unrelated
job outputs. Download the [portable manual evidence](qualification.md#collect-and-review)
within fourteen days. Confirm the final job itself completed successfully and that
the branch rule requires it. The file alone cannot establish either fact.

`scripts/check-contracts.sh` runs offline and checks these inputs.

- Version parity across all files listed above.
- Relay versions in `services/relay/relay.pins` and [four manifests](#9-iroh-relay-servicesrelay).
- Cross-repo tool pin parity (`worker-build`, `ANDROID_NDK_VERSION`, and `wrangler`).
- Valid canonical Ask model manifest (`assets/lists/models.json`).
- Design token parity (`assets/design/tokens.json`): the colours, each person's colour, the pastel fills, the type styles and the space scale typed into `apps/ios/Design`, `apps/macos/Design/MacPalette.swift`, Android's `design/AppDesign.kt`, `screen/ScreenLook.kt` and `screen/ScreenData.kt`.
- Shared Lists labels generated for Swift, Kotlin and TypeScript.
- Structural leak guard across tracked files, with an optional local
  `~/.config/homefellow/leak-patterns.txt`. This covers current files only.
- Cloudflare deploy `wrangler*.toml` sanity (`test-hooks` disabled, `workers_dev = false`, `preview_urls = false`, wake `invocation_logs = false`).

### Patching a shipped release

Cut new versions on `main`. For a 1.0 patch while main advances, branch from the
last shipped tag on the supported `release/1.0` line. Start with a full clone
and freshly fetched, reviewed release tags. Verify the branch ancestry first,
even if a branch of this name already exists. Do not repurpose a prerelease
branch or publish from an old checkout.

Run `python3 -IB scripts/lib/release_evidence.py --check-line` on the candidate.
For example, version 1.0.1 requires the most recent local 1.0 tag to be
`v1.0.0`, its VERSION file to agree and that commit to be a first-parent
ancestor. Apply the same branch protections, manual CI, package checks,
hardware matrix and strict preflight to the patch as to main. Check the
remote branch protections, tag provenance and latest shipped version
separately. Port the fix and regression test to main as a reviewed change.
Release a forward fix when a previous binary cannot safely open current data.

### Reviewing source for distribution

Before proposing a public history, use a complete clone and bind the review
to one commit. Run `python3 -IB scripts/contracts/hygiene.py --history HEAD`
privately. It compares commit and file coverage to the reachable Git graph.
It rejects a shallow history, missing content or a finding. Output identifies
categories and object IDs. A matched pattern can be a test, a removed file,
an old guard or a commit message. Investigate affected objects privately.
The local pattern file contains one literal per line, or `regex:` followed
by a regular expression. Never put its contents in a report.

Use the [distribution inventory](distribution.md) to review each package.
Keep a proposed export on hold until findings, binary provenance, notices,
author metadata, any additional refs and the destination are reviewed.
Raw archives, signed packages, the site and public Git history have
different contents. The guard checks paths and text. It cannot inspect
the meaning of media or grant redistribution rights. An export decision
does not authorize a history rewrite.

### Building with local voice

Set `HOMEFELLOW_VOICE_LOCAL=1` in the environment of the iOS, Mac or Android build command to include the
on-device speech runtime. The Apple harnesses and iOS release wrapper forward this setting to the build Mac. The default is `0`.
For iPhone and iPad, the release script checks the link to the embedded speech framework and signs it with
the same distribution identity as the app.
Typed Ask, including changes and Undo, works independently of this switch. Each app checks the linked
runtime before offering voice downloads, spoken turns or hands-free listening. Builds without local voice
still allow removal of earlier downloads. System dictation and Android's system read-aloud work independently.
With `-PskipCore` or `--skip-core`, Android reuses the previously built native libraries,
so build those with the same setting first.

---

## 2. iOS & iPadOS (`apps/ios`)

### Device signing and internal distribution

Use [the iOS guide](../apps/ios/README.md) for local work. The device
[release wrapper](../apps/ios/scripts/release.sh) uses the production app
identity. Its `build` path signs a package. Its `release` path also uploads
to the configured destination. Neither is needed for simulator development.
Keep the signing inputs, service credentials and distribution instructions
with the operator.

`release-mac.sh` automatically:

1. Compiles `homefellow-ffi` for `aarch64-apple-ios` with `--no-default-features` (no `FileKeyStore`) and verifies `open(folder:)` is absent from generated Swift bindings.
2. Compiles the `Release` configuration and verifies zero debug-only switches (`HFPreview`, `HFSeedMailbox`, `HFPlace`, preview seed strings) leaked into the bundle while `KeychainStore`, `llama_model_load`, and `ggml_metal` are present.
3. Signs inside an ephemeral keychain (removed on exit), verifies entitlements (`get-task-allow = false`, Keychain access group), and checks `Info.plist`.
4. Enforces strictly monotonic `IOS_BUILD_NUMBER` (default UTC `YYYYMMDDHHMM`).

### Capabilities every iPhone build carries

A build people install has **iCloud Documents** (container `iCloud.org.homefellow.app`: automatic backups to
"iCloud Drive, Homefellow", `apps/ios/Core/Phone/Backups.swift`) and the **share extension** (`HomefellowShare`,
Share → Homefellow) with the app group `group.org.homefellow.app`. `release-mac.sh` signs with
`com.apple.developer.icloud-container-identifiers`, `icloud-services` (`CloudDocuments`) and
`ubiquity-container-identifiers`, and stops when the app's profile lacks iCloud Documents or the app group, or when
the share extension's profile (`ios-homefellow-share.mobileprovision`, or `IOS_SHARE_PROFILE`) is missing.
`IOS_ALLOW_MISSING_CAPABILITIES=1` lets an early internal build go without them, with a warning. The simulator's
entitlements (`apps/ios/Config/Homefellow.entitlements`) carry the same keys.

Push wake needs `IOS_APS_ENVIRONMENT=production` (the profile must allow push) **and** `HF_WAKE_RELAY`; setting the
relay without push is refused, since the phone would get no token (`services/wake/DEPLOY.md`).

`scripts/release-preflight.sh` reads the profiles locally or from the build Mac named by `HOMEFELLOW_IOS_HOST`.
Each must contain a team identifier, the matching platform, entitlements and an expiry date. The app and
its share extension must belong to the same team. The structural check reads the embedded property list.
The signer verifies the signature and the entitlements of the resulting application.
The preflight reports missing capabilities and problems with the Sparkle configuration in the same run.
`--skip-signing-check` skips only the profile checks.

### TestFlight and App Store

Verify the signed archive, both profiles, the production endpoints, the
build number and the same Release symbol checks before distribution.
Keep submission records with the operator.

---

## 3. macOS Direct Distribution & Sparkle (`apps/macos`)

The [DMG script](../apps/macos/scripts/release-dmg.sh) builds, signs,
notarizes and staples a disk image for the selected architecture. Use
`apps/macos/scripts/release-dmg.sh --dry-run` for a local planning check.

What `release-dmg.sh` needs and checks besides the identity:

- **iCloud Documents** (automatic backups): a Developer ID provisioning profile for `org.homefellow.app` with the
  iCloud container `iCloud.org.homefellow.app`, at
  `${HOMEFELLOW_CONFIG_DIR:-~/.config/homefellow}/macos-homefellow.provisionprofile` (or `MACOS_PROVISION_PROFILE`).
  It is embedded as `Contents/embedded.provisionprofile` and the iCloud keys (with the team's identifiers and
  `icloud-container-environment` `Production`) are added to the signature. Without it the script stops
  (`MACOS_ALLOW_NO_ICLOUD=1` for a local test build). The committed entitlements can't carry these keys: a locally
  signed Mac app with them is killed at launch.
- **Sparkle** (the Mac updating itself, `apps/macos/App/MacUpdates.swift`): `apps/macos/project.yml` embeds
  Sparkle 2 (Swift package) and names the appcast (`SUFeedURL`, default
  `https://releases.homefellow.org/appcast.xml`) and the EdDSA public key (`SUPublicEDKey`), both from
  `HF_SPARKLE_FEED_URL` / `HF_SPARKLE_PUBLIC_KEY` in `apps/macos/Config/Homefellow.xcconfig`. Debug builds
  clear the public key so local apps and tests do not check the production feed. A build with no key
  doesn't start the updater and offers no "Check for Updates…"; `release-dmg.sh` and the preflight refuse a release
  without a 32-byte key. Before signing a notarized release, `release-dmg.sh` compares the public key in the
  built app with the one returned by `generate_keys -p` on the signing Mac. It stops if they differ or the
  signing key is missing. Sparkle's pieces are signed one by one (no `--deep`). After notarizing, Sparkle's
  `sign_update` signs the DMG with the private key in the release Mac's Keychain and writes
  `Homefellow-<version>-<arch>.dmg.sparkle.txt` for the appcast.

Keep the Sparkle signing key separate from the Apple signing identity.
Consult the [rotation guide](https://sparkle-project.org/documentation/#rotating-signing-keys)
before changing either. The [feed generator](../scripts/generate-appcast.py)
uses the signed DMG and release notes. Check the previous entries, the
configured feed address and the package signature before a feed change.

---

## 4. Android (`apps/android`)

Android releases are built and verified by [`apps/android/release-app.sh`](../apps/android/release-app.sh).

### Local validation and release inputs

Use `apps/android/release-app.sh --dry-run` to inspect the plan. Android
CI can build an unsigned Release APK to check minification and structure.
For distribution, supply the correct signing inputs outside the checkout.
Verify the signed APK and any store bundle against the chosen channel.
See [Android builds](../apps/android/README.md).

Defaults:

Defaults:

- `HF_VERSION_NAME` defaults to root `VERSION`.
- `HF_VERSION_CODE` defaults to UTC `YYYYMMDDHH` (fits safely inside Android's 32-bit `int` / Play Store `2,100,000,000` ceiling).

What `release-app.sh` enforces before writing artifacts and `SHA256SUMS.txt` into `apps/android/out/release/`:

1. Clean Git tree across `apps/android`, `assets`, `crates`, `Cargo.toml`, `Cargo.lock`, and `VERSION` (override with `--allow-dirty` only for local tests).
2. 2-ABI native build (`arm64-v8a` with `ask-local` + `libc++_shared.so`; `armeabi-v7a` with `ask-agent`; zero `FileKeyStore` bindings).
3. `:app:testDebugUnitTest` passes before packaging.
4. Built Release APK inspection:
   - Contains `lib/arm64-v8a/libhomefellow_ffi.so`, `lib/arm64-v8a/libc++_shared.so`, and `lib/armeabi-v7a/libhomefellow_ffi.so`.
   - Only ARM libraries, with the expected ELF architecture. The 64-bit libraries and the APK layout pass 16 KB alignment checks.
   - The SDK's `aapt2` reads the packaged manifest. It must identify `org.homefellow.app` at the requested version and code, with backup off and no debug receiver, debugging or test flag. Both `aapt2` and `zipalign` are required.
   - DEX files exclude the staging mailbox and debug receiver. The build also checks `HTTPS_ONLY = true` and the mailbox in the generated Release `BuildConfig` when present.
   - `apksigner verify --verbose` passes when signed.

A signed build writes both the revision-specific APK and an identical `homefellow-<version>.apk`.
Both appear in `SHA256SUMS.txt`. Publish the latter at `<version>/homefellow-<version>.apk` before
updating `latest`. The website checks that path before redirecting `/download/android`.
Unsigned verification builds omit the download copy from their outputs and checksum list.

---

## 5. Home Node Packaging and Updates (`services/node`)

The [packager](../services/node/package.sh) produces the node archive,
checksum list, version marker and [installer](../services/node/install.sh).
Use `services/node/install-test.sh` for an offline installation, upgrade,
tamper and rollback exercise. For an independent installation, verify
the chosen operator's release directory and set `HOMEFELLOW_RELEASES_BASE`.
Confirm the actual artifacts before advertising an installer URL.

## 6. Store submissions

Keep listings, screenshots, filing records and upload instructions in
private release operations. Validate them against the actual signed build.

## 7. Cloudflare Mailbox (`services/mailbox`)

Roll out the mailbox before distributing clients that retry invitations. The new mailbox acknowledges
the same pending invite when a device retries after a lost answer. Older mailboxes return a conflict.

Follow the [mailbox operator guide](../services/mailbox/DEPLOY.md).
Use `services/mailbox/check.sh` for local tests. Keep local overrides out
of Git. A local `wrangler.local.override.toml` can override environment
selection. Inspect its bindings and routes before any live action.

## 8. Cloudflare Wake Relay (`services/wake`)

The same local override precautions apply here. Use `services/wake/check.sh` for local checks. Follow the
[wake guide](../services/wake/DEPLOY.md) for independent hosting.
Verify delivery on a properly provisioned device before relying on push.

## 9. Iroh Relay (`services/relay`)

See the [relay guide](../services/relay/README.md). Keep
`services/relay/relay.pins` aligned with the manifests for `crates/near`,
`crates/mailbox-client`, `crates/node` and `services/relay/check`.
Run `scripts/check-contracts.sh` and `services/relay/check-config.sh`.
Check real pairing separately against the chosen relay.

## 10. Service checks

Verify the [join page and association files](../services/links/README.md)
on the intended host. For a distribution with a separate website, check its
configuration, download links and update feeds against the approved packages.

## 11. Ask On-Device Models (`assets/lists/models.json`)

[`assets/lists/models.json`](../assets/lists/models.json) is the single source of truth for downloadable on-device Ask GGUF weights — bundled directly into both iOS and Android and loaded at runtime.

### Preparing the five V1 downloads

Native packages use the prepared `-split.gguf` variants. The browser uses
its own [main](../apps/web/ui/ask/release.json) and [compact](../apps/web/ui/ask/compact.json)
pins. Check the exact size, digest, model runtime and notices for each
variant separately. The sixth entry in the [catalog](../assets/lists/models.json)
is external. Weight preparation, training evidence and uploads stay with
release operators. Test a clean download, interruption and offline reuse
on supported hardware before distribution.

## 12. CI & Nightly Verification

| Workflow | Trigger | Jobs & Coverage |
|---|---|---|
| [`.github/workflows/ci.yml`](../.github/workflows/ci.yml) | Every PR, merge group and push to `main` or `release/1.0` (full matrix except [guide-only main merges](environments.md)) | `fast-gate` (contracts, Swift screen inventory, `rustfmt`, `shellcheck`, `actionlint`, `cargo-deny` across all 5 workspaces, relay systemd/budget); `rust-core-and-matrix` (workspace, Ask agent and household checks), `rust-histories` (all 620 simulation seeds), `rust-checks` (Clippy, `--no-default-features`, `ask-local`, `wasm32`, standalone services); `android` and `android-arm32` (ARM libraries and bindings), `android-gradle` (JVM tests, lint and verified R8 Release APK), `android-test-apks` (x86_64 app and instrumentation packages), `android-installed` (parallel Linux phone and tablet jobs each verify both packages and run JNI tests); `ios-build` (simulator build and Release leak check outside PRs), `ios` (complete phone and tablet plans split across four Macs on hosted PRs and main pushes); `macos` (native build and tests), `browser-build` (WASI, bundle and Playwright test list), `browser` (both engines), `ci-status` (required aggregator). |
| [`.github/workflows/nightly.yml`](../.github/workflows/nightly.yml) | Manual dispatch or [opt-in schedule](environments.md) | Full CI, `sim-fuzz-and-scale` (`HOMEFELLOW_SYNC_RANDOM_RUNS=50` + calendar, foreground sync and recovery growth); `cloudflare-workers` (`services/mailbox/check.sh` & `services/wake/check.sh` under `wrangler dev`). Verify live model hosting separately before release. |


The Rust job runs the quick household rehearsal. Full CI adds the hub,
scripted Ask, first-release controls and preview build checks. See
[the environment guide](environments.md) for the daily full matrix,
pinning an earlier client and the separation between inspection and delivery.

[Change selection](../scripts/contracts/ci.py) compares the PR merge or complete queue tree with its event base.
A move counts as a deletion and an addition. Apple edits build both native targets.
An empty diff or an unfamiliar input selects all jobs. The final check independently
computes the selection, requires the planner and fast checks, and accepts a skipped platform job only when
excluded or covered by [verified private checks](environments.md#private-workers-for-trusted-prs-and-merges).
On the first attempt for a trusted PR or its protected merge into main, the controller can reserve the selected
Apple or Linux checks independently. The hosted gate verifies the report for
the current merge and exact reserved worker set, plus all remaining hosted
checks. This path cannot produce release evidence.
A new PR update cancels the previous run on that PR.
Pushes, scheduled checks and manual candidates each have a separate group.
A guide-only result cannot establish that previous code passed or qualify
a promotion. Use full manual CI on the exact candidate for release review.
Rehearse the decision
locally with `python3 -I -m unittest discover -s scripts/contracts -p test_ci.py`.
The browser build records the locked inputs, exact Node version, WASI
and output digests and independently enumerates the cases. Each hosted browser
job downloads the same attempt’s bundle, checks its manifest against
the build job, and verifies the bundle again after testing. Selected PR, queue and push jobs
run both engines on the smoke list. Manual and scheduled full client runs also split the ordinary
suite into six shards. Their union must equal
the inventory exactly once.
The two speed checks per engine are reserved for live verification. The
[receipt checks](../tools/harness/browser_receipts.py) reject any other skip.

Hosted device jobs upload one JSON result per profile. CI Status retrieves the
current attempt’s results and checks their revision, tree, app digests,
destinations, required names and outcomes against the same checkout. Hosted Android
phone and tablet jobs each upload a separate receipt. Both emulators must
install the same two APKs. Phone and tablet Swift results cover
each other's size-specific exclusions. A focused local run cannot replace
the complete suite. After an incomplete hosted attempt, rerun **all jobs**
so every receipt belongs to the same attempt.

Run the scheduled scale cases locally with
`HF_GROWTH_TASKS=20000 scripts/test.sh growth`. It requires each named test
to run in release mode. The calendar cases exercise repeated imports,
multipart history over four years, a busy year of agenda reads and
5,002 appointments over both ICS and CalDAV. A second copy checks the
last appointment after earlier events enter the calendar. The
backlog test times foreground edits and verifies replay and convergence.
The recovery test grows from 100 to 20,000 tasks with eight enrolled
devices and 200 local chats. It times the reader replacement separately
and verifies an offline restore after every stage. Timings are diagnostic.
Compare runs on the same host with the same workload and storage.

Check hosted job results and branch protection separately.
