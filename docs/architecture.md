# How it's built

Three pieces: a core that holds the household, an app that shows it, and a mailbox that passes sealed changes
between devices.

![The pieces](img/pieces.svg)

## The pieces

| Piece | What it does | Written in |
|---|---|---|
| **The core** | Holds the tables, takes every change, merges what other devices send, works out the calendar, to-dos, lists, and chores, talks to the mailbox, pairs over iroh, and runs Ask | Rust (`crates/`) |
| **The iOS / iPadOS app** | Native screens for iPhone, iPad, and the Family Screen. Reads calendars via EventKit, schedules notifications, stores keys in the Keychain | Swift / SwiftUI (`apps/ios/`) |
| **The macOS app** | Native Mac app (sidebar, Settings `⌘,`, menu bar commands, EventKit calendars, Keychain, iroh pairing). Directly shares `apps/ios/Core/` and `assets/` | Swift / SwiftUI (`apps/macos/`) |
| **The Android app** | Native screens for Android phones, tablets, and the Family Screen. Schedules reminders, wraps keys with Android Keystore, pairs over iroh, and runs Ask | Kotlin / Jetpack Compose (`apps/android/`) |
| **The browser preview** | Local development and design review using the Rust core, separate simulated devices and a mailbox in the same browser | TypeScript, React and Rust/WASI ([apps/web](../apps/web/README.md)) |
| **Optional invitation page** | Passes a code to an independently configured app. The mailbox handles redemption. | [Static files](../services/links/README.md) |
| **The services** | Blind E2EE mailbox (`services/mailbox/`), empty-push wake relay (`services/wake/`), and zero-log iroh pairing relay (`services/relay/`) | Rust (WASM Workers & systemd) |

The optional [home node](home-node.md) also runs the core as a member device.

## Browser development preview

The [browser client](../apps/web/README.md) builds the real core with bundled SQLite for WASI.
Welcome starts compiling the module. **Explore the Riveras** shows the illustrated
introduction within setup. Only finishing or skipping it opens the household. The first
visit runs the Riveras seed in a worker and ignores repeated activation while the household
opens. The worker transfers its files and terminates before the main thread mounts
the household using the same compiled module. The transferred files and fresh IndexedDB
reads can reuse whole buffers. Shared snapshots and partial views are copied.
Each household runs inside a separate in-memory filesystem. Each device has its own database, journal
and identity. Changes enter through the same typed writes as the native apps. Devices use the normal
encrypted mailbox protocol with a local mailbox implementation. Opening two panes shows independent
views of two of these devices. IndexedDB stores the files, including the demo keys, together in one
browser profile. A revision check prevents two tabs from silently overwriting each other.
On open, the browser core identifies the index of a failed device. A newer
schema or rules version requires an update. A local storage or key failure on
one device offers retry and a confirmed reset. The reset replaces only that
device’s files with those of an empty device at the same index. To clear the
matching preferences and local frame photos, the WASI core reads the public
device id from the surviving local database or identity. Unidentified files
remain untouched. Resetting the only device
clears that household. Both paths use the same revision check as a save.
If an IndexedDB transaction runs out of space, new writes pause and the caller
waits for a retry. The retry saves the latest in-memory image against the last
durable revision. It covers any queued edits without repeating core commands.
When the last saved edits are ordinary additions or checkmarks, a separate
worker can finish their mailbox round while the tab shows the saved copy.
The worker runs the same Rust sync on a copy of the WASI files. Only the
active tab can adopt its result and save it. Another edit cancels the worker
and finishes the round locally before writing. Access changes and older
snapshots finish pending delivery before the tab shows any records.
Offline installation is an explicit action in About. The service worker
at the browser client’s root verifies the static bundle against digests
generated at build time. Its cache keys are fixed paths. All launch links
use the same shell, with the route and query handled by the client.
The worker leaves household storage, gallery routes, model weights,
speech packs, startup snapshots and the separate reminders worker alone.
Direct links to Rivera screens use the same saved copy as Explore. Fresh Rivera
snapshots store an offset from the browser clock that starts the calendar and
WASI clock in the recorded week of December 14, 2026. Both clocks advance
together. Earlier snapshots and user-created households keep their original
dates. Developer scenes with `preview=1` use a separate temporary copy.
Editors compare form values against the opening draft and send only changed fields
where the core accepts a patch. A second device can update another field while the form
is open. Shared changes and Undo use the normal conflict and attribution rules.
The core checks every household field in a save, including a grouped change
or Undo. A child's device can answer Household questions and choose where
new events go. The name, zone, address, week and weather are read-only.
The browser checks the same rule before consulting a retry receipt.
Changing the town sends coarse coordinates and sets the temperature unit
only when missing. Turning off the forecast clears the location fields and
keeps the unit.
Each simulated device has local example calendars. The sender can edit the
source event when it shares full details. The adapter checks the opening
source and current sender, then submits a complete reading to the core.
The household's note and participants stay independent of that reading.
Taking over a calendar uses only sources visible on the new sender. If it
received a shortened calendar note, its editor leaves that field alone.
Navigation and view preferences such as collection filters stay with each route on each
simulated device and are separate from the synchronized records.
The WASI file adapter reserves space as SQLite files grow. Reads and saved snapshots
use the exact file length and truncation clears the removed bytes. The optional large
calendar fixture is included in Sam’s first encrypted copy before other devices join.
Cropped portraits and new photo picks use the core’s file protocol. The browser hands
the core one temporary JPEG, then deletes the input. Setup, joining and Household can
fit a bundled picture or a file the visitor selects. The original stays out of the
saved data. On personal devices, the photo picker and collection drop target
hold user-selected files only for review. The browser decodes one at a time
and renders upright JPEGs on an opaque canvas. The proof has no original
metadata, measures at most 2048 pixels on its longest edge and fits 900 KiB.
The pick keeps the capture day when present in the readable Exif header.
The core derives the pick reference from the proof and handles duplicates.
Leaving the review or switching devices cancels pending writes.
Folder review considers up to 300 photos from a user-selected directory
or a drop. It skips hidden files and photo library packages. Collections
order new picks by the time added. Folders use capture time when present,
falling back to file modification time for ordering alone. Best shots uses
the Android client's local sharpness, exposure and difference print rules.
The view uses the browser's own face detector when available. An unknown
count stays out of both people and scenery filters. Manual counts and
analysis results live in the open view only. Bundled examples have labels.
The card kit uses the selected device’s available proofs in collection order.
The year’s address export is optional. On a selection or data change, the
view discards prepared files and cancels an unfinished directory export.
Web Share and directory saving require a supporting browser and an explicit
action. A local ZIP uses the same files and names.
Incoming shares use file selection, drop or paste in the active personal
view. Pictures handed to the device wait for review and Photos access.
CSV files enter the same grown-up-only preview as the address book.
The browser has no native share extension or server upload target.
A setup draft can keep the crop in local storage until the household
is ready or the draft is cleared. Each device keeps its own
file folder. The local mailbox receives sealed files before sync discards unreferenced
copies, so Undo also works after adding and removing a photo while offline. After sync,
members fetch their missing files. The views resolve images from the current device’s
projection. The original Rivera picks reference bundled, AI-generated photos of the
fictional family by stable sample keys. The independent house paintings and default
profile illustrations retain their own assets. The direct Ask link bypasses Today
so opening it does not fetch the family album.
Resting photos chosen directly on a Family Screen use a separate IndexedDB
store keyed by household slot, device and local picture ID. The browser
keeps a 1920-pixel maximum JPEG without the source name or camera metadata.
Only reviewed selections enter a transaction. Its household revision also
guards local additions, removals and reset against an older tab. These
photos stay outside the WASI snapshot, mailbox, backup and Ask. Switching
devices ends a pending import and revokes the temporary display URLs.
In the local Home hub example the frame asks the signed hub client for
album names and up to 60 slide IDs from a chosen album. A display read
rechecks the album, or a live pick in an allowed frame collection, before
opening the sealed image. Personal library filters, searches and print
originals stay out of this path. A source change cancels any pending read.
An invitation link holds a random reference in the fragment. Its signed ticket stays
in the household’s WASI files. A QR image carries the same identifier and can be
selected as a saved PNG. The two routes spend one core invite, restricted to its
original role and lifetime. Neither opens a relay nor changes a different profile.
A deliberate confirmation adds another local device. It joins before the person
is chosen. Personal devices track arrivals from the synchronized roster and
announce a device once it has a name.
In side-by-side setup the two devices exchange a signed hello and nonce
inside the same WASI instance. A short-lived QR or paste value identifies
that exchange only. The core computes both confirmation numbers, checks
the hello again on approval, seals the invitation and copy for this device
and transfers the missing photos. The browser carries these between local
copies without opening an iroh connection. Unconfirmed devices and their
keys stay out of snapshots. An enrolled device waiting for a copy signs
its own hello with its existing keys. A personal grown-up’s device with
a complete copy checks the membership and the two codes. A confirmed
refill uses `admit_near` and `load_near` without issuing a new invitation.
If the receiver first needs a newer membership list, the pending mailbox
answer can arrive during that check. The UI identifies the actual source.
The temporary waiting example starts after the mailbox's normal delivery retention period.
A new member joins without an attached copy, requests one through the mailbox and waits for
another local member to answer. While waiting it cannot claim a person.
After one minute, a personal device can opt to carry on with a recorded gap.
This grants no recovery privileges. Until the household row arrives, the UI
uses the local time zone and reads effective app choices separately from
the core. If someone enters a name against the empty roster, that device
remembers the new page ID. When its first full copy arrives a matching name
prompts a choice. Only an explicit merge by a grown-up combines pages, and
the merge can be undone.
The overdue example instead leaves an existing member offline while an uncollected bundle
expires. The member can load a local encrypted backup or carry on with a recorded gap. The
normal sync protocol keeps asking for a copy and merges it with subsequent edits.
Recovery uses the device’s stored key inside WASI. The recovery page checks membership,
the active person and Family Screen access before showing status or changing a key.
Another membership change invalidates an open prompt even within a single clock tick.
The browser exercises unlocking and printing with inert example words. Its local
unlock doesn’t perform system authentication or grant access to working credentials.
The encrypted automatic copy follows the 20-hour foreground interval and refreshes
on a key change. It lives separately from a hand-saved file, both inside the demo
image. The browser records a SHA-256 fingerprint for each downloaded demo backup in
that image. A picker supplies temporary bytes only. The local wrapper checks for a
matching export before asking the core to check the maker, current key and signature.
Loading merges the file through the core. Recovery can attach the same file and
keeps the enrolled device if the optional merge fails. This flow has no access to
system cloud folders, and a downloaded file alone cannot recover a cleared browser.
For a move the browser rechecks the person’s revision, membership version and selected
device owners at confirmation. The core rotates an existing recovery code as part of
removing a grown-up. Other moves make a code first. The final residence change uses the
same revision-checked person editor. If a later step fails the page describes what to
check before continuing.
A separate temporary example adds a real node member with its own device keys. It receives
encrypted changes and starts with no write permissions. For a personal device's photo searches,
imports and card kit originals, the core sends signed requests over an in-memory link. The
node verifier checks membership and nonces before sealing the example service's responses.
The service uses bundled photos and fixture metadata. Its address is fixed in WASI. The
static server never sees the catalog queries or device IDs. Selecting a library on one
device does not configure the others. A collection includes a synced JPEG proof that can
still be used when the example node is removed.

Personal copies can preview the core's reminder plan or opt into delivery in
the open tab. The tab compares successive household wall times and rechecks the
plan before presenting an alert. An optional browser permission also allows
alerts outside the tab. A worker scoped to `/local-reminders/` routes a click
back to the posting tab by client ID and a single-use token. It has no fetch
or push handler and never opens a household. Browsers without worker actions
keep the same controls in the tab. Closing the tab ends delivery. No advance
schedule is acknowledged to the core.

On a secure top-level page with a contact picker, adding a provider can
request the offered name, phone, email and postal address fields for one
contact after a tap. The browser presents the first of each for review and
discards late results on a device switch or navigation away. Using a
contact fills a draft. Saving still uses the provider editor and core.
Local examples and manual entry remain available without this capability.

Only fictional data belongs in this preview. The static server has no household endpoints. The app
offers examples for calendars, photos, weather and system integrations. Ask runs locally in a worker
with verified 0.8B or 2B weights. Each release has a separate local file, and the
browser can reuse a verified snapshot of its public tool definitions. On iPhone
and iPad the browser skips this snapshot and warmup, uses smaller prompt
batches and assembles temporary files from bounded chunks. A session storage
marker identifies the model size during a live turn so a restored tab can offer
Compact after an interruption. Each model can be discovered in local
storage without a server catalog. Switching and removing a file exclude
in-flight questions in all panes. The browser’s idle worker can be
released manually or between questions without deleting the saved file,
its startup cache or conversation history. A user opts into transfers
separately. The live chat
renders record cards from the core’s structured lookup responses. In the phone
layout each tool contributes a short activity row and **Sources** opens the cards.
Sam’s demo offers three questions. Each button selects a native oi-kit
recording by ID. The lake packing list substitutes for an unavailable
question when its own records still match. The app checks the relevant records
before offering each recording and while playing it. Playback uses the
same chat, cancellation, source cards and tool dispatch as a live turn.
Rust runs the recorded tool calls with their original arguments. A
recorded result can help select a matching row in the current results.
The grocery action requires confirmation mode and a fresh proposal.
The browser scales the original call durations and streams the recorded
answer at its token boundaries with approximate timing. The composer
always sends submitted text to live Ask after setup.
Both paths run [oi-kit in WebAssembly](../apps/web/agent/src/lib.rs).
A fresh `StateMachine` and `InferenceRunner` use the active household's
guidance and tool definitions for each turn. The browser provider gets
one completion at a time from Wllama or the selected recording. Only the
live provider uses model weights. The recording supplies the original
model's choices and answer, even though the tools run again locally.
The provider streams visible text to the UI while collecting complete
tool requests. A separate operation dispatches pending requests through
the browser's checked callback into the existing WASI store. Results
return to oi-kit before another model call. The two modules share no
linear memory. The agent has no database or direct write access. The
browser keeps turn state in memory and persists chats and actions through
the household core. It does not resume an interrupted model call.

The Rust bridge carries
ambiguous Household matches through the whole turn. As on native clients, Ask waits for
clarification before drafting a change to a tied record and requires review when
Auto Add could choose between similar records. Each personal device keeps
activity summaries and source cards for up to 20 turns in memory.
The computer-at-home example maps a reserved example address to the
verified browser model. It makes no network request to the address. A
single-word request checks the model without tools, a household prompt
or a chat. Success saves only the model choice for that device. Live
turns on this path use the core's computer prompt and the same personal
tool permissions. Recorded suggestions keep their original guidance.
In the separate temporary hub example, the asking device starts a job
with the core's signed, sealed hub request and polls by job ID. The local
node verifies membership, the signature and nonce, opens the request and
seals the reply. Its read-only tool list, guidance and lookups use the
hub's own synced store. The model worker runs in the same browser. Only
the sender can see or advance that job. The newest 20 answered turns live
in memory separately from personal chats. The next request carries up to
six earlier turns. Leaving Ask pauses polling. A closed tab or a reload
ends this example, including any unfinished work.
Optional speech workers in the browser can transcribe
a short recording and read a reply. The user reviews the transcript before submitting it.
One audio session owns the microphone or output. The voice stage and its
chat controls share this session. Losing visibility or switching devices
releases it. Speech packs live in private browser storage or in memory
for this tab. The app verifies each stored file before running it.
Read-aloud preferences stay with the personal device. No audio is
sent to the server or saved with the household. Production accounts, native key storage and connections
between separate browsers are outside this preview. The comparison gallery lives outside the client build.

## The core

The core is a library inside the app, not a server. The app calls it directly.

**One door for every change.** Whatever changes the household goes through the same steps:

1. It arrives as a save: an answer, an edit, a tick, a calendar change.
2. The core checks it: each value fits its column, and this kind of entry may set that line.
3. It records a log entry and its `change` rows.
4. It updates the tables.
5. It queues the entry for the mailbox.

**Reading and saving.** A screen reads with ordinary queries. It changes things with one call, save, which takes
a list: a whole new row, several columns of one row, or many rows across tables. One save is one log entry. The
tables and the `change` rows are written together or not at all, because they're in the same file. A save
records only what changed, and a group that changed (a to-do's timing, an event's time) is written whole.
Anything not yet delivered to the mailbox is marked unsent and tried again.

**Concurrent handles.** A write transaction takes the SQLite writer slot before
reading its conditions and delivery token. A second writer waits up to five
seconds. A read-only snapshot is deferred, so it can still run alongside a
writer in WAL mode. Neither model inference nor a mailbox request holds a
database transaction open. A native action carries the device, household,
role, person and the revisions selecting this actor and screen into the
transaction. The store compares them again with the writer held. A switch
away and back, including an Undo, invalidates an earlier action. The command
adapter still checks the target and the store still enforces write limits.
A native transfer allows local edits while it waits for a mailbox response.
During a long collect it also yields to one waiting edit between committed
entries and checks access again before resuming. The cursor moves only
after a complete bundle. Restarting from the old cursor deduplicates
entries already committed.

**Dependent edits.** A browser form that needs the result of one save to make another
uses [`edit_group`](../crates/core/src/save.rs) on one device. Each save or Undo uses a
SQLite savepoint inside one transaction. A failed group leaves no entries, local delivery
tokens or calendar intents to send. Successful groups keep ordinary V1 entries, which may
reach another copy in different sync rounds. See the [client feature guide](clients.md).

**Changes from another device** are checked for a signature from a device on the member list and a sound
shape, never against this device's own tables, then go through steps 3 and 4. An entry that needs a newer
version of the rules than this device knows is held whole and applied after an update.

**Tables are described, not hand-written one by one.** Each table is described once: its columns, their types,
what they point at, which columns travel as a group. The door checks and applies a change to whichever table it
names. That's what lets an add-on's tables work later with no new code in the door.

**Views for reading.** From the same descriptions the core can make a read-only view for each kind of entity
other than "other", named after the kind's id, so a furnace can be read as one plain table with its filter size
and fuel as columns. The views aren't part of the first build.

**What the core works out,** fresh on each device and never sent:

- each date a repeating event falls on;
- when each to-do is due and when it starts showing;
- what to notify, and when.

A person's birthday is different: it makes a yearly event, which is saved and sent like any other
([What Homefellow works out](rules.md)).

**No model in the core's ordinary work.** Everything above is code. The only part that calls a model is Ask.

## Today on personal devices and Family Screen

The Rust core resolves `today_board` for each device. It owns presets, card availability and the saved
order, styles and sizes. Both mobile clients save through `set_today_board`. Changing the window's
shape only affects how the cards fit together. The sticky note is local display text and is scoped by
device and display context.

Native and browser sessions use the same Family Screen projection and action checks in
`crates/commands/src/family_screen.rs` before consulting any recorded result. A screen reads names
and faces, the household's basic display settings and its own available controls. It can discover
the household's current hub for its resting album without reading the membership roster. Native
weather uses the household's coarse city coordinates. The browser's example needs only a label.
Device sync continues in the background. The signed role still governs attribution and when the
grown-up code is needed.

SwiftUI and Compose each use one native grid and set of cards for phones, tablets and Family Screen.
A personal board uses the existing agenda and personal to-do models, with a small adapter to the card
display types. A Family Screen uses its existing filtered snapshot and action handlers, including the
grown-up code where required. It never starts a personal Today controller to populate the board.
See [Today](app.md#8-today) and [the layout decision](adr/006-unified-bento-today.md).

## Setup and device layouts

The mobile apps keep an unfinished household draft on the device. The existing creation and membership
commands save the household. Starting apps are set through the household app command. A device joining
an existing home skips these defaults. First-week suggestions are device preferences scoped to the
current membership. Calendar ownership and visibility use the calendar connection commands.

Each native personal layout uses available width and text size to decide whether an index and its
selection can share the screen. The Family Screen continues to use its own filtered data and actions.
Its awake pages share a header and clock. Personal Ask and its voice session stay out of this layout.

The iOS and Mac targets share the SwiftUI voice orb and caption formatting. Compose draws the Android
orb from the same turn phases. The active voice stage and the written conversation use one Ask session.

## The iPhone app

- **Screens** in SwiftUI: Today, Home, Ask, Settings and setup.
- **Calendars** through iOS's own calendar access. One permission covers every account on the phone, with no
  passwords.
- **Notifications** scheduled ahead on the phone, so they fire with no signal.
- **The device's two keys** in the Keychain, marked as never leaving this device.
- **Catching up in the background** when the mailbox's notification wakes it.

## The macOS app

A native macOS 15+ SwiftUI app in `apps/macos/` that compiles the same Rust core (`crates/ffi` built for `aarch64-apple-darwin` or `x86_64-apple-darwin` without `FileKeyStore`), directly shares the cross-platform Swift core layer (`apps/ios/Core/`), Ask FFI models/calls (`AskModels.swift`, `AskCalls.swift`), `InviteLink.swift`, and bundled design/list assets (`assets/`).

- **Native Mac shell** with a folding navigation column, the app picker shared with iPad
  (`apps/ios/App/AppPicker.swift`), a native Settings window, menu bar commands and
  `homefellow://` URL handling. The Mac and personal tablets keep two favorites in local preferences.
  [The shell](app.md#the-shell) describes how each window arranges the places it can open.
- **Calendars & Keychain:** Uses macOS EventKit (`PhoneCalendars` / `CalendarReader`) and macOS Security Keychain (`KeychainStore`) through the shared Swift core.
- **Pairing & Backups:** Supports Side-by-Side QR pairing over iroh (`NearReceiver` / `NearSender`), one-time invite links, 24-word recovery, and encrypted `.hfbackup` export via `NSSavePanel`.
- **Build & test (on macOS):** `apps/macos/build.sh` (or `--debug-only`) builds the Rust XCFramework, generates `Homefellow.xcodeproj` via XcodeGen, compiles Debug + Release, and verifies `KeychainStore` is present and `FileKeyStore` is absent.

## The Android app

The same Rust core, built for Android under a Kotlin + Jetpack Compose app in `apps/android/`. It supports both
personal devices (phones and tablets: setup, Today, Week/Month calendar, Home, Lists, Chores, Ask, and Settings)
and the shared **Family Screen** layout ([How the app looks and works](app.md), 22 to 24), shown when the device's
setting is on and always on a shared device.

| Part | How |
|---|---|
| **Screens** | Jetpack Compose with Material 3. Adaptive layouts for phones and tablets, sharing design tokens and assets (`assets/`) with the iOS app |
| **The family screen** | Compose, scaled from the 13" landscape layout down to 10" tablets and portrait. Gloock, Onest, paintings, faces, and pick lists come from the shared `assets/` directory. Keeps the screen on, hides system bars, dims at night, and offers Android app pinning |
| **Into the core** | The same `crates/ffi` used by iOS: UniFFI generates Kotlin bindings calling `libhomefellow_ffi.so` via JNA (5.19+, 16 KB page aligned). Single JSON `command` surface plus `Keychain` and `Transport` callbacks |
| **The library** | `libhomefellow_ffi.so` for `arm64-v8a` and `x86_64` (with `ask-local` on-device `llama.cpp` + `libc++_shared.so`) and `armeabi-v7a` (with `ask-agent` for remote/home models without `llama.cpp`), built for API 23 with LTO and size optimization by `apps/android/scripts/build-core.sh` |
| **The device's keys** | Files in the app's no-backup folder, each sealed with AES-256-GCM by a non-exportable Android Keystore key, with the item name bound as associated data |
| **The mailbox's HTTPS** | Android's `HttpURLConnection`, no redirects followed. Release builds refuse any mailbox that isn't `https://` |
| **Side-by-side joining** | Shared `crates/near` (`hfnear2:` QR over iroh with `https://relay.homefellow.org` fallback), plus CameraX + ZXing live QR scanning with zero Google Play Services dependency |
| **Which Android** | `minSdk = 23` (Android 6) in code so picture frames stay possible; Android 11+ (API 30+) is supported. Targets API 36 |

Checks:
- `cd apps/android && ./gradlew :app:testDebugUnitTest` — pure JVM unit tests (runs without rebuilding native `.so` libraries when UniFFI bindings are present).
- `apps/android/scripts/test-device.sh` — instrumented tests on an emulator/device with the real native library and a local mailbox.
- `apps/android/scripts/screen-shots.sh` — captures Family Screen screenshots in landscape and portrait against a local mailbox.
- `apps/android/scripts/interop.sh` and `apps/android/scripts/near-interop.sh` — cross-platform iOS ↔ Android sync and iroh reverse-joining tests (using `apps/android/interop/ios-driver`).

## The mailbox

A few requests, listed in [How devices stay in step](sync.md) and exactly in [The exact formats](formats.md).

- **It keeps the member list:** each device, its two public keys, whether it's an adult's, and whether it's been
  removed. It takes joining and removing one at a time.
- **It stores sealed bundles,** gives each the next number, stamps the time it came, and hands back everything
  after a number, in order. The hosted service normally retains bundles for three days after all devices acknowledge them, up to 30 days in total. See [retention and recovery](sync.md).
- **It stores sealed files,** such as photos, and the household keys sealed to each device.
- **It checks** each request's signature, that the device is on the member list, which household key sealed a
  bundle, and sizes. It refuses a bundle sealed with an old key. It never opens anything.
- **It sends a notification with nothing in it** when a bundle arrives.

- **What's in the core and what isn't.** The half that talks to a mailbox (sealing, sending, collecting, checking
  numbers) is in the core, because every device needs it. The mailbox itself is a separate, small service.
- A family can use the hosted service, self-host the mailbox, or use
  [the mailbox in a home node](home-node.md#the-mailbox-in-the-hub).
  A home node also holds a member copy. Background wake delivery is optional.

## Ask

Ask can look up household information and propose changes. The model chooses tools using the question, guidance
and context. Code validates structured tool calls. It never interprets the person's wording to choose a tool or
rewrites an answer to make a change.

**Changes.** Five tools in [the proposal engine](../crates/core/src/ask/proposals.rs) cover calendar events
(`calendar_write`), to-dos, chores and rewards (`todo_write`), shared lists (`list_write`), home details and notes
(`home_write`), and the address book and holiday cards (`contact_write`). A shared Family Screen receives no write
tools. On personal devices, each proposed change has a card in the local chat. The default, `confirm_all`, requires
approval for every change. With `auto_add`, the shared Rust policy still requires approval to create any
calendar event, edit a record or remove information. A calendar override cannot bypass this rule. A proposed
time can be valid even when the model guessed it. The card shows the date and time or the days covered.
Only confirmation saves the event and queues it for sync.

A detail counts as new only when its key is absent on that entity. A holiday card counts as new only for a
year without a card on that contact. Even with **Auto-apply additions** enabled,
a new detail, note or provider link needs review when a targeted pet, vehicle, appliance or
provider shares its kind with another current record. This also applies when the model supplied
an exact name.

The [Household search](../crates/core/src/search.rs) reads current rows, known public labels
and live provider links from the local store. It compares normalized words, prefixes and minor
spelling variations. The picker and Ask share exact aliases, qualified labels and relationship
matches. On personal lookups, qualified provider labels can include a current linked
subject, with or without the provider’s coverage or specialty. The whole label must match.
A collision with a literal record name remains ambiguous. A page lookup keeps the
supplied qualifiers. A Household write needs a unique match
without guessing from a prefix or typo. The proposed target must also win the page lookup for
the same input on the same snapshot. A different or tied result stops the proposal.
Guided setup and calendar subject resolution retain their
own narrower vocabulary. No separate index, embedding service or sync format is required.

A generic kind such as “fridge” matches all current fridges equally, including one named
“The fridge”. When the best matches tie, the page tool offers up to five choices, flags
additional matches and omits the full page and single-record link. On personal devices,
choices can include room, model, year, coverage, practitioner, linked names and labels for
missing equipment facts such as registration expiry. Keyword search can return the same
choices alongside calendar results. A to-do for one car cannot identify which car was meant.

When a page, name or keyword lookup returns tied Household matches, Ask keeps their IDs in
local turn state. The proposal engine blocks Household drafts for those records for the rest
of that turn, including matches beyond the five shown. A new user turn can identify a
specific record. An unresolved provider link subject cannot stand for the whole household.
Linking a provider proposed in the same turn requires a unique match on the normalized
name among provider drafts.

Built-in columns such as model are edited through `update_entity`. A conflicting custom detail cannot replace
the saved column in the lookup. On appliances, Ask resolves installation date and year keys
such as `install_year` to `appliance.installed` before deciding whether approval is required.
An installation correction always needs approval. A lookup describes an age range as an
estimate. Cards and lookup results use display labels, and a follow-up using a unique
formatted custom label addresses its original saved key.

Household proposals validate typed values before presentation. Invalid field objects cannot fall
back to a partial save. Oil change interval and frequency target the existing time preference.
The tool accepts a single duration such as `6 months`, `Every month` or `P90D`. It preserves
the unit in storage. Approval, page and history use readable wording. Distances and mixed units
are refused for that field. Fuel type refers to vehicle powertrain or applicable appliance fuel.
The card can include a linked subject, coverage, year or room so the person can verify the target.

For changes to record fields, marking an item gone and writing notes, Ask retains the
original subject and the version of the resolved record. Approval repeats the unique
lookup and checks the version. A stale or ambiguous draft needs a fresh proposal.
A note update or removal requires one visible match. The optional `match_text`
argument selects a literal substring of the original, ignoring case. The replacement
text never selects a note. Approval checks the note ID and version too. Card edits
cannot override IDs or version checks. The name shown on a new record’s card and
the saved name must agree. Edited note text also replaces the corresponding card text.

Household editors read opaque versions derived from the winning log entries for
the entity, kind-specific fields and alternate names. Each note and service record has a separate version.
The reader takes one SQLite snapshot of the values and their versions.
A guarded save checks the version inside the write transaction after retry detection.
Devices still reconcile edits made independently while offline through the usual
per-field sync rules.

Each chat and the choices of model and automatic additions belong to one person,
device, role and household. Reassigning a device leaves the previous owner's chats
private. [Schema 5](compatibility.md#personal-history-on-upgrade) preserves earlier
data and prevents a downgrade from crossing that boundary.

Each card saves all its changes in one household entry with Ask provenance. Undo reverses that entry across
devices. Cancelling a draft only updates the local chat. A synchronous step of the native agent uses one local edit group. It commits
an automatic addition and the conversation checkpoint containing its Undo card
together. A process exit between them rolls back the step. Resume from the
previous checkpoint without repeating earlier tools. The model runs in the
background outside the transaction. Stopping an answer keeps the cards for saved additions
and discards unconfirmed drafts. The apps refresh the household, replan reminders and schedule sync after an
automatic addition, including when the person stops the answer.

Ask checks the complete start and end values before showing a calendar card and again when applying it.
An all-day event uses dates, a timed event uses local times, and the end cannot precede the start.
A malformed time cannot turn into an all-day event or silently take the default end.
The card and its editor show the last day on the calendar. Rust translates an edited
last day to the stored range once, when the person confirms the card.

Before proposing a to-do addition or update, Ask resolves a supplied assignee
to one active person. An omitted assignee is allowed. A due date must match
a complete day value. Conflicting values, ambiguous people and malformed dates
require clarification before a proposal can be saved, even with Auto Add on.
Each named subject of a new to-do must also resolve.

A calendar move keeps the event's time zone and repeat rule, and keeps its duration when the end is omitted.
A supplied match date must match the event. Ask supports whole-series changes to repeating events and labels
them on the card. It declines a request targeting one occurrence and refuses a saved draft if the repeat rule
has changed since the card was made. See [ADR 008](adr/008-ask-v1-agent-tooling.md).

**Limits and safeguards**

- A question gets up to eight model calls, eight lookups and three tool calls per round. Each call has a deadline
  of 90 seconds at an address or five minutes on the device. The whole question has ten minutes. The oldest
  lookup answers are shortened first as the conversation fills the model's context.
- **An answer cut off** at the token limit is asked for once more, more briefly, and never recorded as an answer;
  words that never stop are cut off, and so is an answer that goes round (the last 60–192 bytes looping three times in succession after the last `</think>`, seen as
  it streams). Twice, and the person sees "That answer ran too long" with Try again, never the repeated words. On the
  device a call may write 300 tokens after its thinking: past that, a small model whose thinking was capped is
  thinking aloud.
- **A repeated call** (the same tool with the same arguments, or a third call about the same name) is answered with
  a note instead of being run again, unless the conversation had to be shortened.
- **What's shown** is the model’s answer outside its thinking markers (`<think>`). Retain formatting and repeated lines, including the same item under different headings.
- **The tools match names as whole words** in titles, places and notes ("Nora" in "Nora dentist cleaning", never in
  "Noralee"), and widen their own span when they find nothing. Which words to look for, and other words for the
  same thing, are the model's to give.

**The native agent runs inside the core.** Goose publishes its agent as a library (`oi-kit`) that runs in
the same program as the app, with no separate process. That's what a phone needs, since a phone app can't start
another program. Our loop advances one step at a time and keeps the turn's state in this device's database, which
suits a phone that may be put to sleep mid-answer.

- The library is young and still changing. We adopt it early on purpose, report what we find, and send fixes
  back to the project.
- What's ours is small and stays ours whichever agent runs: the tools, the guidance, and the tests.

The native agent, the browser agent and the hub get their argument schemas
from `crates/core/src/ask/tools.rs`. The hub has eight read tools. Personal
sessions also get the five proposal tools. The browser adapter asks the core
for the system prompt and tool definitions together, with the current device
person and screen settings.

`ask/turn.rs` keeps the lookup receipts, ambiguous pages and proposals
for one question. The native and browser agents pass structured
tool names and arguments to this code. It checks the target, suppresses
duplicate actions and sends eligible automatic additions through the
existing atomic save. The browser passes the result back to oi-kit for the next step.
Each adapter manages its own provider, identifiers and deadlines.
The original native cache keys still hold interrupted turns.

**The lookup tools** (`crates/core/src/lookups.rs`, `LOOKUPS`) are plain functions in the core. Each answers in JSON of at
most about 400 tokens, with every date's weekday beside it, and each empty answer says what it searched and which
tool to try next. Calendar results shorten long invitation previews before dropping appointments to fit.

| Tool | Arguments | Answers |
|---|---|---|
| `entity_page` | `name`: a name or what it is ("Biscuit", "the vet") | Everything about one person, pet, car, appliance or someone who helps: details, who helps them, notes, to-dos, coming events (tagged for them or naming them), and close matches. Local lookups include one record per job in `recent_maintenance` or `recent_care` (up to 16, with date and distance when known). If a job has both dated and undated records, `also_undated` qualifies the latest dated result. These summaries exclude record ids and visit notes. Lookups without private data omit them entirely |
| `whats_on` | `when` (today, tomorrow, a weekday, this weekend, this week, next week, or YYYY-MM-DD), `who` (a name) | The events and the to-dos due in those days, optionally only someone's; with no events for them, it looks over the past month and the next three and says so |
| `todos` | `which` (`due_soon`, or every open one), `about` (a name) | Open to-dos, optionally only those about someone or something (tagged, naming them, or timed from their events) |
| `last_done` | `what` ("Biscuit grooming") | Recorded visits (`recorded_work`) for a uniquely identified subject and job, reminder ticks and due dates, or a matching note. When shown together, `last_ticked` describes only the reminder. A visit never ticks it. The visit follows the same privacy and partial-date rules as `entity_page`. A request without private access omits visit evidence and related clarifications entirely |
| `lists` | `list`, `include_ticked` | The shared lists, or the items on one list with recently ticked items if requested |
| `search` | `words`: names and things, and other words for the same thing | The calendar from a month back to three ahead, the open to-dos, notes and shared lists, for those words: what matches all of them first, failing that what matches any; it says what it searched |
| `history` | `name`, `field` | Every value one detail has had, with who set it and when |
| `address_book` | `query` ("Millers"), `tag`, `year` (YYYY), `missing_address` (yes) | The family's address book: each household's address, phone, email, tags and, with a year, that year's card (on the list, sent, received) and the year's totals; with a year and no query, only that year's card list. A query's words match whole, a slip or a plural's letter allowed. Refused on a family screen |

The local trail counts a matching note as one result. It opens the record
that supplied the note if that record is still active. Identity and row
counts stay out of the model's answer. A page and a work lookup for the
same record remain separate chips. An unresolved family relationship such
as “parents” asks for names in both `whats_on` and `todos`. “Adults” selects
the recorded role.

**The guidance** gives the model today's date, upcoming weekdays and the household's names. It asks the model
to look up facts, use the tools to propose changes and say when it cannot find something. Earlier turns travel
with the question. The tools and guidance reflect the device's access to household information.

**The model** is matched to each device's platform and memory from `assets/lists/models.json`. Homefellow ships
RAM-tiered V1 fine-tuned Qwen3.5 GGUFs from the configured model host, with exact byte-length and SHA-256
verification before use. [V1 packaging](releases.md#preparing-the-five-v1-downloads) stores the projections
separately for the embedded inference library.

- **3–4 GB phones (2.5 GB+ floor):** **Homefellow Ask 0.8B** (`Q4_K_M`, about 535 MB, non-thinking)
- **6 GB phones and tablets (5 GB+ floor):** **Homefellow Ask 2B** (`Q4_K_M`, about 1.3 GB, adaptive thinking)
- **8 GB phones and 8 GB iPads (6.5 GB+ floor, iOS & Android):** **Homefellow Ask 4B Compact** (`IQ3_XS`, about 2.1 GB, adaptive thinking)
- **8 GB Macs, 12 GB+ Android phones, and 16 GB iPads (8.5 GB+ floor):** **Homefellow Ask 4B** (`Q5_K_M`, about 3.1 GB, adaptive thinking)
- **16 GB+ Apple Silicon Macs (12 GB+ floor):** **Homefellow Ask 9B** (`Q4_K_M`, about 5.7 GB, adaptive thinking), with **Qwen3.5-27B** (~16.7 GB, direct HTTPS from Hugging Face) available as an opt-in general model on 32 GB+ Macs.

As soon as a phone or tablet has a household, its recommended model (4 GB or smaller) downloads by itself on Wi-Fi
only, not in Low Data Mode, leaving at least 2 GB free, in a background download that carries on with the app closed
and resumes after a break. Models larger than 4 GB wait for one click to start rather than downloading automatically
on launch. When a model is here it is checked against its checksum, kept out of backups, becomes what Ask uses, and is
loaded while the app is in front.

The Ask tab has nothing to choose: it opens on the chat. Until the model is ready, one quiet line says how it's going
("Getting Ask ready… 310 of 535 MB", "Waiting for Wi-Fi", "Not enough room on this iPhone: free up 1.2 GB"), and a
question asked meanwhile is kept and answered as soon as it's ready. A phone with too little memory for any model is
told so, with a way to Settings.

Everything about how Ask answers is in Settings, under **Ask uses**: the models this device can run (the recommended
tier marked first, plus smaller/larger options that fit), "Keep Ask ready on this iPhone" (on by default for models
<= 4 GB; Remove download turns it off, so nothing comes back by itself), and **a model at an address**: a computer at
home or a private service, for families who want a stronger model. A household that points Ask at an address gets no
download.

**Ready before the first question.** The model gets ready in the background when its download finishes with the app
in front, when the Ask tab opens, and when an address is saved and tested: the model on the device is loaded and kept
loaded (the library reads every call afresh, so loading is what can be saved); a model at an address reads the guidance and tools
twice, with two different last lines, since Ollama keeps a shared prefix only once two prompts have shared it. A
question stops a warm-up still running rather than waiting behind it.

**On an iPhone, a model on the device runs only while the app is open.** That's fine for Ask, where someone is
waiting for the answer. iOS refuses the graphics processor to an app in the background, so going there stops any call
running, leaves its question waiting and lets the model go; on return the chat says "Paused while Homefellow was in
the background", with Carry on. Otherwise the model stays loaded between calls and questions: the library drops a
model once nothing holds its provider, so the core keeps one provider for the device, released on a low-memory warning
and in the background.

**Thinking, on the device.** The model catalog identifies which models support thinking. Settings → Ask uses
offers Off, Short and Full for those models. The choice is local to this device and applies across questions.

**Who is asking, and the family at a glance.** The guidance identifies this device’s person
and describes each family member using only recorded facts. When several pets, vehicles,
appliances or providers share a known kind, the guidance gives a count with a prompt to clarify. Custom items keep their names. The small on-device model uses
short guidance with fictional examples in `guidance_small.txt`. A model at an address keeps
the full guidance.

A provider’s role in the directory describes the contact. To answer who looks after a particular
person, pet or thing, the small model is asked to check that subject’s `entity_page`. The tool
reports when the record has no linked provider. A household job alone says nothing about which
individuals use that provider. When shortening a long page, the tool retains at least one
recorded link in each direction or reports that the result was too long to show.

**A day tool.** `whats_on` takes a day or a few days as people say them (today, tomorrow, a weekday, this weekend,
this week, next week, a date) and an optional name, and gives that span's events and the to-dos due then, each date
with its weekday. It replaced `events_between` for every model: on set A (42 basic questions) a small model got more
right with it.

**The people and things come with what they are** ("Nora (child)", "Biscuit (dog)", "Paws & Claws (vet)"), and the
guidance says everything about the home is in those details or the lookups, so "how many kids do I have" needs no
lookup. Before, with bare names, the small model said every time that no tool could count children.

**Each call reads only what's new.** The library made a fresh context for each call and read the whole prompt,
1,700 to 3,000 tokens (2.4 to 4 s on the phone). It now keeps llama.cpp's exact state where the guidance and tools
end and where the conversation so far ends, and a call restores the longest that begins its prompt: within a question
a call reads only the lookup's answer, and a new question only its own words (on a desktop CPU, 5.7 s became 0.2
to 1.0 s; on an A16 iPhone, 2.2 s became 0.17 s). The warm-up reads the guidance and tools as a
question would, so the first question after launch starts from them too; the guidance's state is kept apart from
conversations', so a warm-up or another chat never pushes it out.

**Each lookup is reported as it starts.** When the model asks for lookups, one step reports them as under way
(with what each is about, as far as a name finds it) and the next runs them; each ended lookup carries its arguments,
time and rows for "Show Ask's working". The app draws a chip for each as it starts, breathing until it ends. A chat's
summary carries who and what it was about (from what its lookups found) and its questions, for the chats drawer.

**Honest progress.** While a model on the device works, the line under the question says what it's doing, from the
library's own counters: "Getting ready…" while it loads, "Reading your home's details… 40%" while it reads the prompt
("Reading what it found…" after lookups), "Thinking… 240 tokens", "Choosing what to look up…", then the words. A model
at an address says what it's looking at. An answer that ran out of time, ran too long or gave up offers Try again.

**Ask's log** (`ask-log.jsonl`, beside the models folder; at most 256 KB, the older half dropped past it): a line
per model call with the model and its file size, whether it was already loaded and the load time, how long llama.cpp's
backends took to start, GPU layers asked for and offloaded (llama.cpp's own lines), threads, context and batch,
prompt tokens and how many were evaluated, prompt and generation time and rates, thinking and visible tokens, the time
to the first token and how the call ended; and the app's lines at each question's start and end, with the phone's
model, its memory and what's free, Low Power Mode and its temperature. Counts and short words only: the core refuses
any line from the app that isn't flat numbers, flags and words of 64 characters at most, so no question, answer or
name gets in. Settings → About → For testing shares it, shows a line of timings under each answer, and runs **Ask's
speed check**: three fixed questions against a small built-in household, for each model on the phone, as shipped and
with thinking off, its table written to the log.

**The library is patched** (`vendor/oi-kit-local-inference`, through `[patch.crates-io]`; `HOMEFELLOW.md` there says
what and why): the probe behind the progress and the log, llama.cpp's timings switched on, and its log captured.

## How the repository is laid out

```text
apps/ios/              iOS & iPadOS app (SwiftUI, XcodeGen, Keychain, EventKit, Family Screen)
apps/macos/            native Mac app, sharing the Apple core bindings
apps/web/              browser client for development and demos, WASI bridge and tests
apps/android/          Android app (Kotlin, Jetpack Compose, Gradle, Keystore, Family Screen)
assets/                shared design assets (fonts/, paintings/, faces/) and pick lists (lists/)
crates/protocol/       wire formats as code: values, ids, HLC clock, keys, bundles
crates/core/           shared Rust library: tables, commit door, sync, calendar, to-dos, lists, chores, Ask
crates/near/           direct device-to-device pairing and transfer over iroh
crates/commands/       V1 JSON commands and delivery shared by native clients and the browser
crates/ffi/            UniFFI bridge exposing crates/core and crates/near to Swift and Kotlin
crates/mailbox/        mailbox rules and standalone HTTP server
crates/mailbox-client/ blocking HTTP/HTTPS client for the mailbox
crates/wake-client/    wake relay wire types and ringing client
crates/sim/            multi-device convergence and rough-network simulation tests
crates/cli/            command-line device for testing and scripting
services/mailbox/      blind E2EE mailbox Worker (Cloudflare Durable Objects + R2)
services/wake/         zero-content wake relay Worker (APNs / FCM)
services/relay/        zero-log iroh-relay systemd setup and transfer budget guard
tools/harness/         iOS simulator build, test, screenshot harness, and local mailbox runner
vendor/                minimal local patch to oi-kit-local-inference
docs/                  current design, decision records and background measurements
```

## Tests

- **Scripted Ask.** Routine checks use a scripted model. Real-model qualification runs separately.
- **Several copies in one test.** The important tests make two or three copies of a household, change each
  separately, pass the changes around in every order, and check that every copy ends up identical.
- **Feedback while editing.** `scripts/test.sh focus` selects checks for a change.
  The [household rehearsal](environments.md) runs several clients as independent
  processes. The full workspace, installed devices and release checks take longer.
