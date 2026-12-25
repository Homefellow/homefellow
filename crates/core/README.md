# homefellow-core

The household's database on one device: one SQLite file (WAL mode) holding every shared table in
[the schema](../../docs/schema.md), the record (`log` and `change`), and the local tables that decide what's
shown. Everything here works with no network. Values, ids, lines, the clock, entries, the winner rule and the undo
rule all come from `homefellow-protocol`; nothing in this crate re-implements them.

## Opening

```rust,ignore
let store = Store::open("household.sqlite", StoreOptions::default())?;
```

The first open makes the tables and a random device id. Every commit is fully synced (`synchronous=FULL`), so a
save is on disk before its entry can be sent. The device id, the clock's two numbers and the device's
entry count live in a local table and carry on across restarts. `now` is where the store reads the time, so tests
control it. Opening with a newer `rules_version` applies newly understood entries. Other entries stay held.
An older reader or unsupported stored version is refused (`RulesVersionLower`).

## Changing things: the one door

```rust,ignore
let saved = store.save(Who::person(sam), Kind::Add, vec![
    Write::add_with_id("entity", honda.clone(), [("type", Value::text("vehicle")), ("name", Value::text("the Honda"))]),
    Write::add_with_id("vehicle", honda.clone(), [("make", Value::text("Honda")), ("year", Value::Number(2019))]),
])?;
store.save(Who::person(jo), Kind::Edit, vec![Write::set("todo", todo, [("timing", timing_object)])])?;
store.undo(saved.entry.unwrap().id, sam)?;
```

- A write is `Add` (id made here: random or made from its parts; a detail row takes its entity's id, a file the id
  made from its contents), `Set` (plain columns, a group by its name with its whole object, or `details/<key>`,
  `null` removing an entry) or `Gone`.
- In one transaction `save` checks every value against the table's description (`schema.rs`), refuses with a
  typed `CoreError`, drops writes that change nothing, writes `gone` as no on every add, makes the entry (which
  passes `Entry::check` before anything is written), records it, applies it and marks it unsent. A save that
  changes nothing returns `Saved { entry: None, .. }` and records nothing.
- The door also refuses what the schema refuses: a timing with more than one way filled or members that don't
  go with it (`BadTiming`), a detail row for no entity or one of another type, an empty event `time`, a `Set`
  or `Gone` on a row that isn't there (`RowNotThere`), a calendar reading by a person, a save by no one, and a
  change to a calendar's sender, an event's calendar or calendar line, or an `event_source` row that isn't this
  device's to make (`NotYoursToSet`, below).
  Kinds `join` and `remove` go only through `save_membership`.
- **A device whose saves could reach no one saves nothing:** on a device removed from the household every save
  and undo is `DeviceRemoved`; on one with the household but not its keys (restored from a backup) it's
  `DeviceNeedsInvite`. Reading still works. Joining again starts it over as a new device, which saves.
- Every add records `gone` = false even when the row already shows it, so a second person's add stands on its
  own.
- `undo` records an undo whatever it names. One that doesn't count by the protocol's rule changes nothing on any
  device; one whose entry hasn't arrived takes effect when it does.

## Reading

`rows(table, include_gone)`, `row(table, id)` (a gone row can still be opened), `history(line)` (every change,
who, when, and whether it wins, lost, was taken back, ignored or is waiting), `entry(id)`, and `query(sql, args)`
for plain read-only SQL: it runs on a second connection opened read-only, and takes one statement starting with
`SELECT`, `WITH` or `VALUES` that SQLite reports as read-only; anything else is `NotReadOnly` or
`NotOneStatement`. Rows come back with `details` as named entries, each saying whether it fits the entity's
kind now. Tables hold exactly the rows that are there; columns carry no SQLite type, so values from elsewhere are
kept as they came.

## What package F calls

| Call | What it does |
|---|---|
| `device_id()` | This device's id, for its keys and the member list. |
| `unsent()` | This device's entries the mailbox doesn't have, in number order, exactly as made (ready to seal). |
| `stamped(ids, stamp, mailbox_number)` | The mailbox numbered and stamped the bundle holding these entries. May change winners. |
| `mark_sent(ids)` | The mailbox has them; they leave `unsent`. |
| `receive(&[Incoming { entry, mailbox_number, stamp }])` | Entries opened from collected bundles (signatures and membership already checked). One transaction each; returns an `Outcome` per entry: `Applied`, `Held`, `Waiting`, `Ignored` (its clock didn't rise, or another entry from a lower-numbered bundle has its number) or `Duplicate`. Own entries coming back are duplicates and teach their stamp and bundle number. An entry of this device's own that it doesn't hold (it lost its last save after sending it) is taken as its own: the count and clock move past it. |
| `save_membership(who, Kind::Join or Kind::Remove, writes)` | Records a device joining or being removed, through the door's checks. |
| `progress()` | For each device: `in_order` (every number up to here is held) and `highest`. A gap means collect again. |
| `local_get` / `local_set` / `local_remove` | A small key-value store on this device only (`setting`), for F's state between sessions, such as the mailbox clock offset or `collected_to`. |
| `save_needing(who, kind, writes, needs)` | The door for an entry that needs newer rules than version 1 (no more than the store knows). |
| `own_entries_after(n, limit)`, `displaced_own()` | This device's entries after a number, to send again; its entries displaced by another with the same number. |
| `start_over_as_new_device()` | Empties every table and takes a new device id, for a phone restored from a backup. |

## Keeping in step: the `Device`

A `Device` owns the record (a `Store`), the device's secure storage (a `KeyStore`) and a `Connector` that turns a
mailbox's address into a `Mailbox` (the protocol crate's trait: `HttpMailbox` in the app, in process in tests,
where `fixed_mailbox(m)` hands back one mailbox for any address). The device keeps its mailbox's address with
its household, so opening it again needs nothing more. "Now" comes from the store's options.

```rust,ignore
let connector: Connector = Arc::new(|a: &MailboxAddress| Ok(Arc::new(HttpMailbox::new(a.as_str(), timeout)) as SharedMailbox));
let device = Device::open("household.sqlite", StoreOptions::default(), Box::new(keychain), connector)?;
```

| When | The app calls | What happens |
|---|---|---|
| On launch | `status()`, then `sync()` | `NotSetUp`: offer start, join or recover. `NeedsInvite`: a phone restored from a backup (database, no keys); it reads what it has and must be invited again. `Member`: `sync()` collects and sends until there's nothing left. `Removed` (it collected its removal, or the mailbox refused it as not a member): read only; a new invite starts it over as a new device. |
| After a save | `store_mut().save_with(who, kind, writes, &SaveOptions { token, local })` (or `save`, `undo_with`, `save_needing_with`), then `sync()` | The save is durable first; `sync()` seals what's unsent and sends it. With no signal it stops with `Stop::Offline`; call it again later. With a token, the same command delivered again saves nothing and returns the first save (`Saved::repeated`), however often it was cut off; `local` writes one value of the caller's own (not under `sync.`) in the same transaction. |
| After an app update | `upgrade(rules_version)` | Applies what was held for want of the new rules, on the open device. Open with the new version from then on. |
| Starting | `start_household(mailbox_address, name, device_name, person)` | Makes the device's keys and household key 1, starts at the mailbox, records the household, the device's row and its person (`Person::New` adds them) in one entry (kind `join`). The address is kept only once the household is recorded. |
| Inviting (adults) | `invite(adult)` → `Invite`; show `to_text()` as a link or QR code | Collects first, then leaves the sealed welcome package (household, every key, the member list), the ticket's hash and the signed authorisation. Works once, for a day. The text is `hf1-<household>-<code>-<the mailbox's address in hex>`: lower-case letters, digits and hyphens only, so it survives a URL and a QR code; it's read back in either case. |
| Joining | `join(text, device_name, person)` | Everything comes from the invite's text, the mailbox's address included (kept only if the join gets as far as recording the household). The person, existing or new, goes in one entry with the device's row. Makes keys (kept, so asking again after a lost answer uses the same ones), joins, opens the package, starts from its member list, loads the copy left with the invite if there is one, collects from there (from item 1 without one, or asks for a copy if the mailbox has dropped what came first), records its own row. A restored phone starts over as a new device here. `invite(adult)` leaves a copy with the invite; `invite_with_copy(adult, false)` doesn't. |
| Copies (formats sections 14 to 17) | `sync()` does it all: says how far it needs nothing more; on `too_far_behind` (its claim bounded by the household's last number and kept, `held_claims()`) reads who belongs alone, works out what it is missing (never its own bundles or membership changes), carries on at once if nothing is, else asks naming it and stops with `Stop::WaitingForCopy`; carries on keeping everything after a day, at once when it's the only device, or on `carry_on_without_copy()`, recording a gap and keeping a request standing until a device fills it (`copy_state()`: `Filled`, `Waiting`, `Gap`). It answers other devices' requests when it holds something they're missing, even if behind itself, each once. Side by side: `near_hello(name, secret)`, `near_check(hello, secret)` → `NearCheck`, `admit_near(hello, secret, adult, path)` → `NearAdmitted` (invite of 10 minutes; `cancel_near()` on failure), `join_near` or `load_near`, then photos: `files_owed()`, `near_files(ids, dir)` → `NearFiles`, `take_near_file(path)`, `near_files_not_held(ids)`. Backups: `write_backup(path)`, `backup_info(path)` → `BackupInfo`, `load_backup(path, words)` → `BackupLoaded` | Loading is a union in one transaction: the records it lacks are added, nothing is deleted, every table worked out from all of it, the larger position taken, the gaps missing from both kept, the clock moved past the copy's. Any failure to load is a refusal, with a pause doubling from a minute (`copy_refusals()`). A copy file is whole or absent, sealed, with its length and SHA-256; temporary ones a stop left are swept on opening. |
| Removing (adults) | `remove_device(device, by)`; when a person leaves, `set_recovery()` first, then remove their devices | A new key sealed to each device that remains and to the recovery key; a stale list means collect and try again. Every device takes the new key from the removal itself. |
| Recovery code | A new one made when a household starts, kept as `KeyItem::RecoveryKey` (`{"keys": [...]}`, one per household with its name and when and by which device it was set: `kept_households()`, newest first; a key the device knows is stale is dropped; put with `put_following`). Every adult's device holds it: boxes beside the change that sets it (`words_for`), and a new adult's device gets them from another adult's device once its join is collected (the same code set again; `recovery_key_pending()` until then), never in a welcome. `set_recovery()` → new words; `recovery_words()` on a current adult's device; `remove_device` of an adult's device sends one request carrying a new code; `write_backup_with_coverage()` reports record coverage separately from delivery. `backup_wanted()` stays set after a partial export or a change of key on this device and `recovery_words_changed()` until `recovery_change_seen()`; a backup sealed to an earlier key is `BackupFromEarlierKey`; `recover_with_kept_key(mailbox, household, ...)` only after the person chooses it (no person: asked after). Waking: `set_wake(address)`, `wake_held()` |
| Recovering | `recover(mailbox_address, words, device_name, person)`, or `recover_with_kept_key(...)` with the key that followed the person | Looks up the household, is admitted as an adult's device, reads the household's membership changes (resumably; `/v1/membership`, or collecting from an older mailbox) and takes its member list and keys only from the protocol crate's `recover_from_changes`: the change the words anchor and every checked change since. Nothing the mailbox answers is used otherwise (not a `Started` item, not its list, not the keys it hands back), and nothing is sealed until the check succeeds. A failure is a `RecoveryRefused` event and `Stop::RecoveryRefused`; `sync` tries the check again, or `abandon_recovery()` gives it up. Finishing is ordered (keys, list, clear the flag, forget the words) so a stop anywhere is finished on the next launch. |
| Giving up a refused recovery | `abandon_recovery()` → `Abandoned { household, still_listed }` | Forgets what was collected, the device's keys and identity and the words, and takes a new device id; then `recover` with other words or `join` by invite. The mailbox still lists the admitted device (`still_listed`): the family removes it like any device they don't recognise. Until then, starting, joining or recovering again is `RecoveryInProgress`. |

`sync()` returns a `SyncReport`: the entries sent and received, `events` (joins, removals, and faults such as a
membership change or bundle that doesn't check out, a gap, a hole still missing after a second look, one of this
device's entries displaced by another with its number, an entry held for newer rules), and `stopped` with a
reason to try later. Errors are `SyncError`, one variant per refusal.

How it keeps its promises:

- **Keys live only in the `KeyStore`:** the device's identity, the household keys, and recovery words while shown
  or in use. `MemoryKeyStore` for tests; `FileKeyStore` for the thin build's simulators only, built only with the
  `simulator-file-keys` feature (off by default; files are not secure storage), owner-only folder and files. Nothing secret is in the database, a `Debug` or an error.
- **New household keys come only from signed changes:** a welcome package, this device's sealed key inside a
  checked removal, or (recovering) what `recover_from_changes` returns. `collect_keys` isn't used:
  the mailbox knows every device's public key and could seal it a key of its own.
- **Sending** keeps a bundle's exact bytes (in the local `setting` table) until the mailbox confirms them and
  resends those bytes; each refusal is handled by name: a stale key (collect the removal, seal again), numbers
  that don't carry on (mark what's stored as sent, send the rest from the log), a different bundle (stop, report;
  collecting settles it), a stale request (learn the mailbox's time, kept), too many tries (wait until then), no
  answer (later). The mailbox's stamp is told to the record.
- **Collecting** takes items strictly in the mailbox's order, each whole, then keeps its place; taking one twice
  changes nothing, so stopping anywhere loses nothing. Joins, removals and recovery changes are checked with the
  protocol crate against the list as it stood; bundles against the list at their number, then each device's
  bundles must carry on from the last one taken from it (a replay or reordering is a fault; a jump means look
  again). A bundle sealed with a key older than the one in force at its number is refused. A second look
  through everything keeps its place too, and isn't repeated for the same reasons.
- **After a removal** this device drops any pending bundle sealed with the older key and seals those entries
  again, so no old-key bytes leave it once it knows. A wait asked for by "too many tries" lasts at most an hour.
- **Tests** are in `crates/sim`: the thirteen-step household rehearsal, clean and on a rough line, and more.

## The calendar

`calendar.rs`, `rights.rs`, `repeats.rs`, `agenda.rs`, `sending.rs`, `birthdays.rs` and `occurrences.rs` (formats sections 3, 7 and
12; sync.md section 7). Each phone reads its own calendars; what it read becomes ordinary entries of kind
`calendar`, by no person, with `calendar:<id>` as the actor. Every screen shows the family calendar from the
record, through the agenda. Every call below is on `Device` (and `Store`); errors are typed `CoreError`s.

**What the app calls**

| When | Call | What it does |
|---|---|---|
| Showing a day, week or month | `agenda(from, to, &AgendaOptions)` → `Agenda` | Everything overlapping `from..to` (exact moments; at most 400 days, else `BadAgendaRange`), every calendar and Homefellow's own events, each occurrence of a repeating event apart, ordered for display (by day in the household's zone, all-day first, then start, end, title). An `AgendaItem` has the `event`, `occurrence` (the original start, for one occurrence of a repeat), `starts_at`/`ends_at` (moments), `starts`/`ends` (wall time in the household's zone, or days if `all_day`), `title`, `place`, `calendar` (`id`, `name`, `colour`, `whose`, `busy_only`), `for_whom` (entity and name: the people said on the event; with nobody said, the person its calendar belongs to, or for a busy-only calendar that's nobody's own the person whose device sends it, with `for_whom_from_calendar` true), `note`, `kind`, `status`, `made_by`, `repeats`, `moved`, `repeat_problem` (a pattern not understood: shown once, at its first occurrence) and `zone_not_known`. Events of a calendar not shown as everything come with no title, place or notes (busy only, and off on an event's own sheet); calendars shown as off, gone calendars, cancelled and gone events are left out (the options bring the last two back). Whenever it stops short (more than 20,000 items, or the bound on working out repeats) `cut_short` is true, with `cut_short_because` and the events `not_worked_out`. It carries the household's `week_starts`; `week_around(day)` gives that week's range. |
| After reading one of its calendars | `take_calendar_reading(&reading, &opts)` → `ReadingTaken` | Below. |
| Adding an event | `add_event(who, &NewEvent, &opts)` → `EventAdded` | Kind `add`, always with a zone (the one given, else the household's). Written to the household's `new_events_calendar` if this device has its own copy of it (it sends it and has read it, or was told which of its calendars it is), with the intent recorded in `calendar_write` in the same transaction; otherwise Homefellow's own. `write` (`EventToWrite`) is what the app writes: this device's key for the calendar, the link `homefellow://event/<id>`, title, time (zone and repeat), place. |
| Adding an event with who it's for | `add_event_with(who, &NewEvent, &EventFamily { for_whom, kind, note }, &opts)` → `EventAdded` | As `add_event`, with who it's for (each there and not gone, at most 50), its kind and the family's note in the event's own entry: one undo takes back all of it. |
| Changing Homefellow's own event | `change_own_event(by, &event, &OwnEventChange { title, time, place, repeats }, &opts)`, `remove_own_event(by, &event, &opts)` → `Done` | Title, the whole time group, place, or the repeat alone (checked: `BadEventTime`, `BadRepeat`); removing marks it gone. Refused with `NotYoursToSet` for an event on a calendar: the app opens the phone's own editor. `Done.entry` undoes it. |
| The family's lines on any event | `set_event_for(by, &event, &[entity], &opts)`, `set_event_kind(by, &event, Option<&str>, &opts)`, `set_event_note(by, &event, Option<&str>, &opts)` → `Done` | Who it's for (exactly these: missing ones added, the rest removed, in one entry), its kind, its note; any event, on a calendar or not. |
| After writing it | `event_written(&event, source_id)` | Settles the intent; on the sending device also makes its `event_source` row. Saying so twice is harmless. |
| On launch | `calendar_writes()` | Intents still to write. Look for an event already carrying the link, around its date, before writing. |
| Listing calendars | `calendars()` → `CalendarInfo`s | Name, colour, whose, account, `sent_by`, `sent_here`, `sender_removed` (offer to take over), `shown_as`, the range last read and when, and `key`: this device's own calendar for it. |
| Matching a calendar this phone has but doesn't send | `likely_calendar_matches(&[LocalCalendar])` then `link_local_calendar(&calendar, key)` | Offers, for each household calendar this device doesn't send and isn't linked, its own calendar with the same name and account when exactly one fits; the app asks, then links (kept on this device; `unlink_local_calendar` forgets). Refused: `CalendarSentHere`, `UnknownCalendar`, `LocalCalendarTaken`, `BadLocalCalendar`. A first reading of a calendar that looks like one another device sends (same name and account) is refused with `LooksLikeCalendar` unless `confirmed_new`: the app asks "the same calendar" (link) or "a different one" (read again with `confirmed_new`). Linking a key this device already reads into such a look-alike repairs the doubling: its events are matched to the other's by link, calendar id, then exact title and start, merged with who they're for, kind, note and the to-dos timed from them, and the look-alike is marked gone. |
| Taking over sending | `take_over_calendar(who, &calendar, key, &opts)` | Sets `sent_by` to this device (the only value it may set), reporting its shown-as (its own setting, else the calendar's reported one: never quietly "everything"), and in the same transaction says again each event's calendar and lines as the earlier sender left them, so every device keeps the latest version until this device reads. Then read the calendar. |
| Shown as | `set_shown_as(who, key, ShownAs)`, `shown_as(key)` | The sending device's own setting, by its own calendar's key, settable before the first reading. Reported in the shared `shown_as`, and again by each reading if another device changed it. Busy only sends times and nothing else from then on (titles already sent stay); off sends nothing and marks nothing gone. The setting follows the calendar when the phone's key for it changes (the stricter of old and new). |
| What's due, pages, lookups, notifications | `due_on(today)`, `today_for(person, today)`, `today_for_household(today)`, `entity_page(id, today)`, `notification_plan(settings, now)`, `lookup(name, args, today)` | The home and to-dos' functions against `Store::calendar_events()`, the real `due::Occurrences`: repeats worked out, moved and skipped occurrences followed, so a to-do timed from a repeating event comes round each time. |
| Nothing: `sync()` does it | the calendar's upkeep | After each collecting round: the birthday rule (below), and a device holding everything that lost the sending of a calendar withdraws the events it made as its sender that no device took on. |

**Taking a reading.** A `CalendarReading` (the FFI's `reading` JSON): the calendar as the device knows it (`key`,
a stable key kept on this device only; `id` if the app knows the household's calendar; `name`, `colour`,
`account`), the range as days (`from`, `to`, inclusive) and moments (`from_at`, `to_at`, UTC, the end exclusive),
`permission`, `finished`, `part` (`pass`, `last`) for a long range read in parts, and the events: `source_id`,
`link`, `title`, `starts`/`ends` (wall), `starts_at`/`ends_at` (moments), `all_day`, `time_zone`, `repeats`,
`place`, `notes` (the calendar event's own notes: text, `""` or null for none, left out to keep what was read;
stored as `calendar_notes`, cut at `MAX_NOTES` = 4,000 characters with `calendar_notes_cut`, blank after cutting is none; never for busy only; the app sends at most 4,001 and splits a reading into parts by size),
`cancelled`, `changed_at`, `occurrences` (each by its `original_start`: `skipped`, or its own
`starts`/`ends`/`title`/`place`/`notes`) and `occurrence_starts`: for a repeating event, the exact moment (UTC) every
occurrence the calendar returned in the range would originally have started (EventKit's `occurrenceDate`). The
calendar may carry `confirmed_new`. All in one transaction.

- **Checked whole first,** refused with `BadReading(ReadingProblem)`: at most 5,000 events, 200 changed
  occurrences each (20,000 in all) and 100,000 occurrence starts; text within 4 KB (identifiers 1 KB); days,
  times and moments that read back exactly as given and in the form `all_day` says; nothing ending before it
  starts; a range of at most ten years; no event listed twice; occurrences only on a repeating event.
- **A reading that didn't finish, had no permission, or is of a calendar shown as off changes nothing.**
- **Which calendar:** the one named by `id`, else the one this `key` was read into or linked to, else a new row
  (`sent_by` this device, `shown_as` its setting). Another device's calendar is `CalendarSentByAnother`.
- **Which event**, in order: the link (the one named, even if not received yet; a link two events carry belongs
  to the one already mapped, else the lowest calendar id); an `event_source` row on any calendar this device
  sends; an event left over from a device that sent this calendar before, by its `event_source` record, then by
  exact title and start; else new. Every event read gets an `event_source` row. Events are matched in the order
  of their calendar ids. An event whose calendar changes has its calendar saved first, so its other lines count.
- **Only what changed is written,** in entries of about 64 KB so each fits a bundle; the header (`read_from`,
  `read_to`, `shown_as`, `read_at`) at the end of a pass, `read_at` only with something else or once a day old.
- **Parts:** every part gives the pass's whole range; what the pass saw is kept until its last part.
- **Gone** is judged once, at the end of a finished pass, only for what lies inside its range: an event read
  before and not seen, by its exact moments, or, if it repeats, by whether any occurrence lies wholly inside the
  range (a pattern not worked out falls back to its first occurrence); a leftover event of an earlier sender the
  pass didn't match, the same way. An occurrence the pattern makes wholly inside the range, by its exact
  moment, that isn't in `occurrence_starts` is recorded as skipped: never over a moved row, never in an hour the
  clocks skip or repeat, taken back when returned again. A series whose list is empty, holds a start the pattern
  doesn't make, or is past the bound has nothing judged, and `ReadingTaken.skips_not_judged` says which and why.
  A changed occurrence no longer reported is taken back if its original and new starts are inside the range
  with a day to spare.

**Repeats** (`repeats.rs`) are worked out here, by RFC 5545 as python-dateutil reads it, for `FREQ` daily to
yearly, `INTERVAL`, `COUNT`, `UNTIL`, `BYDAY` (with positions), `BYMONTHDAY`, `BYMONTH`, `BYYEARDAY`, `BYSETPOS`
and `WKST`; anything else is `PatternNotUnderstood`. Times on the wall become moments through jiff's bundled zone
database: 5:00 pm stays 5:00 pm across a change of clocks; a time in the skipped hour moves on by the gap, one in
the repeated hour takes the first. The first occurrence always counts. Without a count or set positions only the
days inside the range are looked at. Work is bounded: 200,000 days per event,
two million across an agenda or a reading's judging (`TooMuchWork`), and the caller's limit (`TooMany`).

**Who may set what** (`rights.rs`): a calendar's `sent_by` counts only when a device sets it to itself, and its `shown_as` only from its sender; an `event_change` row on an event on a calendar only from `calendar` entries by that calendar's sender (restated at a take-over); a `device` row only from its own device's `join` (a `remove` for another's `removed_at`), an ordinary entry only for its own `name` and `person`; a store opened under newer rules works those lines out again from its record; an event's
`calendar` and calendar lines (`title`, `time`, `place`, `status`) count from `calendar` entries by the device
that sends its calendar, else from the latest `add` that made it; an event on no calendar is the family's; an
`event_source` row counts only from its calendar's sender. A local save that breaks these is `NotYoursToSet`; an
entry from elsewhere is kept and never wins. Changing a `sent_by` works every dependent line out again.

**Birthdays** (`birthdays.rs`, the rule `person.birthday_event`): each person who is there with a birthday has a
yearly all-day event of Homefellow's own, id made from the rule and the person, kind `birthday`, for them,
written with the rule as actor. A birthday without a year starts in 2000; February 29 falls on February 28 in
other years. A line is rewritten only when what the rule wants differs from what it last wrote, so the
family's edits stand; the event goes with the person or the birthday, and one the family removed stays removed.
`sync` works it after each collecting round; a device that doesn't hold everything (offline) only follows events
the rule made as far as it knows and makes none, so it can't write over an edit it hasn't seen.

**Local tables:** `calendar_read` has `link`, `starts_at` and `ends_at` beyond schema.md. Settings:
`calendar.key.<key>` and `calendar.id.<id>` (which of this device's calendars is which), `calendar.shown.<key>`,
`calendar.pass.<id>`. Indexes on `event` (`starts`, `repeats`), `event_for`, `event_change` and `event_source` by
event, and on `event_source`'s calendar part in `change`.

**Measured** (this machine, optimised unless said): an agenda for a month of 4,182 items among 23,000 events
takes 43 ms (120 ms in a debug build), and one with 3,000 yearly events all shown. Reading 3,000 events over four
years: 2.5 s the first time (almost all in the door's rule for calendar lines), 0.5 s unchanged. 6,000 events in
four parts: 5.4 s the first time, 1.1 s unchanged; the other device takes 11 s to apply them.

## Rules worth knowing

- **Each device's entries are taken in number order.** An entry after a gap waits (it's stored, not applied).
  When the gap fills, each in turn is ignored if its clock isn't later than the last one kept from that device
  (`clocks_not_rising`), else kept and applied. An ignored entry stays in `log`; none of its changes can win.
- **One entry for each number.** If two entries claim one device's number, the one from the lower-numbered
  bundle counts (one not yet in a bundle comes last) and the other is ignored, whatever order they came in. If
  the one that counts changes, that device's entries from that number are taken in order again. A displaced
  entry of this device's own leaves `unsent`: its change is lost, and the app may make it again.
- **Receiving moves the clock** with `Hlc::receive` and the bundle's stamp, for held and ignored entries too.
- **Which change wins** is the protocol's `winner`. The `winner` table holds each line's winning entry, so a new
  change is compared with one row; a take-back or a new stamp works its lines out again from all their changes.
- **A row is there** while at least one standing change set its `gone` to false (every add writes one, and so
  does bringing a row back). In a table with no `gone` (`household`, `device`), while its anchor line has a
  standing change. A detail row is there when its entity is and one of its own lines is set.
- **Held entries** (needing newer rules) are kept as they came in a local `held` table until `upgrade(version)`
  reads them into `log` and `change` and applies them. One whose JSON doesn't agree with the id, device,
  number and clock it came with stays held.
- **Stamps:** if an entry is told more than one stamp or bundle number, the earliest of each is kept, so every
  device settles on the same. One entry should never get two; F may treat that as a fault.
- **Repeating to-dos** are pure functions in `rounds` (`next_due`, `last_done`, `moved_on_from`,
  `appointment_counts`, `due_before`, `done_for_round`, `ignored_links`), with `Store::timing_links` for the loop
  rule. The door refuses a timing that would time a to-do from itself.

## The home, to-dos and Ask's lookups

Typed functions for the screens and Ask, over the one door. No model, no network. Every function that changes
something takes the person (`by`) and `&SaveOptions` (a token makes it safe to deliver twice), saves only what
changed, and returns `Done { id, entry, repeated }`: the row added or changed, and the entry to undo (`None` when
nothing changed); a token used before returns the first save's entry with `repeated`. Refusals are
`CoreError::Refused(Refusal)` (blank, too long, not there, not a person or provider, fields for another type, timed
from itself, a chain over eight, an event that's ended, an occurrence of an event that doesn't repeat, not
repeating, bad zone, too many, unknown question, an answer that doesn't fit, "none" for a list with entities in
it, not one the question is about) or the door's own (`UnknownWord`, `WrongType`, `DetailsWrongKind`, `TimingLoop`, …).
In JSON, a `Field` member that's missing keeps the value, `null` empties it, and a value sets it.

**The home** (`home.rs`)

| Call | What it does |
|---|---|
| `edits::from_json::<T>(text)` | Reads any typed change or input (`HouseholdChange`, `NewEntity`, `EntityChange`, `NewTodo`, `Timing`, `TodoChange`, `GuidedAnswer`, `NotifySettings`, `OwnEventChange`, `EventFamily`, `NewContact`, `ContactChange`, `CardYearChange`, `ContactsFilter`, `CsvImport`, `CsvExport`,
`NewPhotoCollection`, `PhotoCollectionChange`, `PhotoCollectionsFilter`, `NewPhotoPick`) from JSON. Every one denies fields it doesn't have: a misspelt field is `Refused(UnknownField)`, anything else that doesn't read `Refused(Unreadable)`. Ask's lookups stay loose on purpose. |
| `household()`, `set_household(by, &HouseholdChange)` | The one row: name, zone (a name the bundled zone database knows, else `Refused(BadTimeZone)`; so do `start_household_with`, `add_event` and `change_own_event` for a zone they're given), address, `people_list`/`animals_list`/`vehicles_list` (unknown, none, complete), `new_events_calendar`, `week_starts` (sunday or monday; a column this package adds to the household's description). |
| `Device::start_household_with(mailbox, name, device_name, person, zone, week_starts)` | `start_household`, then the zone and first day of the week from the phone, so notifications can be planned from the start. |
| `add_entity(by, &NewEntity)` | A person, animal, vehicle, appliance or provider: `name` (required), `picture`, and `fields`, a `KindFields` tagged by `type` with every column of its table in schema.md. One entry. `add_entity_with(by, &new, &AddedWith)` adds its typed `details`, the jobs a provider does (`looks_after`) and `todos` about it in that same entry, so one Undo takes back the lot. |
| `change_entity(by, id, &EntityChange)` | Name, picture, its own type's columns. |
| `mark_gone(by, id, on, why)`, `bring_back(by, id)` | The `left` group. A gone entity leaves the lists; its page still opens. |
| `merge_people(by, from, into)` | Two people who are the same person: everything that points at `from` moves to `into` and `from` is marked gone ("the same person"), in one entry Undo takes back (schema.md, "Merging two people"). By `into` when this device's person was `from`. `Refused(NotA)` / `NotThere` unless both are people; `MergeWithItself` for one person twice. |
| `set_detail(by, entity, "filter_size", &value)`, `set_free_detail(by, entity, "Shoe size", "3")`, `remove_detail(by, entity, key)` | One `details` line each. Typed entries are checked against `schema::DETAILS` for the entity's kind. |
| `add_other_name(by, entity, "Mom")`, `remove_other_name(by, row)`, `other_names(entity)` | One row per plain name. |
| `add_uses(by, provider, &[Some(entity) or None], "vet")` | A provider already here taking on several at once, in one entry; jobs already there are left. |
| `add_use(by, Some(entity) or None, provider, "vet")`, `remove_use(by, row)` | Who looks after what: one row per job; `None` is the household. The same job said by two people offline is two rows, shown once. |
| `add_note(by, entity, on, text)`, `change_note`, `remove_note`, `notes(entity)` | Dated notes, latest first. |
| `entity_page(id, today, &events)` | Its columns with labels, typed details (filled, and the ones its kind could have), free-form ones, other names, its providers and what for, what a provider looks after, notes, open to-dos about it with their dates, its events in the next 60 days. |
| `home_lists()` | Home's sections by type, by name, with each list's unknown/none/complete. |
| `labels::choices(table, column)`, `labels::detail_choices(entry)`, `home::details_for(type, kind)`, `labels::label(id)` | A list's words with their labels; the typed details a form offers for a kind. |

**Finding by name** (`search.rs`): `find(query, limit)` → `Found { id, name, matched, entity_type, kind, gone,
score }`, best first and gone ones last. By name or other name in plain form, accents and punctuation dropped,
"the", "and" and a possessive's "'s" ignored, a missing or extra word and one slip of the keys tolerated. "The
dog", "the vet" (a provider that does it, or is used for it), "the car", "the pediatrician", "Biscuit's vet".
At most 50 results, 256 bytes and 12 words of query, 20,000 entities.

**To-dos** (`todos.rs`)

| Call | What it does |
|---|---|
| `add_todo(by, &NewTodo)` | Title (required), `who` (a person; empty is anyone), note, `about`, `timing`, `shows_before`, and for a repeating one `last_done` ("When was it last done?"), recorded as a tick that day. One entry. |
| `change_todo(by, id, &TodoChange)`, `set_todo_about(by, id, &[entities])` | Title, who, note, shows-before; what it's about as a whole set. |
| `set_timing(by, id, &Timing)` | `None`, `On { due }`, `BeforeEvent { event, occurrence, days_before }`, `BeforeTodo { todo, days_before }`, `Repeats { every, first_due }`, written as the one `timing` group. Staying repeating keeps the appointment. An event must be happening (an occurrence only of one that repeats); a chain of to-dos timed from each other is at most eight links. |
| `tick(by, todo, on, done_by)`, `skip(by, todo, on)`, `take_back_tick(by, tick)` | A tick is its own row, by `done_by` (a person; the caller if `None`); the same person and day again saves nothing. Skipping is for a to-do that repeats or comes round, or one timed from it. |
| `not_needed(by, id)`, `reopen(by, id)`, `remove_todo(by, id)` | Ends it; takes that back; marks one added by mistake gone. |
| `tie_appointment(by, id, Some(event) or None)` | The event booked for this round of a repeating to-do. |

**What is due** (`due.rs`): `due_on(today, &events)` gives every to-do's `DueTodo` by formats section 13: `due`;
`target` and `week_of` (only last-time-plus-gap is a target, "the week of" the first day of its week, Sunday or
Monday as the household says; a first due date is a day); `shows_from`, `showing`, `overdue`; `done` (a to-do
that doesn't repeat is done by a tick made since its timing was last set: the tick's entry's clock against the
timing's), or done for this round; `last_done`; and `stopped` (`event_cancelled`, `event_gone`,
`occurrence_skipped`, `todo_ended`) when what it's timed from has ended: it leaves Today and stays listed.
A to-do timed from a repeating event with no occurrence named comes round: due before the next occurrence after
the one its last tick was for (the first on or after the tick's day), or, never ticked, the first on or after the
day its timing was set. A chain is followed to its top, with no depth cut, so every device dates it the same.
`today_for(person, today, &events)` is Today's list: showing or overdue, theirs or nobody's, dated before
undated, then by date and title; `today_for_household(today, &events)` the same for everyone. A link the loop
rule ignores (`rounds::ignored_links`) leaves the to-do undated.

**"Today" and the morning hour come from the caller.** While the core bundles `jiff`'s time-zone database for
validating zones and expanding recurring events, `due_on` and `notification_plan` take today's date in the
household's zone and the local wall time as explicit parameters rather than reading the system clock, keeping them
deterministic and easy to test.

**The calendar, through one interface.** Everything above that needs an event takes `&dyn Occurrences`:
`day_of(event, occurrence)`, `between(from, to)`, `state(event)` (happening, cancelled, gone), `repeats(event)`
and `next_on_or_after(event, day)`. The calendar's package provides the real one; until then
`StoredEvents(&store)` reads the tables, exact for single events and named occurrences (`event_change`), and
knows only a repeating event's first date. An event's day is its wall date in its own zone.

**What to notify** (`notify.rs`): `notification_plan(&NotifySettings { person, adult, hour, minute }, now,
&events)` → `NotifyPlan { schedule, cancel }`. For the next 60 days, each dated to-do of this person's (or
nobody's, for an adult) notifies the morning it starts showing and the day it's due, at the device's morning
hour, as a time on the wall in the household's zone (`at`, `time_zone`), for the phone's calendar trigger. Ids
are stable per to-do, reason and day; `cancel` lists ids scheduled before that aren't wanted now (done on another
device, moved). At most 64, the earliest. `prepare_notifications` reserves an installation on this device.
`confirm_notifications` checks its generation, owner and effective schedule again and records
the accepted requests in the local `notification` table. `notify::plan` is the same as a pure function.

**Ask's lookups** (`lookups.rs`): `lookups::LOOKUPS` describes each (name, one line, its text arguments) for the
agent layer to register; `lookup(name, &args_json, today, &events)` → `Answer { matched, result, truncated }`,
written by `to_text()` within 1,600 bytes. The seven lookups are `entity_page` (includes close matches, folding in
entity search), `whats_on` (events and due to-dos for "today", "tomorrow", a weekday, "this weekend", "this week",
"next week", or a date, optionally for one person), `todos` (open, `due_soon`, or about someone), `last_done`
("grooming Biscuit" finds "Take Biscuit to the groomer", the upkeep before a to-do timed from it; two equally close
are both returned as `candidates`, never one picked by id; else the latest matching note), `search` (calendar,
to-dos, and notes by whole words), `history` (every value of one field, who and when), and `address_book` (the
address book's households by words in their name or address, a tag, a year's card list with sent and received, or
those missing an address; refused on a family screen like every lookup). Arguments are loose: a
bare string or common key aliases. An unknown lookup or missing argument is answered with a note the model can act
on. Accounts and VINs are masked (wholly, when eight characters or fewer). An entity's free-form details are cut
before the answer is fitted, so a page stays fast. Only shared tables are read.

**Files** (`device/files.rs`, on the `Device`): `add_file(by, bytes, "photo")` keeps the file in `files_dir()`
(beside the database: `household.files/`), saves its `file` row (its id from its contents) and, in the same
transaction, a note to send it; `set_photo(by, entity, bytes)` does that and sets the picture in one entry.
`send_files()` (after `sync()`) seals each with the household's current key and stores it at the address key 1
makes; `fetch_files()` or `fetch_file(id)` gets the ones this device doesn't hold (or holds damaged), checks the
contents against the id, and keeps them; `file_path(id)`. One file missing, damaged or too large doesn't stop the
others: each is in the report's `failed` with its `FileProblem`, and is tried again next time (a fetch that
failed goes after the others). At most 10 MB a file and 20 a call. Every step can be stopped and
repeated: files are written whole (a part file, synced, renamed), the mailbox keeps the first copy of an address,
a held file isn't fetched again. Refusals are `SyncError::File(FileProblem)`: empty, too large, bad kind, damaged
(not the file named), not held, the folder, a key not held. A device that joins later or recovers holds every household key so
far, so it opens files sealed under earlier keys at the same address.

**Guided questions** (`questions.rs`, editable wording in `questions.txt`): `guided_questions(limit)`
gives the questions to put now (open, not settled): pets and vehicles (none, or their names), then providers:
vet and groomer once there's an animal; the kids' dentist, pediatrician and school once there's a child;
internet, landscaping, electricity, cleaning; the car's insurer and mechanic once there's a vehicle. A question
about some of the home names them, sorted ("Who's Eli and Nora's dentist?", "Who insures the Honda?", "Who's
Pepper and Bubbles' groomer?"). A provider
question is settled only by a provider doing that job for the very ones it asks about (a dentist for a child, an
insurer for a vehicle). Every question has a "no": `GuidedAnswer::None` ("we don't have a vet") or `Skip`
("don't ask again") is kept once for the household in `guided_answer`, a table this package adds (its id made
from the question's id, so two people answering offline make one row; `question`, `answer`: none or skipped,
`by`, `at`, `gone`). "No pets" is refused (`ListNotEmpty`) while an animal is in the home.
`answer_question(by, id, &GuidedAnswer)` saves everything an answer sets in one entry: a list's `none`, or each
name added and the list `complete`; a provider found by name (or added with its job) and a `uses` row for each
child, vehicle or the household; for pets, the pet when there's one, otherwise those in `for_whom` (the question
lists `choices`, and stays until it's said which).
`answer_reviewed_question` also checks the open card's revision and selected subjects in the save
transaction. The card identifies its job and the meaning of the alternate button. Completing a
nonempty list uses `CompleteList`. Dismissal makes no change. A repeated provider answer reads
the link in the original entry even if someone has since reused the name.

Tests: `src/tests/home.rs`, `todos.rs` (the grooming example end to end, month ends, a moved event, a skipped
round, a loop made on two devices, Today's order), `search.rs` (a table of queries and what each finds first),
`notify.rs`, `lookups.rs` (sizes, loose arguments, nothing private), `questions.rs`, `fixes.rs` (each of the
review's findings, the reviewer's search table and grooming pair, and tests for the five breakages its mutation
run found uncaught); in `crates/sim`,
`tests/all/home.rs` (two people colliding, each store equal to its rebuild and the other; both saying "no vet";
starting with a zone) and `files.rs` (each step interrupted, a spoiled file refused, one bad file not stopping
the others on either side, after a key change, a late joiner).

## What the screens read in one call (added for Today and Home)

| Call | What it does |
|---|---|
| `AgendaItem.repeat_rule` (`repeats::describe`) | How an event repeats, as parts a screen words: `frequency`, `interval`, `weekdays` (Monday first), `position` (the 2nd, the last: with `weekdays`), `days_of_month` (-1 the last), `months`, `until` (a day in the event's zone), `count`, and `complicated` when the pattern holds more (days of the year, several positions, a part not read: say "Repeats"). Days the pattern leaves to the first occurrence are filled in from it, as working out does. |
| `event_view(event, occurrence)` → `EventView` | One event as the agenda shows it (`item`), for a repeating one the occurrence named by its original start or its first; `skipped` for a skipped occurrence (at the time it would have had); `own`; `can_change` (its own, or this phone has the calendar); `added_by`/`added_at` from the record (none for a calendar's or a rule's); `calendar_key` and `source_id` (the phone calendar's own id: what this phone read for its `event_source` row, or what it was given when it wrote it). Refused: `NotThere` (event or occurrence), `NotARepeatingEvent`. |
| `todos_for_event(event, occurrence, today, &events)` → `EventTodo`s | The to-dos timed from an event (for one occurrence: those timed from it and those that come round each time) and those it's the appointment of: the due list's `DueTodo` flattened, with `tie` (`before`, `appointment`), `days_before`, `occurrence`; in the due list's order, done and ended ones included. |
| `home_lists()` | Each `EntitySummary` also has `entity_type`, `lives_here`, `breed`, `year`, `make`, `model`, `location`, a provider's `jobs` (the page's `Job`s) and `left`; `HomeLists.gone` lists every gone entity by name with `left`. One query a table (a test counts the statements). |
| `Left.why_label`, `labels::gone_reasons(type)`, `labels::gone_reason_label(type, why)` | The reasons offered for leaving, per type, in `labels.rs`; a known word on a page or in `gone` comes with its label, anything else is shown as typed. |
| `who_set(table, row, column)` → `Option<SetBy>` | The standing change of one line (a column, a group by name or member, a details entry): `by`, `how` (`person`, `calendar`, `rule`, `other`), `actor`, `at`, `on` (the household's day), `entry`. `UnknownTable`, `UnknownColumn`. |
| `Shown.value_kind`, `Shown.choices`, `DetailField.value_kind` | What sort of value a column or detail takes (`text`, `number`, `yes_no`, `day`, `day_year_optional`, `day_optional`, `any_date`, `moment`, `length`, `choice`, `row`), and a choice's words. |
| `DueTodo.about_gone` | Everything the to-do is about is gone (rules.md, "When things change"): not showing or overdue, not on a page's Coming up, not notified; still in the due list; back when the thing is brought back. |
| `Device::join`/`recover` with `Person::Later`, `person()`, `author()`, `set_device_person(person, change, &opts)` → `PersonSet` | Join or recover first, say whose the phone is after. Until then the door refuses every change on the device (`Refused(NoPerson)`: saves, undos, calendar readings, files, rules, and `invite`, `set_recovery`, `remove_device`) except the entry that says it; it reads and keeps in step, and leaves the birthday rule to the others. A child's device can only be a child (an existing one, or a new person saved with role child); an adult's anyone who isn't a child, or a new grown-up (`Refused(NotA)`). A new name a live person goes by (as the name search compares) is that person (`existing`). A different person than the device has is `Refused(PersonAlreadySet)` unless `change`; the same one again saves nothing. `Person::Nobody` keeps the earlier behaviour. |
| `Device::check_forget(asked)`, `forget_household(asked)` | On a removed phone (or one restored without keys, or after giving up a recovery): the files folder, then the keys, then every table emptied and the file compacted; a new device id. Stopped anywhere it can be asked again, and `open` clears a files folder left with no household. `StillBelongs` on one that belongs unless `asked`. |
| `tick`, `skip` before an appointment | A repeating to-do ticked or skipped on a day before its appointment's day is untied from it in the same entry (the timing whole, `appointment` cleared): the round ends and the next counts from the tick; undoing the entry brings both back (formats section 13). |
| `Device::recovery_waiting()`, `has_recovery_code()` | Whether words set here match the collected membership and await acknowledgement, and whether the household has a code. Pending attempts survive dismissal for retry. |

Measured (release, this machine): a year of the agenda for four calendars, 1,500 events (60 weekly) and 200
to-dos, 3,097 items: 23 ms (`a_year_of_the_agenda_for_a_busy_household`, ignored; run with `--release --ignored`).

## Tests

`cargo test -p homefellow-core` (or `scripts/test.sh`). No model, no network; a few seconds. A harness makes
several stores in temporary files and passes entries between them through a stand-in mailbox. The convergence
test runs 24 seeded random histories made through the door; the fuzz test (adopted from this package's review)
runs 30 histories of raw entries against a tidy-order reference, rebuilds and an oracle written from the rules.
`HOMEFELLOW_CONVERGENCE_CASES=1000` runs more of both and `HOMEFELLOW_SEED=<n>` replays the one a failure names.
Test stores live in `/dev/shm` where the machine has it, since every save is fully synced. `Store::rebuild(path)` rebuilds every table from the record into a fresh store,
and `snapshot()` compares two stores.

## Lists, chores, devices' settings and colours

`family_lists.rs`, `chores.rs`, `family_screen.rs`, `limits.rs` and `colours.rs` (schema.md: Lists, Chores,
`screen`; formats.md section 9, "A family screen"). Every saving call takes a `Who`: a person on a phone; on a
shared device no one (`Who::actor("screen")`) or the person a tap names.

| What | Calls |
|---|---|
| Lists | `lists()` (Groceries first, offered before it's made), `list(id)` (to get, ticked, chips from what was ticked before, who added each), `save_list(who, form, opts)` (name, icon and screen privacy in one entry), `add_list`, `change_list`, `remove_list`, `add_list_items(who, list, texts)` (each its own item; the first item makes Groceries), `tick_list_item`, `remove_list_item`, `edit_list_item`, `clear_ticked` |
| Chores | `chores_on(day)` (each child, eldest first, with their chores that day, stars and goal; the family's goal), `chores()`, `chore_children()`, `stars()`, `add_chore`, `change_chore`, `remove_chore`, `tick_chore(who, chore, child, day)`, `take_back_star`, `add_reward` (takes the place of the one saved for), `change_reward`, `remove_reward`, `give_reward(who, reward, day)` (records how many stars it reset) |
| Devices | `role()` (`GrownUp`, `Child`, `Shared`, `Node`: the signed member list's grown-up first, then the home hub, then shared), `device_is_shared(device)`, `node_settings(device)` → `NodeSettings` (`node`, `node_writes`), `set_node_settings(who, device, &NodeSettingsChange)` (a grown-up's; never a grown-up's device made the hub), `device_settings(device)`, `this_device_settings()`, `set_device_settings` (shared and a shared device's name a grown-up's; the family-screen layout and what it shows, also the device's own person's), `set_screen_calendar`, `set_screen_code` (a salted hash), on a shared device `check_screen_code` (five wrong, then a wait), `take_back_star_with_code`, `give_reward_with_code`, `undo_on_screen(entry)` (what it did within ten seconds, by the opposite change); `Device::join_near_shared`, `Device::join_as_shared`; `Device::join_as_node`, `Device::join_near_node` (the household's always-on home hub, refusing and deleting its keys if let in as a grown-up's: `GrownUpsDevice`), `Device::become_node()` (a hub that joined before hubs joined as such) |
| Colours, private | `colours()` (picked, or given in turn by when each was added), `set_colour`, `set_private(who, "todo", "note" or "list", id, yes)` |

- **What each kind of device may change** is refused at its own door (`limits::check`, inside `save`): a child's
  device `ChildsDevice`, a shared one `NotOnAScreen`, the home hub `ChildsDevice` for whatever its `node_write_*`
  settings don't allow (and always for devices' settings, screens' calendars, the household's apps, chores, the
  address book, photo picks, removing anything and undo). Typed functions that check something the door can't (a screen's
  code, a screen's moment to undo) pass it through `save_through`.
- **What a shared device reads** is filtered here: private to-dos leave `todo_facts`, the agenda shows each calendar no
  more than its phone shares and its own settings choose, and `entity_page`, `notes` and `find` refuse.
- **An older store** opened by this build makes the new tables and fills them from its record
  (`sql::fill_new_tables`); `tests/fixtures/before-lists.sqlite` and `before-devices.sqlite` are two, and
  `tests/lists_older.rs` and `tests/devices_older.rs` ran on the builds before to show they took these entries
  without breaking.

## The address book

`contacts.rs` and `contacts_csv.rs` (schema.md: Address book; docs/ffi.md: Address book). Households to send
cards to, never needing a person in Home, with their tags and their cards year by year. Every saving call takes the
person (`by`) and a token; a grown-up's phone only (a child's `ChildsDevice`, a screen's `NotOnAScreen`), refused
at the door too (`limits::check`).

| What | Calls |
|---|---|
| Reading | `contacts_list(&ContactsFilter)` (`query`, `tag`, `year`: on that year's list, `missing_address_only`, `include_card_year`), `contact_get(id)` (tags and every year's card). A child's phone reads; a family screen is refused (`NotOnAScreen`) |
| Changing | `add_contact(by, &NewContact)` (random id, tags in the same entry), `change_contact(by, id, &ContactChange)`, `remove_contact`, `set_contact_tags(by, id, tags)` (only the difference, one row per tag), `set_card_year(by, id, year, &CardYearChange)` (the year four digits, 1900 to 2999, else `OutOfRange`) |
| CSV | `contacts_preview_csv(&CsvImport)` (reads only; refused on a child's phone too), `contacts_import_csv(by, &CsvImport)`, `contacts_export_csv(&CsvExport)` (`generic`, `shutterfly`, `minted`, `avery`) |

- **An import's rows are the same on every phone**: a household it adds has the id `contacts::import_id(label,
  postal)`. Matching again goes by that id when its row is live, then by label and postal code among live
  households, then to the import's own removed row (`previously_removed`, left alone unless `restore_removed`).
- **An import is one transaction of several entries**, each of about `contacts_csv::ENTRY_BUDGET` (64 KB) of
  changes at most, a household never split, so each fits a bundle; only what changes is written, so importing the
  same file again records nothing.
- **The CSV reader and writer are the core's own** (no crate added): RFC 4180, a byte-order mark, CRLF or LF, `;` or
  tab separators, and formula cells written with a `'` in front and read back without it.

## Photo picks

`photos.rs` (schema.md: Photo picks; docs/ffi.md: Photo picks). Collections the family picks photos into together,
the picks, and who likes each. Every saving call takes the person (`by`) and a token, and is refused at the door
too (`limits::check`).

| What | Calls |
|---|---|
| Reading | `photo_collections(&PhotoCollectionsFilter)` (`kind`, `year`), `photo_collection(id)` (its picks, the most liked first, with `voters` and, from the record, `added_by`). A child's phone reads all; a family screen only `frame` collections (another is `NotOnAScreen`) |
| Collections | `add_photo_collection(by, &NewPhotoCollection)`, `change_photo_collection(by, id, &PhotoCollectionChange)`, `remove_photo_collection`: a grown-up's (`ChildsDevice`, `NotOnAScreen`) |
| The home hub's photos | `Device::set_hub_link(link)`, then `hub_photo_albums(hub_url, hub_device_id)` → `Vec<HubPhotoAlbum>`, `hub_photo_feed(hub_url, hub_device_id, album_id)` → `HubPhotoFeed` (empty `album_id`: every album's), `hub_photo_asset(hub_url, hub_device_id, asset_id, HubPhotoSize)` → `HubPhotoAsset` (`device/hub.rs`): each request signed with this device's key and each answer opened with the household's (`homefellow_protocol::hub`); stale once → signed again at the hub's time; a key not held yet → `MissingKey`; anything else → `SyncError::Hub(HubProblem)` |
| Picks | `add_photo_pick(by, collection, &NewPhotoPick)` (a household file already kept, or a `ref_key` such as `immich:<asset>`), `Device::add_photo_pick_file(by, collection, bytes, &NewPhotoPick)` (a proof's bytes: kept, its `file` row and the pick in one entry, sent by `send_files`), `remove_photo_pick` (a grown-up's), `toggle_photo_vote(by, pick, on)` (a grown-up's or a child's, as themselves) |

- **Phones are enough**: a proof is at most `photos::PHOTO_PICK_MAX_BYTES` (1 MiB, `TooLong` on `file`) and a
  collection holds at most `MAX_PICKS_PER_COLLECTION` (60, `TooMany`); the device path checks both, and who may
  pick, before the proof is written to the folder.
- **One pick per photo**: its id is `photos::pick_id(collection, ref_key)`, the reference in its one form
  (`photos::ref_key`), so the same photo picked on two phones is one pick; a like's id is `vote_id(pick, person)`.
- **A file is never taken with a pick**: `remove_photo_pick` marks only the pick gone, and deleting someone keeps
  their picture's file while a live pick shows it (`deleting.rs`).
