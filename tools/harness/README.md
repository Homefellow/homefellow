# The harness

Scripts run from a Linux build host to build and test the iOS/iPadOS app (`apps/ios`) on a Mac over SSH, run a
local mailbox server, and inspect commands against the core.

## One household across processes

Run from the checkout root on Linux or macOS with Rust and Python 3. These commands use
the debug binaries under `${CARGO_TARGET_DIR:-target}`. The Python tests can run before the build.

```sh
python3 -IB tools/harness/test_mixed.py
cargo build --locked -p homefellow-cli -p homefellow-mailbox
python3 -IB tools/harness/mixed.py
```

[The mixed rehearsal](mixed.py) starts a private loopback mailbox and three independent
CLI sessions with separate databases, identities and key folders. Only the built-in Rivera
family and two repository JPEGs are used. It needs no accounts, device selection, hosted
address or model. It deletes its temporary directory on exit. The CLI stores test keys
as files, so keep scratch private and never upload the directories.

Sam's phone and Jo's tablet go offline while Sam's replacement edits the grocery list.
The phone reopens offline. After the mailbox accepts its task, the driver kills the sender
before the reply and checks delivery on the replacement. Jo returns last. The driver checks
a repeated save ID, original authors, exact photo bytes, Family Screen refusals through
restart, restored access and both authors' Undo results. It compares the final records and
membership hashes after reopening every copy and requires empty queues. Each run prints
input digests and step names. Keep the commit, build command, output and exit status
together. Reproduce a failed step by rerunning the same inputs from the beginning.
Keys, device IDs and port numbers are fresh each time.

### Spent stars on two devices

The quick and extended runs use the [same three-star example](stars.json) as the
Rust simulator and browser core. A child earns a reward and spends it before a
profile merge. While one copy is offline, the other merges the children and
retries the delivery. Both copies must agree after reconnecting, refusing the
old approval and undoing the merge. Check the child and family totals separately.

To exercise an older rules-1 reader, verify the retained writer and candidate
hashes against their build records first. Use fresh, disposable data only.

```sh
python3 -IB tools/harness/stars.py --previous "$earlier_cli" --candidate "$cli" --peer "$cli" --mailbox "$mailbox"
```

For a dedicated, empty Android emulator, set `ANDROID_SERIAL`, add
`--avd hf_NAME`, and supply matching debug APKs for the previous and candidate
builds. The peer and mailbox remain host binaries. The emulator receives the
same commands through the installed debug interface. This exercises the core
and storage. Keep the separate UI and physical-device checks.

### Retained versions

Run once for each supported previous and oldest CLI using the retained SHA-256 from its
release record. Use a compatible V1 binary with the scenario's commands. A missing pin,
a mismatch or a byte-identical candidate fails. The original phone updates offline, the
tablet joins it on the old build and then updates in place. The replacement always runs
the candidate. Supply an explicit `--mailbox` binary to repeat against a retained service.

```sh
debug=${CARGO_TARGET_DIR:-target}/debug
candidate=$debug/homefellow-cli
box=$debug/homefellow-mailbox
python3 -IB tools/harness/mixed.py --previous "$previous" --previous-sha256 "$previous_sha256" &&
python3 -IB tools/harness/upgrade.py --previous "$previous" --candidate "$candidate" \
  --peer "$previous" --mailbox "$box" &&
python3 -IB tools/harness/recovery.py --previous "$previous" --candidate "$candidate" --mailbox "$box"
```

Use trusted local executables only and compare every printed digest to the release record.
[Upgrade](upgrade.py) also tests service records and retained files with an older peer.
Use `--refuse-downgrade` for a known schema boundary or `--compatible-rollback` only for
a proven compatible pair. [Recovery](recovery.py) exercises partial and complete backups
after loss of the original phone. Before a release exists, label any earlier development
binary as a rehearsal baseline. CLI results cannot qualify signed installed or physical devices.

### Scripted calendar and Home Node

```sh
cargo build --locked -p homefellow-cli -p homefellow-mailbox -p homefellow-node --features homefellow-ffi/ask-agent
python3 -IB tools/harness/mixed.py --node "${CARGO_TARGET_DIR:-target}/debug/homefellow-node" --ask
```

The two switches work independently and can accompany a pinned previous CLI.
`--ask` uses [the scripted local model](ask_cards.py) on the candidate. With Auto Add
enabled, a grooming appointment still needs review. The driver reopens the pending card,
confirms, replays after another restart and undoes it from the original phone. It checks
all three agendas and the other clients' chat privacy. No weights are downloaded.

`--node` takes the path to a debug or packaged Node executable. The driver makes a
fresh master key and configuration under the temporary directory with the console and
backups disabled. The Node joins without adult status or write grants. Three cold starts
compare tasks, completions, attribution and Undo links against Sam's database using
read-only SQLite connections. Run this option on a dedicated runner. The Node's
`join` command accepts its disposable one-use invite as a process argument.

### Guided native handoff

On a dedicated lab host, append `--guided` to either mixed command in a private terminal.
This adds native peers to the **same** household after the automated checks. The driver
does no device discovery, installation, forwarding or resets. Use only a fresh iPhone
simulator, a disposable Android tablet emulator and a separate Mac test account with
isolated debug builds. Record their revisions, package digests and versions separately.
Use fictional device names, no personal accounts, no shared clipboard or calendar sync,
and restrict network access to the test services. Require debug builds that accept the
loopback invite. Stop if any copy is already set up or points at a hosted service.

1. At the first prompt expose only the printed port on the same loopback port for each
   client. Use a loopback-only SSH reverse forward to the build Mac when remote and
   `adb -s "$ANDROID_SERIAL" reverse --no-rebind "tcp:$port" "tcp:$port"` for the verified
   test emulator. Never replace an existing mapping. Type `ok` only after each requested
   observation passes.
2. Use **Paste invite** with the temporary code file on the simulator. Choose Sam.
   Invite Android and Mac separately as Jo, then check both images. Keep codes out of
   logs and clear the disposable clipboards. Confirm private list access before the driver
   changes the tablet layout, absence after a restart and access again after recall.
3. Disconnect the simulator, save the specified task and restart offline. For an upgrade,
   install the retained candidate over the earlier debug build on that simulator before
   reopening. Preserve data and the signing identity. Stop the simulator app after the
   offline check. If the Mac shares the forward, restore it now. Verify the Mac edit on
   Android before relaunching the simulator app. The CLI checks the three new member
   types and owners, both task origins, and Sam's Undo from another device. Confirm the
   final UI on every app.
4. Interrupt on any mismatch. Close the test apps, remove only these port forwards and
   dispose of the isolated copies on success or failure. Keep UI observations separate
   from the CLI result. The harness cannot identify an installed binary from its device type
   or prove what appeared on screen.

## What the Apple harness needs

- `ssh` to a build Mac with key auth. The Mac needs Xcode, Rust in `~/.cargo/bin` with the `aarch64-apple-ios`
  and `aarch64-apple-ios-sim` targets, and XcodeGen in `/opt/homebrew/bin`.
- Python 3 on this machine (standard library only), and Rust in `~/.cargo/bin`.

| Variable | Default | What it is |
|---|---|---|
| `HOMEFELLOW_IOS_HOST` | required | SSH host for the build Mac |
| `HOMEFELLOW_IOS_DIR` | `Development/homefellow-app-build` | The project's folder on the Mac, under its home folder |
| `HOMEFELLOW_HARNESS_ADDR` | auto-detected via `tailscale ip -4` | This machine's address as the simulators see it; the local mailbox listens there |
| `HOMEFELLOW_VOICE_LOCAL` | `0` | Set to `1` to include local speech in builds for simulators and real devices |

The Apple build scripts use [one source mirror](apple_sync.py) with
[shared rsync exclusions](apple-sync.exclude). Give each checkout its own relative
directory under the remote home. The mirror deletes stale source files there.
It compares content and lets changed files acquire a new modification time on the
Mac so two edits in one second reach the incremental compiler. Private training and benchmark
directories, local credentials, GGUFs and Android build outputs stay off the build Mac.

### Reading the iOS journey diagnostics

In a full iPhone run, look for `bookmark` records during
`testSavedVehicleReturnsToItsAreaAndKeepsBookmark`. A tap marks a request.
Compare the last XCTest activity with elapsed time since the case began. After
8 and 28 seconds without new activity the harness tries to sample the app,
test runner, Xcode driver and SpringBoard. A simulator reply only confirms that
the service answered. Check `still_quiet` before attributing a sample to the
pause. A run-loop wait can look idle, and buffered output can hide a pause.
The XCTest result and the installed test receipts remain authoritative.

On iPad, a failed calendar selector wait requests one accessibility snapshot
before rotation. The selected tab describes the navigation controls. The page
can still be loading. If only `snapshot=requested` appears, the snapshot result
is unknown. Keep raw traces, screenshots and accessibility trees private.

## The scripts

| Script | What it does |
|---|---|
| `tools/harness/app-shots.sh [place ...]` | Builds `apps/ios` on the Mac, installs fresh on `HF-App`, sets the Riveras up through the real core against a local mailbox, takes screenshots in light, dark, and largest text size into `tools/harness/out/app-shots/`, and shuts `HF-App` down. `python3 tools/harness/app.py build\|up\|down\|shots\|test` runs individual steps (`test` builds Debug-only and runs the Swift unit/UI tests; `build --release` also verifies Release strips debug flags). See `apps/ios/README.md` |
| `tools/harness/mailbox.sh` | Builds and starts a local mailbox on this machine, with a fresh database in a temporary folder, until Ctrl-C |
| `tools/harness/cmd.sh <who> '{"do":"status"}'` | Sends one JSON command to a simulator's app inbox and prints the reply. Exits 3 if the outcome is unknown |
| `tools/harness/db.sh <who>` | Exports a consistent copy of a simulator's household database to `tools/harness/out/<who>.sqlite` and prints the path |

They are thin wrappers around `tools/harness/app.py` and `tools/harness/hf.py`. The command-line device is
`target/release/homefellow-cli <folder> '<json>'` (or one command per line on standard input); see `crates/cli`.

## Test builds for real devices (`device.py`)

[Device tooling](device.py) is separate from the local rehearsal. Some
commands register, sign, install or package apps and use a remote build
folder. Only use them with authorization and a dedicated test device.
Check the bundle or package ID, enabled entitlements and service addresses
against the [build channels](../../docs/environments.md). A development
build can differ in backup, share extension, push and invitation support.
A successful simulator check does not cover those paths.

## Running a local mailbox by hand

```sh
export HOMEFELLOW_IOS_HOST=<your-mac>
export HOMEFELLOW_HARNESS_ADDR=<this-machine-ip>
tools/harness/mailbox.sh &               # prints "mailbox at http://<addr>:<port>"; stop it with kill %1
```

**A mailbox left behind.** The harness stops its mailbox by its own process id when it ends, by finishing, by
an error, or by SIGTERM, SIGHUP or SIGINT (a closed ssh session, a timeout, `kill`, Ctrl-C); only SIGKILL can
skip that. To check none is left:

```sh
pgrep -a homefellow-mail               # the server, by its process name (shortened to 15 letters); no output: none left
ls -d /tmp/hf-mailbox-* 2>/dev/null   # its folder; none left either
kill <pid>                            # only a pid that line showed, and only one you started
```

## The commands

Every FFI JSON command, its fields, reply shape, error codes, and device folder layout are documented in the canonical reference: [`docs/ffi.md`](../../docs/ffi.md).

## How commands reach the app

The harness writes the command, with its id inside, to `<Application Support>/inbox/<id>.json` in the app's
data container (found with `xcrun simctl get_app_container`), under a temporary name renamed into place. The app
watches that folder with a dispatch source, runs each command through Rust in id order and writes the reply to
`<Application Support>/replies/<id>.json`, also renamed into place. The harness waits for the reply on the Mac,
in one ssh round trip. A command takes about 0.1 to 0.3 seconds.

**No command is lost or run twice.**

- Every saving command (add, set title, note or timing, tick, undo, an entry needing newer rules) passes its
  id to the core as the save's token, recorded in the save's own transaction. Delivered again, however often it
  was cut off and whatever ran in between, it saves nothing and answers with its own first entry
  (`"repeated": true`). This holds even if this layer's record of it is gone.
- Rust also records each command id with its reply in `commands.sqlite`. A known id is answered from the record,
  marked `"repeated": true`, without running again. The same id with a different command is `id_reused`.
- Start, join and recover, cut off after they succeeded, find the device already a member and finish (a
  recovery not yet checked is carried on by a sync, and a refusal is reported as one). Remove, invite, the
  recovery code and sync are safe to run again in the core. The test switches are written in the same
  transaction as their reply.
- Secrets aren't recorded: an invite's text and the recovery words are left out of the record. Delivered again,
  such a reply says `"secret_withheld": true` (the words come back only while the core still shows them).
- Records past the newest 1,000 are let go; the harness redelivers within seconds.
- The app still removes a command file only after its reply is written, keeps a reply it couldn't write and
  tries again every second, and skips a command whose reply file is already there.
- If no reply comes in time, the outcome is **unknown**, not cancelled. The harness leaves the request in the
  inbox, says so, and `cmd.sh` exits with status 3 (other failures exit 1).

**Why not the URL scheme.** On iOS 26.5 `simctl openurl` shows "Open in "Homefellow Thin"?" every time, which
needs a tap. A watched folder needs no tapping and leaves the app running. **The app has to be in front:** a
backgrounded app is suspended and its inbox isn't read.

## The run

`python3 tools/harness/hf.py run` builds the mailbox server and the command-line device here and the app on the Mac, boots both
simulators, installs fresh on both, and starts the mailbox (`crates/mailbox`'s server) on
`HOMEFELLOW_HARNESS_ADDR` at a free port with a new database in a temporary folder. Plain HTTP, on the tailnet
only. Then the thirteen steps, comparing the devices by snapshot hash after each (on a mismatch it prints the
rows each has that the other hasn't). It stops the mailbox by its process id, and removes its folder and the
command-line device's, however it ends. It leaves the simulators running; `python3 tools/harness/hf.py sims down` shuts them.

"Offline" is the `set_offline` command, not the simulator's network, except in step 8, where Jo's app is closed.
"Agree" means the same snapshot hash: the same record and the same member list. The third device is the command-line
device, joined as Sam's laptop.

| Step | What it checks |
|---|---|
| 1 | Sam's app starts the household and sets the recovery code |
| 2 | Sam invites Jo; Jo's app joins; same hash |
| 3 | Sam's to-do appears on Jo's |
| 4 | Both offline (and each one's sync then does nothing, its change waiting); Sam ticks, Jo renames; online, both kept, same hash |
| 5 | Both offline; both rename; the later one shows on both |
| 6 | Both offline; a date against a repeat; one whole timing (the repeat, with nothing of the date) |
| 7 | Sam adds by mistake, Jo edits it, Sam undoes the add; gone on both |
| 8 | Jo's app really closed; Sam undoes his tick; Jo's app launched again comes back without it |
| 9 | Each device saves a new to-do it hasn't sent (offline switch on). Both apps terminated and relaunched: each has a new process id (the one `simctl launch` reports, matching `status`), the same hash, still offline with the change waiting. Back online, both changes are sent and agreed, nothing unsent |
| 10 | The command-line device joins. Jo goes offline with an unsent note; the command-line device removes Sam's phone. Jo comes back: the note arrives; at the mailbox every bundle Jo sent after the removal is sealed with key 2 and none with key 1. The removed phone's sync is refused by the mailbox as not a member (`not_a_member`, with the `refused_as_not_a_member` event), it gets nothing, it says `removed`, it still holds key 1 and only key 1, its hash is what it held before, it lacks Jo's note, it opens every bundle from before the removal and none from after (a member opens those) |
| 11 | Jo's clock a day ahead; Jo renames. Within five minutes of that bundle's stamp, a later rename from the command-line device still loses (as formats section 5 says); once the stamp plus five minutes has passed, a new rename wins, and Jo's shows as `lost` in the history. The run waits that out in real time |
| 12 | Jo's app knows rules version 2 and saves a note needing it; the command-line device (version 1) holds it without applying it; updated to version 2, it applies it; same hash |
| 13 | First a snapshot from the others, who agree. Then HF-Sam gets a fresh install (no database, no keys) and recovers with the 24 words alone, as Sam, syncing with nobody else syncing. Checked on its own: every row the others held is there, everything else is its own row and entries, the member list is theirs plus itself as an adult with the same key number, and the to-dos are as they should be. Only then do the others sync, and all three agree |

## The smoke check

1. Build here and on the Mac. Bring both simulators up. Install fresh on both.
2. `ping` on each; each is `not_set_up`.
3. Start a mailbox here. Each simulator starts a household of its own against it and adds a to-do.
4. Terminate and relaunch each app. The hash and the to-do are unchanged.
5. Export both databases here and read the to-do with Python's `sqlite3`.
6. While Jo's app saves 12 to-dos, export Jo's database over and over. Every copy must pass an integrity check and
   hold whole saves only (as many to-dos as entries that made them), and at least one must land midway.
7. Make Sam's `replies` a regular file and send `add_todo`: the outcome is unknown and the request stays. Remove
   the file: the kept reply appears, the request goes, and there is one more to-do, not two. Then deliver one id
   twice: the second reply is `repeated`, with the same to-do, and nothing ran again.

## The calendar check

`python3 tools/harness/hf.py calendar` builds as the run does, installs fresh on both simulators, grants the app full calendar
access with `xcrun simctl privacy <device> grant calendar org.homefellow.app` (so nothing is tapped), starts a
mailbox, and on HF-Sam deletes and makes again its own calendars "HF-harness Family" and "HF-harness Kids"; it
checks that a calendar not named so is refused. Then, comparing both devices by snapshot hash after each step:

| Step | What it checks |
|---|---|
| 0 | Sam starts a household; Jo joins |
| 1 | "Dentist" next week in Sam's Family calendar; Sam reads it and syncs; Jo has it once, on that day and time |
| 2 | Reading again with nothing changed makes no entry, leaves nothing unsent, sends nothing and changes nothing |
| 3 | Jo adds Eli and says the dentist is for him; Sam moves it to the next day in Calendar, reads, syncs: Jo has the same event (same id), on the new day, for Eli, one |
| 4 | Renamed in Calendar: the title follows on Jo's |
| 5 | A range that doesn't hold the dentist: not marked gone anywhere |
| 6 | Deleted in Calendar, the full range read: gone from its calendar on both, still for Eli |
| 7 | Family set as the calendar for new events; "Piano recital" added in Homefellow (in the phone's zone); the app writes it to Family with the link (`found` false), one recital across all the harness's calendars. Read back by its link, the reading makes no entry; one recital on both, with the id Homefellow gave it |
| 8 | "Violin recital" added with `crash_after_write`: the app writes it and exits before recording. A copy of its database shows the intent still "to write". Relaunched, the app finds the event by its link and records it: one in the phone's calendars, the intent written with that event's id, one on both phones |
| 9 | The piano recital moved in Calendar to Kids, which Sam's phone also sends: reading Kids then Family, it's still the same event on both, now on Kids, not marked gone |
| 10 | "Swim meet", made in Calendar (no link) and said by Jo to be for Eli, moved from Family to Kids: the same event on both, now on Kids, still for Eli |
| 11 | "Piano lesson", weekly, with one occurrence moved a day: one event on Jo's with its pattern and one `event_change` row (`moved`, by its original start); reading again changes nothing |
| 12 | "School holiday", all day: its first day and the day after its last on Jo's; reading again changes nothing |
| 13 | "Call with Tokyo" at 08:00 Tokyo time on the range's first day, which is the evening before where the simulators are: read with a wider range, then the usual one; not marked gone, on either phone |
| 14 | "Piano recital (copy)" in Family carrying the recital's link: a separate event; the recital keeps its id, on Kids; reading both calendars again makes no entry |

It leaves the simulators running; `python3 tools/harness/hf.py sims down` shuts them.

**What EventKit's identifiers did** (iOS 26.5 simulator, local calendars on one device; the same in every run):

| Case | External identifier | Local identifier |
|---|---|---|
| An event just created in Calendar (timed, all day, or in another zone) | given at once | given at once |
| An event just written by the app (with its link) | given at once, after the save is committed | given at once |
| Moved in time (to the next day) | unchanged | unchanged |
| Renamed | unchanged | unchanged |
| Moved to another calendar, with the link | unchanged | unchanged |
| Moved to another calendar, no link | unchanged | unchanged |
| One occurrence of a repeating event moved | the series keeps its own; the changed occurrence has the series' with `/RID=<n>` after it | the changed occurrence has a new one |
| Deleted | gone | gone |

So the app groups a changed occurrence under its series by that external identifier with `/RID=` cut off. Step
10 keeps the swim meet because the lookup covers every calendar this device sends and the id survived the move.
**Still to check on two real phones:** an iCloud-shared calendar, where the other phone's ids for the same event
may differ, a move between an iCloud and a local calendar, whether the external identifier is stable once the
event syncs to the server (Apple documents that it can change), and whether the link in the URL field survives
iCloud and other accounts.

**Not yet, and stated in the core's README:** a deleted repeating series that began before the range read isn't
marked gone until repeats are worked out into dates; and a device that has a calendar but doesn't send it (Jo's
phone and the shared Family) isn't yet told which of its own calendars that is. Skipped occurrences can't be read
from EventKit at all, so only changed ones become `event_change` rows from the app.

## Historical measurements (Mac mini, Xcode 26.6, iOS 26.5 simulator)

| | Time |
|---|---|
| Build on the Mac after the change to the real core (Rust release for both targets, bindings, app) | 75 s |
| The run, from a clean start (fresh installs, fresh mailbox; simulators shut down at the start) | 370 s, twice in a row (prepare 28 s, the thirteen steps 342 s) |
| Of which: waiting out step 11's five minutes | about 300 s |
| The smoke check | 18 s with the app built and the simulators up |
| The calendar check, from a clean start (simulators shut down at the start) | 68 to 83 s (prepare 34 to 49 s, the fourteen steps 35 s) |

## What the run doesn't cover, and needs real phones

- **Waking in the background.** A backgrounded simulator app is suspended, as on a phone; nothing here
  exercises the mailbox's wake-ups or how often iOS honours them.
- **The screen locked.** `simctl` can't lock a simulator, and the simulator doesn't enforce file protection
  (`about` reports none for the database). Whether Rust can read the database and key files while locked needs
  a phone.
- **Real key storage.** Keys here are plain files. The Keychain, its access classes, and what a backup or a
  restore to a new phone carries need a phone (and the Keychain implementation of `KeyStore`).
- **A shared calendar.** The calendar check reads local calendars on one simulator. What the ids do across two
  phones that share an iCloud calendar, and whether the link written into the URL field survives iCloud and
  other accounts (Google, Exchange), needs two phones.
- **Real networks.** The line here is the tailnet with no loss. The core's handling of a rough line is tested in
  `crates/sim`, not here.

## The core's `Device` API, from the app's side

The core now keeps the mailbox's address (and the invite carries it), records the person with the membership
change, takes a save token, and raises the rules version on an open device, so this layer no longer works around
any of those. What's left:

- **Whether a recovery is open** isn't something the core says: it reports "member" until the recovery is
  checked. This layer keeps its own flag (set when recovering starts, cleared by a sync that finishes it or by
  `abandon_recovery`). Suggestion: `Device::recovering()`, or a `Status::Recovering`.
- **"No answer" has two shapes.** `invite` and `remove` report a missed answer while catching up as
  `Mailbox(Transport { "no answer" })`, dropping the transport's own message, while `sync` reports
  `Stop::Offline`. This layer maps both, and uses its offline switch to tell "offline" from "no answer".
