# FFI JSON Command Reference

Apple, Android and the CLI use the native `crates/ffi` dispatch
(`command(handle, json) -> json`). The browser lab uses `apps/web/src`
and WASI. Both adapters use [crates/commands](../crates/commands/README.md)
for their common operations and delivery rules.

## Contents

- [Envelope & Conventions](#envelope--conventions)
- [Device Lifecycle, Sync & Core Commands](#device-lifecycle-sync--core-commands)
- [Household, Entities, To-Dos, Calendar, Side-by-Side & Backups](#household-entities-to-dos-calendar-side-by-side--backups)
- [Shared Lists, Chores, Device Settings & Privacy](#shared-lists-chores-device-settings--privacy)
- [Address book](#address-book)
- [Photo picks](#photo-picks)
- [Home hub](#home-hub)
- [App-Side Calendar Bridge Commands (iOS Harness)](#app-side-calendar-bridge-commands-ios-harness)
- [Error Codes](#error-codes)
- [Device Folder Layout](#device-folder-layout)

---

## Envelope & Conventions

One JSON object, with the command's name in `do` and an optional `id` (1 to 64 letters, digits, `-` or `_`).
The reply is one JSON object with `"ok": true` and the command's fields, or `"ok": false`, an `error` code, a `message` for people, and sometimes a `detail` (the mailbox's own refusal, as it sent it).

- A field naming a row is never `id`, which is the command's own id; every saving command passes that id to the core as the save's idempotency token.
- A member's `status.access_revision` identifies the device, household, actor, role and current layout choice. Undoing a person or layout change restores the view with a new revision. A queued action may carry it as top-level `if_access`. An invalid value fails with `bad_argument`, a superseded value with `record_changed`, before accepting a delivery id or replaying a reply. Refresh status and discard the old action on mismatch. The condition is optional for V1 compatibility, has no effect on the delivery digest and grants no permissions. The same condition applies to a whole browser edit group.
- Saves that name `entity`, `todo`, `row`, or `note` reply with `id` (the row), `entry` (to undo; `null` when nothing changed), and `repeated`.
- Dates are `YYYY-MM-DD`, moments `YYYY-MM-DDTHH:MM:SS.mmmZ`, wall times `YYYY-MM-DDTHH:MM`.
- Objects (`change`, `entity`, `timing`, `answer`, `reading`, `local`) are the core's own types in their JSON form (`crates/core/README.md`).
- A command is at most 2 MiB (2,097,152 bytes) of JSON text; a longer one is `bad_argument` before it's read. That leaves room for the largest field a command carries — a contacts CSV, itself at most 1 MiB — with JSON's escapes around it, so a CSV just past its own limit is the core's `too_long` (`field` `csv`).
- The core's door refuses every change on a phone that was removed or restored without its keys (`device_removed`, `device_needs_invite`); a typed change with a field it doesn't have is `unknown_field`, one that doesn't read is `unreadable`.

### Finding the owner of an operation

The [operation index](../crates/commands/operations.json) lists the Rust
handler, queue, maximum effect, screen checks, app switch and participating
adapters. Look up the name in this reference for its wire fields. For example,
`save_service` runs in `crates/commands/src/home.rs`. It uses the generated
Apple and Android requests and the browser's generated validator. The native
receipts project into `Done` and `SavedRow` after checking the required entry,
identifier lengths, optional revision and the target of a correction or
removal. The browser checks the same receipt and target before returning it
to feature code. The generator emits `RefusalCode` for all three clients.
Platform error wording and the response to an unfamiliar code remain local.
`clients.apple` is relative to `apps/ios/Core` and shared with the Mac.
Android paths start at `org/homefellow/app`. Browser paths start at
`apps/web/ui/contracts`. A signature describes the Rust argument readers and
reply value. A handwritten adapter remains responsible for checking both
directions. Presence in the index alone says nothing about test coverage.

The [V1 compiler output](../crates/commands/contract.json) records the
declarations in `catalog.rs`, `policy.rs`, `error.rs` and
[`examples/contract/schema.rs`](../crates/commands/examples/contract/schema.rs).
The [boundary declarations](../crates/commands/examples/contract/boundary)
describe admission, identity, recovery, copies, sync, local notifications,
Ask, reviewed cards, voice, household edits, task actions, lists, chores,
device settings, the Today board, contacts, photos, file transfer,
calendar readings, calendar writes, event edits and agenda views.
Photo pick and card-year requests keep their fields at the top level.
A CSV mapping can leave out a header by assigning it `null`. Clients
can send either spelling of the mapping key, and both are checked.
A personal home page includes its edit revision. The reduced tablet page
has a closed set of fields, empty detail groups and only public notes.
The home selector also keeps separate shapes for full records and faces.
An extra field on a reduced view is a malformed response. Household
settings expose fewer fields on a browser frame than on a personal tablet.
The native `lookup` response carries a tool result object or array and
its text rendering. The adapter presents the text. It issues no actions
from a returned document.

In `entity_page` tool results, `providers` lists providers linked to the
subject and `looks_after` lists a provider’s recorded jobs. Empty lists
are omitted. The `provider_links` text explains when a subject has no
provider or a provider has no recorded jobs. The page still counts as a
match. A truncated result can omit jobs and shorten names.

The manifest gives every operation a request, success, refusal, owner
and policy. When a browser client takes a different form, `browser` names
its checked request and result. This includes the local mailbox, selected
photo bytes, the reminder preview without a scheduling version, and the
browser turn API. The typed group is called `group` at the client and
`apply_edits` in WASI. Its first action determines the saved receipt.
The browser and native client share other records.

The Ask card carries display fields. Rust retains
its own original selection and validates a requested edit against it.
[Paired examples](../crates/ffi/tests/fixtures/exchanges.json) exercise the
same positive and malformed requests and responses on both native clients.
A tagged choice names its discriminant and the required fields of each arm.
An `alternatives` rule allows one populated field. A list addition needs
one of `text` and `texts`. A board can instead leave both `board` and
`preset` empty to reset its layout. The screen code check can succeed
only with `right: true`. The code itself stays out of the device settings.
Swift and Kotlin generate `WireModels` from the same declarations. A
switch without a default covers every native opcode, including the hub,
console and test controls. Each declaration's `scope` is checked against
the independent client inventory. A dormant command becoming a client
operation requires a matching scope update. The `file-keys` controls
remain unavailable in device builds. The native test checker rejects
a successful reply from an operation without a declaration. A real
device checks the request before dispatch and the complete reply before a
typed projection, even if the client only needs one field. The preview model
can use partial synthetic rows. A successful save with an unreadable receipt
requires reconciliation. Ordinary records accept additional fields.
The integration tests check the actual requests, fresh and replayed successes,
and refusals against the compiler output. A secret can be withheld on replay.
A refused visit retains the submitted unit even when that value was invalid.

`Required` needs a value, `Nullable` also permits an explicit null and
`Optional` allows absence. `Maybe` allows either absence or null. `Replace`
clears an omitted or null field. `Default` uses the documented default.
`Legacy` allows a missing field on older forms. A new correction or removal requires the original record revision.
The generated receipt keeps a required, nullable Undo entry. A named refusal
in an operation is a common outcome. The full refusal list applies to all
commands and an unfamiliar code is still a failure.

After changing a declaration, regenerate and check offline with the cached toolchain.

```sh
cargo run --locked --offline -p homefellow-commands --example contract -- --write
python3 scripts/contracts/clients.py --write
python3 scripts/contracts/inventory.py
scripts/check-contracts.sh
cargo test --locked -p homefellow-commands --test compiled
```

Native `open_with_keychain` returns an `OpenError.Failed` with a stable code
and a display reason. `schema_too_new` and `rules_version_lower` require an
update. `keys` includes temporary lock or platform failures. Only readable
but malformed identity bytes give `damaged_keys` at open. SQLite corruption
or a non-database header in one local database gives `damaged_store`.
Neither authorizes automatic erasure. Browsers use the same codes and check
the failed index and the stored version before replacing that device. A missing identity for an enrolled device still opens as
`needs_invite`. A status read failure on an open handle is retryable.

The compiler emits native operation and argument order separately from sorted
JSON objects. The quick check verifies the input digest, checks the order lists
for complete, unique names and compares field types, delivery and access with
the tracked operation inventory. The Rust test verifies the complete output. Unknown names fail before claiming a new delivery ID,
including a browser-only name sent to the native handle. Before setup, a
household save such as `add_todo` returns `not_set_up` with or without a
delivery ID. An explicit stale `if_access` still returns `record_changed`
before consulting the journal.

- **Surfaces.** A shipping adapter participates in at least one app. The CLI and
  native test harness drive the same session. They also exercise legacy commands
  with no current UI and five file-key test switches. File-key commands require
  that build feature. Browser sessions add admission, simulated service and
  grouped actions. The browser public `group` maps to `apply_edits`. The local
  calendar source handles `example_event` and `save_example_event` in TypeScript.
- **Access.** Personal commands run the app check before reading a receipt.
  Global means no individual app switch. Lookup and privacy use the requested
  data type. Cross-app results are filtered in the core. On a Family Screen,
  `family_screen.rs` checks the role, current screen settings and row visibility.
  Tablet adds filtered native reads. Device services can finish an incoming
  copy, but the ability to list missing file IDs never permits opening a photo.
  Core author checks, membership checks and `limits.rs` govern the actual write.
- **Lifetime.** A projection can be dropped. A runtime task is owned by a
  session or turn. Stop it through the corresponding cancellation operation.
  A local, file, network, household or membership effect may already have
  happened when a caller stops waiting. Reconcile the effect before repeating.
  A turn can record a chat and perform an authorized household change. Never
  infer write authority or lack of side effects from a read queue.
- **Native sessions.** Ask polls that can advance a turn, transcript changes
  and local settings use the writer. Model inference runs in the background.
  Projections use a separate connection and check for reassignment across a
  read. A failed refresh discards that reader. The writer retains its actual
  receipt, the next read reports the failure and a later read retries open.
  A separate handle can change the current person after admission. Saves,
  Undo and grouped edits compare the original access with the current store
  in their transaction. Signed mailbox requests also compare access before
  the exchange and after the response, before applying it. A mismatch gives
  `record_changed`. A send already accepted by the mailbox stays pending
  locally until reconciliation on the next sync.
  `is_transfer` identifies `sync`, `send_files`, `fetch_files` and
  `fetch_file`. During their mailbox exchanges the same handle admits one
  household edit at a time through a temporary connection to the same
  device and journal. During a long collect, an already waiting edit can
  also run between committed entries. The writer checks device access again
  after the edit. The cursor advances only for a complete bundle, so a stop
  leaves the committed prefix in place and the next collect skips duplicates.
  A failed open refuses only that edit. Identity changes, Ask turns and
  other transfers wait for the writer.
  To measure foreground contention on an isolated pair, run
  `cargo test --locked --release -p homefellow-ffi --test keychain foreground_during_catchup -- --ignored --nocapture`.
  Set `HF_GROWTH_TASKS` to 100, 3300 (default) or 20000. The test reports
  read, save and idle round times and verifies retries and peer snapshots.
- **Delivery.** Native `id` opts into the device journal. The journal survives
  restart and is retired on forgetting that household. A retry uses the same
  inputs, identity and delivery ID. A changed input gets `id_reused`.
  Household writes and personal Ask turns bind the digest to the person
  and access revision admitted before checking the command. Recheck that
  snapshot before reservation. A change at that point gets `record_changed`
  without taking the ID. A later switch cannot change the owner, and the
  store checks the original access again inside the write transaction. That binding outlives the reply cache. Reuse by a different
  person or after a person round trip gets `id_reused`. A legacy tablet
  `add_list_items` can retrieve a receipt for a still-visible target after
  a layout change. This leaves the Undo window closed. Explicit `if_access`
  still checks the complete revision. Repeating a projection reads it again.
  Browser retry is opt-in for each eligible command and for the group envelope.
  A screen Undo also needs its live offer. Local credentials and one-use
  responses such as invitation secrets are excluded from recorded replies.
  Every operation uses the refusal envelope below.

The other entry points have separate lifetimes. UniFFI opens and owns handles,
reports routing and refusal codes and projects unsaved household guides.
Near links own cancellable encrypted transfers. Voice engines own audio streams,
model files and cancellation. The WASI allocator and result buffer last through
one call. The optional hub uses core APIs directly. Its signed photo and Ask
routes live in `crates/node/src/api` with separate token-scoped REST and MCP
routes. Its local administration surface lives in `ops.rs`. None of those
routes grants a general native command capability. The calendar harness below
also has its own host-only entry points.

---

## Device Lifecycle, Sync & Core Commands

| Command | Fields | Reply |
|---|---|---|
| `ping` | | `pong` |
| `status` | | `state` (`not_set_up`, `member`, `recovering`, `needs_invite`, `removed`), `access_revision` (opaque text or null), `belongs`, `recovering`, `process` (the app's process id), `household`, `adult`, `device`, `person`, `list_version`, `key_number`, `keys_held`, `unsent`, `held`, `mailbox`, `offline`, `clock_offset_seconds`, `rules_version`, `person_needed` (joined or recovered, whose it is still to say), `recovery_waiting` (words set here wait to be written down; the words aren't in it), `has_recovery_code`, `recovery_key_follows` (the recovery key kept here follows the person to their other devices, as the key store says; null when none is kept), `waiting_for_copy` (too far behind, waiting for another device's copy), `copy_state` (`filled`, `waiting` with `waiting_since`, or `gap` with `gap_before`: "Some changes from before ... may be missing"), `copies_refused` (in a row; say so from 3), `files_owed` (side by side: files still to arrive; don't offer to remove the old phone while any are), `copy_too_large` (get the household side by side or from a backup), `backup_wanted` (the key changed here or the last export needs a refresh), `recovery_words_changed` (until `recovery_change_seen`), `recovery_words_change` (`removed`, `device`, `name`: why), `recovery_key_pending` ("The recovery key will arrive from another phone"), `holding_back` (each `device`, `since`: never said how far it has stored; an adult can remove it), `wake_address`, `wake_held`, `role` (`grown_up`, `child`, `shared`, or `node`: the household's always-on home hub, which the apps never run as), `family_screen` |
| `snapshot` | `tables` (default true) | `hash`, `tables`: the record's own comparison form (`Store::snapshot`), every table's rows in key order, and `members`: who belongs as this device worked it out (every device ever listed, with its adult flag and when it joined and was removed, the list's version and the key number). The hash covers both |
| `start` | `mailbox`, `household`, `name`, `device_name`, optional `time_zone`, `week_starts`, `device_type`, `setup_children` (boolean, requires `time_zone`) | the status. Makes the person, recorded as a grown-up (`role` adult) who lives here, and remembers the mailbox. When setup supplies whether the roster includes a child, the founding entry enables Lists and, for families with children, Chores. Omission preserves the older command and writes no app choices. |
| `invite` | `adult` (required: true or false), `copy` (default true: leave a copy of the household with the invite) | `invite`, the text to pass to the other device; `household`; `copy_left` (false when the mailbox keeps no copies, or it couldn't be left: the joining device then asks for one) |
| `join` | `invite` (its text carries the mailbox's address, the household and the code), `name` (a new person) or `person` (an existing one's id) or `person_later: true`, `device_name`, optional `shared`, `device_type` | the status, and `events` |
| `remove` | `device` | the status, `removed`, `events` |
| `set_recovery` | optional boolean `keep` (true keeps the words until `recovery_shown`, omitted or null means false). Malformed values return `bad_argument` before any key change. | `words`, the 24 words |
| `recover` | `mailbox`, `words` (left out: the recovery key kept in this device's secure storage, for `household`, which the app asked for along with who they are, and then `adults_device` is required: the person's yes to "Is this phone a grown-up's?"), `name` or `person` or `person_later: true`, `device_name`, optional `device_type` | the status, and `events`. Admitted but refused (`recovery_refused`) or cut short (`stopped`), the device is `recovering`: a `sync` tries the check again, `abandon_recovery` gives it up |
| `abandon_recovery` | | the status (`not_set_up` again), `abandoned_household`, `still_listed` (the admitted device, still on the household's list until the family removes it) |
| `add_todo` | `title`, optional `who`, `note`, `about`, `timing` (typed, with `way`), `shows_before`, `last_done`, boolean `private` (default false) | a save, and `todo` equal to `id`. A repeating one needs `first_due` or `last_done` (`repeats_undated`); so does one added with an entity (`add_entity`'s `with.todos`) |
| `set_title`, `set_note` | `todo`, `title` or `note` | `entry` (null if nothing changed) |
| `set_timing` | `todo`, `timing`: an object with any of `due`, `repeats_every`, `first_due`, … (or typed `Timing` with `way`), or null | `entry` |
| `tick` | `todo`, `on` (default today, by this device's clock), optional `done_by` or `reminder` | `tick`, `entry`, `next` |
| `undo` | `entry` | `entry` is the new log entry, `undoes` is the requested original entry. Replaying the same command ID returns the same pair. This is a receipt for the Undo request. Only a matching author can reverse an add, edit or completion, including from another device. See [taken back](formats.md#7-which-change-wins). |
| `todos` | | `todos`: each with `id`, `title`, `note`, `status`, `timing` (the members set), `done`, `ticks` (`id`, `on`, `by`, `skipped`), in id order |
| `history` | `row`, `column`, `table` (default `todo`) | `history`: each change with `entry`, `kind`, `by`, `device`, `at`, `value`, `standing` (`winning`, `lost`, `taken_back`, `ignored`, `waiting`) |
| `sync` | `include_hash?` (boolean, default true) | `sent`, `received`, `events` (each with its `type`; also `too_far_behind`, `copy_loaded`, `copy_refused` (with `count`), `copy_answered`, `carried_on` (with `missing`), `bad_held_claim`, `queue_refused`, `short_collect`, `copy_too_large`, `recovery_words_changed`, `backup_wanted`, `wake_refused`), `stopped` (null, or a `reason`: `no_answer`, `wait_until`, `removed`, `not_a_member`, `gap`, `more_to_do`, `recovery_refused`, `stale_requests`, `waiting_for_copy`, `upgrade_required`, `maintenance` (with optional `retry_after_secs`), `household_gone` (advisory), `unreadable_response`), `offline`, `hash` (omitted only for `include_hash: false`, also while offline). Swift and Kotlin opt out. `snapshot` still returns the authoritative hash. |
| `watch_auth` | | `Read` command (never queues behind an in-flight `sync`). Returns `url` (`wss://…/v1/watch`, or `ws://…/v1/watch` when `https_only` is off) and `headers` (`Homefellow-Household`, `Homefellow-Device`, `Homefellow-At`, `Homefellow-Nonce`, `Homefellow-Signature`), freshly signed with a single-use nonce and the device's learned clock offset. Refuses `http://` mailboxes when `https_only` is on (`bad_address`), or when the device is not a member |
| `set_offline` | `offline` (default true) | While offline every request to the mailbox fails as unanswered, and `sync` does nothing and says `"offline": true` |
| `set_clock_offset` | `seconds` (up to ten years either way) | This device's clock is moved that far |
| `set_rules_version` | `version` (1001 or 1002) | `rules_version`, `held`. The simulator calls `upgrade` and applies entries held for these rules. It can resume an interrupted upgrade through test version 1002. Reserved requirements 2 through 1000 stay held. A downgrade returns `rules_version_lower`. The native app uses its compiled rules limit. |
| `make_needing` | `todo`, `note`, `needs` | `entry`: a note saved as an entry needing that rules version (only a supported version) |
| `try_open_bundle` | `bundle` (as the mailbox stores it) | `opened`, `key_number`, `why`: whether this device's keys open it |
| `take_calendar_reading` | `reading`: the core's `CalendarReading` as JSON (`crates/core/README.md`) | `calendar` (null for a reading cut short of a calendar not yet made), `new_calendar`, `taken`, `judged`, `entries`, `events` (each `source_id`, `event`, `by`: `link`, `source` or `new`, `unknown_link`, `foreign_link`), `gone`, `repeated` |
| `add_event` | `title`, `starts`, `ends` (`YYYY-MM-DDTHH:MM`, or days with `all_day`), `all_day`, `time_zone` (else the household's; neither is `bad_new_event`), `repeats`, `place`, optional `for` (entity ids), `kind`, `note`, optional `booking` (personal device only, a single non-repeating event for a repeating to-do, with `todo` and `revision` from its sheet), optional `code` (on a shared device when `events_edit` is `code`) | `event`, `entry`, `write`: what to write to the phone's calendar (`event`, `calendar`, `calendar_key`, `link`, `title`, `starts`, `ends`, `all_day`, `time_zone`, `repeats`, `place`), or null when it's kept in Homefellow only |
| `event_written` | `event`, `source_id` | `event`, `source_id`, `state`. The local callback can also save a synced `event_source` row. It has a household effect and repeating the confirmation with the same source ID leaves one mapping |
| `calendar_writes` | | `writes`: what's still to be written, each as `add_event`'s `write` |
| `events` | | `events`: every event (gone ones too), each with its columns, `for` (entity ids), `sources` (its `event_source` rows), `changes` (its `event_change` rows) and `write` (the intent's `state` and `source_id`, if any); `calendars`, each with `key`, this device's own key for it if it sends it |
| `set_event_for` | `event`, `entity` | `event_for`, `entry` |
| `add_person` | `name` | `person`, `entry` |
| `set_new_events_calendar` | `calendar` (or none) | `entry` |

---

## Household, Entities, To-Dos, Calendar, Side-by-Side & Backups

| Command | Fields | Reply |
|---|---|---|
| `recovery_words`, `recovery_shown` | | `words` for the current key in the collected member list on an adult’s device, or null while a change awaits confirmation, the key is unavailable or the device lacks access. `recovery_waiting` covers confirmed words set here. Acknowledging a previous sheet preserves a pending retry. `shown` |
| `set_device_type` | `device_type` (`phone`, `tablet`, `computer`, `frame` or `unknown`) | `device_type`: what this device's own row says now. For a device that already belongs, this records the kind on its own `device` row if it differs. Setup hints on `start`, `join`, `join_near` and `recover` never edit an existing membership. `unknown` records nothing. Any device may, a child's or a shared one too. |
| `devices` | | `devices`: each `device`, `this_device`, `name`, `person`, `adult`, `device_type` (`phone`, `tablet`, `computer`, `frame`, or `unknown` for one that never said), `shared`, `family_screen`, `node` (the household's always-on home hub: show it as "Home hub"), `node_writes` (`lists`, `calendars`, `todos`, `home`: what a grown-up has let the hub write), `joined_at` and `removed_at` (numbers in the household's count; `removed_at` null while it belongs), `last_entry_at`; in the order they joined |
| `household`, `set_household` | `change` (`HouseholdChange`) | `household` includes `apps` (effective switches), `app_access` (per ID, one of `personal`, `board`, `frame`, `hidden`) and `can_manage_apps` (boolean). The latter two describe this copy and are never synced. A frame only displays permitted photos. Unknown keys and missing views are unavailable. A child's device can set only `people_list`, `animals_list`, `vehicles_list` and `new_events_calendar`. A mixed request with a settings field is refused in full (`childs_device`). A change returns `id: "household"`, `entry` (null for an unchanged value) and the save’s repeat flag. An omitted field is kept and an explicit null clears a nullable field. |
| `set_household_app` | `app` (`lists`, `chores`, `contacts`, …), `enabled` (bool) | a save. Grown-ups can turn an app off and back on across devices. A personal request for that app after an explicit off choice gets `not_there`, even on retry. Its data returns when enabled again. A V1 household without a choice can still create the first item |
| `plan_registration` | `today` (household day), optional `expires` (year, month with year or full day) | `due` (day or null), `years` (this year through the next three plus the existing value), `months` (month number and `first_year` for the next valid choice). Read only on a personal device. The existing expiry stays as entered until edited. A month and day without a year returns `out_of_range` |
| `plan_appliance` | `entity` (`NewEntity`), optional `with` (details and draft ID only), `choices` as below | `revision`, `state` and ordered `tasks`. Personal device, read only |
| `add_entity`, `change_entity` | `entity` (`NewEntity`), and `with` (`AddedWith`: `details`, `looks_after`, `todos` and optional `appliance` review, added in the same entry); `entity` and `change` (`EntityChange`) | a save. On a child's phone, a person already here keeps their `role` and `lives_here` (`childs_device`); a person it adds is given them as sent |
| `edit_entity` | `entity`, `edit` with the original `revision` and changes below | a save whose `id` is the requested entity |
| `mark_gone`, `bring_back` | `entity`, `on` (a partial date), `why` | A save. Refused for a person on a child's phone (`childs_device`). For `mark_gone`, a trimmed `why` equal to `added_by_mistake` returns `out_of_range`. Use `delete_entity` for that operation |
| `merge_people` | `from`, `into` (two people) | A save with `id` equal to `into` and one `entry` for Undo. Live contact references move with the other references to `into`. Labels and mailing history stay with the contact. The merge marks `from` gone. See "Merging two people" in [the schema](schema.md). A missing person or a different kind returns `not_there` or `not_a`. The same person twice returns `merge_with_itself`. Moving a chore tick preserves its original earning and all resets. If a tick needs copying and its origin cannot be verified, `chore_origin_unknown` leaves both people and the chart unchanged. Sync and review the chart before a fresh attempt. A same-day collision keeps the survivor’s tick without copying. See [ADR 010](adr/010-chore-earnings-across-person-merges.md). When the merge moves this device from `from` to `into`, the receipt can include `merged_access`, the resulting local `access_revision` at save time. After a person change, offer Undo only for a fresh matching receipt. An omission or a replay cannot restore an old offer. |
| `set_detail`, `set_free_detail`, `remove_detail` | `entity`, `key` and `value` (JSON boolean for `yes_no`, null clears it); `name` and `value` with optional `previous_name`, then `key` (`free:<name>` for a free one) | a save |
| `add_other_name`, `remove_other_name`, `other_names` | `entity`, `name`; `row`; `entity` | a save; `names` |
| `add_use`, `remove_use` | `entity` (none: the household), `provider`, `job`; `row` | Removal ends all known live copies of that provider, subject and job in one save. Undo restores them together. Retrying an already ended row leaves a later addition intact. |
| `delete_entity` | `entity`: something added by mistake, deleted with what links to it, in one entry (refused for a person with a phone or the one deleting, and on a child's phone) | a save |
| `add_uses` | `provider`, `entities` (each a row, or `null` for the household), `job`: in one entry | a save |
| `add_note`, `change_note`, `remove_note`, `notes` | `entity`, `on`, `text`, optional `private` / `note`, optional `revision`, `on`, `text`, `private` / `note`, optional `revision` / `entity` | a save or `notes` |
| `service_delivery` | `entity`, no command ID | `pending`, null or this copy’s unresolved new visit below |
| `acknowledge_service` | `entity`, `delivery`, no command ID | `acknowledged: true` after resolving that visit locally |
| `save_service` | `entity`, `service` (a visit or correction, described below), optional `revision` for corrections, optional `track_delivery` on new visits | a save, with `id` of the first or corrected record |
| `remove_service` | `service` (record id), optional `revision` | a save removing just that job |
| `entity_page` | `entity`, `today` | `page` including `edit_revision`, optional `service` and optional `next_birthday` |
| `home_lists`, `find` | ; `query`, `limit` (1 to 50) | `lists`; `found` |
| `choices`, `detail_choices`, `details_for`, `label` | `table`, `column`; `entry`; `type`, `kind`; `id` (a word) | `choices` (each `id`, `label`: a column's words, or for `chores_reward`, `stars` the stars offered for a reward, `10`, `15`, `20`, `30`, `40`, `60`, written as text; any of 1 to 999 is taken); `choices`; `details`; `label` |
| `guided_questions`, `answer_question` | `limit` (1 to 50); `question`, `answer` (`GuidedAnswer`), optional `place` with a provider name and `revision` from the question | `questions`; a save |
| `lookups`, `lookup` | ; `name`, `args`, `today` | `lookups`; `answer`, `text`. A combined lookup omits disabled apps. Native retries of lookup, today_board and household read the current view after verifying the request ID |
| `change_todo`, `set_todo_about` | `todo`, `change` (`TodoChange`); `todo`, `about` | a save |
| `tie_appointment` | `todo`, `event` (none unties), `revision` from the to-do sheet and the selected agenda item's `starts` in the household zone | a save. An older request can omit the comparison fields. A present `starts` requires both IDs and the revision. A changed round, moved start, ineffective date, series or hidden calendar refuses with `record_changed`. Cancelled or removed events return `event_ended`. For a new event use `add_event.booking` to book in the same entry and calendar write transaction. Both paths require the event day to follow the latest completion or skip. An ineffective new booking returns `record_changed` and leaves the previous appointment and calendar untouched. |
| `skip`, `take_back_tick` | `todo`, `on`, optional `reminder` for a skip. `tick` for taking one back | a save (`tick` names the tick); `tick` and `skip` also `next`: where the to-do stands that day after it (its new next due date). A tick or skip dated before a repeating to-do's appointment unties it in the same entry (`docs/formats.md` section 13) |
| `not_needed`, `reopen`, `remove_todo` | `todo`, optional `revision` on removal | a save |
| `todo` | `todo`, `today`, optional `reminder` | `todo` with `edit_revision`, `private`, typed `timing`, `due`, `about`, `added_by` and `ticks` |
| `due`, `today` | `today`; `today`, `everyone` | `todos` (`DueTodo`s in Today's order) |
| `agenda`, `week_around` | `from`, `to` (moments), `include_cancelled`, `include_gone`, `for_display` (optional flags, default false), or `day` | `agenda` (with `for_display` a visible single-day all-day import with birthday evidence and a matching explicit tag or unambiguous title replaces the generated birthday for display only, each item's `for_whom` is the people said on the event; with nobody said, the person its calendar belongs to, or on a busy-only calendar that's nobody's own the person whose device sends it, and `for_whom_from_calendar` is then true); `from`, `to` |
| `today_board` | optional `device` (default this one) | `board`: `device`, `customized`, `preset`, `widgets` (each `id`, `on`, `variant`, `size`), `presets`, `catalog` |
| `set_today_board` | optional `device` (default this one), optional `board` (`preset`, `widgets`) or `preset` (omit both to reset), optional `code` (required on a shared screen) | a change. A grown-up may set any device's board; a child may set only their own; a shared screen needs the grown-ups' code (`needs_code` / `wrong_code` / `no_screen_code`) |
| `notification_plan` | `now` (household wall time), `hour`, `minute`, `versioned` (true on current native clients) | `plan` with `schedule`, `cancel` and a native `version` |
| `notifications_scheduled` | `plan_version` and exactly the ordered scheduled `ids` | `recorded` count or `plan_changed` |
| `calendars`, `likely_calendar_matches` | ; `local` (`LocalCalendar`s) | `calendars`; `matches` with `calendar`, `key` and optional `restore_from` (sender device id eligible for automatic recovery) |
| `link_local_calendar`, `unlink_local_calendar` | `calendar`, `key`; `calendar` | `calendar`, `key`; `calendar` |
| `take_over_calendar`, `set_calendar_whose`, `set_shown_as`, `shown_as` | `calendar`, `key`, optional `restore_from` (rechecked, `record_changed` if stale); `calendar`, optional `whose` (null/omitted = shared); `key`, `shown_as`; `key` | `entry` (possibly null) for each change, `shown_as` for the read. Sharing is `everything`, `busy_only` or `off`. A native `set_shown_as` id covers the local choice and any report together, including before the first reading. |
| `change_own_event`, `remove_own_event` | `event`, `change` (`OwnEventChange`, including optional `note` for a personal edit, null clears it), optional `for` (replaces who it's for in the same entry), optional `code` (required on a shared device); `event`, optional `code` (required on a shared device). Both accept optional `revision` from `event.edit_revision`. An event on a calendar is `not_yours_to_set` | a save |
| `set_event_whom`, `set_event_kind`, `set_event_note` | `event` with `for` (exactly these people), `kind` or `note` respectively. All three require a personal device and accept optional `revision`. A shared screen can set `for` through `change_own_event` with the configured approval | a save |
| `change_event`, `remove_event` (kept) | as `add_event` with `event`; `event`: the same as `change_own_event` and `remove_own_event` | a save |
| `set_event_for`, `remove_event_for` (kept) | `event`, `entity`: one added to or taken off who it's for, the rest kept | a save (`set_event_for` also `event_for`) |
| `add_file`, `set_photo` | `path` (a file the app wrote), `kind`; `entity`, `path` and optional `revision` | a save |
| `send_files`, `fetch_files` | | `sent` or `fetched`, `waiting`, `failed` (each `file`, `error`, `message`) |
| `fetch_file`, `file_path` | `file` | `path` (null when not held) |
| `set_device_person` | `person` (someone already here) or `name` (someone new), exactly one; `change` (default false) | `id` (the person), `entry`, `repeated`, `existing` (the name was someone already here, who was used), and `status`. A child's phone is only a child (`not_a`); a different person than it has is `person_already_set` without `change`; the same again saves nothing. Until it's said, the core refuses every change on the phone (`no_person`), calendar readings, `invite` and `set_recovery` included |
| `forget_household` | `asked` (default false) | the status (`not_set_up`): this phone's copy of the household is deleted: earlier replies, files, keys, then the record, so a stop anywhere can be asked again; opening with no household clears replies and files left over. On a phone that belongs, `still_belongs` unless `asked` |
| `near_hello` | `name` (the device's, to show), `secret` (base64: the one-time secret its code showed) | `hello` (base64: send it first inside the side-by-side channel), `device` |
| `near_confirmation` | `hello`, `secret`, `nonce` (base64, from the member device) | `confirmation`: the six digits to show, once the nonce has come |
| `near_check` | `hello`, `secret` (the one scanned) | `device`, `name`, `nonce` (base64: send it to the new device now), `confirmation` (the six digits from hello, secret and nonce), `belongs` (one of the household's own: a refill, no admission). `bad_hello` for another secret's, one over 10 minutes old, or one already acted on |
| `admit_near` | `hello`, `secret`, `adult` (required), `path` (where to write the copy) | `invite_sealed` (base64, null for a refill; the invite lasts 10 minutes), `path`, `length`, `sha256`, `position`, `records`. Admitting needs an adult's device and a connection; send both, then delete the file |
| `set_wake` | `address` (an `https://` address at the wake relay; empty or left out clears it) | the status (`wake_address`, `wake_held`), `events` (`wake_refused` if the mailbox doesn't ring that relay) |
| `recovery_change_seen` | | `seen`: the person has seen that the recovery words changed |
| `kept_households` | | `households` (each `household`, `name`, `mailbox`, `set_at`, `set_by`), newest first: the recovery keys this device's keychain holds |
| `recovery_made` | | `made`: who made the household's current recovery code and when, on every device (one that joined after the code was made, or was recovered, reads the change that made it from the membership changes the mailbox keeps): `device`, `device_name`, `by` (the person whose device it is: `entity`, `name`, `colour`; null until its row says), `at` (when the mailbox received the change), `on` (that day in the household's zone). A code set again only to share its words made nothing. Null when there is no code, or this device couldn't read the change ("Sam made it on November 23.") |
| `near_joined` | `device` | `joined`: after a failed transfer, from the member list after catching up |
| `near_am_i_in` | | `joined`: on the new device, after a failed transfer (if not, joining again with the same invite is safe) |
| `missing_files` | | `files`: every file the record lists that isn't held, to ask for side by side ("the rest") |
| `copy_limits` | | `copy_bytes`, `file_bytes`: the largest copy and file this device takes |
| `copy_hash` | `path` | `length`, `sha256` |
| `set_key_sync` | `on` (required) | `on`: whether the platform's syncing of the kept key is really on; `recovery_key_follows` reflects only this |
| `cancel_near` | | `cancelled`: the transfer failed, the invite made for it is cancelled |
| `files_owed` | | `files`: on the new device after a copy side by side, the IDs of files still to come. The receiving service finishes this exchange even when admission has already turned on Family Screen. Displaying a file still requires access to that photo. |
| `near_files` | `files` (ids), `dir` | `files` (each `file`, `path`, `length`, `sha256`: sealed, to send), `not_held` (ids to name as not held) |
| `take_near_file` | `path` (one file that arrived; deleted after) | `file`, `files_owed` |
| `near_files_not_held` | `files` | `files_owed` |
| `backup_info` | `path` | `made_by`, `made_at`, `position`, `maker_belongs`, `this_household`, `current_key` (sealed to the household's current recovery words; false when it was written before they were made, and loading it is refused with `backup_from_earlier_key`: warn first. Meaningful when `this_household`), `recovery_signed` |
| `carry_on_without_copy` | | the status, `events`, `sync_stopped`: too far behind, carries on keeping everything, with what's missing recorded as a gap |
| `join_near` | `invite_sealed`, `path` (the copy received), `name` or `person`, `device_name`, optional `shared`, `device_type` | the status, `events`, `sync_stopped`. The file is deleted whatever happens |
| `load_near` | `path` | the status, `events`, `sync_stopped` (a refill). The file is deleted whatever happens |
| `write_backup` | `path` | `path`, `length`, `sha256`, `position`, `records`, `coverage` (see below). A local file sealed to the recovery key |
| `load_backup` | `path`, `words` (left out: the kept recovery key) | the status, `position`, `added` (entries it didn't hold; an older backup changes nothing). A union: nothing held is deleted. A backup has no photos |
| `copy_read` | `path`, `offset`, `max` (at most 262144) | `bytes` (base64), `next`, `size`, `done`: a copy file in pieces, from any offset |
| `copy_write` | `path`, `offset` (where the file ends; 0 starts it afresh), `bytes` (base64, at most 262144) | `size` |
| `event` | `event`, `occurrence` (an agenda item's, for one occurrence of a repeating event) | `event`: `item` (as the agenda shows it), `edit_revision` (opaque version of the event and its assignments across occurrences, a stale save returns `record_changed`), `own_repeat` (exact repeat pattern for a repeating Homefellow event, null for calendar events and one-off events), `skipped`, `own`, `can_change`, `added_by`, `added_at`, `calendar_key`, `source_id` |
| `event_todos` | `event`, `occurrence`, `today` | `todos`: the due list's fields with `tie` (`before`, `appointment`), `days_before`, `occurrence`, in the due list's order |
| `gone_reasons` | `type` | `choices`: the reasons offered for leaving |
| `who_set` | `table`, `row`, `column` (a column, a group or its member, or `details/<key>`) | `set_by`: `by`, `how` (`person`, `calendar`, `rule`, `other`), `actor`, `at`, `on`, `entry`; null when nobody set it |

An imported event whose pattern cannot be expanded can still appear at its
first occurrence. With `repeat_problem.why` set to `pattern_not_understood`,
the nested `problem` object identifies the error in its `problem` field.
Both `not_supported` and `bad_value` include the offending rule `part`.
The other outer reasons are `too_many` and `too_much_work`.

For a confirmed provider name and place, `answer_question` accepts the place alongside
the provider answer. The address and links share one entry. Ambiguous provider name matches
and conflicting saved addresses return `not_for_this_question`.

For an existing entry, send one `edit_entity` command with `edit.revision` copied from
`page.edit_revision` when the editor opened. Optional `edit.change` is an `EntityChange`
with `name`, `picture` and/or typed `fields`. `edit.details` maps typed keys to values.
`edit.colour` applies to people and pets. Omission leaves an answer alone and explicit
null clears it. `add_names` contains names and `remove_names` contains alternate name row
IDs belonging to this record. A single `custom` object takes `name` and `value`. Include
`previous_name` for replacement or rename, even for an unchanged key. To remove it,
supply the original `name` with a null `value` and omit `previous_name`.

The core validates and saves the entire edit in one entry. Retrying the same command ID
replays its result. A different revision returns `record_changed`. Reopen the record
before applying the change again. Note rows carry their own `edit_revision`. Use it as
`revision` with `change_note` and `remove_note`. Note text, date and Family Screen
privacy save together. On creation `private` defaults to false. On edit, omission
preserves the existing flag.

An existing portrait uses `edit_entity` for a painted face or clearing a picture.
For file bytes, include the page's original `edit_revision` as `set_photo.revision`.
The same comparison covers both picture and colour. It runs again under the
writer lock. A stale editor receives `record_changed` and cannot replace the
portrait or queue an upload. Null is invalid. Setup and V1 clients may omit
the comparison. A retry with the same command ID keeps its original receipt.

A to-do editor sends the reviewed `todo.edit_revision` as `change.revision`
for `change_todo` or as `revision` for `remove_todo`. It covers the row,
relationships, completions and skips. A mismatch returns `record_changed`
without saving. A retry of the original request with its original command
ID returns the receipt even after that revision has changed.

In `TodoChange`, leave out unchanged fields. Clear `note`, `who` or
`shows_before` with null, `about` with an empty array and `timing` with
`{"way":"none"}`. Set `private` with a boolean. A timing change may
include `keep_done: true` to retain the reviewed one-off completions on
their original days with their original credit. When changing to a repeat,
`last_done` supplies a completion date. These choices require the reviewed
revision and the new timing. All changed fields and tick decisions save
and undo together. The V1 single-field commands remain available.

Each real installation reserves a new opaque 64-character lowercase hex
`version`. It covers the active person, access generation, morning time,
all scheduled fields and cancellations. Acknowledge only after OS
acceptance. Use the same session and version, without a delivery `id`.
A stale version, wrong ids, changed schedule or different access cannot
consume a newer plan. After restart or refusal reconcile OS state against
a fresh plan. Earlier callers omit `versioned` and `plan_version`. A single
unambiguous ordered ID list can still acknowledge their own current plan.
The browser preview reserves nothing and cannot acknowledge.

Each `notification_plan` item includes `repeats` and the task's `revision`.
Keep `{revision,due,time_zone}` from the plan as `reminder` for a notification
action. A `todo` read can check it before posting or opening the alert.
A `tick` or `skip` with that object also checks it when saving. Send the
current household date as `on` and omit `done_by`. A different recipient,
changed task or completion history, moved due date or changed household
zone returns `record_changed`. Refresh the plan. A retry with the same
command ID returns the saved entry. An explicit null or malformed reminder
is a bad argument. Ordinary task actions omit the field.

To correct completion without changing timing, send the reviewed
`revision` and `done_by` in `change`. A person ID replaces all standing
one-off completions with one on the latest completion date. Null takes
back all standing one-off completions, or just the latest tick or skip
on a repeating to-do. Omission leaves credit alone. When dates tie, the
lowest tick ID is first, just as on the sheet. A credit correction and
a timing change cannot be combined.

A person’s `entity_page` includes `page.next_birthday` when the saved birthday
has both month and day and the next date is representable. Its `day` is a
full date on or after the requested `today`, even beyond the events range.
February 29 falls on February 28 in a non-leap year. Its `turns` is the
positive age on that day, or null if no year was supplied or the age would
be zero or negative. Its `event` is the rule’s event ID. Use it to avoid
showing the birthday twice without suppressing another person’s event.
The existing `events` array is unchanged.

`entity_page` returns custom details in `page.free` as `{name,label,value,requires_unlock?}`. Show `label`
and use the original `name` for edits, removal and `who_set`. When `requires_unlock` is true,
keep the legacy identifier masked until local authentication. Offer review and removal only.
Ask and filtered lookups omit these rows. A client reading an older
reply can fall back to `name`. An appliance page shows a known installation in the
`installed` column, including an unambiguous date saved by older versions as a custom
installation detail. `who_set` follows that detail while it supplies the displayed date.
Setting or clearing `installed` in `change_entity` also clears the superseded estimate
and recognized legacy detail in that entry.

For `set_free_detail`, supply `previous_name` when editing a saved custom detail. A rename
and its new value share one save, replay token and undo. An absent source, protected source,
occupied destination on rename or reserved field name returns `out_of_range` without changing
either value. Use `change_entity` for built-in fields and `set_detail` for typed details.
Older water heater forms can still submit their unlisted fuel as `free:Fuel`.

A missing or null `with` on `add_entity` means no extra fields. A successful add
returns the created row and its journal entry. `add_uses` returns the provider
as `id`. An existing link alone returns `entry: null`. A null element of
`entities` means the whole household. Native and browser deliveries can
repeat the same request ID, including after Undo, to recover the original
receipt. Use a fresh request ID if the name, fields or targets change.

For a fridge, `add_entity` accepts `has_water_filter` as an optional boolean in `with.details`.
Omit it when unknown. `entity_page` returns the answer as a `yes_no` typed detail and suppresses
unfilled `water_filter_model` and `water_filter_location` entries for an explicit false. A filter
answer or code creates no to-do by itself. Include an opted-in reminder in the same `with.todos`
array, with the selected month interval (for example, `P4M`) and `first_due`.

`plan_appliance` takes the current household `today` (full date) in `choices`.
`last` is optional. Omission or null leaves the task off. Answers are `this_month`,
`one_to_three`, `three_to_six`, `this_year`, `last_year`, `longer`, `never` and
`unknown`. Optional `filter_months` is 1–12. `monthly_tests` defaults to false.
The typed appliance details carry the installed parts. The reply distinguishes
`planned`, `off`, `unanswered`, `no_filter`, `sealed`, `no_tank` and `unsupported`.
Each task gives `task` (`air_filter`, `water_filter`, `batteries`, `alarm_test`
or `flush`), `first_due`, `every` and `reason` (`estimate`, `unknown`, `due_soon`
or `monthly_test`). Only the first date uses the rough answer. No tick is inferred.

Confirm with `add_entity.with.appliance` containing the original `revision`
and the current `choices`, including the household date at confirmation.
Supply `with.todos` in task order, with native titles and notes. The save checks
the name, parts, answers, day and repeating dates again before the single
attributed edit. It refuses a mismatch or occupied draft ID as `record_changed`.
Legacy callers can still add entities without a review. A delivered retry
uses the original command ID and body, including the original day.

A personal `home_lists` reply includes `lists.guide` for the same snapshot.
`areas` maps kitchen, systems, vehicles, care, pets, insurance, services and bills
to `{visible, rows, suggestions}`. Rows are ordered entity IDs. Each candidate
has an `action` (appliance, vehicle, coverage or provider) and a `kind`. A
provider also has `subject`, the entity ID or null for a general suggestion.
`bookmark_areas` maps a record ID to its shared bookmark area when two views
share one mark. Other bookmarks keep their original area. `filter_units`
contains IDs that can open the filter editor. Nothing here asserts that a
size or any other detail is missing. Review choices and marks stay local.
The family selector omits the guide, including when replaying a personal
request. A native in-memory inventory can use the pure UniFFI
`household_guide(inventory)` helper with the same list fields and local IDs.
It has no open device. It returns guide JSON or null on an invalid or oversized
inventory. Never use a candidate or local ID as permission to read or save.

In `home_lists`, a provider row may have `provider_focus` with `{id, label}` for the explicit
`coverage_type`, `medical_specialty` or `dental_specialty` matching its current main job. Omit the
field for unknown or `other` values, shared or Family Screen devices and reads hiding private details.
For example, a new insurer can include `"with":{"details":{"coverage_type":"health_insurance"}}`
in `add_entity`. Both the type and `looks_after` are optional. The number stays in the provider’s
existing account field. A second policy with its own number has its own provider row.

`find` also matches explicit insurance types and specialties, a vehicle’s make, model and applicable
cabin or engine filter code, an appliance’s make, model and room, a fridge’s water filter code and
a furnace or AC’s filter size. It matches the filter’s own location and combinations such as
“basement furnace” and “hall closet filter”. A fridge marked as having no water filter and a car
marked electric omit water and engine filter matches respectively. The `matched` field carries the
matching words, including the filter label and value. Practice and practitioner names can
identify a doctor, dentist or vet. The lookup skips VIN, serial, account, plan name, agent,
office hours, notes and custom fields.
Filter sizes accept `x` or `×` between dimensions.

The local `find` results are ranked across entity types, with former records last. Discovery
aliases include “washing machine”, “filters”, “cabin filter” and “medical insurance”. The last
requires explicit health coverage. A subject and job such as “Honda insurance” can match a
current `uses` link by subject name, alternate name, make or model. The `matched` string then
identifies the subject and job. Exact subjects take precedence over spelling variations.
An exact subject plus coverage requires both the link and the coverage. Search accepts room
and item in either order, vehicle identity with year, and a provider with its coverage label.
On personal reads the full label can include a current linked name, as in “Oak Dental (Nora)”
or “Rivera Mutual (Car insurance, Bluebird)”. For multiword queries with a current result
scoring at least 95, `find` drops hits below 70. These thresholds apply to browsing.
Ask accepts the same Household aliases and disambiguates using the linked subject, room, year
or practitioner. A spelling or prefix suggestion alone cannot authorize a Household change.
Guided answers retain their narrower vocabulary. The app’s `entity_page` returns stored durations
such as `P90D`. The Ask `lookup` for that page gives “Every 90 days”. The local service summary
marks a dated record with `also_undated: true` when the same work has an undated record too.

Additional fields in replies: an agenda item's `repeat_rule` (`frequency`, `interval`, `weekdays`, `position`, `days_of_month`, `months`, `until`, `count`, `complicated`); each of `lists`' rows' `entity_type`, `lives_here`, `breed`, `year`, `make`, `model`, `location`, `jobs`, `left`, and `lists.gone`; `left.why_label`; a page's and `details_for`'s `value_kind` (and a page's `choices`); a `DueTodo`'s `about_gone`. `set_household`, `start`, `add_event` and `change_own_event` refuse a zone the core's zone database doesn't know (`bad_time_zone`).

---

For a provider question, `guided_questions` names only the subjects still missing the link. With
multiple possible subjects, `choices` holds their remaining `{id,name}` pairs, even when only one
remains. Send the selected ids as `for_whom` in the `provider` answer. With multiple pets the caller
must specify which ones to link. A household-wide `none` or `skip` settles the entire question.

Each card also gives `job` (the provider job or null), `subjects` (all eligible names and IDs,
including an implicit single target), `no_action` and an opaque `revision`. Pass the revision
unchanged. A different list, name or set of eligible targets returns `record_changed`. A reviewed
answer with unoffered targets or an empty selection for nonempty `choices` returns
`not_for_this_question`. Older V1 calls without a revision retain their implicit target rules.
Only reuse a command ID for exactly the same submission.

When `no_action` is `none`, send the ordinary `none` answer. For `complete_list`, send
`{"answer":"complete_list"}` with the revision. The result names `household` and marks the
nonempty list complete in a single undoable edit. For `dismiss`, close the card locally
without submitting any answer.

### Backup coverage

A successful `write_backup` describes the encrypted file identified by
`sha256`. Use a distinct temporary path per invocation. A repeated receipt
describes the original export. Check the file and its digest again before
delivery. An older reply without `coverage` has unknown coverage.

The native [receipt](../crates/commands/src/backup.rs) and the browser
preparation share [the coverage declaration](../crates/core/src/device/copies/backup/coverage.rs).
Each field's `automatic` condition in the manifest applies before a
destination can replace its previous generation. `Info` leaves the
field for the destination to check, including signing and monotonic
versions. `Legacy` in this receipt allows a missing field only in an
older reply. An explicit null is invalid. The browser export adapter
attaches its encrypted bytes after the WASI writer returns.

| Field in `coverage` | Meaning |
|---|---|
| `complete` | No known missing household entries in this device's snapshot |
| `omitted`, `unconfirmed` | Count omitted and the subset of local entries still lacking a mailbox number or stamp |
| `gaps`, `waiting_for_copy` | Inclusive missing mailbox ranges and whether this device is waiting for another copy |
| `list_version`, `key_number` | Membership version and household key number in the header |
| `recovery_signed` | The current recovery signing key also signed the header |
| `current_key`, `maker_belongs` | Locally checked against the member list at completion |
| `refresh` | Try again after a partial export, concurrent change or loss of eligibility |
| `photos`, `device_data` | Both false in this format |

Position and record count are on the outer reply. A fresh export can be
complete on one phone while another still has offline edits. A receipt
does not confirm another provider accepted the bytes or that today's words
can open an older file. Use `backup_info` and the normal restore checks.

### Linked provider phones

On a current person or pet’s `entity_page`, `page.providers[]` may include the provider’s main
`phone` alongside its job. Only grown-ups on personal devices get this shortcut. The value comes
from the live provider record. It is absent on reverse links and in `home_lists`.

### Household supplies

`entity_page` returns `page.supplies`, an array of `{detail,label,location_detail,work,item}`. Only a
grown-up looking at a current item with private details visible gets shortcuts. Resolve `detail` and
optional `location_detail` by id in `typed` or `typed_unfilled` for display and editing. When `work`
is present, use the first matching `service.records` row for the latest change and the same work id
for an optional new visit. Food has no work id. A null `item` allows a missing part to be entered.
The page can show this information with Lists off.

`restock_supply` takes `entity`, `detail`, the exact non-null `item` from the selected shortcut,
and a required `list` id from `lists`, including for Groceries. Pass a fresh command `id` as the
retry token. The core rechecks the item, kind and applicability before using the ordinary list
write. The result contains `id` and `entry`, with `repeated: true` for a replay of a saved change.
A null entry means the item was already open. Only the item text goes into Lists. No new service
or to-do rows are written. A changed supply or disabled Lists app returns `out_of_range`. A retired
item or missing list returns `not_there`. Child and shared devices are refused with `childs_device`
and `not_on_a_screen` respectively.

### Maintenance and care history

On a car, motorcycle, appliance with a known kind, or pet, `page.service` supplies `options` (ordered
`{id,label}` pairs) and `records` (each `{id,work,work_label,on,odometer,unit,note}`).
Use `work` for selection and `work_label` to display a job, even when it leaves the picker.
The last four fields are nullable. Records sort by date descending with undated work last. Higher
distance breaks ties across miles and kilometres. A saved job may outlive its original picker option.
An electric car omits oil and engine air filter suggestions. A fridge with `has_water_filter=false` omits
`water_filter` and a smoke alarm with `battery_type="sealed"` omits `battery`. An unknown answer keeps
the choice available. A ventless dryer replaces `vent` with `condenser_cleaning`. A tankless
water heater replaces `flush` with `descaling`. Only a known tank offers `anode`. Appliance-specific
jobs such as `dishwasher_filter` and `spray_arms` keep independent histories. Show the supplied
labels and send the selected ids. The same rules apply to new visits. Existing records can still be corrected.
The section is absent when private data is hidden. A shared device cannot save or remove a record (`not_on_a_screen`).

For a new visit, `track_delivery: true` requires a command `id` on the
individual request. The copy records the original visit before attempting
the save. Reopen with `service_delivery` for the same item and access
revision. The required `pending` field is null when there is no unresolved
visit. Otherwise it contains `entity`, `delivery` (the original command ID),
`access_revision`, the typed `service` draft and one of these states.

- `committed` includes `receipt: {id, entry}` from the original save token,
  even after a crash before the journal received the reply.
- `refused` includes the refusal code in `reason`. Review the draft before
  making a new attempt.
- `uncertain` has no confirmed result. Only retry the original request
  with the same ID and access. Storage failures can leave this state.

Use `acknowledge_service` to close a committed or refused visit once seen.
A different pending ID or an unresolved outcome gets `record_changed`.
The acknowledgement changes only the local journal. Undo still uses the
original entry. The same admitted person and revision govern lookup and
acknowledgement. An older unresolved visit whose owner cannot be verified
returns `storage` without its draft. Keep the copy intact for recovery.
See [local delivery on upgrade](compatibility.md#pending-visits-on-upgrade).
Old untracked requests and corrections retain V1 behavior.

`save_service` takes an `entity` id and a `service` object with a nonempty array `work` of distinct option ids.
A visit saves one row per selection in one change. Pass an existing `id` with exactly one job to
replace that record on the same item. Omitted optional fields clear on replacement. Supply at least one of

- `on` as `YYYY`, `YYYY-MM` or `YYYY-MM-DD`, no later than today when the household zone is known
- `odometer` as a whole number from 0 through 9,999,999 with `unit` of `mi` or `km`, only on vehicles
- `note` as up to 8,192 UTF-8 bytes after trimming, required for `other`.

`page.service.reminders` is an array of `{id,title,every,due,earliest}` for open repeating to-dos
directly about this item. Only a grown-up on a current item's page gets choices. `every` is a length
such as `"P8W"`. Both dates are nullable full days. `due` is the current target. `earliest` is the
first eligible day, the later of the booked day and the day after the last completion or skip,
using whichever limits exist. An early completion before the due date is allowed within those limits.

On a **new** visit with a full `on` date a grown-up may echo up to 50 distinct selected objects in
`service.complete`. The echoed choice may omit either date whose value was null.
Omit `complete` or send `[]` for history alone. Each selection adds an ordinary
`todo_done` for the visit day in the same undoable save. No recurrence is created. A missing or
unlinked to-do, a changed choice, a duplicate, an ineligible date or a selection on a correction
refuses the whole save (`out_of_range`). A child's device cannot submit completions (`childs_device`).
Refresh the page before choosing again. A successful save returns the first service `id` and the
undoable `entry` (null for a no-op correction). A retry with the same command token returns the
original result with `repeated: true` without writing again. An optional
`edit_revision` on a new save or correction is the version of the first
record at commit. An older writer or a retry recovered from the underlying
save token can omit it. Reload the page for the current review and targets.

Before adding the replay flag, native and browser readers check the stored
reply and any existing flag. A visit success needs the original row and
an explicit entry field. Compare both with the original save, including
after Undo. A no-op correction can still return a null entry. A damaged
receipt returns `storage` without a new write or acknowledgement. For a
tracked visit use `service_delivery` to reconcile the original save token.

`remove_service` takes the record id in `service`. Corrections and removals leave completions alone.
Supply the original service record’s `edit_revision` as the top-level `revision` on both commands
when changing an existing visit. Each service record has its own version.
Send a new command ID after reviewing a different record or changing a draft.
Native and WASI bind each maintenance delivery to the household, device,
person, role and access generation. Reusing an ID after a change, even with
a new access condition, or with a different request returns `id_reused`.
The binding keeps a digest after the reply cache expires. A pre-binding
save needs both its original request digest and the correct author for
any recorded entry. A missing digest with a used store token requires
reconciliation against the saved records. Older native clients
can omit a revision. An empty string is refused as `bad_argument`. A revision
that no longer matches returns `record_changed`.
The commands use the usual save tokens and refusals, including `blank`, `out_of_range`, `not_there` and
`too_long`.

## Shared Lists, Chores, Device Settings & Privacy

Each chore definition and its daily rows share an `edit_revision` covering its
fields and assignments. Each goal has an `edit_revision` that also covers the
recipient's balance and most recent reset. Send the displayed value as
`revision` when editing, removing, ticking or giving. Send the displayed
tick's `entry` to take back that particular tick. The next tick can reuse
its row ID. When setting a goal, send the old goal's revision in `previous`
or explicit null for an empty slot. Omitting these conditions keeps older
clients working. A stale condition returns `record_changed` without spending
stars. After reviewing the latest chart, use a new command ID.

Read the list's ID from `lists` even before the first grocery item. Send that
ID with an addition to a selected list. The reply names the first requested
item even when the first write creates Groceries or the item is already on
the list. Reuse the delivery ID only to repeat the same command. A duplicate
addition, an empty clear or a tick already recorded can have a null `entry`.
Repeating it leaves later changes alone. Only a new tap gets a new ID.

Implemented in `crates/commands/src/family.rs`. On a shared device (`status.role == "shared"`), a change is by no one, or by `by` (the child whose chore it is); a to-do's `tick` there needs `done_by`. Every saving command takes the command's `id` as its token.

| Command | Fields | Reply |
|---|---|---|
| `lists` | | `lists`: each `id`, `name`, `icon`, `groceries`, `made` (Groceries is offered before it's made), `private`, `to_get`, `added_by` (up to three people). Private lists are hidden on a shared device or when `family_screen` is on. Adding to a hidden list or ticking a hidden list item or to-do by an earlier ID is refused |
| `list` | `list` (default Groceries) | `list`: `id`, `name`, `icon`, `groceries`, `made`, `private`, `to_get` and `ticked` (each `id`, `text`, `ticked`, `added`: `person` or `screen` and `at`), `chips` (original ranked history up to 12), `suggestions` (up to six Add again choices from that history, excluding visible items by the same normalized key used for writes) |
| `save_list` | `form` with `action` set to `create` or `change` | a change (`id`, `entry`, `repeated`). One grown-up save for the complete form, including privacy. Accepts a delivery ID on native and WASI |
| `add_list`, `change_list`, `remove_list` | `name`, `icon`; `list`, `name`, `icon`; `list` | a change (`id`). A grown-up's |
| `add_list_items` | `list` (default Groceries; made by the first item), `texts` (each its own item, at most 50) or `text` | a change (`id`: the first item). Anyone |
| `tick_list_item` | `item`, `ticked` (default true) | a change. Anyone |
| `remove_list_item`, `edit_list_item`, `clear_ticked` | `item`; `item`, `text`; `list` | a change. A grown-up's |
| `chores` | `on` | `chores`: `on`, `children` (eldest first: `child`, `name`, `picture`, `colour`, `stars`, `chores` each with `done` and `edit_revision`, `left`, `goal`), `family` (a goal), `chores` (every chore) |
| `add_chore`, `change_chore`, `remove_chore` | `chore` (`title`, `icon`, `days`: Monday 1 … Sunday 64 added up, `stars` 1 to 3, `for_whom`), then `chore`, `change`, `revision` for an edit or `chore`, `revision` for removal | a change. A grown-up's |
| `tick_chore` | `chore`, `child`, `on`, `revision`, `by` (on a shared device) | a change. Anyone; the id is made from the chore, the child and the day. On a child's phone only on the household's today, by this device's clock in the household's zone (`childs_device`; not checked while the household has no zone) |
| `take_back_star` | `tick`, `entry`, `code` (on a shared device) | a change. A grown-up's, or a screen with the grown-ups' code |
| `add_reward`, `change_reward`, `remove_reward` | `reward` (`title`, `icon`, `stars` 1 to 999 (the ones to offer: `choices` for `chores_reward`.`stars`), `child`: none for the family's), `previous` for a new goal, `reward`, `title`, `icon`, `stars`, `revision` for an edit or `reward`, `revision` for removal | a change. A grown-up's |
| `give_reward` | `reward`, `on`, `revision`, `code` (on a shared device) | a change: the count it was reaching starts again from zero |
| `device_settings` | `device` (default this one) | `settings`: `device`, `shared`, `name`, `family_screen`, `chores`, `lists`, `todos`, `events_edit` (`off`, `code` default, or `anyone`), `rests_after`, `night_from`, `night_to` (minutes after midnight), `code_set`, `node`, `node_writes` (`lists`, `calendars`, `todos`, `home`), `calendars` (each `calendar`, `name`, `colour`, `shared_as`, `chosen`, `shown_as`) |
| `set_device_settings` | `device`, `change` (any of `shared`, `name`, `family_screen`, `chores`, `lists`, `todos`, `events_edit`, `rests_after`, `night_from`, `night_to`) | a change. `shared` and `name` are a grown-up's (never this device, never a grown-up's device made shared); a person's own device may set its layout. A family screen is for tablets and frames: turning `family_screen` on, or `shared` on without `family_screen: false` (a shared device shows it otherwise), for a device whose `device_type` is `phone` or `computer` is `not_a` (`wanted`: tablet or frame). An `unknown` device may |
| `set_node_settings` | `device`, `change` (any of `node`, `write_lists`, `write_calendars`, `write_todos`, `write_home`, each true or false) | a change. A grown-up's (`childs_device` on a child's phone or a hub, `not_on_a_screen` on a shared device); a grown-up's device is never made the hub (`not_a`). `node` says the device is the household's always-on home hub; each `write_*` lets the hub write that kind: adding to lists and ticking items; its calendar feeds' readings; adding to-dos and saying they're done; the home's details and notes |
| `set_screen_calendar`, `set_screen_code` | `device`, `calendar`, `shown_as` (none: as its phone shares); `device`, `code` (four digits; none removes it) | a change. A grown-up's (a child may set their own device's `screen_calendar`) |
| `check_screen_code` | `code` | `right`. On a shared device: `no_screen_code` if none is set, `wrong_code`, or `code_wait` with `detail.seconds` on the fifth wrong try and while waiting |
| `undo_on_screen` | `entry` | a save for a currently visible change from this shared device within ten seconds. `id` names the first affected row. |
| `colours`, `set_colour` | ; `entity`, `colour` (none: given in turn) | `colours` (by id: `colour`, `picked`) and `choices`; a change |
| `set_private` | `table` (`todo`, `note` or `list`, never Groceries), `row`, `private` | a change |

`save_list` writes the existing V1 list row. A create form requires text
`name` and boolean `private`, with optional text `icon`. A change form
requires the row ID in `list` and supplies only the changed `name`,
`icon` and `private`. On change, missing and null both leave that field
alone. Clients omit unchanged fields. Groceries cannot be private. A blank
name, invalid icon, disallowed visibility or denied role rejects the whole
form. A missing `form` returns `bad_argument`, an unknown field in a
variant returns `unknown_field`, and a malformed variant returns `unreadable`.

Use a fresh command ID for a changed selection and repeat the original ID
when delivery is uncertain. The list and visibility travel together under
one entry, so the first sync of a private list never presents its name on
a Family Screen. A single Undo rolls back the form. Older copies can
receive the entry. An older local library refuses the new operation.
Do not split a private form into `add_list` and `set_private` on fallback.

**The home hub** (`node`): the household's always-on device (`homefellow-node`), with no person. Who's a grown-up's
comes first: a grown-up's device is `grown_up` whatever its `node` or `shared` say. A hub reads everything (it has
no family screen, whatever `family_screen` says) and writes only what `node_writes` allows, never removing anything,
and never devices' settings, a screen's calendars, the household's apps, chores, the address book or photo picks
(`childs_device`). A hub joins as one by itself; the apps only show it and set what it may write.

### Family Screen access

The command layer checks the current device, person, layout and target before returning a recorded
result. It reads the screen projection afresh even for an earlier read ID. An ID still has to match
its original request. A private list or to-do stays hidden, including when the device's own person
could see it before entering Family Screen. `screen_calendar` still applies. An off calendar is hidden
and a busy-only event omits the title, place and notes.

- A shared device or a personal tablet in this layout can read the family selector in `home_lists`
  and the display settings in `household`. Vehicle, appliance, provider and departed rows are empty.
  The household address and calendar destination are absent. Native weather keeps the coarse city
  coordinates. Only the hash is available in `snapshot`.
- `devices`, other devices' settings, history, personal pages, Ask conversations and actions,
  the address book and household management return `not_on_a_screen`. The device's own
  `device_settings` gives its `device_type` and, when present, active `hub_devices` in join order
  for the local album picker. A person can leave the layout on their own tablet by changing only
  `family_screen` to false. A shared device still needs a grown-up's device to change its settings.
- The native V1 reads `events`, `todos` and `todo` return filtered records. Event source IDs and
  calendar keys and accounts stay private. The to-do switch gates task reads. A personal tablet
  also retains the V1 `todos` lookup and the family selector's public notes. Its `entity_page`
  reply is limited to that person's or animal's selector fields and public notes, without
  editable facts or linked records. Shared devices and browser screens refuse these page requests.
- Older native households without a Lists choice can add their first Groceries item via
  `add_list_items` without a list ID when the widget is on. Disabling Lists or hiding
  the widget closes this path.
- Screen actions require the corresponding switch and a visible target. Only current family pictures
  and proofs in an enabled frame are available through `file_path` and `fetch_file`. Sync, file
  delivery and stopping local model work can continue.
- An Undo offer is local to the current layout, device, household and author. The five-second
  offer is checked again at use. Replaying a save never issues a fresh offer. A personal tablet uses
  `undo` under the same person. A shared device uses `undo_on_screen` and the core's ten-second
  outer limit. An expired offer returns `too_late_to_undo`.

---

## Address book

Implemented in `crates/commands/src/contacts.rs` over `crates/core/src/contacts.rs` and `contacts_csv.rs`; the tables
are in [The full schema](schema.md#address-book). One row per household or mailing unit, its tags and its holiday
cards by year. Every saving command takes the command's `id` as its token. **Who may:** a grown-up's phone, all of
it; a child's phone the reads and the export, every change and the CSV preview and import refused
(`childs_device`); a family screen nothing at all (`not_on_a_screen`). `contacts_list`, `contact_get`,
`contacts_preview_csv` and `contacts_export_csv` are reads and never wait behind a change or a sync.

A **contact** in a reply: `id`, `label`, `greeting`, `members`, `person` (a person in Home, or null), `street1`,
`street2`, `city`, `region`, `postal_code`, `country`, `phone`, `email`, `notes`, `verified_on`, `tags` (in order),
`missing_address` (of `street1`, `city`, `postal_code`, those empty), `card_year` (in a list asked for a year:
that year's `year`, `include`, `sent_on`, `received_on`, or null) and `card_years` (from `contact_get`: every
year's, the latest first; empty in a list).

| Command | Fields | Reply |
|---|---|---|
| `contacts_list` | (a filter left blank is no filter) optional `query` (words in the label, greeting, members, address but not the country, phone, email or tags, in their plain form; not notes), `tag`, `year` (only those on that year's card list), `missing_address_only` (default false), `include_card_year` (that year's card on each, without filtering) | `contacts`, by label in its plain form; gone ones left out |
| `contact_get` | `contact` | `contact`; `not_there` when it isn't there or is gone |
| `add_contact` | `contact` (`NewContact`: `label`, and any of `greeting`, `members`, `person`, `street1`, `street2`, `city`, `region`, `postal_code`, `country`, `phone`, `email`, `notes`, `verified_on`, `tags`) | a save, and `contact` (its id, random). A blank label is `blank`; text longer than its column takes `too_long` (notes 8 KB, the rest 1 KB); a `person` that isn't one `not_there` or `not_a` |
| `change_contact` | `contact`, `change` (`ContactChange`: the same columns but `tags`; a missing member keeps, `null` empties, the label can't be emptied), optional `change.review` | a save |
| `remove_contact` | `contact` | a save: marked gone; its tags and cards stay with it |
| `set_contact_tags` | `contact`, `tags` (the whole list, possibly empty) | a save. Tags in their one form (`Holiday Cards` is `holiday_cards`), at most 32 (`too_many`). Only the difference is written, so a tag another phone adds meanwhile stands |
| `set_card_year` | `contact`, `year` (four digits, 1900 to 2999, else `out_of_range`), and any of `include` (true or false), `sent_on`, `received_on` (dates), each kept when missing and emptied by `null` | a save. The year's row is made the first time, the same on every phone |
| `contacts_preview_csv` | `csv` (the file's text), optional `mapping` (or `mapping_override`), `default_tag`, `year`, `restore_removed`, as `contacts_import_csv` | `preview`: `revision`, `headers`; `columns` (each `column`, `header`, `field`: the field it's read as, or null); `has_label`; `counts` (`new`, `update`, `unchanged`, `previously_removed`, `invalid`, `missing_address`); `rows`, each `row` (the header is 1), `status` (`new`, `update`, `unchanged`, `previously_removed`, `invalid`), `id` (the household it adds or matches), `label`, `fields` (by column), `tags`, `changes` (the columns that change, and `tags`, `card_year`, `restored`), `missing_address`, `problems` (`no_label`, `too_long:<column>`, `bad_date:verified_on`, `bad_tag`, `too_many_tags`, `duplicate_of_row:<row>`, `ambiguous_household`). Changes nothing |
| `contacts_import_csv` | `csv`, optional `mapping` (field to header text: fields `label`, `first_name`, `last_name`, `greeting`, `members`, `street1`, `street2`, `city`, `region`, `postal_code`, `country`, `phone`, `email`, `notes`, `tags`, `verified_on`; `null` leaves a field out; an unknown field is `unknown_field`, a header not in the file `not_there`), `default_tag` (given every household too), `year` (every household put on that year's list), `restore_removed` (default false), `revision` from the preview | `entries` (in order; none when nothing changed), `added`, `updated`, `unchanged`, `restored`, `previously_removed`, `invalid`, `repeated`. A file with no label column (nor first and last names) is `blank`; more than 5000 rows or 64 columns `too_many`; more than 1 MB `too_long`; a quote left open `unreadable` |
| `contacts_export_csv` | optional `format` (`generic`, the default; `shutterfly`; `minted`; `avery`, else `unreadable`), `tag`, `year`, `only_complete` (leave out households missing a street, city or postal code) | `csv`, `format`, `rows`, `left_out` (for `only_complete`), `missing_address` (rows in it missing part of their address) |

**Editing one household.** A sheet sends its `change` with a `review` member containing the original
`id`, the fields and tags the sheet opened with in `before` (a `NewContact`), and the selected `tags`.
A touched field must still have its original value or the proposed one. A different target or a
conflict gives `record_changed`. Other fields keep their current values. Rust applies just the tags
selected or deselected since opening, preserving another phone's changes and checking the resulting
limit. Details and tags commit in one entry, with one Undo and one retry ID. Failure saves neither.
Omitting `review` keeps V1 patch behavior. A null review fails. The review belongs inside the strict
change object so a core predating it returns `unknown_field` before any save.

**Reading a file.** RFC 4180: quoted cells, `""` inside them, commas and line breaks inside quotes, a UTF-8
byte-order mark, CRLF or LF, and `;` or tab instead of commas when the header row uses those most. Columns are
recognised by their common names: `family`, `household`, `envelope`, `name`, `name on envelope`, `first name` and
`last name` (joined for the label when there's no label column), `greeting`, `members`, `street`, `address`,
`address 1`, `address 2`, `apt`, `city`, `state`, `province`, `region`, `zip`, `postal code`, `country`, `phone`,
`email`, `notes`, `tags` (split on `;`, `,` or `|`), `verified on`, and longer headers by the words in them
(`Address 1 - Postal Code`). An empty cell never empties what's stored; tags and a year's card are only added.

**Matching, the same on every phone.** A household an import adds has an id made from its label and postal code,
so two phones importing the same file make the same rows. Importing again matches that id first; otherwise a live
household (added by hand, or added again after the import's was removed) whose label (in its plain form) and
postal code (letters and digits) are the same; otherwise, when someone removed the import's own row, it is
`previously_removed` and left alone unless `restore_removed`. Two rows of one file for the same household: the
second is `invalid` (`duplicate_of_row`). When no live import ID matches and two live households have
the same name and postal code, the row is `invalid` (`ambiguous_household`). Give them distinct
names before importing that row.

**Review.** Save the preview's `revision` with the same file and options. The importer checks the
matched households and the values it would replace inside the transaction, before recording the
first entry. If another device changed a match or one of those values, `record_changed` asks the
caller to show a fresh preview. Unrelated fields, tags and card years remain independent. Reusing
the original delivery ID returns its receipt even if those households later change. Older V1
requests without a revision still work. A null revision is invalid.

**Saving in pieces.** An import is one transaction of as many entries as it needs, each of about 64 KB of
changes at most and never splitting a household, so every entry fits one bundle (256 KB) however long the file;
entries are of kind `add` (or `edit` when they add nothing), by the person, with the actor `import:contacts_csv`.
Only what changes is written: importing the same file again records nothing.

**Exports.** `generic` has every column (`Label`, `Greeting`, `Members`, `Street 1`, `Street 2`, `City`, `Region`,
`Postal Code`, `Country`, `Phone`, `Email`, `Notes`, `Tags`, `Verified On`) and reads back as it was written.
`shutterfly`: `Name`, `Address Line 1`, `Address Line 2`, `City`, `State`, `Zip Code`, `Country`. `minted`: `Name on
Envelope`, `Street Address 1`, `Street Address 2`, `City`, `State/Province`, `Zip/Postal Code`, `Country`, `Email`.
`avery` (5160 labels): `Envelope Name`, `Address 1`, `Address 2`, `City`, `State`, `Postal Code`, `Country`. Rows by
label, CRLF line ends. A cell starting `=`, `+`, `-`, `@`, a tab or a carriage return is written with a `'` in front
so a spreadsheet won't run it as a formula; an import takes the `'` off again.

## Photo picks

Implemented in `crates/commands/src/photos.rs` over `crates/core/src/photos.rs`; the tables are in [The full
schema](schema.md#photo-picks). Collections of photos the family picks together, each photo picked into one, and
who likes each. Every saving command takes the command's `id` as its token. **Who may:** a grown-up's phone, all of
it; a child's phone reads every collection, picks photos and likes them as its person, and making, changing or
removing a collection and taking a photo out are refused (`childs_device`). A family screen reads only the
collections made for it (kind `frame`). Other collections are omitted from the list and opening one by ID
returns `not_on_a_screen`. This also applies to a personal tablet while `family_screen` is on. A shared
device cannot change photos (`not_on_a_screen`).
`photo_collections` and `photo_collection` are reads and never wait behind a change or a sync.

**Choosing and reviewing a collection.** Carry the `destination` from the chosen collection through
file selection, preparation and each save. It names the same collection, title, kind, year and source
across a batch. A new like, note or pick leaves that choice usable. A move to a Family Screen or a
changed title requires choosing again. A stale choice returns `record_changed` before keeping the file.
When creating and filling a new collection in a single group there is no prior destination.

An edit can include `change.review` with the collection's `id`, `revision` and `before` (the original
`title`, `kind`, `year`, `note` and `external_source`). The core checks the target, audience and fields
being replaced. Independent edits can stand together. Changing the kind to `frame`, changing a frame's
source or confirming removal also checks all the details and the actual selection against `revision`.
Votes and sort order do not affect it. A changed choice is `record_changed` and saves nothing. Older
clients can omit these inputs. Duplicate deliveries keep the original receipt even when the first
request changed no rows. A retry after a later removal cannot put the pick back.

**Proofs, so phones are enough.** Every phone holds every live file, so a photo is picked as a small proof the app
makes first (downscaled to about 2048 pixels on the long side): at most 1 MiB (1,048,576 bytes; larger is
`too_long`, field `file`, refused before anything is kept), and at most 60 picks in a collection (`too_many`). The
proof goes in by its `path`, never as JSON; like `add_file`, it is kept, its `file` row saved with the pick in one
entry, and it is sent by `send_files`. The original stays on the phone. A photo kept elsewhere (a home hub's
library) is picked by its reference, `ref_key` `<source>:<id>` (`immich:<asset id>`), with or without a proof.

A **collection** in a reply: `id`, `title`, `kind` (`collection`, `holiday_card` or `frame`), `year`, `note`,
`external_source`, `pick_count`, `vote_count` (likes on its picks, all told), `cover` (the file of its most liked
pick that has one, or null), `destination` and `revision` (opaque versions for picking and editing).
A **pick**: `id`, `ref_key`, `source` (`file`, `immich`), `file` (its proof, or null,
also when its file is gone), `caption`, `taken_on`, `votes`, `voters` (people, by id; a person deleted as added by
mistake never counts), `added_by` (the person who picked it, from the record), `added_at`.

| Command | Fields | Reply |
|---|---|---|
| `photo_collections` | optional `kind`, `year` (four digits, else `out_of_range`) | `collections`, the latest year first, then by title; gone ones left out |
| `photo_collection` | `collection` | `collection`, and `picks`: the most liked first, then the first picked; `not_there` when it isn't there or is gone |
| `add_photo_collection` | `collection` (`NewPhotoCollection`: `title`, and any of `kind` (default `collection`; another word is `unknown_word`), `year`, `note`, `external_source`) | a save, and `collection` (its id, random). A blank title is `blank` |
| `change_photo_collection` | `collection`, `change` (`PhotoCollectionChange`: the same; a missing member keeps, `null` empties, the title and kind can't be emptied), with optional `change.review` | a save |
| `remove_photo_collection` | `collection`, optional `revision` | a save: marked gone; its picks and likes stay, and in the same entry each of its picks' proof files that nothing else shows (an entity's picture, a live pick in another collection) is marked gone, so every phone lets go of it. Undo brings it all back |
| `add_photo_pick` | `collection`, optional `destination`, and the photo: `path` (a proof the app wrote), or `file` (a household file already kept, at most 1 MiB), or `ref_key` (with a proof at `path` or as `file`, or none); optional `caption`, `taken_on` (a day, a month or a year) | a save, and `pick` (its id, made from the collection and the reference, so the same photo picked on two phones is one pick; picked already, nothing is saved). No photo at all is `blank`; a `ref_key` that isn't one, or a `file:` reference naming another file, `unreadable`; a `file` not there `not_there` |
| `remove_photo_pick` | `pick` | a save: the pick is marked gone, and in the same entry its proof file too unless someone's picture or a live pick in another collection shows it, so every phone lets go of it; Undo brings both back. Picking the photo again brings the same pick back (with its proof given again as `path`; a `file` that went is `not_there`) |
| `toggle_photo_vote` | `pick`, optional `on` (true or false; left out, the other of how it stands) | a save, and `voted`: whether this phone's person likes it now. One like per person, however many phones they tap on |

---

## Home hub

Implemented in `crates/ffi/src/hub.rs` over `crates/core/src/device/hub.rs`. The household's always-on home hub
([Home hub](home-node.md)): its photos (its Immich bridge, [Photos from Immich](home-node.md#photos-from-immich):
albums, feeds, a photo at a size, the people Immich knows, and a search by who's in a photo, the year, favourites
and words, through the albums shown or the whole library as the hub allows) and Ask on the hub ([Ask on the hub](home-node.md#ask-on-the-hub)). Every request is signed with this device's
key, a question is sealed under the household's key on its way, and every answer is sealed under it too
(`homefellow_protocol::hub`), so plain `http://` is private and the hub's own, with no crypto in Swift or Kotlin.
Each command is a read: it changes nothing in the household and never waits behind a change or a sync (an
unplugged hub on the LAN is said within about five seconds; through the tunnel, within twenty).

`hub_url` is the hub's address as a grown-up typed or scanned it: `http://…` or `https://…` on the LAN or
Tailscale, or `iroh://<endpoint id>[?relay=…][&addr=…]` — the hub's tunnel, for a phone away from home with no port
forwarding or VPN ([Away from home](home-node.md#away-from-home)). The same commands work the same way at either.
`hub_device_id` is its device id (the `devices` entry with `node`).

| Command | Fields | Reply |
|---|---|---|
| `hub_photo_albums` | `hub_url`, `hub_device_id` | `albums`: each `id`, `name`, `asset_count`, `feed_url` |
| `hub_photo_feed` | `hub_url`, `hub_device_id`, optional `album_id` (left out or empty: every album's) | `album` (or null), `assets`, newest first: each `asset_id`, `source_ref` (`immich:<id>`, a pick's `ref_key`), `taken_at`, `width`, `height`, `entity_ids` (the household's people in it), `album_ids`, `is_favorite` (false from a hub that doesn't say), `thumb_url`, `display_url`, `original_url` |
| `hub_photo_asset` | `hub_url`, `hub_device_id`, `asset_id`, optional `size` (`thumb` default, `display`, `original`; another is `bad_argument`), `path` (where to write it) | `path`, `content_type` (`image/webp`, `image/jpeg`, …), `bytes`. The photo, opened, is written to `path` whole (beside it first, under a name of its own so two fetches of one photo at once never mix, then renamed over it), never sent as JSON. A thumbnail written there is ready to be `add_photo_pick`'s proof, with `ref_key` its `source_ref` |
| `hub_photo_people` | `hub_url`, `hub_device_id` | `people`: the people the hub's Immich knows by name, those linked to someone in Home first, each `id` (Immich's), `name` (Home's when linked, else Immich's), `entity_id` (the person in Home, or null) and `is_favorite`; `library_search_enabled` (whether the hub searches Immich's whole library, words too, or only the albums it shows). A family screen is `refused` (403) |
| `hub_photo_search` | `hub_url`, `hub_device_id`, all optional (left out, null or empty: not filtered): `people` (a list of at most 10 ids, each Immich's or a person's `entity_id`: photos with every one of them in), `year` (`"2026"`, 1900 to 2999; a number works too), `favorites` (true: only Immich's favourites), `query` (words, at most 120 characters: `"beach"`), `album_id`, `page` (from 1), `limit` (1 to 100, default 60; a number outside that is taken as the nearest) | `assets` (each as `hub_photo_feed`'s, with `is_favorite`), `page`, `has_more` (another page follows), `library_search_enabled`. A filter that isn't one is `bad_argument`, never sent. A photo found is fetched with `hub_photo_asset`. A family screen is `refused` (403) |
| `hub_ask_start` | `hub_url`, `hub_device_id`, `question` (1 to 2000 characters), optional `today` (`YYYY-MM-DD`, this device's today; the hub's when left out), optional `history` (the chat's earlier turns, oldest first, each `{"question", "answer"}` of at most 2000 characters; only the newest six are sent) | the question as the hub holds it: `job_id`, `status` (`running`), `answer` (null), `tools_used` (`[]`), `error_code`, `error`, `created_at`, `finished_at`. The hub answers it in the background, with the household's own model and Ask's lookups, while this device sleeps |
| `hub_ask_poll` | `hub_url`, `hub_device_id`, `job_id` | The returned ID must match the requested question. Start and poll reject an unusable reply ID (empty, padded or over 64 bytes) with `protocol`. The job has `status` `running`, `done` (with `answer`, the model's words as they are, and `tools_used`, each lookup it ran, by name, in the order first run) or `failed` (with `error_code`, one of Ask's: `ask_unreachable`, `ask_model_failed`, `ask_too_slow`, `ask_core`, and `error` in words) |

What goes wrong, in the codes every command uses: the hub refusing is `refused` with `detail` `{"from": "hub",
"status", "error"}` (`403`: this device isn't, or is no longer, the household's, or a family screen asking; `404`: a
photo it doesn't show, photos or Ask off, or a question this device didn't ask or that was let go; `429`: too many
questions waiting; `503`: not yet in a household; `401` with `error` `stale`: it kept finding this device's clock
off, after signing again once at the hub's time); `no_answer` (or `offline` with the test switch) when nothing
answers; `bad_address` for an address that isn't `http://`, `https://` or `iroh://`; `bad_argument` for a blank or
too-long question, earlier turns too many or too long, or a `today` that isn't a date; `missing_key` when the hub
sealed it under a household key this device doesn't hold yet (`sync`, then ask again); `protocol` for an answer that
isn't sealed or doesn't open; `removed` on a device that was removed.

---

## Voice Ask

Implemented in `crates/ffi/src/voice.rs` over `crates/voice` ([ADR 007](adr/007-local-voice-ask.md)). Manages the bundled on-device voice model catalog (`assets/lists/voice_models.json`), per-device hardware tier planning, device-local voice settings (`ask.voice`, never synced), household STT keyterms, and presentation-layer spoken text chunking.

| Command | Fields | Reply |
|---|---|---|
| `voice_catalog` | optional `platform` (`ios`, `android`, `macos`), optional `memory_bytes` (positive whole number), optional `is_32bit_arm` (bool, default `false`), optional `has_home_node` (bool, default `false`) | `models` (filtered by `platform` when given), `voices` (curated TTS presets), and `plan` (recommended `vad_id`, `kws_id`, `stt_id`, `tts_id`, `tts_strategy` (`on_device`, `home_node`, `system_tts`), `sequential_unload`, `total_download_bytes`, or `null` if `platform`/`memory_bytes` omitted) |
| `voice_settings` | | `settings`: device-local `VoiceSettings` (`read_aloud`, `voice_id`, `speech_rate`, `wake_word_enabled`, `wake_phrase`, `auto_send_on_pause`, `follow_up_window_secs`, optional `stt_model_id` / `tts_model_id`), defaulting cleanly when unset |
| `set_voice_settings` | `settings` (`VoiceSettings` object, or `null` to reset to defaults) | `settings` as validated and stored locally on this device; invalid preset, rate, phrase, or model override returns `bad_argument` |
| `voice_keyterms` | | `keyterms`: up to 64 sanitized, deduplicated household entity names (people, animals, vehicles, appliances, providers) for local STT biasing |
| `voice_prepare_spoken` | Cumulative `text` (string, at most 4096 bytes), optional `previous` (the last successfully prepared partial for this answer, nonblank, same limit) and optional `finish` (bool, default `true`) | `cleaned` (full text with `<think>` blocks and visual Markdown markers stripped without rewriting words) and `chunks` (newly completed speech chunks, including any unfinished tail on the final call). Omit `previous` for a new answer. No text is stored by this command. |

**Direct audio runtime (`VoiceEngine`, UniFFI object in `crates/ffi/src/voice_runtime.rs`):** To avoid base64/JSON overhead for 16 kHz microphone frames and 24 kHz speaker PCM streams, `VoiceEngine` is exported directly through UniFFI alongside `command` (enabled by the `voice-local` feature, backed by `sherpa-onnx` 2.0): `new(num_threads)`, `status()`, `load_vad(path)`, `load_kws(dir, phrase)`, `load_stt(dir)`, `load_tts(dir)`, `process_vad(pcm_16k)`, `process_wake_word(pcm_16k)`, `transcribe_pcm(pcm_16k)`, `synthesize_stream(text, voice_id, speed, generation, sink)`, lock-free `cancel_tts()` (for instant barge-in), `unload_stt()`, `unload_tts()`, and `release_all()`. Builds without `voice-local` keep the identical UniFFI shape with `status().available == false`.

**Voice asset installer (UniFFI functions in `crates/ffi/src/voice_runtime.rs`):** Always compiled (independent of `voice-local`) so Swift and Kotlin share one verified installer over `crates/voice/src/installer.rs`:
- `voice_install_asset(downloaded_path, model_id, expected_sha256, dest_dir) -> Result<String, VoiceRuntimeError>`: streams SHA-256 over the downloaded file, refuses mismatches (`VoiceRuntimeError::EngineFailed`), atomically moves single `.onnx`/`.ort` files or safely extracts `.tar.bz2` archives (rejecting path traversal and links, flattening the top archive directory) into `dest_dir/<model_id>/`, writes `.installed`, removes the source download, and returns the installed file/directory path.
- `voice_asset_installed(dest_dir, model_id, expected_sha256) -> bool`: verifies that `dest_dir/<model_id>` exists with a matching `.installed` SHA-256 marker.

---

## App-Side Calendar Bridge Commands (iOS Harness)

The app runs these itself, calling Rust as it needs to, since they interact with EventKit on the phone:

| Command | Fields | Reply |
|---|---|---|
| `calendar_access` | | `access`: `full`, `write_only`, `denied`, `restricted` or `not_determined`; `time_zone`, the phone's |
| `read_calendar` | `key`, or a unique `name`, `from`, `to` (days, at most four years apart) | `take_calendar_reading`'s reply, with `ids` (`source_id`, `local_id`) and `read_events` |
| `add_event` | as above, plus `crash_after_write` | as above, with `written` (`event`, `source_id`, `found`, `recorded`) |
| `calendar_write` | `crash_after_write` | `written`: pending writes completed |

Compiled only into debug/harness builds (`HOMEFELLOW_THIN`), acting only on calendars whose name starts with `HF-harness ` (anything else is `not_a_harness_calendar`):

| Command | Fields |
|---|---|
| `sim_make_calendar`, `sim_delete_calendar` | `name` (a local calendar) |
| `sim_add_event` | `calendar`, `title`, `starts`, `ends`, `all_day`, `time_zone`, `url`, `repeats` |
| `sim_move_event` | `calendar`, `title`, `starts`, `ends` |
| `sim_move_occurrence` | `calendar`, `title`, `occurrence`, `starts`, `ends` |
| `sim_rename_event` | `calendar`, `title`, `new_title` |
| `sim_move_to_calendar` | `calendar`, `title`, `to` |
| `sim_delete_event` | `calendar`, `title` |
| `sim_list_events` | `calendar` (or every harness calendar): `events`, a year back to two ahead |

---

## Error Codes

Authoritative list in `crates/commands/src/error.rs` (`Code::ALL`), mirrored as typed `RefusalCode` enums on both iOS (`CoreError.swift`) and Android:

`bad_json`, `not_a_command`, `unknown_command`, `bad_argument`, `bad_command_id`, `id_reused`, `panicked`, `offline`, `no_mailbox`, `no_answer`, `refused` (with `detail`), `wait_until`, `not_set_up`, `already_set_up`, `needs_invite`, `removed`, `not_adult`, `not_a_member`, `bad_invite`, `bad_welcome`, `bad_recovery_code`, `membership_rejected`, `recovery_keys_dont_match`, `recovery_refused`, `recovery_in_progress`, `not_recovering`, `missing_key`, `too_many_rounds`, `stopped`, `keys`, `damaged_keys`, `damaged_store`, `protocol`, `storage`, `row_not_there`, `wrong_type`, `bad_timing`, `timing_loop`, `bad_reference`, `unknown_entry`, `rules_version_lower`, `schema_too_new`, `needs_unknown_rules`, `bad_reading` (with `detail.problem`), `calendar_sent_by_another`, `unknown_calendar`, `not_yours_to_set`, `no_write_intent`, `bad_new_event`, `blank`, `too_long`, `not_there`, `not_a`, `fields_for_another_type`, `timed_from_itself`, `not_repeating`, `repeats_undated`, `bad_time_zone`, `too_many`, `unknown_question`, `answer_doesnt_fit`, `bad_time_of_day`, `list_not_empty`, `chain_too_long`, `event_ended`, `not_a_repeating_event`, `not_for_this_question`, `unknown_word`, `unknown_detail`, `details_wrong_kind`, `detail_out_of_range`, `person_cant_be_deleted`, `childs_device`, `no_entity`, `wrong_entity_type`, `empty_event_time`, `bad_agenda_range`, `bad_local_calendar`, `local_calendar_taken`, `calendar_sent_here`, `looks_like_calendar` (with `detail.calendar`), `file_empty`, `file_too_large`, `file_bad_kind`, `file_damaged`, `file_not_held`, `file_folder`, `file_missing_key`, `file_unreadable`, `unknown_list`, `plan_changed`, `record_changed`, `device_removed`, `device_needs_invite`, `unknown_field`, `unreadable`, `bad_event_time`, `bad_repeat`, `no_person`, `person_already_set`, `merge_with_itself`, `chore_origin_unknown`, `still_belongs`, `bad_copy`, `no_recovery_code`, `bad_hello`, `backup_from_earlier_key`, `not_on_a_screen`, `needs_code`, `wrong_code`, `no_screen_code`, `code_wait` (with `detail.seconds`), `too_late_to_undo`, `out_of_range`, `door_refused`, and `other`.

Ask's own refusals: `ask_no_model`, `ask_unreachable`, `ask_model_failed`, `ask_model_broken`, `ask_too_slow`, `ask_bad_question` (a blank question), `ask_question_too_long` (a question over 2000 bytes once trimmed, however long it was sent), `ask_bad_address`, `ask_not_home_network`, `ask_no_such_chat`, `ask_nothing_asked`, `ask_no_such_test`, `ask_no_such_proposal`, `ask_proposal_already_handled`, `ask_unavailable`.

On native devices, `ask_model` returns the saved `model` or null. The
`set_ask_model` command accepts that choice in `if_model` alongside the new
`model`. Null in `if_model` requires no saved choice. Omit `if_model` for
the original unconditional request. A change of file, thinking level or
address during a download or test returns `record_changed`. The check and
local update are atomic. A null new model forgets the selection. A successful
reply returns `model` as kept, including the normalized address. This command
never removes files or creates a household log entry.

`ask` with `question` and optional `chat` returns `chat` and `turn`, the
new question message ID. Supply that `turn` with `ask_step` and `ask_stop`.
After reopening, use the last person line ID on a waiting chat. A stale
question returns `record_changed` inside the same transaction as the step
or cancellation. V1 requests without `turn` address the current question.

Ask chats, proposals, model choice and Auto Add are personal on each device.
`ask_chats` lists only this owner’s chats. A chat belonging to a different
person returns `ask_no_such_chat` even for deletion, cancellation or a card
review. A person change retires old delivery IDs. Reopen the chat to review
a card after returning. See [upgrading personal history](compatibility.md#personal-history-on-upgrade).
Changes use `Store::save` with `actor: "ask"`.

- `ask_stop` (`chat`, optional `turn`) → `{ line }`. With no open question, `line` is null. A stopped line keeps applied
  proposals with their Undo entry IDs, even when its answer text is empty. Pending proposals are discarded.
- `ask_changes_policy` → `{ policy: { mode: "confirm_all" | "auto_add", domain_overrides? } }`. This is
  the stored preference. Calendar proposals always need explicit confirmation,
  even with a calendar override. `is_additive` describes the change.
  Use the card's `status` to tell whether it was saved.
- `set_ask_changes_policy` (`mode?`, `domain_overrides?` or `policy`) → `{ policy }`
- `ask_confirm_proposal` (`chat`, `message`, `proposal`, `today`, `payload?`) → `{ proposal, done }`. Confirming a card for an app now turned off returns `record_changed`. A to-do card cannot become a chore by editing its fields.
  A proposal includes `edit_fields`, the ordered controls for that pending
  action. Each has a `key`, `label` and `kind`. An empty array means no
  editor. Initial values are in the proposal's `payload`. On confirmation,
  send only the values the user changed. The web adapter uses `edit` for
  the same object. All fields except `items` take nonblank strings.
  `day` uses YYYY-MM-DD and `event_time` accepts a day or a local time
  such as `2026-11-25T09:30`. If a calendar card has a start and end,
  both must be dates or both must be times. The end cannot precede the start.
  For all-day events, initialize the Ends control from the field's
  `last_day` when present. It is the final visible date. Submit an edited
  final date as `last_day` and a timed end as `ends`. Omit an unchanged end.
  Moving just the start preserves the last visible day, even for a one-day event.
  The original payload and older requests still use `ends` for the first
  excluded date, or the start itself for a single day. Sending both keys is invalid.
  An invalid time or range fails with `bad_event_time` and leaves the card pending.
  `text`, `multiline`, `phone` and `email` describe the remaining input controls. The core checks the current
  card and the target again, including when a second device has synced.
  On a list creation or addition, the edit is an object containing only
  `items`, a nonempty array of nonblank strings. The reviewed list and
  existing item IDs stay fixed. A rename or a changed selection requires
  review again. The card status and the household entry commit together,
  including on undo.
- `ask_dismiss_proposal` (`chat`, `message`, `proposal`) → `{ proposal }`
- `ask_undo_proposal` (`chat`, `message`, `proposal`) → `{ proposal, undoes }`. For this card command,
  the V1 field `undoes` holds the **new Undo entry ID**. The original entry is the applied card's
  `status.entry_id`. In the log, the new entry points back to that original entry. Retrying the
  card command with the same ID returns the same Undo ID with `repeated: true`. Refresh the
  household to check the result after delivery.

A refused `start`, `join` or `recover` leaves the device pointing at the mailbox it had (or none). Only a recovery the mailbox admitted keeps the new address, so it can be tried again or abandoned.

---

## Device Folder Layout

A device's folder holds:
- `household.sqlite` — the core's database (household tables, change log, mailbox address, device's person);
- `keys/` — plain key files (only under `file-keys` in CLI/tests; mobile builds use iOS Keychain / Android Keystore);
- `commands.sqlite` — local delivery digests, access bindings, a bounded cache of redacted replies,
  unresolved visit drafts and settings (including test switches in non-release builds).
