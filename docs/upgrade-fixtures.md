# Testing a household across builds

## First release

The [plan](../tools/harness/upgrade-plan.json) declares a single initial
version with **no shipped predecessor**. Run this on a clean, complete clone
including tags, with the pinned Rust toolchain and a fresh target directory.

```sh
umask 077
work=$(mktemp -d)
export CARGO_TARGET_DIR="$work/target"
scripts/test-household.sh first-release "$work/first.json"
```

The driver runs real CLI writes, offline edits, duplicate delivery, peer
sync, scripted Ask, a hub restart, Undo and recovery from encrypted backups
after source loss. It reopens fresh, populated and interrupted copies, refuses
keyless edits and checks journal continuity. The harness queries the pending receipt directly to detect a mismatched journal. This control does not establish how the app handles a retry. It also opens the frozen
schema-one store, verifies the version-one backup and tests refusal of future
rules before journal access. Every peer runs the candidate. The receipt names
the build, plan and results. It supplies no historical or installed upgrade evidence.

A missing or malformed plan, different version, shallow clone, existing
`v[0-9]*` tag or configured predecessor stops this run. Never remove a tag
or unset a known predecessor to get a pass. A clone cannot detect omitted
tags or unrecorded distributions. Review the independent release index and
any retained test installs before relying on the initial declaration.
Changing the intended first version requires reviewing the plan separately.

Before the first distribution, capture and audit the writer and packages below.
At shipment, retain the tag, source, supported versions, toolchains, receipts
and rollback policy independently. Replace the initial declaration and its
CI and preflight checks with required retained-writer verification for the
next build. Keep qualification blocked until that transition is tested.
[Release qualification](qualification.md) always requires independent review,
installed evidence and strict preflight.

## Run the historical check

This separate pre-release check needs a reviewed development line. Keep
its version-one plan outside the repository. It pins the earlier revision,
tree, behavior boundary and the same frozen fixture digests. Missing inputs
fail without falling back to the first-release path. Use Linux, the pinned Rust toolchain, a clean checkout with full ancestry and
a private directory outside the repository. Keep the candidate target separate
from the earlier build.

```sh
umask 077
work=$(mktemp -d)
export HF_DEVELOPMENT_PLAN="$reviewed_plan"
scripts/previous-client.sh "$work/earlier"
scripts/test-household.sh historical "$work/earlier"
cat "$work/earlier/upgrade.json"
```

To reuse the earlier build, move its `upgrade.json` into private evidence
storage first. Each successful run writes a new receipt.

The build script exports only the pinned ancestor with `git archive` and builds
its CLI with locked dependencies in a fresh target. Missing history, a different
tree, missing build receipt, changed executable or candidate with the same
SHA-256 fails verification. The rehearsal opens a disposable empty household
with each CLI and checks the actual schema and rules against that revision.
Use a separate Cargo target for concurrent checkouts with different format
versions. Four writer and reader pairings check the known
differences in contact links, provider jobs and late tasks, including Undo.
When advancing this pin, review the new behavior expectations in
[ontology.py](../tools/harness/ontology.py) as well as the commit and tree.

The [extended rehearsal](environments.md) uses real CLI processes, a temporary
loopback mailbox and test identities. It exercises both peer versions, lost
replies, offline edits, the Family Screen, scripted Ask, a restarting hub,
JPEG transfer, backup recovery after source loss and two authors' Undo.
Separately, the CLI opens a copy of the frozen schema-one store directly
and a second copy through the earlier client. Each path must preserve the
library task, groceries, held entry and unsent count. The existing workspace
tests check the frozen version-one backup independently. The plan pins its bytes.

After the mailbox accepts Sam’s task, the rehearsal stops the phone before
the acknowledgement arrives. Its queue must still contain the original
task entry. If the app or rules version changed, the first upgraded sync
also announces those changes. The check compares the phone with an
already upgraded peer and permits only that exact device edit. All three
copies must then agree with empty queues.

Keep the plan, CLI, toolchain, source and receipt together in private
storage. Local `quick` and `extended` remain available for same-build checks.

## Retain and verify each version

Keep a private, durable release index even for patches. Save the exact source
and package identities, build tools, channel, supported OS range, retention
window, supported predecessor lists for installs, backups and live peers,
and tested rollback policy. Keep packages and the test CLI separately by
digest. Store the printed record SHA-256 in the reviewed index. A digest
supplied by an untrusted archive cannot authenticate that archive.

Rehearse capture and audit with the same development build as above.
`capture` creates only synthetic data. It accepts no existing household.

```sh
store="$work/objects"
writer="$work/earlier/target/debug/homefellow-cli"
driver=tools/harness/continuity.py
record=$(python3 -IB "$driver" capture "$store" --previous "$work/earlier")
python3 -IB "$driver" audit "$store" --record "$record" "$writer"
python3 -IB "$driver" verify "$store" --record "$record" "$writer" \
  --receipt "$work/retained.json"
```

For a new release, run capture on its clean source with a reviewed behavior
name instead of `--previous`. Change that name whenever a meaning changes,
including when the schema stays the same. Supply each already retained package
as a labeled file. The tool records hashes only. For example, with an existing
package and private store, capture and audit the current writer as follows.

```sh
record=$(python3 -IB "$driver" capture "$store" --behavior reference-fixes \
  --artifact android "$package")
writer="${CARGO_TARGET_DIR:-target}/debug/homefellow-cli"
python3 -IB "$driver" audit "$store" --record "$record" "$writer" \
  --artifact android "$package"
```

Keep that CLI before rebuilding. The version-one record identifies the
test writer by revision, tree, version, toolchain, binary digest, schema,
rules, protocol, bundle, backup format and journal source blob (the journal
has no separate format number). Audit checks the exact supplied package set,
source metadata, CLI and object hashes. It cannot establish package signing,
installation or origin. Every distinct record or file occupies one read-only
SHA-256 object. Preserve the original store and the reviewed digest list.

Each record contains three images of a new test install, taken with all
writers stopped. Only the two databases, their sidecars and the synthetic
JPEG are eligible. Keys, mailbox files and invitations stay out.

- Empty setup must reopen, finish and accept a retry with exactly one member.
- A lived-in home retains the Riveras. The app commands must still show
  Biscuit's vet, the private list and its contents, and the album with its
  captioned photo. The JPEG must match byte for byte.
- The driver kills the offline writer after its task receipt. The copy must
  retain both WALs, one pending task, its author, device, subject and matching
  journal entry. The historical check substitutes an older journal on a
  disposable copy and requires the missing receipt to be detected.

Populated images have no keys. They must retain identity, request a new
invitation and refuse writes. Live sync and recovery use fresh test clients
with temporary keys. A retained CLI image cannot prove Keychain, Keystore,
browser or distributed package continuity.

On a later candidate, pass one `--record SHA256 CLI` per supported version in
source order, oldest through previous. Use the complete reviewed sequence.
The driver checks ancestry, hashes and order. It cannot discover an omitted
release. It selects the oldest, previous and both sides of every format or
behavior change. For each selected writer it tests the direct jump, then
every intervening reader in sequence if available. Each path starts with a
new copy, checks expected data on every open, reopens the final result and
compares logical snapshots. It also exercises an older live peer and recovery
for each selected source. No older binary opens the upgraded original.

For a failure, retain the receipt or failure log and original objects.
Recover damaged objects only from a verified copy. Fix forward on another
disposable copy. Revert harness changes together with their workflow step if
necessary and report historical coverage as missing until a distinct writer
passes again. Never use a same-build result to clear that gap.
