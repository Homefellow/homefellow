# Reading and updating a V1 household

The repository has pre-release inputs, including a frozen schema-one store and
version-one encrypted file. They test specific formats. They do not establish
a public install history. Keep the oldest supported reader, previous build and
each intervening migration boundary as separate upgrade cases. Before publishing
a release, archive the exact artifacts, toolchains and fictional empty and
populated installs. Record their supported OS versions and retention window.
Retirement of any persisted form needs a tested migration and evidence that
no supported installation, file or returning device still depends on it.

| State and owner | Reader and writer | What happens on restart or failure |
| --- | --- | --- |
| Household projections, Rust store | `household.sqlite`, schemas 1 through 5. The [schema](schema.md#local-sqlite-schema-versioning-pragma-user_version) names each addition. Write the current schema only. | Rebuild from log, changes and held entries. Create columns before their indexes. Roll back interrupted schema work. A newer schema or rules version requires an update. Keep the original files and sidecars together. |
| Home hub API delivery | The hub retains the original `hub-api:` save token namespace. A local setting binds each new keyed request to its normalized operation, arguments and token configuration, plus the actual day of a completion. | Recheck current access on retry. A key without both records, changed arguments or a reissued token of the same name returns `409`. Leave older entries intact and inspect the result before issuing a new key. |
| Local delivery, commands and core | `commands.sqlite` records request digests, a bounded reply cache, household write access bindings, unresolved visit drafts and settings. Older digests remain readable for V1 retries. The journal owner can retire that reader only after older pending requests are unsupported. The store records save tokens and unsent entries with the save. | Keep the same token and reviewed request across uncertain delivery. For earlier writes, check the stored digest and the author of the saved entry or each attributed step of a browser form. Refuse an evicted legacy digest for a known save. Respect current access before replay. Never compact the retry history as part of an upgrade. Local chats, notifications and calendar intents belong to this copy. |
| Identity and attachments, native host | Apple Application Support under the bundle ID, household folder and Keychain. Android no-backup household and keys directories, sealed by Keystore. The test CLI alone uses file keys on disk. | Preserve device identity and pending file bytes on install-over. Retry missing files from a peer. A locked device or failed open requires diagnosis before reset. A replacement device needs its own admission. |
| Encrypted backups, core and host | [Version 1](formats.md), membership, signer and recovery key checked by the core. Preserve older readable files across destination changes. | A copy merges numbered history. Keep unsent work and photos on the original device until transferred. A backup is separate from installation state, file transfer and personal settings. A key change needs another copy. |
| Peer delivery, protocol and core | Protocol 1, bundle 1, versioned membership, `hf1` invitations, `hfnear2` pairing. Continue to accept compatible old writers. | Verify membership, role and origin. Retain unknown lines in the record and hold entries needing newer rules. An unsupported delivery envelope stops collection before advancing past it. Test replay and Undo after reconnect. |
| Browser lab, WASI and TypeScript | IndexedDB `homefellow-local-demo` v3, slot images and revision heads. Read supported prior images and existing scoped preferences. | A reset leaves a version marker. An older tab cannot overwrite another revision. Quota failure pauses durable saves. Keep a blocked or unreadable image for retry or update. Browser examples have no native credentials. |
| Bundled adapters, commands | [V1 JSON](ffi.md), CLI, Swift, Kotlin and browser adapters. Keep persisted requests and old receipt readers distinct from ephemeral app calls. | Add compatible fields and reject unsupported meanings. Remove a compatibility adapter only after checking consumers, replay fixtures, old clients and retained backups. |

### Chore earnings and device rules

An updated app opens a rules-1 household at 1001. The last pre-update CLI
could simulate all values through 1000. Values 2 through 1000 are reserved.
Entries with those requirements stay held on receive, backup import and
upgrade, including in the frozen schema-one store. A database stamped
with a reserved simulator version is unsupported. The CLI can simulate
1002 to test holding the next version.

A previous device holds a rules-1001 merge whole while ordinary rules-1
edits continue to sync. Upgrade releases supported held entries. Opening
the upgraded database in the old app or CLI fails even without a merge.
Use a disposable cold copy for downgrade checks. Recover by updating
forward. See [ADR 010](adr/010-chore-earnings-across-person-merges.md).

### Existing appointment links

A V1 appointment identifies one event row. The reviewed command can
also compare the selected `starts` from the agenda and the to-do
revision. Keep both values and the event ID unchanged on retry.
Older commands can omit the start. Every new link checks current
calendar visibility and rejects a series, whose individual occurrences
cannot be selected by row ID. Existing history, sync and stored links
are unchanged. A compatibility reader without the comparison cannot
protect a new selection against a concurrent move.

### Pending visits on upgrade

A new tracked visit records its admitted access in a local
`visit.admitted.<id>` setting in the same journal transaction as its
pending draft. Acknowledgement removes both together. This setting is
local to `commands.sqlite`. The household schema, request digests, sync
and backup formats stay the same.

Earlier writers could record the person selected after the visit began.
A matching digest and access revision alone cannot prove who wrote that
draft. Keep the original binding. Verify a committed visit against the
author, entity and token in the store. Without a commit or admission
proof, allow review only for a single standing assignment to the current
person. Otherwise keep the unresolved record hidden, refuse its retry
and acknowledgement and block a replacement for that item and revision.
Preserve the databases and sidecars for review. An earlier app lacks this
check and must not be used to inspect an ambiguous draft.

### Personal history on upgrade

Schema 5 keeps earlier chat rows together with the model choice and Auto Add
policy for a device whose record has a single, standing assignment to the
current person. When the record cannot establish this, keep the earlier
rows without an owner, hide them and start with confirmation required and
no model selected. Returning to a known owner and role restores that person’s
own history and preference. A chat title, a question or an address is never
evidence of ownership.

Keep the stored Auto Add mode and domain overrides. On this build Ask requires
confirmation for every new calendar event, including on a returning device
with a calendar override. Existing saved events and Undo cards stay intact.
Earlier clients can still apply additions under their own rules until updated.

An earlier build refuses an upgraded SQLite file before it can list someone
else’s chats. Update the app again to reopen it. Earlier peers can still sync
their own databases and read version-one backups. Run the CLI driver with
`--personal-ask --refuse-downgrade` against the last schema-four build to
cover both clear and ambiguous assignments and the older reader refusal.

### Opening after an interrupted update

The app checks `household.sqlite` before opening or creating `commands.sqlite`.
This includes committed pages in the write-ahead log (WAL). When a WAL is
present, the compatibility check inhibits SQLite’s
[checkpoint on close](https://www.sqlite.org/c3ref/c_dbconfig_defensive.html#sqlitedbconfignockptonclose).
On a cold start the short query-only check uses a private index. If another
process holds the database it falls back to a shared reader. Writers still
use normal shared access. The store checks versions again on its own
connection and under the migration write lock. Keep each database and
its [WAL](https://www.sqlite.org/wal.html) together after a refusal.
Reopen with a compatible build to recover pending receipts.

Native applications refuse a household with rules newer than their build.
The command-line simulator can test [rule upgrades](ffi.md) through version
1,002. It can reopen a supported simulated upgrade even if the process stopped
before recording the new setting. A higher stored version is refused before
the simulator opens its delivery journal. An unsupported simulator setting
cannot raise the household version.

## Reproduce

For a fresh, complete clone with tags, start with the
[first-release check](upgrade-fixtures.md#first-release). It exercises the
candidate against itself and frozen fixtures while there is no shipped
predecessor. It provides no evidence of upgrading an installed app.

The [historical check](upgrade-fixtures.md#run-the-historical-check) needs a
separate reviewed development plan and full ancestry to build the earlier
writer. See the same guide for retaining synthetic CLI fixtures at release.

Use a temporary test server and test-only binaries built from the revisions
under comparison. Pass absolute paths. The driver starts its own loopback
mailbox and makes a temporary home. It opens a new CLI process per call.
The optional compatible rollback check is only for builds with compatible
schema and rule versions. For a too-new store use the refusal tests instead.

```sh
cargo test --locked -p homefellow-core --lib v1_baseline
cargo test --locked -p homefellow-core --lib newer_rules_in_a_wal
cargo test --locked -p homefellow-core --lib a_peer_upgrading_before_our_write_lock
cargo test --locked -p homefellow-ffi --test keychain newer_household_refusal
cargo test --locked -p homefellow-protocol backup
cargo test --locked -p homefellow-sim compat
cargo test --locked -p homefellow-cli --test visit -p homefellow-ffi --test app --test keychain
python3 -I tools/harness/upgrade.py --previous "$PREVIOUS_CLI" --candidate "$CANDIDATE_CLI" \
  --peer "$PREVIOUS_CLI" --mailbox "$TEST_MAILBOX_BINARY" --compatible-rollback
```

To check what each file actually restores, run the recovery exercise with a
previous CLI that supports service records and photo collections. The candidate
must return a coverage receipt.

```sh
python3 -I tools/harness/recovery.py --previous "$PREVIOUS_CLI" \
  --candidate "$CANDIDATE_CLI" --mailbox "$TEST_MAILBOX_BINARY"
```

The driver freezes two enrolled copies before recording any changes under
test. It removes the source folder and imports the previous and partial
generations independently while offline. After the complete import it checks
authorship, the reminder plan, actual photo availability and repeat imports.
It reconnects for the JPEG transfer, both authors’ Undo, display recall and
admission of a fresh device. A generated plan alone cannot establish that an
OS delivered a reminder.

The CLI visit tests restart the process for each command. The app and
keychain suites also exercise the native transport callbacks against a
loopback mailbox. Only those two test targets use that transport helper.

For Android, specify `ANDROID_SERIAL` and `--avd` with an empty, dedicated
`hf_` emulator, use matching debug APKs as previous and candidate, and omit
the rollback option. The harness uses the debug command receiver and removes
the loopback forward to work offline. It leaves the fictional install on the
emulator. For the browser use the [retained build procedure](../apps/web/README.md#checking-a-browser-upgrade) to verify both manifests and the loaded client.
None of these exercises qualifies signed packages or physical devices.


## Reading earlier refusals

The [V1 refusal fixture](../crates/commands/tests/fixtures/refusals-v1.txt)
pins the 129 original wire words. The compiled contract must retain each of
them even when it gains a new word. Clients handle an unknown refusal as
a failure. `damaged_store` and `damaged_keys` identify confirmed damage at
open. A busy database, a full disk, or unavailable protected storage can
be retried without offering to clear the copy.

## Household edits across V1 builds

An older writer can still store the deletion marker through an ordinary
departure. An updated reader suppresses active tasks whose subjects were
all deleted, even when the task arrived afterwards. An older reader can
still show that task. Undo restores the original links.

Removing a provider job ends every matching row known to the updated
writer. An older writer may end one copy and leave the job visible.
An unseen concurrent addition still stands. An older person merge can
leave an address book link behind. Existing logs supply no reliable
destination for a backfill. The newer writer moves live contact links
with the merge, in rows that earlier readers already understand.

These changes use existing rules and rows. Pending local Ask cards that
lack the reviewed selection, role or list visibility require a fresh draft.
The card can be dismissed. Applied cards keep their existing Undo entries.
