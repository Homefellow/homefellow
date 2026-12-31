# Working on a client feature

Start with the [product](product.md), [commit and sync rules](architecture.md#the-core)
and the [operation reference](ffi.md). Use one decision in Rust for all devices.
The clients retain the draft, focus, navigation, wording and layout. A reader can
follow an action from its presentation to its receipt using the map below.
Use the [journey and access checks](journeys.md) to compare the same result
on personal devices and the Family Screen.

## Native and browser adapters

The V1 vocabulary, argument parser, errors and journal live in
[crates/commands](../crates/commands/src/lib.rs). Its [per-session operations](../crates/commands/src/session.rs)
own a device, a journal and its last notification plan. The handlers for calendar,
contacts, family, files, home, photos, screens, today and todos moved from
`crates/ffi/src` to the same file names under `crates/commands/src`.
Device lists and line history use one projection there. A host selects the
operations it can expose, then the core checks who may run them.

The [native adapter](../crates/ffi/src/commands.rs) owns UniFFI routing,
keychain and transport callbacks, native-only operations and legacy harness
forms. The [browser adapter](../apps/web/src/session.rs) owns the WASI device
lifecycle, its path restriction for the selected photo, and the local sandbox.
Each adapter adds its platform status after identity changes. Use the shared
device clock for defaults and the household date supplied by the app for UI work.

For WASI the mailbox exposes a `sqlite` feature independent of the HTTP
server. The in-process example hub and the home node use the request type
and verifier in [protocol/hub_auth.rs](../crates/protocol/src/hub_auth.rs),
formerly in `node/src/http.rs` and `node/src/hub_auth.rs`. The node keeps
its public module names. The browser has no external hub socket.

A typed declaration in [the command catalog](../crates/commands/src/catalog.rs)
selects its existing checked reader for each field. The resulting Rust input
can only execute with those types. The reply encoder uses the domain type.
For example, `entity_page` takes a row ID and a full date and returns an
`EntityPage` under `page`. The two visit writes return `ServiceReceipt` and supply restocking returns `Done`.
The `retry` marker allows a WASI journal ID. `direct` reads get a fresh result.
For `native_retry` the browser sends the single action without an ID.
A group of personal changes can carry its own ID for the whole group.
Native delivery keeps its existing optional ID semantics on all operations.
The outer command can carry future fields. Typed nested input uses the
domain's own deserializer. Refusals always use the shared `Failure` mapping.

After changing a declaration, rebuild the compiled manifest with
`cargo run --locked -p homefellow-commands --example contract -- --write`.
Regenerate client bindings with `python3 -IB scripts/contracts/clients.py --write`.
The generator reads operation policy, native declaration order and positional
arguments from the manifest. The inventory also checks the actual Rust handlers
and each platform’s adapters.
`scripts/check-contracts.sh` checks the tracked output and calls that bypass
typed requests. In files with Compose UI, use a typed request from the
feature adapter. The [source checks](../scripts/contracts/test_clients.py)
reject raw operation selection, request construction and JSON types there.
The Python generator and offline contract checks need no built libraries or network access.
Swift uses a generated `CoreOperation` for every command and a
`CoreRequest<Reply>` for the typed entries. Keep the feature action and
domain models handwritten. A reviewed removal carries the original ID and
revision together even though V1 can still decode an older request without
a revision.

[Handwritten exchanges](../crates/ffi/tests/fixtures/exchanges.json) pin
the nested requests and replies for a display agenda, a tracked visit and
a furnace plan. The browser omits two false agenda flags and sends the
addition draft with the plan. The native examples include the flags and
omit the optional addition. The test for writers checks undeclared fields
recursively. Rust still decides which existing inputs it can read. See
[the fast checks](../CONTRIBUTING.md#check-the-actual-requests-before-installing-an-app)
for the standalone Swift compiler, Android JVM and browser commands.
They run the same clients as the apps, without device keys or a mailbox.

The iOS and macOS projects both include [the shared Apple sources](../apps/apple/Sources/).
The Foundation-only `Values` directory holds the date types, reviewed
visit and draft, and the registration choices supplied by `plan_registration`.
`swift test --package-path apps/apple` exercises those exact files with
Swift 6 on Linux or macOS without creating an app or opening a household.
`Maintenance` uses the app’s existing `HomeStore` and typed commands.
Each presented editor owns its form, reminder choices, access generation
and journal result. Reappearing preserves the draft. Retiring the editor
clears it and prevents another submission. Changing person dismisses the
old sheet. A pending visit stays with its original person and copy.
`Controls` contains shared SwiftUI presentation. Both Apple pickers keep
the original precision of a vehicle expiry until the person chooses a
month. Only a preview for this date, expiry and person may show a due
day. Save sends the expiry and the core sets the linked renewal.
Phone navigation, iPad
panes, Mac windows, keyboard commands and entitlements belong to the apps.
Both Apple palettes, Android's `Palette` and `Ink`, and the web stylesheet
read the [semantic palette](../assets/design/tokens.json). Regenerate with
`python3 scripts/contracts/design.py --write`. The web app already reads
people and fills from that JSON. Android also generates its colour enum.
The platforms resolve appearance at runtime. The contract suite checks
generated bytes, adapter names, alpha and the core's list of colours.
Typography, spacing and controls remain platform-specific.

[Lists labels](../assets/design/lists.en.json) supply whole English phrases
for counts on personal and shared surfaces. A specific zero or singular
form takes precedence over the general form. Regenerate the Swift, Kotlin
and TypeScript functions with `python3 scripts/contracts/terms.py --write`.
Each client decides which counts to show and how they fit beside a title.

The [dependency checks](../scripts/contracts/test_apple.py) cover both
project inputs and reject app routers, previews and platform imports in
the shared layers. Check [wording](app.md#the-words) where it appears
in the app, including translated labels and screen reader output.

On Apple, `PortraitDraft` retains the visible picture, page revision and
person's access generation while the photo tray is open. A letter or face
uses `edit_entity`. The native JPEG encoder hands `set_photo` the same
revision and removes its temporary file after either result. Both trays
offer the returned entry for Undo. Setup and Add can still attach a first
photo to a newly created page. The colour editor retains the distinction
between an automatic ring and a picked colour, including when they match.
`PhotoFraming` keeps the circular crop inside the original image. Shared
`PhotoFramingControls` uses that calculation for zoom, gestures, labelled
movement buttons and Reset crop. Each platform draws its own image.

On Android, setup and Household use one `PhotoFitSheet`. A `PhotoFrame`
uses a fraction of the circle for movement and the same square of source
pixels for the preview and JPEG. The slider, buttons and gestures all
respect the same limits. Cancel discards the crop.

Android Add and Edit share `RegistrationPicker`. The picker keeps an
existing exact day until changed. It uses the earliest year offered by
the core and hides a superseded preview while requesting the new one.

The Apple and Android adapters use one native handle per open copy.
They ask Rust to classify each command. Separate queues for reads, transfers
and other commands let a save reach the writer during a mailbox wait.
[Native sessions](ffi.md) enforce which operations can run at that point.
The installed test drivers [hold a successful send reply](../tools/harness/fixtures.py)
on a dedicated loopback mailbox. Both apps must save before releasing it,
retry with the same entry and deliver the edit to another copy.
A scoped Android `Core` shares the original handle and its queues.
Closing the session rejects new calls from every view, drains synchronous
native work even if the caller cancelled, then releases the handle and queues.
An incomplete open releases everything it allocated.

Android uses `CoreOperation` and generated `HomeRequests`, `FamilyRequests`
and `TodayRequests` to construct a
`CoreRead` or `CoreSave` with its result decoder. `Core.read` decodes a fresh
projection. `HomeModel.save` keeps the token across delivery attempts and
runs refresh, notifications and sync. The live [page decoder](../apps/android/app/src/main/java/org/homefellow/app/home/EntityPageCalls.kt)
refuses a missing section or an unknown editor type. Optional legacy
maintenance data is still readable. A refusal is a `CoreRefusal` with a
stable wire code.

`HomeReads` supplies the same search projection to the toolbar, Household
and the duplicate check. Choice menus keep the ID and label together.
If an option lacks either or a key is repeated, the app cannot safely
offer that menu. Feature code sends the prepared request through
`read`, `perform` or `save`. The offline check also covers calls inside
extensions of `Core`. Kotlin also requires an explicit `RawCoreTransport`
opt-in for any direct call. Only the request transport, the debug command
receiver and the instrumentation harness opt in.

[SetupRequests](../apps/android/app/src/main/java/org/homefellow/app/setup/SetupRequests.kt)
owns Android’s start, join, recovery and exit commands. Setup opens the
household only after a member reply. The person on the device must match
the saved person. Picture, photo and colour changes use `HomeEdits`.
Both the duplicate-name prompt and the Household page merge people
through `HomeModel.mergePeople` and the generated `HomeRequests`.
The saved row must be the selected person before the app offers Undo.
An open Household editor keeps the stored colour from its own page for
the full edit. A later refresh of the displayed ring cannot change the
draft. Automatic and every named swatch expose a separate checked state
and a 48 dp touch target in the Android accessibility tree.

`HomefellowTheme` reads Compose's observable window animation scale. A
change to Remove animations applies while the current activity stays
open. The sheet keeps its input focus, the selection ring and added-row
flash are hidden and a completed row shows its full strike immediately.
The reading time before a completed row leaves a list is independent of
the motion setting. On Android the first setup page enters from the bottom.
The page of household members slides toward the leading edge over the
week. Back, touch, keyboard and accessibility actions leave with the old
page. The calendar, app and invitation steps share one week. Remove
animations takes each page straight to its destination.

See `SetupRequestsTest` and `CoreOnAndroidTest.aDraftRequestsTheFirstAppsOnce`.

Android `SupplyFields` renders each location supplied by the core even if the
part is unknown. Shopping requires the exact item and an active Lists grant.
A change to the grant closes the picker. The core rechecks a pending order.

On Android the picture tray owns the original page, person and photo
crop. Choosing Use photo returns to the tray for review. Cancel discards
the temporary JPEG. Save retries the same typed request until the choice
changes and offers its own Undo. A later page revision or person cannot
adopt the draft. `PortraitChecks` exercises the real fitter, temporary file
ownership, the accessibility actions, JNI, peer delivery and Undo.

Apple and Android bind each system unlock for recovery words to the
current access generation. Returning to the original person
still requires a fresh unlock. Apple’s [MoveOutReview](../apps/ios/Core/MoveOutReview.swift)
and [the Android review](../apps/android/app/src/main/java/org/homefellow/app/settings/MoveOutReview.kt)
keep the checked devices and verify the choices against the current list
after the prompt. An unavailable list, a changed owner or a changed role
requires another review before any action. When the household has no code,
the first registration must finish before removal. Only confirmed words
after the last removal can complete the move. Today makes a first code
only when the core confirms the household has none.

[RecoveryRequests](../apps/android/app/src/main/java/org/homefellow/app/settings/RecoveryRequests.kt)
handles setup, recovery, moving out and automatic backups. A `CoreEffect`
runs a one-time action without a delivery ID. Recovery secrets stay out of
the replay journal. Inspect the backup first. A missing `current_key` is
compatible with older headers, but a malformed flag or change count
cannot confirm a successful load. A normal load uses `HomeModel.save`.
The setup task owns its temporary copy until the attached file is loaded,
even if the setup page closes. A failure there does not repeat admission.

[DeviceAccess](../apps/android/app/src/main/java/org/homefellow/app/DeviceAccess.kt)
opens the personal app only for a recognized member. Older replies can
identify a role with an explicit adult flag. An unreadable member or
unknown state offers a retry and stops personal work. Starting a different
household also forgets the calendar connections, automatic backup folder
and last backup dates. The documents in the previous folder stay there.
See `ReminderAccessTest` and `CoreOnAndroidTest`.

Android’s `CopyOwner` opens on the IO dispatcher. Workers and the foreground
share that one session. Each `SyncWorker` reads fresh access before syncing
and rechecks after the round. A temporary failure in one background step
allows independent work to continue. Cancellation stops the next step,
including after a native call returns. See `BackgroundStepTest` and
`CoreOnAndroidTest.freshWorkersUseTheSameCopyAfterChangingPerson`.
A newer schema or newer rules require an update.
Locked storage, an unrecognized open error or a failed status read can be
retried. A damaged identity or confirmed SQLite corruption permits a reset for that
failed open. On an unlocked device the same holds for an unreadable short
sealed item or a confirmed missing Keystore alias.
A successful retry invalidates the offer. The owner checks again after
confirmation, before stopping sync and reminders. No live session can
authorize a reset.

A durable marker outside the household prevents a fresh open across
interrupted cleanup. Finish reset requires another confirmation. Setup
photos, local frame copies, temporary household photo caches, the local
copy, sealed keys, Keystore alias and household preferences must clear before
setup. Local cleanup refuses to follow links outside the selected tree. Existing external documents and model files stay
in place. `CopyOwnerTest` injects failures at each step. The installed test
uses a separate folder, preferences and Keystore alias.

Apple’s [DeviceReading](../apps/ios/Core/Models/Device.swift) checks the same
membership fields. Only the five known states in `DeviceStatus.State` can
reach `HomeStore`. An unfinished recovery can appear on a read. Admission
needs a member reply. An unreadable status closes the previous screen
and offers a retry on the same open copy. `OpeningFailure` shares the
retry wording and reset options between iPhone, iPad and Mac. Only confirmed
damage and an unfinished reset offer removal on the failure screen. A second
open checks that the failure still applies. The explicit Mac settings action
checks the same presentation before retiring the open copy.

The real Apple store opens its Keychain and both native sessions off the
main thread. A reset detaches all views, drains all three queues, then records
the reset outside the household. Setup drafts and local photo frame copies
go with the local household. The device-only Keychain partition must be
empty before clearing the marker. An interruption requires another
confirmation. Synced recovery material, external backups and models stay.
A confirmed empty device can clear unfinished setup after an error.

In Mac Debug the delete query requests all accounts in this app’s
device-only Keychain service. A separate lookup must find no remaining
item. `-HFResetHousehold YES` waits for the initial read. It leaves an
empty copy in place and replaces only a grown-up’s personal copy with
a matching device and household receipt from `-HFSeedMailbox`. The receipt
lives inside the local household folder. Older or joined homes, unfinished
setup and failed opens require manual review. The Debug event stream
reports `reset_refused` in those cases. On success, wait for `seeded_ready`
after `reset_ready` before using the new Riveras home. If the seed reports
`seed_failed`, the household is incomplete.

The chosen person, saved row and updated device must agree. See
`PersonChoice` on Apple, Android’s `SetupRequests.setPerson` and the browser’s
[session contracts](../apps/web/ui/contracts/session.ts) and `matchesAnswer`.
The browser checks the picker flag and requires an access revision on a
member. Test with `AccessChangeTests`, `CommandBoundaryTests`,
`SetupFlowTests`, `ReminderAccessTest` and `check-inputs.mjs`.

[NearRequests](../apps/android/app/src/main/java/org/homefellow/app/NearRequests.kt)
checks the replies for a side-by-side join, copy and photo refill.
`NearJoin` and `NearAdmitter` coordinate the transfer. Only a member
result opens the household. A photo must be in the requested set and
may appear once across the supplied and missing files. Rust decides
admission, device role and the files still owed.

[DeviceRequests](../apps/android/app/src/main/java/org/homefellow/app/settings/DeviceRequests.kt)
owns Android’s device roster, screen settings, invitations, device removal
and PIN checks. A `DeviceChange` carries only the touched fields. Device
pickers and calendar senders use the same roster. Family Screen reads
the permitted apps from `DeviceApps` and uses the same rest times as the
settings editor. A missing removal marker or malformed flag does not grant
access. Each PIN check is a new attempt.

[SetupResume](../apps/ios/Screens/Setup/SetupResume.swift) shares the setup
and join steps across iPhone, iPad and Mac. If this device still needs a
person, resume at the person picker. A saved week step resumes that week.
An older admission with no saved step continues at calendars.
`SetupDraft` reads the retired birthday question as the picture question
for both the current step and a saved return step. It keeps the original
member order and applied IDs. The views own navigation and focus.

An Apple preview keeps the active setup step and whether setup is underway
in its own `HomeStore`. It never starts from the installed household's
join step or writes its progress there. A device reopening after first
unlock resumes the stored step as usual. See `StoreTests`.

Swift's `Command` and Kotlin's `CoreWire` reserve the operation and delivery
fields. Pass a setup member's stable retry token through the command adapter.
Only the legacy `label` lookup uses `id` as a top-level argument. A normal
save has a nonempty row ID and an explicit entry. Null means the save
changed nothing. An absent entry or a non-boolean success flag fails decoding.
The same [invite examples](../crates/ffi/tests/fixtures/invite-links.json)
run against the shared Apple parser and the Android setup parser. A native
link carries one unambiguous invite. Rust decides if it can be used.

The browser builds [record checks](../apps/web/ui/contracts/records.ts) from
the Rust declarations and [operations](../apps/web/ui/contracts/generated.ts) from
the same catalog. The generator accepts a small set of serde attributes and
fails on an unfamiliar declaration. TypeScript infers both sides of a request
from those checks. [The transport](../apps/web/ui/core.ts) checks arguments
before a write and validates a complete page before an editor uses it.
New reply fields are preserved. Unknown editor types and malformed records
are refused. Keep the stronger review rules on the normal action, including
the pairing of an odometer with its unit.

Open a browser device through [client.ts](../apps/web/ui/client.ts). It
checks action arguments before handing them to the existing WASI interface.
The ABI tests call the transport directly so older forms and refusals
such as a restricted screen or an unclaimed device still reach Rust.
The contract check flags direct use of this interface in the product UI.
Keep the inferred argument and reply types at call sites. This includes
the device cache, preview routes and fixture builders. The raw WASI
transport uses `Record<string, unknown>`. A reader must check a value
before using it, including failure details. The source check rejects
`Fields` and explicit `any` annotations in both TypeScript and TSX, and
casts to `Fields`, `Record`, `any` or `unknown`. See the
[calendar examples](../apps/web/ui/examples.ts) for typed reading and
matching and the [Ask trail](../apps/web/ui/ask/trail.ts) for the distinct
types of saved chat lines and temporary hub replies. A hub reply can name
lookups but cannot include a proposal to apply.

The [Lists and Chores operations](../apps/web/ui/contracts/family.ts)
use Rust list summaries, items, chore edits and reward projections. Adding
a single item takes `text`, a batch takes `texts`. Omission selects
Groceries. The browser rejects an explicit null target to keep an
interrupted selection from writing to the default list. Use
`tests/family.types.ts`, `scripts/check-inputs.mjs` and the Lists, Chores,
Today and Family Screen browser journeys when changing these forms.

### Browser device operations

The [command types](../apps/web/ui/contracts/index.ts) separate reads,
changes and their results. A device view uses a typed read, or submits a
change to the household so refresh, local save, forwarding and feedback
stay together. The [session operations](../apps/web/ui/contracts/session.ts)
check admission, claim, replacement, settings, code entry, backup metadata
and sync. Device roles come from Rust. A local invite link refers to the
current origin, one demo slot and a pending ID. Its scan and acceptance
are checked again by Rust. Until the new device chooses a person, its
household projection stays restricted. The original device ID and
progress survive a reload.

The [generated browser guards](../apps/web/ui/contracts/wire.ts) infer
`WireInput` and `WireReply` from the Rust manifest. The [typed client](../apps/web/ui/client.ts)
checks the structure of each request and reply, including the selected files
on the browser side of WASI. Open is checked at the engine. The outer
success may omit `ok`. A successful hub job read may include its own
`error`. An outer refusal still takes precedence.

The appliance and registration previews use the compiled reply checks
directly. Declare nested reply fields in the Rust boundary and regenerate
the clients. TypeScript infers the complete reply, including optional
members. A new reply type on these paths needs no second record list.

Each [individual action](../apps/web/ui/contracts/operations.ts) can narrow
that structure for a particular control or check a relationship to its
request. The personal page editor requires a revision even when another
screen can display a reduced page. WASI accepts only tagged schedules.
The native bridge also reads older untagged schedules. [Grouped edits](../apps/web/ui/contracts/edits.ts)
use the allowed names from the Rust form parser. The client checks the
entire list and any links to the first receipt before staging files. The
core checks the links again and commits or aborts together. Keep the same
delivery ID across retries. Grouped Undo uses the resulting entries in
reverse order. The [Undo action](../apps/web/ui/undoActions.ts) keeps the
original entries in order and submits a reversed copy together. The first
receipt identifies the reversed entry. Only an already recorded V1 group
can omit that field on replay. Single Undo on a shared device uses
`undo_on_screen`. A personal tablet on the wall uses `undo` under the owner.
The same [screen checks](../crates/commands/src/family_screen.rs) run for
both, before the command or its receipt can be returned. Apple uses
`Core.undo` and `undoOnScreen`. On Android
[Undo](../apps/android/app/src/main/java/org/homefellow/app/family/Undo.kt)
checks the original entry and returns the new one.

[Ask](../apps/web/ui/contracts/ask.ts) checks descriptions, history, review
targets, source cards and job replies. The inference adapter reassembles
structured calls and checks each batch against the core's tools and budget
before dispatch. It checks cancellation between calls. Only the Rust tool
receives the arguments. A confirmation carries chat, message and proposal
IDs with the reviewed edits. Model prose passes through unchanged.

Browser preferences for Household are stored under the device, slot and
person. The key still contains the literal `household.undefined.` prefix
written by V1. This keeps existing bookmarks and Later choices readable
after an upgrade or return to an older client.

### Browser destinations

Each page in [destinations.ts](../apps/web/ui/destinations.ts) owns its
parameters. Use `go` or `push` with its name and arguments, or `openTab`
for a destination that can be opened on its own. The renderer covers every
branch. [Navigation](../apps/web/ui/navigation.ts) validates restored stacks
and keeps the page objects for their drafts, scroll and focus. A bad detail
link is reported before mounting a view. Test both the compiler cases in
`tests/navigation.types.ts` and the dynamic cases in `scripts/check-inputs.mjs`.

Each local editor in [sheets.ts](../apps/web/ui/sheets.ts) declares the
arguments for `show`. A sheet opened from a scene or embedded in another
screen goes through the same check. Use `layer` to select the supported
editors in a form. A to-do editor receives its reviewed task with the due
state. An event editor can receive a visible local source. A new item
doesn't need an existing row. Callbacks and selected files belong only to
the open form and never enter saved navigation.

The preview controls accept only the layouts, households, devices and
screens on offer. An empty selection keeps the current household and
device. Unknown appearance or text-size parameters use the system
appearance or standard text. See [selections.spec.ts](../apps/web/tests/selections.spec.ts).
[Setup links](../apps/web/ui/labOpening.ts) open the requested step. Finishing
setup or exploring the Riveras opens Today without replaying that step as a
device destination. The return link keeps its original gallery comparison.
The shared photo example starts on the Family Screen board. Unknown preview
destinations still show an error. See [preview.spec.ts](../apps/web/tests/preview.spec.ts).

### Sending and collecting changes

`SyncReport` in [Device.swift](../apps/ios/Core/Models/Device.swift) replaces
the separate `RoundReport` in `KeepingInStep.swift`. `Core.sync` is the one
Apple reader for both a manual and a background round. On Android,
[SyncRequests](../apps/android/app/src/main/java/org/homefellow/app/core/SyncRequests.kt)
owns the three replies formerly read in `Household`.
[SyncRounds](../apps/android/app/src/main/java/org/homefellow/app/core/SyncRounds.kt)
serializes rounds. Callers that arrive during a round wait for a fresh one
before checking membership for calendars or reminders. They can share that
round. If the caller running it is cancelled, a waiting caller takes over.
The owner returns one summary with entry counts, membership changes and
fetched photos across continuations. The last stop determines the advisory.
The reminder receiver still has a four-second budget to wait for sync.
On Apple devices, “Catching up…” belongs to the current round. A slow
unanswered round restores the previous connection label unless there's a
new state to show. It never updates the time of the last successful sync.

Rust writes the event and stop fields in [args.rs](../crates/commands/src/args.rs).
The native clients use the same `SyncSignals` sets for membership refreshes,
unanswered requests and file transfers. Update `native_sync` in
`scripts/contracts/clients.py` and regenerate when changing this mapping.
For a maintenance pause, read `retry_after_secs`. Native readers accept
`retry_after_seconds` only if the wire key is absent. A missing reply or
invalid stop cannot clear the pause. The browser worker reports stops
separately for each device in its local household.

The [shared example](../crates/ffi/tests/fixtures/sync.json) combines a
membership change and a pause. Exercise it in the FFI library,
`CommandBoundaryTests`, `SyncRequestsTest` and `check-inputs.mjs`.
`SetupFlowTests` also checks the advisory across a failed retry.

### Browser lab and device state

`labStore.ts` opens slots and prepares the Riveras, including fixed review
examples. `labPanes.tsx` supplies the entry destination to each visible
device. Only the lab chooses the initial visit and prepares review routes.
The phone, tablet, Mac and frame share `deviceReading.ts` and `deviceSave.ts`.
A device subscribes to `store.ts` and treats the active access revision as
the lifetime of that view. `client.ts` checks the command before and after
the WASI call. `delivery.ts` owns a background round. `ui-imports.mjs`
checks import direction in the build, including lazy dependencies. Exercise
the same edit on all four layouts with `tests/catch-up.spec.ts`.

### Browser storage and worker messages

[Browser slots](../apps/web/ui/slots.ts) share one IndexedDB open. A blocked
upgrade is abandoned, even if the other tab closes later. Try again starts
a fresh request. A late handle closes without displacing a newer open.
A version change or forced close releases only its own connection.
`storage.spec.ts` holds a real v1 reader across the failure and retries in
the same tab. `check-sessions.mjs` also forces out-of-order callbacks.

[Storage contracts](../apps/web/ui/contracts/storage.ts) check incoming device
counts, unique filenames, picture directories and binary contents before
mounting a saved household. A damaged snapshot remains in IndexedDB. A reset
is represented by its original version record without an image. Background
sync uses a copy in a worker. Only the current round can replace the
live household. The browser checks the round ID and reopens the returned
image to compare every device ID in order. A mismatched, older or malformed
reply falls back to foreground sync with the original files. Cancelled
rounds cannot replace the live household. See `tests/catch-up.spec.ts`.
An interrupted manual sync returns no report. Delivery failure after a
local save leaves its receipt intact. Reopen the same IndexedDB copy and
retry delivery without resubmitting the edit. See `check-maintenance.mjs`.
[Preferences](../apps/web/ui/contracts/preferences.ts) check onboarding and
join drafts, calendar choices, tablet settings and Household progress.
Pane-local overrides use the same checks as persisted preferences.
[Speech contracts](../apps/web/ui/contracts/voice.ts) check pack ranges,
finite audio and which replies belong to the active worker. Activation
returns only a match result. The [digest worker](../apps/web/ui/contracts/digest.ts)
distinguishes an interrupted check from a checksum mismatch. The
[scanner](../apps/web/ui/reader/types.ts) checks incoming PNG frames and
text replies. Run `npm run test:core` in the browser app after building the
core. It includes `check-inputs.mjs` and `check-workers.mjs`.

### Household readings and Family Screen names

On Android, use `HouseholdHeader.reading` for the household's settings and app
access. `home/HomeReads` supplies the lists, colour choices and history of who
set a field. The snapshot, person pickers and Family Screen read the same
records by ID. Keep a missing name distinct from a missing record. Use the
current reading when offering a person a turn, even if an older record still
names a former member.

To change a setting, start at [SetHousehold](../crates/commands/src/catalog.rs).
The Apple [editor](../apps/ios/Core/Phone/HouseholdSetting.swift), Android
[editor](../apps/android/app/src/main/java/org/homefellow/app/settings/HouseholdEditor.kt)
and [browser actions](../apps/web/ui/householdActions.ts) keep a delivery ID
for the same patch until acknowledged or refused. The receipt must name
`household` and include `entry`, even on a no-op. A failed town change keeps
the search available. Test partial edits and retry with `CommandBoundaryTests`,
`HouseholdChangeTest`, `HouseholdEditorTest` and the browser input checks.

A Family Screen gets its own reduced reading from Rust. Never fill in absent
fields or photos from personal state. Apple's `ScreenReading` and Android's
`HomeParser` keep unknown kinds distinct from grown-ups and children. Names,
kind labels and colours grant no permission.

### A change of person, role or display

Use the device status `access_revision` for outstanding UI work and the
`if_access` precondition on a save. [Commands](../crates/commands/src/family_screen.rs)
compares the household, device, role and person. For the device's person,
shared mode and Family Screen it includes the winning entries and the ones
taken back by Undo. A switch away and back retires old requests even if
both changes arrive in one sync. Undo can restore the old view without
reactivating its queued work. Unrelated widget settings leave that work
alone. This key never grants permission. The core still checks the
action and its target.

When Sam combines their own duplicate page with the one that arrived
from another device, the merge itself changes the device's person. The
old screen and its Undo actions still close. Rust returns the surviving
ID and an optional `merged_access` on the receipt. Only a fresh receipt
that matches the new personal view can create a new Undo there. It must
match before the client attaches the usual `if_access` to that action.
A remote change during delivery cancels the offer. An ordinary merge of
two other people keeps the same screen. See the two-device check in
[family_screen.rs](../crates/ffi/src/tests/family_screen.rs), Apple
`DevicePairTests`, Android `AccessChangeTest` and the browser's
[delayed roster](../apps/web/tests/delayed-roster.spec.ts).

Swift [HomeStore](../apps/ios/Core/HomeStore.swift) clears personal projections
and changes the visible root's identity on an access change. Overlapping
readers await the latest refresh so a launch link can use the household name.
The [browser turn](../apps/web/src/ask.rs) and [example hub job](../apps/web/src/hub_ask.rs)
belong to the access revision at the start of the question. The access key stays
local to the simulation. The browser cannot advance a stale turn or poll a
previous job after a screen transition. Run `npm run test:core` in `apps/web`
to exercise both changes arriving in one round.

In a browser slot, [ChatSessions](../apps/web/ui/ask/sessions.ts) retires the
old view and cancels queued work before the next draw, including in hidden
panes. The chat and list composers can restore unsent text for the same
device, person and role after a temporary display change. The Family Screen
never receives a personal draft. Check the callback and ownership cases in
`scripts/check-sessions.mjs` and the two-device interaction in
`tests/screen-boundary.spec.ts`.

A browser conversation and its hub each have a separate in-memory worker
scope. Equal tools and system messages alone cannot authorize reuse. A new
owner starts with fresh weights or a verified public prefix. No scope goes
into a prompt or saved file. A late load disposes its own worker and a late
restore cannot release the new one. `scripts/check-inference.mjs` exercises
both races. `scripts/check-ask-turn.mjs` switches people during the first
call of a recorded question against the real WASI household.

### Ask card review and undo

[Chat](../crates/core/src/ask/chat.rs) looks up the card on this device by
chat, message and proposal ID. Confirmation or undo and the resulting local
card status share one transaction. A failure to update the chat also cancels
the corresponding household entry and its retry token. Dismissal stays local.
An unknown card alongside a recognized card stays untouched.

[Review fields](../crates/core/src/ask/proposals/review.rs) come from Rust
for each pending card, including those read from an older chat. A view can
send changed values for those fields. Rust computes the choices again
before applying the edit. [One command handler](../crates/commands/src/ask.rs)
serves the native and browser transports. The local metadata stores the
corrected headline and details beside the same household change.

A task, event or address-book correction or removal checks
the [original selection](../crates/core/src/ask/proposals/selection.rs)
and the winning entries for the record and its relationships. A changed
target or a newly ambiguous match needs a fresh review. A card from an
earlier version without the necessary review information can still be
dismissed. Applied cards keep their Undo entry.

[Completion cards](../crates/core/src/ask/proposals/completion.rs) resolve
one active person and keep the date shown at review. An implicit match
must clear the same threshold in either category. When a task and a chore
both match, ask for the kind before drafting.

A provider card records the chosen job and scope. A link to the household
must say `home` or `household`. Neither a missing subject nor the provider's
own name can select that scope. Ask can infer an omitted unlink job only
from a single live relationship. A new namesake or a changed selection
requires a fresh review. A supported role or alias must match in full.
Only an explicit choice of Other can classify an unfamiliar job as Other.

[Chore and reward cards](../crates/core/src/ask/proposals/chart.rs) resolve
the structured tool arguments against one day's chart, including the named
children and each star count at stake. Ask needs a unique match when two
children share a chore or the family and a child have similar goals. The
same selection must still hold on confirmation. Replacing an existing
reward always requires review. The card names the previous goal.

Ask resolves a named list against the visible lists. Tied matches require a choice in Lists.
After a tie another tool call in that turn cannot select a tied candidate by dropping the
name. An omitted write target otherwise defaults to the built-in Groceries list. An
ambiguous default shows “built-in” and requires review, as does an approximate match.
A new namesake invalidates an earlier default card. Confirmation rechecks the
original selection, name and visibility. Pending cards without the original visibility
require fresh review. A completed delivery can still be replayed.

The [list card](../crates/core/src/ask/proposals/lists.rs) accepts edited
items for a new list or additions to an existing list. It checks the reviewed
list ID and name, and checks each selected item's ID, text and tick state.
Other shoppers can add items concurrently. Clearing ticked items needs the
same complete selection. An older clear card without a selection needs a
fresh review.

The Apple clients share the [card draft](../apps/ios/Core/Ask/AskCardDraft.swift)
and [SwiftUI fields](../apps/ios/Screens/Ask/AskCardFields.swift). Their
review session stops a batch if the person, display or chat changes.
[DevicePairTests](../apps/ios/Tests/DevicePairTests.swift) checks the
receiving list on a second device and takes back the change. Run the test
command under `python3 tools/harness/ask_cards.py <command>` to supply
a scripted model. Give the test runner a temporary loopback
`HF_TEST_MAILBOX` and the wrapper's `HF_TEST_ASK_PORT`. When building
remotely, forward the two loopback ports and pass the values as
`TEST_RUNNER_HF_TEST_MAILBOX` and `TEST_RUNNER_HF_TEST_ASK_PORT` to
Xcode. The test uses fictional groceries and needs no model download.

On Android, [AskReview](../apps/android/app/src/main/java/org/homefellow/app/ask/AskReview.kt)
validates the field descriptions, encodes the changes and checks the receipts.
The controller binds a batch to the starting chat and access revision.
`apps/android/scripts/test-device.sh` supplies the same grocery scenario to
the Android emulator. `AskReviewTest` exercises individual controls and
`CoreOnAndroidTest` also exercises the native library and two copies.

In the browser, the offline [contract generator](../scripts/contracts/clients.py)
derives the allowed keys and control kinds from Rust. The
[form](../apps/web/ui/ask/review.ts) encodes just the changes and the
[reply checks](../apps/web/ui/contracts/ask.ts) require the right card, status
and receipt. `check-inputs.mjs` checks malformed edits and `ask-tour.spec.ts`
follows the reviewed groceries through a resize, save and Undo.

### Ask interruptions

[The open question](../crates/core/src/ask/pending.rs) belongs to its
message ID and access revision. Handles on the same device and revision
can stop one another's calls. The access check also runs inside the
transaction that applies an automatic change. Reopening a chat after
reassignment requires its original owner. An old question cannot finish
even if that person is back. Earlier questions without a revision stop on
upgrade. Previously saved cards with known receipts retain their Undo.

Apple and Android chat and voice keep the `AskTurn` returned by the core. A waiting
chat resumes with the last person line. The UI checks the access generation
and outstanding question after each callback, including a delayed Stop.

The browser passes the `turn` from `ask_begin` on tools, answer and stop.
A worker may have already committed an addition before it exits.
[The restart check](../apps/web/scripts/check-ask-turn.mjs) reopens that
image, verifies the stopped line and takes back the entry on two devices.

### Ask model settings

Model files can be reused on this device. Each person has a separate
choice of model and Auto Add policy. The setting describes a preference.
Render the status and details of the card returned by Rust. Even a calendar
addition with `is_additive: true` requires approval, including on a device
with Auto Add already enabled.

A late address test or download sends
the previous choice in `if_model`. An explicit null requires the setting
to be empty. Rust checks the choice and current access before saving.
Both the [Apple](../apps/ios/Screens/Ask/AskModelActions.swift) and
[Android](../apps/android/app/src/main/java/org/homefellow/app/ask/AskModelActions.kt)
settings screens and background jobs check the saved choice and the
current download before retiring old model files. Removing a pending replacement leaves the active choice,
other partial transfers and unrelated files alone. Changing the address
or leaving the form discards a pending test. The test sends no household
changes.

[Android Ask requests](../apps/android/app/src/main/java/org/homefellow/app/ask/AskRequests.kt)
decode chat lines, stop and delete replies, policy changes, model tests,
speed checks and warm-up. An unknown progress value cannot stand in for a
finished answer. The chat controller keeps draft text when deletion fails.

### Ask through a home hub

The [Rust device](../crates/core/src/device/hub.rs) owns the number and
length of history turns. Apple, Android and the browser use generated
bounds. The browser clips history in Rust. Count Unicode scalars for
history and hub questions. The local Ask limit uses UTF-8 bytes. Preserve
turn order and leave the displayed answer intact. A new job must have an ID the device can poll. A poll for
one question cannot put another question’s answer into its history.
Both the native commands and the browser’s example hub use this check.
[HubAskCalls](../apps/android/app/src/main/java/org/homefellow/app/ask/HubAskCalls.kt)
decodes the job and previously saved turns on Android. The controller
receives typed jobs. A number or object can never stand in for the
answer or a tool name.

### Native voice turns

[Apple](../apps/ios/Screens/Ask/LocalVoice.swift) and
[Android](../apps/android/app/src/main/java/org/homefellow/app/ask/VoiceRequests.kt)
use the same local voice calls in personal chat and on Family Screen.
The device owns the microphone prompt, installed files, and audio driver.
Leaving the foreground, ending a session or entering night mode closes
the listener. A late permission result cannot reopen a closed session.
On Android, the system speech fallback needs an installed offline voice.
It keeps sentences in order during startup and discards them on Stop.

For streamed speech, pass the complete current answer and the previous
successfully prepared partial to [`voice_prepare_spoken`](ffi.md#voice-ask).
Rust handles sentence boundaries, including the unfinished part of a
sentence in the earlier update. Send updates in order and drop any
prepared audio from an interrupted turn. The same rule applies with a
local voice pack and with the system speaker.

### To-do edits and completions

One editor submits one `NewTodo` or `TodoChange`. The Rust catalog's
`payload` reader keeps the fields of a new to-do at the top level of
the V1 request. Native `TodoDelivery` and the browser's
[todoActions](../apps/web/ui/todoActions.ts) retain the same request ID
for an uncertain save. The UI supplies the fields that changed, the
reviewed revision, and a completion choice when the day changes. Rust
checks the revision and writes the new timing, relationships, visibility
and replacement ticks in one transaction. Ask uses the same change for
a title and due date. No first delivery of a private to-do includes a
public version.

Use `DevicePairTests`, Android `TodoFormsTest` and `CoreOnAndroidTest`,
and the browser input, core and overlap tests to trace a stale removal,
a delivery retry and Undo. Android's `TodoReads` serves Today, search,
the Family Screen and reminder workers from the same checked projection.

A later change to completion starts from the sheet the person saw.
Swift's `TodoSheet.correctCompletion`, Android's `TodoChange.correctCompletion` and the
browser's `todoActions` send its revision and the new `done_by` choice
in a single `change_todo`. Rust decides which ticks still count and keeps
the completion date when the family changes the name. A stale sheet
requires a fresh reading. Immediate **Undo** uses the saved entry so it
can restore everything changed together, including an appointment link.

### Displaying a calendar range

[`Agenda::for_display`](../crates/core/src/agenda.rs) owns the birthday
comparison formerly in Swift’s `BirthdayTwins`, Kotlin’s `AgendaPlacing`
and the browser’s `todayReading`. The calendar keeps its own event.
Only a visible, active all-day import lasting one day can replace a generated
birthday. Either the event kind or the title must indicate a birthday. One
explicit participant identifies the person unless the title conflicts.
Without a tag, the title must name one of that day's birthday people
unambiguously. An inherited calendar owner supplies no evidence. The rule
compares whole names without regard to case, accepts “Noras birthday” and
preserves diacritics. Timed, cancelled, busy-only and multi-day entries
leave the generated birthday visible.

The `agenda` request defaults to the original full result. The typed
Apple `Core.agenda`, Android `CalendarRequests.agenda` and browser
`displayRange` opt in to the display projection for setup, Today, search
and the Family Screen. The command returns the original occurrence IDs
in order. Nothing changes in the store, to-do links, reminders or Ask.
See `birthdays.rs`, `DevicePairTests`, `CoreOnAndroidTest`, the browser
maintenance checks and `tests/planner.spec.ts`.

A person’s page can show their next birthday even beyond the calendar’s
sixty-day window. Rust reads the saved birthday and returns the date,
optional age and matching rule event ID in `entity_page`. This replaces
the date arithmetic in both versions of `PageComing` and in the web
`ComingUp` view. Clients format the title and age locally and substitute
the birthday for that event ID only. They keep other family members’
events and refresh the page when the household day changes.

Browser Planner, Today and search views use the checked `AgendaItem`
and `DueTodo` from `todayReading.ts`. Use `eventRecord` for the saved
series and the agenda item for an occurrence. The removal sheet checks
the identity of its opening record. A new to-do linked to an event also
checks that the displayed meeting matches the event and any selected
occurrence. The core checks save targets again.

### Calendar edits and appointments

Open an event through `event`. Keep its `edit_revision` with the draft until
the editor closes, including while waiting for a grown-up’s code. The revision
covers the series and its explicit assignments. The calendar grid may shorten
the displayed time or show only people with a column. The native Family Screen
editors read the complete first occurrence on tap. They retain all assignments
and the exact `own_repeat` pattern when moving a series. An imported calendar
continues to own its event times.

Use Swift’s `EventDraft` and `EventClock`, Android’s `EventTimes` and
`EventRequests`, and the browser’s `EventForm` to compare with the opening.
Send only changed fields in `change_own_event`. A rename leaves the original
time, zone and recurrence alone. All-day ends are exclusive. Equal start and
end clock times span a full day. A stale review returns `record_changed`.
The browser can first reconcile independent fields with a newer reading and
sends that reading’s revision on save.

A booking starts on the chosen round’s to-do sheet. Pass the to-do ID and
its reviewed revision as `booking` on the same `add_event` request as the new
event. Rust verifies that the round is open, links the event and queues any
calendar write. One receipt covers the save and Undo. Keep a personal form’s
delivery token for an uncertain reply. Never keep an approval code in that
retry state. Exercise the paths with `event_edits`, the FFI family and screen
tests, `DevicePairTests`, Android’s `ScreenEventsTest` and `CoreOnAndroidTest`,
and the browser calendar, appointment and core tests.

To reconnect an existing appointment, open **Booked?** on the corrected
round. Apple, Android and the browser start in the due week (this week
if overdue). They read each chosen week from the agenda, including days
outside Today’s cached range. Changing weeks or cancelling writes nothing
and leaves the new-event default alone. Select a visible single event by
its date and time. Send its ID and displayed wall start as `event` and
`starts` with the reviewed to-do `revision` to `tie_appointment`. A title
is never an identifier. The store checks access, the round and the event
again. Reopen a stale review. A hidden or missing link can be unavailable
without exposing calendar details.

When booking the next round, use an appointment after the latest completion or
skip. The comparison follows the date in the event's own time zone, as in the
due list. The same rule applies when creating an event and linking it in one save.

Taking back a completion and linking an event are two separate edits.
A person credited on a hub entry cannot Undo it on the hub’s behalf.
After **Not done after all**, explicitly choose an event if an early
completion detached one. This keeps later changes such as a new note.

On Android, run the installed `BookingSheetTest` with the other disposable
tests. It opens the picker over a task, waits for a later frame to supply
the dates, browses, cancels and reopens. The second visit must pass the
reviewed round and the chosen event, even when two titles match.

### Calendar sharing, ownership and retries

Setup and Settings use Apple’s `PhoneCalendars` and Android’s
`CalendarConnections`. Both pause local imports while saving a sharing
change. Only a confirmed reply and current personal access can resume
them. On recovery the shared Rust matcher supplies `restore_from`
for an eligible former sender. The takeover checks it again at save time.
When the sender has changed, refresh the choices. A matching name alone
never authorizes a device to start sending events.

On Android, `CalendarRequests` supplies the same checked agenda to
Today, search and the Family Screen. A busy item has no title, place or
notes. The agenda ends at the next local midnight, including across
daylight saving changes. Pending writes keep their Homefellow event link
until acknowledged. If provider lookup fails, wait for a retry. Only a
successful empty lookup permits inserting a new copy.

In the browser, [local calendar delivery](../apps/web/ui/calendarSource.ts)
uses example files on the selected device. An individual event with a
retry token and a legacy group both check pending calendar writes. Each
event has a stable local source ID. Check the device, event and pending
write replies at the connector boundary inside the WASI adapter. Write
the file before acknowledging the intent and match the receipt to both
event and source IDs. The connector keeps the editor's access check
throughout. A repeat after reload leaves an acknowledged copy alone.
`scripts/check-maintenance.mjs` tests both paths against the WASI store.

Only a complete provider pass can mark events gone. A valid empty cursor
is an empty reading. A failed query, missing columns, permission loss or
an event missing from the second query yields no reading. Busy-only
Android queries omit title, place and description. Both platforms retain
only Homefellow event links in busy readings. `CalendarProviderTest` uses
a wrapped, in-memory provider and never opens the device calendar.

### Reminder delivery

Use `notification_plan` for the intended recipient, schedule and cancellations.
Each item carries a task revision, effective due day, household time zone and
whether it repeats. Keep the first three together as the `reminder` condition
on `todo`, `tick` or `skip`. Use today's household day for the action. Rust
checks the same open round, recipient and linked appointment before opening
the sheet or saving. A repeated delivery with the same save token returns the
earlier result. A later tap cannot complete the next round.

Apple's `Reminders` and Android's `ReminderWorker` acknowledge a plan with
`notifications_scheduled` after installing all its requests. Apple compares
the actual pending requests before and after installation, on resume and
after changes. Each trigger uses the resolved household instant in UTC,
including the first occurrence of a repeated hour and the next matching
minute after a skipped hour. A missing request, unexpected trigger, change
of person or stale schedule prevents acknowledgment. Reminders settings
warn when confirmation fails and the next refresh checks again. The
disposable iOS simulator verifies replacement and removal in the system
notification center. The acknowledgment records scheduling only.

If an older alert lacks the review fields, read a fresh plan. Android
keeps the review and schedule in alarm preferences and reads the current
title at delivery.
The browser's `reminders.tsx` keeps the same condition for its menu and
system alerts. Exercise moved appointments, retry, Undo and an edit on a
second device in the notification, device pair, Android and browser tests.

### Android access and reminders

`HomeModel` serializes refreshes and owns sync. A `HomePresentation` owns drafts, Today, Ask and Family Screen
work across tab switches and rotation. `DeviceAccess` compares the person, role, device, household, layout and
opaque revision. On change, discard that presentation, its navigation and its cached projection before reading
the replacement. The new `Core.at` view shares the original handle and queues, with the same delivery condition
as a foreground action. See `AccessChangeTest`.

The Family Screen reads its visible rows and Today layout through a
revision-scoped `ScreenFeed`. Compose observes one immutable `ScreenContent`.
If another read wins, the screen leaves composition or either read is
refused, the old result cannot replace a newer one. A failed refresh
removes the old rows, photos and actions before offering Try again. See
`ScreenFeedTest` and `personalTabletRechecksOldActionsAfterRemoteLayoutChange`.

Use `DeviceAccess.reading` for membership checks during setup, background
sync, reminders and the arrival screen. An unknown status cannot select
an adult's calendar setup. `HomeSnapshot.opening` reads the same access
and pending counts before refreshing dependent records. The activity
provides the active session to `MailboxWatch`. Only its adapter reads the
watch reply. `HomeModel` accepts prepared requests. For a single save it
refreshes after the core accepts the operation and before the receipt can
reach the editor. Use `DeviceRequests.node` for a hub setting and
`BoardRequests` for Today. The layout editor keeps the original device
ID, including on reset. Test with `DeviceReadingTest`, `TodayBoardTest`
and `CoreOnAndroidTest`.

`notify/ReminderAccess.kt` binds a planned alarm and Done or Skip action to the
personal member that planned it. Recheck after a background sync and before dispatch. Work scheduled by a
version without the comparison key is replanned from the local core. A revoked destination cannot open from a
delayed tap. Only `notify/ReminderLink.kt` resolves the destination against
the foreground model. `ReminderAccessTest` covers the membership and app checks.

`ReminderCoordinator` serializes periodic work, immediate requests and
broadcast delivery. The worker reviews elapsed jobs before planning the
future. A missing key or a temporary failure leaves the job for another
attempt. A revoked permission, a change of owner or a completed round
suppresses it. Each reviewed job is saved before arming. Reconciliation
includes jobs left by an interrupted installation. A matching tagged
notice can survive the removal of its elapsed alarm. The worker checks
the current task again to retire that notice. An acknowledgment requires
the complete local set and successful OS calls. Android exposes no
general app API for enumerating the alarm queue. The disposable emulator
test inspects AlarmManager separately, exercises failed opening and
checks the single recovered notification. Use `ReminderPlanTest` and
`CoreOnAndroidTest.alarmReplanningAndActionsKeepTheReviewedRoundAcrossTheNativeBoundary`.

## Starting a household

Only the first `start` receives `setup_children`, whether there is a child on the
draft roster. The [command arguments](../crates/commands/src/args.rs) feed the
same [device setup](../crates/core/src/device/start.rs) on native and WASI.
[Membership](../crates/core/src/device/members.rs) keeps the answer with the
pending admission and writes [the initial choices](../crates/core/src/apps.rs)
alongside the first person. A retry continues that admission. A subsequent
membership, recovery or roster edit cannot switch an app back on. A client
omitting the field writes no choices. The store still checks explicit choices
first, then live data for older households.

## Built-in household apps

The [catalog](../crates/core/src/apps.rs) supplies the stored keys in
`schema::HOUSEHOLD_APPS`, personal titles, library descriptions, first roster
choices and permitted Family Screen surfaces. Run
`python3 scripts/contracts/apps.py --write` to refresh the three clients after
a change. The normal offline contract check also checks these files. An app
uses the same stable key on every device. A changed title never changes pins.

The [household read](../crates/commands/src/home.rs) combines two separate
answers. `apps` says which apps the household has enabled. `app_access` says
which surface this copy may use for each app. A board can be a tile on a
Family Screen. A frame can only display permitted photos. A hidden or
unrecognized surface has no destination. Only a personal grown-up can manage
apps. The client must also have a local destination for that surface. Discovery
is for supported, permitted apps that are off.

[Personal requests](../crates/commands/src/apps.rs) check explicit off choices
before reading old replies. [Family Screen actions](../crates/commands/src/family_screen.rs)
check the current projection, widget, target record and role. None of these
checks replace row privacy, the [limits](../crates/core/src/limits.rs) on saves
or checks at the receiving device.

[Ask tools](../crates/core/src/lookups.rs) use the same explicit off choice.
A combined search skips disabled lists, and calendar and to-do results
skip a disabled chore chart. [Drafts](../crates/core/src/ask/proposals.rs)
check both at creation and when the person approves a change. A deliberate
off choice keeps existing data, including saved chat history. The user can
still dismiss a card or undo a personal change under the usual undo rules.
The tool checks do not inspect a question or alter text the model wrote.

### Apple registration

[DeviceApps](../apps/ios/Core/Models/DeviceApps.swift) intersects installed
IDs with the current surface. [WideShell](../apps/ios/App/WideShell.swift)
and [MacRouter](../apps/macos/App/MacRouter.swift) bind them to `Place` and
`MacSection`. Each tab keeps its own presentation. When permission changes,
[Routes](../apps/ios/App/Routes.swift) removes links and dependent detail pages
from every stack. Keep each route's owner with `Pushed.app`. Add checks to
`WidthTierTests`, `MacAppTests` and the shared `CommandBoundaryTests`.

### Android registration

Add a destination to [RailPlace](../apps/android/app/src/main/java/org/homefellow/app/app/RailShell.kt).
The rail, app picker and [DeviceApps](../apps/android/app/src/main/java/org/homefellow/app/DeviceApps.kt)
use the same typed registration. [HomeSnapshot](../apps/android/app/src/main/java/org/homefellow/app/HomeSnapshot.kt)
reads the household, [PageStack](../apps/android/app/src/main/java/org/homefellow/app/PageStack.kt)
removes inaccessible destinations and [HomePresentation](../apps/android/app/src/main/java/org/homefellow/app/HomePresentation.kt)
retires their saved pages and drafts. Settings, setup and incoming shares
go through `HomeModel.setHouseholdApp`. Test missing views, malformed grants,
stale links and re-enabling with `DeviceAppsTest` and `CoreOnAndroidTest`.

### Browser registration

[appAccess.ts](../apps/web/ui/appAccess.ts) lists installed personal and board
tabs. Each is checked against the Rust key and the [page definitions](../apps/web/ui/destinations.ts).
[pages.tsx](../apps/web/ui/pages.tsx) renders them. The same filtered collection
drives search, pins, navigation, settings and discovery. Settings keeps its
existing order. The frame gets a separate passive surface. See
[check-inputs.mjs](../apps/web/scripts/check-inputs.mjs) for a test-only
packing view over Lists and the pinned, disabled and unsupported cases.

### Adding a built-in app

For a view over an existing feature, register a typed destination only on
the clients that implement it. Reuse that feature's permission and switch.
Keep the five top-level places unchanged. A view can link to the existing
manual action when a local connector is unavailable. Never register an
action that the device cannot perform.

For an independent household switch, add its stable ID, title, detail, first
roster choice and screen policy to the Rust catalog. Update effective switch
reads, storage and any legacy fallback in the core, then regenerate the
client tables. Define which existing commands depend on it in the personal
request check. Review new privileges, writes and any Family Screen actions
separately against the schema, save limits, dispatch, replay, row privacy,
sync and Undo. A local registration never grants a command. Follow the
[command checklist](../CONTRIBUTING.md#change-an-appliance-reminder) for new operations. Exercise an older
household, an unsupported client, a child, a shared tablet, stale shortcuts
and an off/on round trip with existing data.

## Household areas and providers

[AreaInventory](../crates/core/src/home/areas.rs) projects the current
entities and their explicit jobs into the [home_lists reply](ffi.md).
A Kitchen appliance and its Home systems appearance point to the same row.
Use the projected bookmark owner and keep existing local review keys.
A provider can appear under multiple jobs. A link answers a suggestion for
one subject and job. An unspecified policy type answers no coverage question.
The filter editor is a shortcut for eligible equipment, even with a known size.

The [Household catalog](../assets/lists/household.json) names the groups and
eligibility rules. An explicit manual choice may offer more targets than a
prompt. Run `python3 scripts/contracts/household.py --write` after changing
the catalog. The browser reads the JSON directly. The native tables use
typed target groups, with the normal offline drift check. For each rule
change, test both manual choices and prompts. See the
[shared cases](../crates/ffi/tests/fixtures/household-areas.json), the
[two-device test](../crates/sim/tests/all/home.rs) and
[Family Screen tests](../crates/ffi/src/tests/family_screen.rs).

### Add a person, pet, vehicle, appliance or provider

Both Apple targets use [HouseholdAddition](../apps/ios/Screens/Home/Add/HouseholdAddition.swift).
`AdditionReview` replaces the separate command switches in `AddSheet` and
`MacAddSheet`. `AddToHomeSheet` and `MacAddFormSheet` pass only the values
of fields offered on the current form. Preserve the proposed entity ID for
the drawing and keep it separate from the request ID. An unchanged retry
keeps the same request. A different answer, link or person gets a new one.
The form holds the created row while it retries a picked photo. Test with
`AddApplianceTests`, `AddVehicleTests` and `MacHomeTests`.

The [command catalog](../crates/commands/src/catalog.rs) binds `details_for`,
`add_entity` and `add_uses`. An addition needs a journal entry for Undo.
Linking everyone again may legitimately change nothing. Its receipt must
name the selected provider in either case.

* Android's four addition wizards use
  [HouseholdAddition](../apps/android/app/src/main/java/org/homefellow/app/home/HouseholdAddition.kt)
  and `HomeRequests`. `CastApply` uses the same constructors with each setup
  member's stable token. The appliance form supplies its own answers to the
  reminder plan. See `HouseholdAdditionTest` and the coffee maker and
  provider checks in `CoreOnAndroidTest`.
* The browser's `add`, `newProvider` and `links` views share
  [additionActions](../apps/web/ui/additionActions.ts). A photo and colour
  ride with the new row in the same edit group. [setupMembers](../apps/web/ui/setupMembers.ts)
  applies the initial roster and uses the same member definition as the
  [draft reader](../apps/web/ui/contracts/preferences.ts). See `check-inputs.mjs`,
  `providers.spec.ts`, `household-save.spec.ts` and `setup-pictures.spec.ts`.

[Browser addition drafts](../apps/web/ui/additionDraft.ts) distinguish the
answers a shortcut can prefill from the live editor, including a fitted
picture and a chosen existing provider. The sheet checks each step and
its Back path. Dynamic text answers use only the detail IDs offered for
the selected kind. Empty controls stay absent on the save. A selected
negative answer, including “doesn’t live here”, survives.

A browser view takes its input types from the checked replies. `Entity`
includes the restricted Family Screen shape. Only a personal provider
record supplies its jobs. Smaller components can request just an ID
and name or the visible portrait fields. The offline client checks reject
the old unrestricted `Fields` type and explicit `any` annotations in views.

### Edit a Household record

Before showing a record, check its ID against the requested row and each
answer against its control. A missing answer is different from a negative
answer. A number must fit the range of exact integers shared by JSON readers.
An incomplete number can be corrected or cleared. Saving other answers
while it is incomplete cannot remove the old number.

* Apple uses `Core.entityPage`, `ShownDetail.fitsControl`, `CoreValue`
  and [HomeEditing](../apps/ios/Screens/Home/HomeDetails.swift) for both targets.
  A legacy preview can omit the control type.
* On Android [EntityEditDraft](../apps/android/app/src/main/java/org/homefellow/app/home/EntityEditDraft.kt)
  owns the answers for `EditEntitySheet` and `EntityEditFields`. The year
  picker accepts a number and a change handler. `EnergyAnswers` contains
  the quantity rules that used to live with `EnergyInput`. Only `HomeEdits`
  turns the reviewed answers into a single page change.
* The browser checks each generated `shown` field and the request-to-page
  relationship in `contracts/operations.ts`. The single and full editors in
  `home.tsx` use [page edits](../apps/web/ui/pageEdits.ts) to prepare an
  `edit_entity` request. The original revision travels with the draft, even
  when the page refreshes underneath it. [Value handling](../apps/web/ui/factValues.ts)
  and [energy fields](../apps/web/ui/energyFields.ts) are shared with Add.
  Use `facts.tsx` and `energy.tsx` for the actual controls.

Rust uses `EditEntity` and the existing `home::PageEdit` type. Every client
checks the returned ID against the requested page. For an undelivered
receipt on the browser, retry the unchanged draft with the same delivery
ID while that editor is open. A different edit gets its own ID.

Use `CommandBoundaryTests`, `MaintenanceContractTest`, `HomeEditsTest`
and `check-inputs.mjs` for malformed replies, clears, and exact numbers.

### Appliance reminders

[Appliance care](../assets/lists/appliance-care.json) supplies the kinds that
offer reminders, filter sizes, rooms, filter locations and default intervals.
The browser reads it through [applianceCare](../apps/web/ui/applianceCare.ts).
Run `python3 scripts/contracts/household.py --write` for both native
`ApplianceCare` tables. The picker and the save use the same defaults.

The browser calls [`plan_appliance`](ffi.md) through `reviewAppliance`.
The [Rust planner](../crates/core/src/home/appliance.rs) uses `firstMonths`,
clips to the last valid day and applies `fallbackDays` for overdue or
unknown history. A skipped answer leaves the reminder off. The editor
displays the returned dates and saves those same tasks with its wording.
`additionActions` reads the household clock again at confirmation. The
editor keeps one proposed row ID through retries of this addition. See
`check-inputs.mjs` for midnight and rollback, `check-maintenance.mjs`
for the shared examples and `entry.spec.ts` for the three layouts.
Both Apple sheets use [AppliancePlanner](../apps/ios/Screens/Home/Add/AppliancePlanner.swift).
A changed form, household day or access generation invalidates the review.
The sheet remains editable while the plan loads and offers retry on failure.
`ApplianceReminders` supplies titles and notes from the returned task kinds.
`DevicePairTests` confirms dates and Undo using the installed Rust library.
Android [ApplianceInput](../apps/android/app/src/main/java/org/homefellow/app/home/HouseholdAddition.kt)
pairs an immutable set of answers with the household day, a proposed row ID
and the current access revision. Compose discards the old review on change.
`ReviewedAppliance` uses one set of `ApplianceReminder` values for the lines and
the save. `ApplianceChecks` runs the same 15 examples on two installed copies.
The native picker tables omit the first-date estimates.

### Vehicles and appliance brands

The offline make, model, year and brand selections come from
[vehicles](../assets/lists/vehicles.json) and [brands](../assets/lists/brands.json).
A scanner and a keyboard must both produce a checked VIN. Neither starts a
directory request. The person can also enter a vehicle by hand.

* [VehicleLists](../apps/ios/Screens/Home/Add/VehicleLists.swift) and
  [VehicleIdentification](../apps/ios/Screens/Home/Add/VehicleIdentification.swift)
  supply both Apple targets. They replace the separate catalogs and VIN
  reader in the Mac app. `VIN.swift` still owns the iPhone and iPad camera.
  [VehicleSearch](../apps/ios/Screens/Home/Add/VehicleLookup.swift) owns
  the explicit network actions and the current model question.
* Android's [VehicleAdding](../apps/android/app/src/main/java/org/homefellow/app/home/VehicleAdding.kt)
  describes the question and the offered choices. `AddVehicleWizard` cancels
  pending work when the question changes. `VehicleLookup` and `BusinessLookup`
  were part of `AddScanners`. Both now read bounded responses through
  `LookupResponse`. An invalid answer keeps manual entry available.
* [equipmentCatalog](../apps/web/ui/equipmentCatalog.ts) replaces the
  lookup tables in `entry`, `facts` and `vehicles`. The scanner worker
  imports only the [VIN reader](../apps/web/ui/reader/vin.ts). The demo
  uses two local examples and the bundled extra models. No VIN or make
  goes to an external service.

Test invalid responses, a draft that changed before the answer, and a
missing model with `CommandBoundaryTests`, `VehicleLookupTest` and
`check-inputs.mjs`. Test the controls with `AddVehicleTests`, `MacHomeTests`
and the vehicle, scan and VIN Playwright journeys.

### Find a provider from a business search or contact

[BusinessSearch](../apps/ios/Screens/Home/Add/BusinessSearch.swift)
supplies the contact conversion, directory results and state previously
split across `AddSources`, `FindBusinessSheet`, `MacAssetCatalog`,
`MacAddSheet` and `MacEntitySheets`. Both Apple targets keep their own
system picker and map. Read only fields available on the selected card.
A change of search words retires the old request, even if the person
returns to the original words. The Android sheet has the same rule.
Search sends only the submitted words to Apple Maps or OpenStreetMap.
The demo uses local examples. Test changing words before and after a reply
with `CommandBoundaryTests` and `AddMapsTests`.

### More questions

[The core](../crates/core/src/questions.rs) supplies the job, the people,
pets or vehicles a provider can serve, and what the second button does.
Use `subjects` for a selection, even when a single name appears in the
question itself. Use `choices` for the initial chips. Keep a person's
selection across refreshes. If none of their choices remain, offer even
the last eligible name as a tap. Only the core can decide whether a
reviewed question still applies.

Follow `guided_questions` and `answer_question` through the command catalog.
Keep the revision and request ID on a retry. Check the returned row before
offering a link or Undo. Dismissing **Not sure** is local.

* Apple shares [selection, delivery and confirmation](../apps/ios/Screens/Home/HomeQuestions.swift)
  and [receipt checks](../apps/ios/Core/GuidedQuestions.swift) between
  `QuestionCardView` and `MacHomeQuestions`. The one-at-a-time guard moved
  from `HomeParts` to `Core/Phone/HomeOnce`. See `CommandBoundaryTests`.
* Android's `HomeQuestionCard` uses `home/HomeQuestions` for choices and the
  [answer adapter](../apps/android/app/src/main/java/org/homefellow/app/home/GuidedAnswer.kt)
  for delivery. `HomeQuestionMemory` stores device preferences. See `GuidedAnswerTest`.
* In the browser, `questions.tsx` uses [questionActions](../apps/web/ui/questionActions.ts).
  See `tests/questions.spec.ts` and `scripts/check-inputs.mjs`.

## Lists and Family Screen privacy

[The list form](../crates/core/src/family_lists.rs) combines name, icon
and visibility. The [handler](../crates/commands/src/family.rs) obtains the
current author. The first save alone must be safe to sync. Read the
[command contract](ffi.md#shared-lists-chores-device-settings--privacy)
for compatibility with V1 list readers and older commands.

- iPhone, iPad and Mac keep a [delivery](../apps/ios/Core/Models/FamilyListForm.swift)
  per editor. [ListsRules](../apps/ios/Core/ListsRules.swift) compares the edited
  fields with the opened list. `HomeStore.saveList` uses the normal save path.
- On Android [the typed form](../apps/android/app/src/main/java/org/homefellow/app/family/FamilyListForm.kt)
  selects only changed fields. The sheet keeps its delivery through retries.
- [Browser actions](../apps/web/ui/listActions.ts) use the same Rust form and
  [delivery logic](../apps/web/ui/saveDelivery.ts) as the maintenance editor.
  A privacy change always takes the foreground refresh path. A refused form
  stays open. The generated requests moved from `contracts/home.ts` to
  [contracts/generated.ts](../apps/web/ui/contracts/generated.ts).
- Verify with `a_private_list_stays_private_on_first_sync_and_one_undo_reverts_the_form`,
  `DevicePairTests`, `CoreOnAndroidTest` and the browser input checks.

### Item entry and Undo

Start at the [list commands](../crates/commands/src/family.rs). V1 accepts
`text` or `texts`, exactly one. Rust keeps Groceries' stable ID before the
first item creates the row. A selected list, including a renamed Groceries
list, keeps its ID. Custom list names need not be unique. The [store](../crates/core/src/family_lists.rs)
uses the list and the item's plain name for repeat purchases, simultaneous
additions and edits. It returns the first requested item's ID, even when
creating the list was the first write or the item was already there.

- On Apple, [ListEntryDraft](../apps/ios/Core/Models/FamilyListForm.swift)
  moved out of the store. Return captures the list, words and generated
  request. Today, Lists and dictation all use `HomeStore.saveItem`.
  Failed items wait beside newer typing. Editing the words starts a new
  request. An old draft cannot fill a new membership's text field.
- On Android, [ListReads](../apps/android/app/src/main/java/org/homefellow/app/family/ListReads.kt)
  checks IDs, tick state, privacy and authors for both personal and shared
  views. [ListChanges](../apps/android/app/src/main/java/org/homefellow/app/family/ListChanges.kt)
  binds the visible row to `FamilyRequests`. Each `PendingListItem` keeps
  its own delivery through a failed save and retry. `HomeModel` coordinates
  the save and refresh. The screen has its own restricted copy.
- In the browser, [listActions](../apps/web/ui/listActions.ts) owns the
  operations used by the table, editor, microphone and sample. The editor
  checks its target before opening the sheet. The [WASI session](../apps/web/src/session.rs)
  checks current device access on delivery and records a fresh screen
  edit once. Replaying a receipt never offers another Undo.

A successful command can have nothing to change. Its receipt is local and
has no household entry. Retrying an empty clear after someone goes shopping
leaves the new ticks alone. See `a_list_delivery_survives_rename_clear_and_removal`,
`an_acknowledged_empty_list_action_cannot_change_a_later_shopping_trip`,
`ListEntryDraftTests`, `ListReadsTest`, `check-inputs.mjs` and `check-core.mjs`.

## Chores, rewards and Family Screen

Ask checks a completion against open tasks and unticked chores for the
selected day. Even with a child named, a matching task and chore require a
choice of `kind` in `todo_write`. Only the chore card shows a star award.
The same check runs at approval for that day and person. An older card
without a saved selection must be drafted again.

[The chart](../crates/core/src/chores.rs) reports the child, assignment,
star count at the time of the tick, log entry and goal. [Reviewed changes](../crates/core/src/chores/review.rs)
check the chore assignments, current goal slot or recorded tick and save
together. A reward's revision includes its round. Even earning the same
balance again cannot make an earlier confirmation valid. A new goal
expects an empty slot or the version of the goal it visibly replaces.
A shared device still needs the grown-ups' code for giving or taking back.
A retry of a duplicate tap cannot earn another star after a take-back.

- Apple uses `ChartTarget` and [FamilyCalls](../apps/ios/Core/FamilyCalls.swift)
  in Today, the chart and the shared display. [ChoresWords](../apps/ios/Screens/Chores/ChoresWords.swift)
  owns the replacement line, selected goal and order of celebrations on
  phone, tablet and Mac. The shared code sheet remembers the shown entry
  or goal version. Undo belongs to the tick that offered it.
- [ChoreChart](../apps/android/app/src/main/java/org/homefellow/app/family/ChoreChart.kt)
  replaces separate Android readers in Today, Chores and the screen.
  [ChoreForms](../apps/android/app/src/main/java/org/homefellow/app/family/ChoreForms.kt)
  builds the actions for personal and shared controls.
- [choreActions](../apps/web/ui/choreActions.ts) uses the same generated
  fields for browser controls. See `DevicePairTests`, `MacListsChoresTests`,
  `ScreenModelTests`, `CoreOnAndroidTest`, `chore-chart.spec.ts` and the
  [multi-device simulations](../crates/sim/tests/all/family_features.rs).

## Address book, cards and files

The household editor starts with the contact it opened. A refresh can
update the page beneath it. Save uses one `change_contact` with the
changed columns and the tag selection in `change.review`. The
[store](../crates/core/src/contacts.rs) decides which values still match.
It merges independent edits and refuses an overlapping replacement or
a changed target before any write. A tag added elsewhere stays, and a
removed tag is not re-added by leaving a chip alone. The old column
patch and standalone tag commands remain available to V1 clients.

- [ContactDelivery](../apps/ios/Core/ContactsEditing.swift) replaces the
  two saves in the iPhone, iPad and Mac sheets. It keeps the original ID
  and the generated request through an uncertain reply. Preview handles
  the combined form. Only the Rust-backed devices simulate concurrent edits.
- Android's [ContactDelivery](../apps/android/app/src/main/java/org/homefellow/app/contacts/ContactDelivery.kt)
  and [ContactsCalls](../apps/android/app/src/main/java/org/homefellow/app/contacts/ContactsCalls.kt)
  prepare a typed read or save. The app and test recorder receive the same
  request. A broken result cannot replace a list of households with an empty one.
- Browser [contactActions](../apps/web/ui/contactActions.ts) binds the
  address, selected chips and retry ID to a single save. The old tag merge
  in `book.tsx` is gone. [contactBook](../apps/web/ui/contactBook.ts)
  shares card lists, envelope lines, formats and file checks with Photos,
  preview routes, handoff and the card kit.

Exercise `an_address_and_its_tags_have_one_review_receipt_and_undo`,
`DevicePairTests`, `ContactsTest`, `CoreOnAndroidTest` and the two
open sheets in `book.spec.ts` and `address-import.spec.ts`.


A spreadsheet preview belongs to the selected file, column mapping, tag,
year and choice about removed households. Rust checks the preview revision
before replacing any household. A changed match, street about to be replaced
or affected card list needs another look. Unrelated details can still
change. See [the CSV plan](../crates/core/src/contacts_csv.rs) and the
[command reference](ffi.md#address-book).

- [ContactsImporting](../apps/ios/Core/ContactsImporting.swift) owns the
  displayed options, current read and pending import on Apple devices.
- [ContactImport](../apps/android/app/src/main/java/org/homefellow/app/contacts/ContactImport.kt)
  captures the matching request and preview for the Android sheet.
- [contactFiles](../apps/web/ui/contactFiles.tsx) is shared by the
  browser book and file handoff. [contactImport](../apps/web/ui/contactImport.ts)
  pairs the displayed preview and retry ID. A sync that changes the
  preview requires acknowledgement even if the target disappears.

The generated calls also cover filtered lists, export and card years.
A year edit keeps the existing fields at the top level. Leaving a date
out keeps it, sending null clears it. See the matching [tests on two
phones](../crates/sim/tests/all/contacts.rs).

## Shared size, number and time limits

[The limits generator](../scripts/contracts/limits.py) reads the
[photo](../crates/core/src/photos.rs), [hub](../crates/core/src/device/hub.rs),
[Ask question](../crates/core/src/ask/chat.rs),
[CSV](../crates/core/src/contacts_csv.rs), [automatic backup](../crates/core/src/device/mod.rs)
and [exact JSON integer](../crates/protocol/src/canonical.rs) constants
directly from Rust. The browser checks the last one against
`Number.MAX_SAFE_INTEGER`. Run `python3 -I scripts/contracts/limits.py --write` after
changing one. The offline contract check detects stale values.

A photo search counts distinct people and Unicode scalar values. Swift
and Kotlin trim a long query to the core limit. The browser asks the
person to shorten it. The initial gallery size, JPEG encoding settings
and system picker limits remain local to their platforms.

## Photo collections and sharing

[Photo picks](ffi.md#photo-picks) have two different checks. A picker
keeps the collection ID and its destination through the wait for a file,
a library download or a second batch. A changed title, year, source or
audience needs another choice. Other people can still add pictures or
like them. Deleting a collection or displaying it on a Frame also needs
the reviewed selection. Likes and display order do not change that
selection. [Rust](../crates/core/src/photos.rs) checks the target, merges
independent detail edits and refuses stale changes inside the save.

- On Apple devices [PhotoEditing](../apps/ios/Core/PhotoEditing.swift)
  keeps the original draft and pending request for both editor sheets.
  [PhotoPicking](../apps/ios/Core/PhotoPicking.swift) takes over the common
  work from `PhotoCollectionView` and `MacPhotosView`. Each platform owns
  its system picker, presentation and access prompts.
- On Android [PhotoDelivery](../apps/android/app/src/main/java/org/homefellow/app/photos/PhotoDelivery.kt)
  and [PhotosCalls](../apps/android/app/src/main/java/org/homefellow/app/photos/PhotosCalls.kt)
  take typed requests from the sheet, file handoff and home library.
  The personal album, card export and Family Screen use the same
  [filePathRequest](../apps/android/app/src/main/java/org/homefellow/app/core/CoreCalls.kt).
  The file ID must match, and only an explicit null path means the
  proof is pending. The Frame checks its current access before display.
  Native clients save one pick at a time, report unreadable files
  separately and stop on a changed destination. Each accepted pick has
  its own receipt. The proof is temporary.
- In the browser [photoActions](../apps/web/ui/photoActions.ts) owns the
  editor, removal and voting actions that used to live in `photos.tsx`.
  [photoImport](../apps/web/ui/photoImport.ts) stages the chosen proofs
  before one grouped save. Only the WASI bridge supplies a file path.
  [groupDelivery](../apps/web/ui/groupDelivery.ts) keeps one ID per
  editor while the result is uncertain. Add and fitted portraits use it
  too. The portrait editor keeps the original page revision and the stored
  colour separate from the ring. Automatic clears the stored choice. Even
  picking the same colour as the automatic ring is an explicit edit. A
  drawing and colour use one `edit_entity`. A fitted photo starts a group
  with the same revision check before any colour change. A conflicting
  edit stays open until the person chooses to reopen it.
  Redrawing an unchanged file into a new buffer can reuse
  the receipt. Changing a field or any byte starts a different request.
  [hubAccess](../apps/web/ui/hubAccess.ts) resolves the device's example
  address for Ask, Photos and Frame. The view in `hubLibrary` gives
  [hubBrowser](../apps/web/ui/hubBrowser.ts) its filters and visible
  limit. The adapter uses the current catalog's album IDs and search
  capability and checks returned albums and pages before displaying them.
  The example library and [Rivera seed](../apps/web/ui/photoSeed.ts)
  use bundled photos. Neither requires a connected account.

Exercise `DevicePairTests`, `PhotoModelsTests`, `PhotosTest`,
`CoreOnAndroidTest`, the browser's `check-inputs` and `overlap.spec.ts`.
Check transfer and Undo separately from the user interface. A repeated
delivery cannot put back a pick or vote someone has since removed.

## Backup delivery

The core prepares the sealed file. Each client is responsible for
delivering it to the selected destination and describing the outcome.

On iPhone, iPad and Mac, [Backups](../apps/ios/Core/Phone/Backups.swift)
checks the path and file length before handoff. A completed iOS share
or a successful Mac save records the date for that household, device
and person. Cancelling or changing owners retires the temporary file.
The Mac panel and the coordinated iCloud write replace an existing
file atomically. An unfinished renewal remains due. A Family Screen
receives no personal history. Earlier timestamps without an owner stay
unattributed. See [BackupDeliveryTests](../apps/ios/Tests/BackupDeliveryTests.swift)
in both Apple projects.

On Android, [AutoBackup](../apps/android/app/src/main/java/org/homefellow/app/settings/AutoBackup.kt)
serializes the first save and background saves. The folder belongs to
one household, device and parent. To continue an older folder choice
without an owner, the previous document must identify this household
and device. The writer commits the retry flag before preparing a file.
A complete copy needs a current key and maker, a nondecreasing position,
list version and key number, a fresh document and verified bytes. The
previous verified generation remains. Only an older generation with
matching bytes can be retired. Legacy, changed and unreadable files stay
in place. The next successful exchange or background round retries a
pending export. The share chooser confirms only that the file was offered.
The page warns about partial or unknown coverage before opening it.
[BackupFolderChecks](../apps/android/app/src/androidTest/java/org/homefellow/app/BackupFolderChecks.kt)
exercises provider failures. [AndroidDocumentChecks](../apps/android/app/src/androidTest/java/org/homefellow/app/AndroidDocumentChecks.kt)
uses the system picker, persisted permission and local document provider
on a disposable emulator. Cloud delivery needs a separate account check.

The browser's [automatic backup](../apps/web/ui/backupActions.ts)
belongs to a single local demo household. It requires a named grown-up,
a complete personal copy and a local key. An automatic copy with a
future date, a superseded key or a removed maker needs replacing.
A local replacement also needs a complete Rust receipt with a position,
membership version and key number at least as recent as the prior file.
A fingerprint associates local coverage with the sealed bytes. A legacy
fingerprint still permits a matching attachment, with coverage shown as
unknown. The manual copy is independent. An incomplete download needs
confirmation and uses a separate filename. It cannot replace either
local slot. Demo files require the original browser profile and household.
[Recovery](../apps/web/ui/recovery.tsx)
checks the selected file against the size, the Rust export receipt
and the current recovery state before offering to load it. WASI
checks it again when loading the file or recovering another phone.

## Finding a client feature

Start with the domain, then the platform's adapter and the screen that owns
the interaction. Only the host controls focus, OS integration and view
lifetime. Keep projection and authorization together in Rust whenever
different clients read the same private data.

### Apple

Phone and tablet live in [apps/ios](../apps/ios). The [Mac project](../apps/macos/project.yml)
also compiles the plain Swift files below. A new shared file outside
`Core` needs a matching source entry there. Keep the Mac inspector and
menus and the compact and wide navigation views with their targets.

[OnDeviceSpeech](../apps/ios/Screens/Ask/OnDeviceSpeech.swift) runs the
Apple speech analyser for Ask and Lists. It checks the same availability
as Settings. Each system prompts for microphone access through its own
API. Only iOS and iPadOS activate an audio session. Closing the surface,
backgrounding it or changing access ends the listener. Stop waits for
settled words in the Ask draft. Cancel discards them, including any result
still being prepared. A Family Screen list takes a new settled phrase at
each pause. See `DictationLifetimeTests` and `ScreenChoreAndListTests`.

[AskLog](../apps/ios/Screens/Ask/AskLog.swift) keeps the timing fields
and the defaults key for each OS. The Mac still uses its own estimate of
available memory and decides when to release a model in `MacAskShared`.

| Action | Earlier location | Current owner and starting test |
| --- | --- | --- |
| Inspect an Ask answer and its sources | `Screens/Ask/AskTrail` and `App/MacAskShared` | [Core/AskTrail](../apps/ios/Core/AskTrail.swift) owns chips and lookups. `AskTrailView` renders on mobile. `Core/AskChatRules` and `Core/DictationState` share conversation and speech state. See `AskWordingTests`. |
| Import contacts and change a holiday card | `MacContactsShared` and phone contact screens | `Core/ContactsImporting`, `Core/ContactsWords` and `Core/Models/ContactModels`. See `ContactModelsTests` and `MacContactsPhotosShellTests`. |
| Edit a list or show who added an item | `ListsScreen`, `ListScreen`, `MacListsShared` and `MacTodayBento` | [Core/ListsRules](../apps/ios/Core/ListsRules.swift) and `HomeStore.editList`. See `MacListsChoresTests`. |
| Choose an addition, edit a detail or find a row | The mobile Home forms, `HomeParts`, `PageParts` and `MacHomeShared` | `Screens/Home/HomeEditing`, `Screens/Home/HomeRows` and `Design/FaceChoices`. See `HomeLogicTests` and `PageLogicTests`. |
| Navigate a day or read an event's source | `TodayParts`, event forms and `MacTodayShared` | `Screens/Today/TodayLogic` owns `DayAnchor`. `Screens/Today/EventPresentation` owns shared display rules. See `TodayLogicTests`. |
| Resume a draft member, copy or recovery | Setup steps and `MacSetupShared` | `Screens/Setup/SetupApply`, `Screens/Setup/DraftMembers` and `Screens/Setup/CopyAndRecovery`. See `SetupFlowTests` and `CommandBoundaryTests`. |

### Android

Paths here start at the [application package](../apps/android/app/src/main/java/org/homefellow/app).
The [matching JVM tests](../apps/android/app/src/test/java/org/homefellow/app)
exercise projections without Compose. `scripts/contracts/test_android.py` checks that
the copy owner stays in `Household` and that core, workers, visit state and screen
data stay independent of Compose and the foreground model. Map weather codes to
icons in `design/WeatherCodes.kt` and colours to Compose in `screen/ScreenLook.kt`.
Use `CoreOnAndroidTest` on a device
for the Rust bridge, cold start and access changes.

| Action | Earlier location | Current owner |
| --- | --- | --- |
| Open a device, refresh or sync | `HomeModel` | The coordinator still owns the handle, queues and save lifecycle. `HomeState`, `HomeSnapshot`, `DeviceAccess`, `HomePresentation`, `SyncBackoff`, `PageStack` and `JsonFields` separate state, reading, access, retries, navigation and decoding. |
| Start or pair a household | `HomeModel`, `app/MainShell` | `setup/SetupActions`, `setup/PairingActions`, `app/CopyStateBanner` and `app/NavigationActions`. |
| Search or change a Household record | `app/MainShell`, `home/HomeEntry`, `home/HomeSheets`, `home/FaceTraySheet` | `app/HouseholdSearch`, `home/HomeLookup` and `home/HomeEdits`. Under `home`, use `EditorReading`, `EntityEditFields`, `EntityEditRules`, `AdditionFeedback`, `BundledFaces`, `ContactIntents` and the sheet for the action (`DetailEditor`, `EditEntity`, `GoneEditor`, `LooksAfter`, `MergePerson` or `NoteEditor`). |
| Return to Today, a board, a list or a page | Screen-local state and `family/GroceriesPanel` | `family/ListsPlace`, `family/ChoresTodayKept`, `home/HomeKept` and the presentation for this copy. `today/TodoCompletion` records ticks and `core/HouseholdTime` supplies calendar boundaries. |
| Compose shared controls | `design/AppDesign` | Under `design`, use `AppSheet`, `Avatars`, `Controls`, `FormControls`, `PaintingHeader`, `PhraseText`, `Rows`, `UndoNote` and `WindowLayout`. |

### Browser

[main.tsx](../apps/web/ui/main.tsx) loads the ordered stylesheet and mounts
the lab. Paths below start at [apps/web/ui](../apps/web/ui). Keep shared
readers and controls independent of the pages that render them. The
[build](../apps/web/scripts/build.mjs) checks the runtime import graph of
the app and workers. Use type imports for type-only dependencies.

On entering the week from setup the heading takes keyboard focus. Direct
links keep their initial focus. When a board resize moves a text field
between rows, `grid` restores its selection only if the same draft still
exists, the device access is unchanged and focus hasn't moved elsewhere.
The list and note own the text. The board uses no second copy to animate
a resize. `tests/board-focus.spec.ts` samples both directions and the
normal and reduced motion setup paths.

| Action | Earlier location | Current owner |
| --- | --- | --- |
| Open or recover a local household, select a device or compare two | `main` | `lab` composes `labOpening`, `labSession`, `labOptions`, `labLayout`, `labControls`, `labPanes` and `labWarnings`. `store` owns the local image and delivery. |
| Navigate, save, dismiss a sheet or undo | `main` | `device` composes `deviceReading`, `deviceSave`, `devicePreferences`, `deviceNotices`, `deviceTabs`, `pageStack`, `pageActions`, `paneLayout` and `paneControls`. `appAccess` and `routeAccess` check destinations. |
| Render a route or preview | `pages` and `main` | `pages` and `overlay` render live destinations. `previewEntry` and `previewRoutes` handle fixture links. |
| Reuse a field, focus rule or toolbar | `common` | `deviceContext`, `pageState`, `actionSheet`, `detailPopover`, `faces`, `formControls`, `libraryPhoto`, `pictureChoices`, `tableRows` and `toolbar`. |
| Read Today, calendar, lists, chores or a Family Screen | Mutual imports between the pages | `todayReading`, `dayRows`, `calendarRows`, `listRows`, `choreRows`, `choreActions`, `rewardNotice`, `boardFilters`, `frameDisplay`, `screenCode`, `screenPlacement` and `places`. |

## Household · maintenance and supplies

| Responsibility | Source | Check |
| --- | --- | --- |
| Visits, corrections, completion, revisions and restocking | [service.rs](../crates/core/src/home/service.rs), [supplies.rs](../crates/core/src/home/supplies.rs) | `tests::home`, [two-device tests](../crates/ffi/tests/maintenance.rs) |
| Request, refusal and delivery | [delivery.rs](../crates/commands/src/delivery.rs), [home.rs](../crates/commands/src/home.rs), [journal.rs](../crates/commands/src/journal.rs), [WASI session](../apps/web/src/session.rs) | [Captured V1 cases](../crates/ffi/tests/fixtures/maintenance.json) |
| iPhone, iPad and Mac | [VisitEditor](../apps/apple/Sources/Maintenance/VisitEditor.swift) → [MaintenanceAction](../apps/apple/Sources/Maintenance/Maintenance.swift) → [Core.maintenance](../apps/ios/Core/CoreCalls.swift) via [HomeStore.change](../apps/ios/Core/HomeStore.swift). [Shared form](../apps/apple/Sources/Values/ServiceForm.swift), [phone and tablet editor](../apps/ios/Screens/Home/ServiceHistory.swift), [Mac editor](../apps/macos/Screens/MacServiceHistory.swift) | `MaintenanceContractTests`, `DevicePairTests`, `HouseholdEntryUITests`, `MacHomeTests` |
| Android phone and tablet | Under [the app package](../apps/android/app/src/main/java/org/homefellow/app), `home/Maintenance.kt` uses `home/VisitEditor.kt`. It and `home/HouseholdSupplies.kt` use `home/MaintenanceActions.kt` → `core/MaintenanceCalls.kt` and `HomeModel.save`. Decode history in `home/MaintenanceJson.kt`. | `MaintenanceContractTest`, `VisitEditorTest`, `VisitEditorChecks` on installed devices |
| Browser | [Visits](../apps/web/ui/service.tsx) and [supplies](../apps/web/ui/supplies.tsx) → [feature hook](../apps/web/ui/useMaintenance.ts) → [checked action](../apps/web/ui/maintenance.ts) and [household lifecycle](../apps/web/ui/store.ts) | `tests/maintenance.types.ts`, `scripts/check-maintenance.mjs`, `tests/service.spec.ts` |

On Android the visit form scrolls under a fixed bar. With larger text or
a short window, the person can still reach the repeating tasks and notes
while Save and Cancel stay available. `VisitIntent` carries just the choice,
date or text that changed.
`VisitEditor` updates its immutable `VisitScreen` atomically. A callback
from an earlier render cannot replace another field. The app keys the whole
presentation by access generation. The sheet retires the editor when it
leaves composition. Cancellation after dispatch requires another journal
read before a save can be tried. The process owns the open copy independently
of these screen lifetimes.

A new visit has no record ID. It may include exactly the repeating tasks the
person selected. The receipt identifies the first job and the entry to undo.
One save contains all the work and ticks. A correction or removal carries the
ID and revision from the opened record. On `record_changed`, keep the
draft and ask the person to review the current record. Never replace the
revision silently. A restock sends the original item, detail and chosen list.
An explicit null entry means there was nothing to undo.

For a new visit, ask `service_delivery` before enabling Save. The original
access and delivery ID stay with the reviewed draft, even when an editor
goes away. A committed receipt resumes the ordinary refresh and Undo.
An uncertain delivery can retry only the stored action. A refused draft
can be edited after review. Use `acknowledge_service` only for that exact
receipt or refusal. Two open editors cannot resolve the same receipt twice.
The local journal stays on the device. The visit itself syncs normally.

### Other additive deliveries

Trace shipping reachability through [the operation inventory](../crates/commands/operations.json).
Household commands with delivery IDs share the [journal checks](ffi.md).
Automatic recovery of a new visit across editor lifetimes uses its own pending
record. The other editors below can retain a request while open. After losing
that state, check the saved rows before choosing to make a new addition.
Matching labels or dates never identify an earlier save.

| Action | Where it starts and what owns the request |
| --- | --- |
| To-dos, events and appointment links | `TodoDelivery` and `EventDelivery` on native, `todoActions` and calendar editors on web. Linking an appointment is a separate action. |
| Entity, related people and guided answers | Native `AdditionDelivery`, `QuestionDelivery` or `AnswerDelivery` and the corresponding browser forms keep the reviewed selections with the submission. |
| List, items and restock | Native `ListDelivery` uses `save_list` for creation. Web supplies can issue `add_list` directly. Keep the selected list with the items. |
| Notes and who looks after something | `NoteAndGoneSheets`, `LooksAfterSheet`, `MacHomeSheets`, Android `HomeEdits` and browser notes and links create the action on submit. |
| Chores, rewards and giving a reward | `ChoreSheets`, `MacChoreSheets`, `ChoreForms` and `choreActions` submit the reviewed action. Review the current state before trying a changed award. |
| Contact, CSV import, collection and photo pick | Native `ContactDelivery` and `PhotoDelivery` and browser `contactImport` and `photoImport` have separate steps. Keep the source bytes and review selection together. |
| Grouped browser forms | `apply_edits` owns one request ID. Each step has a derived token. On upgrade the journal checks the authors of all saved steps. |
| Direct person, file and other-name helpers | `add_person` and `add_file` are CLI paths. `add_other_name` is used for seeded examples. The normal alias editor uses `edit_entity`. |
| Ask | Reviewed proposals and authorized automatic actions belong to their turn. A question’s text is never a retry key. |

## Adding an operation

1. Define the data a person must review. Capture a minimal allowed case, a
   refusal and an unchanged or retried result with the Riveras. Include the
   state visible on a second device. Use the same fixture in each adapter test.
2. Put permissions and validation in the existing domain method. Recheck
   stale inputs at save time. Use one save with its `SaveOptions` and actor.
   Include core and sync tests. Prefer a single entry for a logical action.
3. Add or update the Rust command, its read or write classification, stable
   refusal codes, and [wire documentation](ffi.md). Keep old readers and
   requests working. Check absent, cleared, unknown, explicit none and zero
   independently. Decode the nested reply before rendering or reporting success.
4. Make the normal client action carry all reviewed fields. Capture a token
   when creating an immutable delivery. Reuse it for an uncertain reply.
   A changed selection is a new delivery. Run through the existing client
   save path so refresh, notifications, reminders, sync and Undo stay together.
5. Update previews and test-only resources separately. Exercise the real
   controls after reopening and after a competing edit. Run
   `scripts/check-contracts.sh`, `scripts/test.sh dev`, `scripts/test.sh browser`,
   the relevant Playwright journeys, Android JVM and device tests, and the
   Apple harnesses. See [the repository checklist](../AGENTS.md).

For real Apple adapter tests, give XCTest a private loopback mailbox using
`TEST_RUNNER_HF_TEST_MAILBOX` in the build Mac's `xcodebuild test` environment.
Use HTTP with host `localhost` and the test server's explicit port. A pair uses
two disposable folders and memory key stores. Without this opt-in the pair
tests report a skip. Ordinary contract tests need no server.

For the full Apple suite, give the two founding-roster cases their own
loopback test server with an empty database. Set
`TEST_RUNNER_HF_TEST_SETUP_MAILBOX` to that second URL. The nine pair
households and two setup households together exceed the default of ten
starts per hour on a single test mailbox. Both servers keep their usual
limits. A focused setup test can still use the primary server alone.
The browser fixtures stay outside the shipped bundle.

## Installed checks

CI runs `tools/harness/apple_tests.py` on the build Mac after building each target.
From the repository root on that host run the following for the phone, then use
`tablet` or `mac` with a different output file. Omit `--pairs` for the full suite.

```sh
python3 tools/harness/ask_cards.py python3 tools/harness/apple_tests.py phone \
  --pairs --revision "$(git rev-parse HEAD)" --output "$TMPDIR/phone.json"
```

Hosted CI builds the iOS simulator bindings, framework and assets once.
On hosted PRs and pushes to main, one Mac runs `build-for-testing` and
shares the Debug products and mailbox executable for that attempt.
Main still builds and checks Release before sharing test products.
Each test worker verifies the archive digest, sets its own fixture ports
in the Xcode test plan and runs
`test-without-building`. The key-store check runs on each tested app bundle.
Each screen size gets two hosted Macs. One runs household entry and the
other runs the remaining tests and enumerates the unfiltered Xcode plan.
CI Status checks that all four workers used matching binaries and distinct
simulators in this attempt. It requires each result exactly once per size
and each skipped test to pass on the other screen size.
Other events run the whole plan on one simulator per size. A failed job
leaves the other jobs running.

For a local run after building iOS, use
`bash tools/harness/apple_mobile.sh "$(git rev-parse HEAD)" "$TMPDIR/mobile-results"`.
The wrapper runs both suites concurrently on a local Mac. The tablet uses
temporary derived data to avoid overlapping Xcode writes. If invoked on
a single GitHub-hosted Mac, this wrapper runs the profiles in sequence.
Each simulator boot reports progress and has a ten-minute limit.

The household entry, grocery interaction, Today board and forecast UI tests set
`HFPreviewAtPlace=1` in the launched app's environment. In Debug this
prepares a named in-memory preview before showing the first tab or page.
The Today layout, app discovery and forecast interactions share the same
launch helper. The status bar appearance check retains an ordinary launch.
The empty household loads its list after selecting the page. Its tests
wait for the first-use text because the starting household also has area
buttons. The iPad keyboard tests open New event from the board's Add menu
in each orientation and require the software keyboard to appear. Gestures
and animations run normally. Setup, launches with a saved household and
Release builds use the normal launch path.

Use `existsOrWait` for persistent content such as a second field on a
visible page. It checks once immediately and keeps the XCTest timeout if
the element is absent. When the previous screen can still match, wait for
the transition first. Check keyboard visibility, control state and tap
readiness separately. The iPad inspector tests check both orientations,
then reuse the open landscape inspector to check the board after closing it.

Each mobile run creates and retires one simulator. Add `--reduced-motion` to
the phone or tablet command to check setup and board changes with Reduce
Motion enabled in that simulator. The Mac tests use an isolated
bundle identifier. The device pair cases use real bindings with disposable keys,
two loopback mailboxes and scripted grocery responses. The tablet run includes
the shared board UI. Preview-backed cases exercise layout and presentation.
The lists in `tools/harness/skips-*.txt` allow skips for size-specific UI,
household journeys assigned to the other device and Mac live opt-ins.
Every iOS case must pass on at least one size. Both sizes run the direct
save and navigation tests. A missing mailbox fails verification.

Full Apple runs ask Xcode to enumerate the tests in the built bundles on
that destination. Each receipt contains the planned test identifiers and
the outcomes from the result bundle. Both the runner and the CI check
require exactly one outcome per identifier, including permitted skips.
The focused `--pairs` run checks its named selection and cannot substitute
for a full receipt.

For Android, build the x86_64 core, `:app:assembleDebug` and
`:app:assembleDebugAndroidTest`. On a Linux KVM host with the API 36 Google APIs
image run `apps/android/scripts/test-installed.sh "$TMPDIR"` with a private
output directory to run both profiles in sequence. Append `phone` or `tablet` to
run a single profile as CI does on separate workers.

On a shared Linux host, set `HF_ISOLATED_ADB=1` for each invocation to start
one loopback ADB server per emulator. The phone and tablet can then start
together and keep their connections when a developer's ADB server exits.
The script waits for its server to bind and stops it during cleanup.
Dedicated hosted runners use the default server.

Each result lists APK hashes, device dimensions and the executed
instrumentation cases. A skipped JNI test fails the run. These tests use
temporary folders, a scripted model and a simulated provider. The emulator
and simulator lanes do not qualify physical notification delivery or live
accounts.

### Apple backup delivery

The copy receipt in [the command reference](ffi.md#backup-coverage) describes
a temporary encrypted file. `WireBackupReceipt` in Swift and Kotlin checks
the same typed members and gap ranges. The generated `ready` tests come
from the core declaration. A legacy reply without coverage never advances
a generation. Browser receipts use the smaller `PreparedBackup` projection
and require the selected bytes on export. The three adapters share
[the export examples](../crates/ffi/tests/fixtures/backup.json).

The Apple writer verifies length and SHA-256.
Automatic delivery requires known, complete coverage. It persists a retry
before export, coordinates a fresh filename in the Documents container, reads
the bytes back, rechecks access and the recovery key and only then advances
the owner's history. Each installation keeps the preceding verified generation.
It retires an older file only when its digest still matches its own receipt.
The original household filename and files changed by a person stay untouched.

Sharing a partial or older file requires a warning. A completed share sheet
confirms handoff to the chosen activity. Only the Mac save panel and coordinated
automatic copy can check bytes in a known destination. A local coordinated
write cannot confirm that the provider finished uploading.
