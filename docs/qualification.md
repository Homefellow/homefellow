# Candidate qualification

Use private, synthetic evidence for one source revision and one full hosted
attempt. The [release runbook](releases.md) covers the separate distribution
steps. No check here tags, signs, uploads or deploys an artifact.

## Candidate files

[The file checks](../scripts/lib/release_packages.py) inspect the actual
candidate inputs. Retain them with their build logs outside the repository.
Each package has its own SHA-256. Preserve the individual signatures and
the original installation media for review.

| Name | File and checks |
|---|---|
| `ios` | Device IPA. The app and share extension need the expected identifiers, versions, executables, profiles, code resources and privacy manifests. Check the iCloud folder, app group, mailbox and any push configuration. |
| `macos` | ZIP of the signed `Homefellow.app` from the candidate disk image, with the app at the top level. Check the embedded profile, iCloud folder, privacy manifest, Sparkle framework, feed and update key. |
| `android` | Release APK. Use the SDK tools to verify the signature, manifest, libraries, alignment, shared assets and absence of debug commands. |
| `bundle` | Signed Android App Bundle from the same build. Verify the JAR signature and compare every DEX file, native library and runtime asset against the APK. |
| `node` | Versioned Home Node `.tar.gz`. Require one executable for the named system and architecture. Verify its reported version on that system. |
| `mailbox`, `wake` | Each service’s release `build/index_bg.wasm` with the expected Worker and Durable Object exports. |
| `mailbox-js`, `wake-js` | Corresponding `build/index.js` entry points and exported object classes. Keep both service builds free of test hooks. |

Inspect the Apple signatures and effective entitlements on the Mac, using
the original profile and signing identities for comparison. Check the
Android signing certificates, bundle manifest, supported install paths and
version codes. Review the packaged endpoints and confirm the updater with
the shipped key. File structure checks alone cannot identify the authorized
signer, establish a chain of custody or prove a successful update.

For the browser lab keep the exact `tested-web-<attempt>` artifact, including
`client.json` and `dist/`. The source digest in the test plan must match the
checkout, and the bundle and Wasm digests must match those exercised by
every shard. Keep physical Safari and installed interop results separate
from simulated households.

## Collect and review

1. Use a clean, complete `main` or [supported patch](releases.md#patching-a-shipped-release) checkout with a new `VERSION` and one
   `## [X.Y.Z]` changelog section containing release notes. Prepare native
   and browser tools, both web npm installations and the Apple configuration
   as in [the runbook](releases.md). Leave signing and capability overrides
   unset. Use the approved push environment and update key.
2. Dispatch CI on the authorized candidate revision. Download the
   `candidate-N` artifact from the successful full attempt before its
   fourteen-day expiry. Keep its contents in private storage. It contains
   the tested browser files, receipts, staging records and an `inputs.json`
   with source, run identities and hosted file hashes. Preserve the original
   structure including `hosted/first-release-N/first.json`,
   `hosted/verified-jobs-N/`, `hosted/histories-N/`, `hosted/tested-web-N/`
   and `hosted/receipts/receipt-N-*/` beside the private index.
   Here `N` is the attempt number. Check the actual job conclusion and branch
   rules in the hosted service. A local reproduction cannot establish them.
   Record the output of `python3 -IB scripts/lib/release_evidence.py --hosted-files "$DIR/hosted"`
   in the index. The browser bundle has its own digest.
   Check the [first-release plan and historical evidence](upgrade-fixtures.md).
   Match the run, attempt, revision, tree, version and fixture results.
   A first-release result tests one build. Keep historical comparisons
   and installed evidence separately. Require distinct writers, matching
   package hashes and direct and sequential upgrades for retained versions.
   Every required suite remains mandatory. If evidence for an obligation
   is unavailable, hold qualification for independent review. Never record a
   missing predecessor as a passing installed upgrade.
3. Run `python3 -IB scripts/lib/release_evidence.py --requirements` to list
   each suite, evidence kind and required result. Retain the command, exact
   build and dependencies, OS, destination, fictional fixture, timings,
   expected and observed counts, assertions, first failure, skips, retries
   and disposition in a sanitized report for each suite. Keep earlier
   failures. A new attempt needs its own complete set of hosted results.
4. Review all outcomes against the source, package hashes and configuration.
   In particular, check the complementary phone and tablet tests, the live
   Mac tests and the reserved browser speed cases. The latter two groups
   need separate evidence beyond their ordinary CI runs. Exercise old
   opt-ins and new defaults. A hidden control cannot prove a disabled
   writer. Record any scope decision with the responsible maintainer.
5. A reviewer checks the actual reports, artifact provenance and identity
   of the signers before recording a decision. Keep an incomplete index
   open. Retain the original approval in the private review record. The
   script checks consistency and file hashes and cannot authenticate a
   person, their observations or the origin of a locally supplied record.

## Index format

Use UTF-8 JSON with unique field names. All file references are
`{"path":"reports/run.log","sha256":"…"}` with a lowercase hexadecimal
SHA-256 of the exact bytes. Use relative paths below the index directory,
ordinary nonempty files and no symlinks. Keep sensitive records outside Git.

| File | Required fields |
|---|---|
| `qualification.json` | `source` contains `revision` and `tree` from `git rev-parse HEAD HEAD^{tree}` plus `version` from `VERSION`. `run` has string fields `id` and `attempt`. `hosted` maps the downloaded record paths to their digests. `packages` maps every name above to a file reference. `suites` maps every required suite name to a JSON file reference. |
| Each suite file | `suite` and `kind` match the requirements. `operator` and `environment` identify the tester and setup. `log` is a file reference to the report. `results` maps each required name to its observed status. Only `passed` satisfies a required result. `candidate` is the identity below. |
| `review.json` | `reviewer` identifies the person who reviewed the evidence. `decision` must be `approved` and `sha256` must match the exact bytes of `qualification.json`. |

A suite’s `candidate` contains `revision`, `tree` and `version` from the
source, `run` from the index, `browser` from the plan’s `app` digest and
`packages` mapping each package name to its digest string. This binds every
report to the exact candidate. A changed package invalidates the review.

Run the following from the repository root with the private absolute path.

```sh
scripts/release-preflight.sh --strict --evidence "$QUALIFICATION_INDEX"
```

Strict mode rejects every advisory override, verifies the index before and
after the local tests, and stops on a missing, failed or stale result.
Approval here covers only the candidate review. Tagged artifacts, rollout
and publication are separate decisions.
