# How devices stay in step

Every device keeps the whole household. When something changes on one, it sends the change, sealed, to a
mailbox. The mailbox holds it until the other devices collect it.

![Two phones and a mailbox](img/sync.svg)

## 1. Every device keeps everything

Each device has its own copy of every table in [What's stored](data-model.md). The app only ever reads and
writes that copy. So the calendar, the home and the to-dos open at once and work with no signal.

## 2. What travels

Changes travel as rows of two tables: `log` and `change`.

When Sam changes the Honda's plate, his phone records one log entry and one `change` row. Those two rows are
sealed and sent. Jo's phone receives them, adds them to its own `log` and `change`, and writes the new plate into
its `vehicle` table.

- **Something new travels the same way.** When Sam adds the Honda, his phone makes up its id, and the `change`
  rows carry that id with each value. Jo's phone makes the same row with the same id.
- **Nothing is rebuilt.** When a change arrives, the device updates the one line it names. A new device starts
  from a copy of the household that another device made (section 9), then collects what came after it.
- **A device catches up before a change when it can.** The app collects from the mailbox when it's opened and
  again just before a save, if there's signal. It never waits for it.

How each entry and bundle is written is in [The exact formats](formats.md).

## 3. The mailbox

Devices are almost never awake at the same moment, so they can't hand changes to each other directly. The
mailbox is a shelf that holds changes for whoever's asleep.

| The device says | The mailbox does |
|---|---|
| "Start a household" | Makes a new shelf and a member list with the first device on it |
| "Here's an invite" / "Let me in, with this ticket" | Holds a sealed welcome package, then adds the new device and hands it the package |
| "Take this device out" | Marks it removed and stores the new household key, sealed to each device that remains |
| "Who belongs?" / "Give me my sealed keys" | Returns the member list, or the household keys sealed to this device |
| "Here's a bundle of changes" | Stores it, gives it the next number and stamps the time it came |
| "Give me everything after number 412" | Hands back what's newer, in order |
| "Here's a file" / "Give me that file" | Stores or returns one sealed file, such as a photo |
| "Here's the recovery key" / "Let me in, with the recovery code" | Keeps the recovery key's public half; admits a device that proves it has the code |
| "Here's how to wake me" | Keeps the device's wake address, and rings it when something comes |
| "I've stored everything up to 412" | Notes how far this device has got |
| "I'm too far behind: I want a copy" / "Here's a copy for that device" | Notes the request; holds one answer for a day |
| "I can't find this file" | Lists it as wanted, for a device that has it to store it again |

Every request but starting and joining is signed by the device, and refused if the device isn't on the member
list.

**The mailbox is a queue.** It keeps a bundle (or a file) until every device that belongs has said it stored it,
plus a few days (3 by default), and never longer than a limit (30 days by default), whether or not everyone has.
It keeps who belongs and the sealed household keys for good, since they're small and hold nothing about the
family. Nothing is dropped until every device has said at least once how far it has got, so a household with a
phone on an older app is never pruned. A device that comes back after the limit is told it's too far behind. If
all it missed was its own, it simply carries on. Otherwise it asks the family's other devices for a copy (section
9), and while it waits shows "Waiting for another device in your home". After a day, at once if it's the only
device, or when the person says so, it carries on without: it keeps everything it has and shows "Some changes from
before November 3 may be missing" until a device that has them turns up and fills the gap. The operator sets the
days; a family's own mailbox can keep everything. The numbers never start again.

**What it can and can't see:**

| It sees | It can't see |
|---|---|
| A random number for the household | Any names, dates or text |
| How many devices there are, and which are adults' | Who the people are |
| How big each bundle is, and when it came | What kind of change it is |
| Each device's internet address | |

**Anonymous service counters (hosted mailbox):** To understand adoption and size Cloudflare capacity, the hosted
mailbox (`services/mailbox/src/metrics.rs`) emits purely aggregate, fire-and-forget counters to Cloudflare Workers
Analytics Engine: at most one anonymous pulse per active household per UTC day, ISO week, month, and year (carrying
coarse device-count buckets `1`/`2`/`3-4`/`5+`, whether any shared/non-adult device belongs, whether recovery is set,
whole-MB rounded storage, and — on monthly pulses only, to prevent cross-pulse correlation — the `YYYY-MM` start month;
yearly pulses and monthly L28 habit milestones `habit_4d` / `habit_15d` emit only bare counts with zero extra SQLite
writes) plus aggregate start, invite, cancel, join, remove, send, file, recovery, copy, watch-connect, and typed refusal
counters, byte totals, and sanitized `Homefellow-App` version strings. No `HouseholdId`, `DeviceId`, hashed identifier,
IP address, or household content is ever written to analytics.

Each household has a storage limit, so the mailbox can't be used as free storage.

In version 1 the mailbox is one we host. Nothing in how devices talk to it depends on that.

## 4. Waking the other devices

When a device is open (and on macOS while the app is running, or on an always-on Family Screen or home hub talking
to a remote mailbox), it holds a single lightweight WebSocket (`GET /v1/watch`) to the mailbox — supported by both
the hosted Cloudflare Worker and the standalone self-hosted Rust mailbox (`homefellow-mailbox`). Whenever another
device stores a change, the mailbox sends a contentless `"poke"` frame and the watching devices sync immediately
(typically under 200 ms), dropping foreground polling to a 10-minute safety net (and zero polling during a Family
Screen's night mode). Against older mailboxes without `/v1/watch`, devices fall back automatically to adaptive
polling (60 s awake, 5 minutes resting, off at night).

Each sync round discovers inline whether the mailbox supports piggybacked `ack_through` and `has_wanted` on
`/v1/collect`, so an idle sync takes one request and receiving a new bundle skips separate `/v1/ack` and `/v1/wanted`
round trips while remaining compatible with older mailboxes. Rapid bursts of user edits send the first change
immediately and coalesce follow-up taps within 2 seconds into one trailing sync.

**When the app is closed.** Background work can reduce the delay before a
device sees a change. A connection and time to run are both required.
Opening the app starts a catch-up attempt ([ADR 009](adr/009-works-everywhere-better-where-it-can.md)).

| Device | Closed, or in the background |
|---|---|
| iPhone, iPad | iOS's background refresh, as often as iOS allows (it learns from how often the app is opened, and never runs it for an app swiped away). Where the mailbox lists a wake relay, it also rings the device's wake address, and the relay sends one empty background push: the system wakes the app briefly, the app collects, re-plans its reminders, and the screen is right when it's next opened. |
| Android phone or tablet | A background job every 30 minutes when online, which Android may run less often to save battery. Just before a reminder rings, the app collects for up to 4 seconds, so it doesn't ring for a to-do someone else has already done or moved; with no signal it rings from what the phone already has. No push: Android builds run without Google's services. |
| Mac | The WebSocket while the app is running, even behind other windows. Nothing once it's quit. |
| Family screen (iPad or Android) | The WebSocket all day while it's on screen; only the safety-net polling stops at night. |

**Wake relays.** An iPhone needs a push-enabled build and a matching
relay configuration. The [wake relay](../services/wake/README.md)
is optional. Android uses background work and a reminder check instead
of push (see ADR 009).

The iOS app treats the push as a wake signal. It ignores the payload and asks the current store to sync.
Before the store is available the app reports no data. After a round it reports new data only if the store's
revision changed.

A phone decides how often it honours background time and wakes. If it holds them back, the device catches up as
soon as the app is opened. Two things can be late because of that: a notification about something another person
just added, and, on an iPhone, the cancelling of a reminder for something another person has already done.

## 5. When two devices change the same thing

Every change names one line of one row: "the Honda's plate". The rule is one sentence:

**For each line, the latest change is the one shown.**

| What happened | Result |
|---|---|
| Sam changes a to-do's title, Jo changes its note | Two different lines. Both stay. |
| Sam and Jo both rename the Honda | The same line. The later one shows, and the earlier one stays in the history. |
| Sam adds a provider to Biscuit while Jo adds another | Two new rows in `uses`. Both stay. |
| Sam and Jo both tick the same to-do | Two ticks. It's done. |
| Jo marks the Sienna as sold while Sam adds a note to it | Both stay. The note is on a car that's gone. |

This is rare. A device catches up when it's opened, so two people only change the same line unseen when both are
without signal, or within seconds of each other.

Each entry also carries a `rank`, which is 0 for every entry in version 1. Later it lets a value typed by hand
outrank a model's reading: the highest rank wins, then the latest change.

### What "latest" means

Each log entry carries a clock made of three parts:

1. **the time,** which is the device's own clock, or the latest time it has seen on any entry if that's later;
2. **a counter,** which goes up when the time hasn't moved on;
3. **the device,** so two entries can never tie.

Because the time part never falls behind what the device has seen, an edit made after seeing someone else's
always counts as later, even on a device whose clock runs slow.

**A clock set ahead.** A device whose clock is set far ahead would otherwise win every disagreement. So the
mailbox stamps every bundle with the time it received it, and every device sees the same stamp. An entry counts
as made at its own time, or the stamp plus five minutes, whichever is earlier. Every device compares the same
times, so none has to hold anything back. The exact clock is in [The exact formats](formats.md).

### What keeps it right

- **The order things arrive in doesn't matter.** A change from another device is checked for a signature from a
  device on the member list, and for a sound shape. It's never checked against the receiving device's own
  tables. Then it's kept and applied. A to-do about the Honda that arrives before the Honda is kept, and shows
  once the Honda arrives.
- **Applying something twice changes nothing.** Every log entry has its own id, and a device ignores one it
  already has.
- **Saving writes only what changed.** When Sam edits a to-do's title, only the title is recorded. So Jo's edit
  to its note is never overwritten by Sam's screen. A group that changed is written whole.
- **Lists are rows, never one value.** Who an event is for is one row per person, so two people adding at once
  never overwrite each other. Each entry in an entity's `details` is its own line for the same reason.
- **Values that belong together win together.** A to-do's timing is one line. So is an event's time (start, end,
  all day, time zone and repeat), one occurrence's time, and an entity's leaving (gone, when and why). Two people
  changing a group at once get one person's whole version, never half of each.
- **A device can tell when it's missing something.** Each device numbers its own entries 1, 2, 3, with no gaps.
  A hole in another device's numbers shows, and the device collects what's missing.
- **A device holds what it doesn't understand.** Each entry says which version of the rules it needs. A device
  that knows an older version keeps the entry whole, applies none of it, and applies it after the app is
  updated.

## 6. Undo

Undo takes back one earlier thing: the tap on Done that was a mistake, the dog added twice, the wrong date.

An undo is a log entry that names one earlier entry. From then on, the changes that entry made can never be
what's shown. Each line shows the latest change that hasn't been taken back.
An Undo can arrive before its target. On receipt of an entry, the store
looks up Undos naming it by the `log_undoes` index and checks which ones
are applied and count for that author.

| What happened | What shows |
|---|---|
| Sam taps Done by mistake, then Undo | The tick is taken back. The to-do is open again. |
| Sam changes the plate to ABC 123, then taps Undo | The plate from before. |
| Sam changes the plate, Jo corrects it to ABD 123, then Sam taps Undo | Jo's correction. Sam's change is taken back, and Jo's is the latest one left. |
| Sam and Jo both tick a to-do, then Sam taps Undo | Still done. Sam took back his tick, and Jo's stands. |
| Sam adds "Biscut", then taps Undo | Nothing. The add is taken back, so the row isn't shown. |
| Sam adds "Biscut", Jo fixes the spelling, then Sam taps Undo | Nothing. The add is taken back, so the row isn't shown. Jo's edit stays in the history. |

- **An undo counts only if it's the same person's** add, edit or tick. Any other undo is ignored by every
  device.
- **Joining, removing a device and calendar changes can't be undone.**
- **There's no redo.** To get something back, make the change again.
- **An undo that arrives before the entry it names** waits for it.

Every device works this out the same way, whatever order things reach it. Undo never takes back what someone
else did. Undoing an add removes the row even if someone else has edited it since, and their edit stays in the
history.

## 7. Calendars

Each device reads its own calendars. The family calendar is built from what the devices send.

**One named device sends each calendar.** Jo's phone sends her work calendar. For the shared Family calendar,
which both phones have, Sam's phone is the sender, and the calendar's page says which. Handing over to another
device is a step the family takes, or is offered when the sender has been removed.

**Because only one device sends a calendar,** the ordinary rule orders its changes: the latest entry wins. The
calendar's own "last changed" time is only what the sending device uses to notice that an event has changed.

**An event has a permanent id of its own.** The sending device finds which event a calendar event is in this
order:

1. the link back that Homefellow writes into every event it adds;
2. the calendar's own id for it, kept in `event_source`;
3. otherwise it's new, and gets a new id.

So the event and everything attached to it ("for Eli", a to-do two days before) stay put.

Automatic recovery only resumes a uniquely matched calendar sent by another device of the same person.
The core offers its sender id on the match and checks the sender and person again in the takeover transaction.
Turning sharing off on either copy prevents automatic recovery. A person can still choose a manual takeover.

**When another device takes over sending,** it matches the calendar's events by the link, then by the calendar's
own id, then by the same title and start. What it can't match becomes a new event.

**One occurrence of a repeating event** is known by when it would originally have started.

**A device sends only when its own calendar has changed.** It keeps a private note of what it last read and
compares against that.

**Missing isn't always gone.** A phone can only read a range of dates, and only with permission. The sending
device records the range it read. An event is marked gone from its calendar only if it falls inside that range,
the device had permission, the read finished, and the event wasn't there. The calendar's page shows when it was
last read.

**What a person chooses for each calendar:** show everything, show only busy times, or keep it off. That choice
is the sending device's own setting. The calendar's row reports it, and another member changing that row changes
nothing about what's sent. For "busy only", the device sends the times and nothing else. Switching to "busy only"
stops titles being sent from then on. It doesn't remove the ones already sent, and every screen shows that
calendar's events as busy, with no title.

**Calendars nobody switched on** aren't read into Homefellow at all. For a new local calendar with no setting,
the initial choice is everything. An unrecognized stored setting instead counts as off. A native command retry
keeps the original receipt even when the calendar had no household row yet, so it leaves a later choice intact.

**Every screen shows the family calendar from the table,** not from the phone's own calendar. So what's on screen
always matches what to-dos are timed from.

**Adding and changing:**

- At setup, the family picks which calendar new events go to.
- A new event is written to that calendar if the device it's added on has it. Otherwise it's kept in Homefellow
  only.
- The event carries a link back to itself in the calendar event's URL field. Any device that has the calendar may
  write an event Homefellow made. So when Jo adds the dentist to Family from her phone, Sam's phone meets it with
  its link and there's one dentist, not two.
- The device records that it's about to write before it writes, then looks for an event already carrying the
  link. So a crash halfway never produces the event twice.
- In version 1, an event from a calendar can be changed only on a device that has that calendar.

## 8. Who belongs

This works the same on every kind of device. Nothing here depends on one company's account.

### Keys

- **Each device has two keys,** made on the device and kept in its secure storage: one it signs with, and one
  that new household keys are sealed to. Neither leaves the device or goes into a backup. The device signs
  everything it sends.
- **The household has one key at a time,** numbered from 1, which seals everything sent to the mailbox. Every
  device that belongs holds it. It only ever leaves a device sealed: in a welcome package, to another device, or
  to the recovery key.
- **When a device is removed, the household gets a new key.** The removed device keeps what it already had and
  can read nothing that comes after.

### Adding and removing happens one at a time

Everyday changes work with no signal. Adding or removing a device is different: it needs signal. The mailbox
keeps the member list and takes these requests one at a time, so every device agrees on who belonged, and when.

- **Joining** is allowed by an adult's device ahead of time: the invite it leaves at the mailbox is signed, and
  says whether the new device is an adult's or a child's.
- **Removing** is a request signed by an adult's device. It carries the new household key, sealed to each device
  that remains and to the recovery key. The mailbox marks the device removed and moves to the new key in one
  step.
- **After a removal the mailbox refuses anything sealed with the old key.** A device that was offline finds its
  bundle refused, collects the new key, seals its unsent changes again and sends them. So nothing new is ever
  sealed with a key the removed device holds.
- **A child's device can do what a grown-up's can, except manage who belongs.** It holds the same data and changes
  things like any other device. It can't invite, remove a device, or set or see the recovery code.

### The situations

| Situation | What happens |
|---|---|
| **A second parent joins** | Side by side: Jo's phone shows a code, Sam's scans it and asks "Add Jo's iPhone?". Apart: Sam sends an invite link, which carries a copy of the household. |
| **A new phone, with the old one to hand** | Side by side from the old one, then remove the old one. |
| **A new phone, and the old one is lost** | The other adult invites the new phone and removes the lost one. |
| **A phone restored from a backup** | Local data and device keys are both excluded from OS backups (`Application Support/org.homefellow.app/` on Apple, `noBackupFilesDir` on Android), so a restored device starts clean and recovers via iCloud Keychain, 24 words, side-by-side transfer, or an invite. If an older backup did carry a database without its keys, the core detects `needs_invite` and offers joining with an invite, 24-word recovery, or starting fresh. |
| **A child gets a device** | Invited as a child's. In version 1 a child's app doesn't let them change things. |
| **An iPad for the kitchen** | Side by side, as for any device: it shows a code, a grown-up's phone scans it and asks "Whose is this?", and the answer is "The household's, shared", with its name. It's admitted as a device that isn't a grown-up's, has no person, and shows the family screen. Removing it replaces the household's key, as for any device. |
| **Someone moves out** | An adult removes their devices: the recovery key and the household key are replaced as each grown-up's device goes. Their page is marked as no longer living here. |
| **Every device is lost** | The recovery key (from the person's keychain, or the 24 words), on a new device, admits it as an adult's and unlocks the household's keys. It then loads the household's backup and collects what the mailbox still holds. |

### The one-time code

1. Sam taps **Invite**. His phone makes a one-time code. From it, the phone works out two values: a ticket, and a
   key that locks the welcome package. Neither can be worked back to the code.
2. It leaves the locked welcome package at the mailbox, with the ticket's fingerprint and a signed note that
   allows one adult's device to join. The package holds the household's id and every household key so far.
3. Sam sends the code as a link, or shows it to scan.
4. Jo opens it. Her phone works out the ticket and the key from the code, makes its own two keys, and shows the
   ticket to the mailbox. The mailbox adds her phone to the member list and hands over the package.
5. Her phone unlocks the package, loads the copy of the household Sam's phone left with the invite, and collects
   what came after it. With no copy (it was gone, or the invite was shown to scan), it asks the household's other
   devices for one and shows "Waiting for another device in your home" until one answers.
6. Sam's phone shows "Jo's iPhone joined".

- **The code works once and expires in a day.** Afterwards the mailbox deletes the package.
- **The mailbox can't open the package.** It sees the ticket, which proves who's asking. The key that unlocks
  the package never reaches it.
- **Sam is told who joined.** A device he doesn't recognise can be removed at once.

### The recovery code

A new recovery key is made when the household is started, and kept in the phone's secure storage, marked to
follow the person to their other devices (iCloud Keychain on an iPhone). Every grown-up's phone gets it: sealed to
each when it's set, and in the welcome package when a grown-up's phone joins. Nobody is asked to write anything
down at setup. The 24 words are the same key written down, shown in Settings on request on any grown-up's phone,
for anyone who wants paper. It's the last resort, for when every device is gone. Removing a grown-up's phone makes
a new one in the same request, so a lost phone can't let itself back in; that includes moving to a new phone side
by side and then removing the old one. Whenever the key changes, the phone that changed it writes a new backup, and
every grown-up's phone says the written words have changed until someone has looked. A backup from before the
change is refused, saying so. Recovering with a key that followed the
person happens only when they choose it, after saying which household and who they are.

Only an admitted adult device can show words matching the collected
member list. A key following its owner lets a replacement request recovery.
The restored database alone cannot authorize displaying the words. When a request
to change the code has an uncertain outcome, its words stay in secure storage
for the next attempt. The device offers neither those words nor the previous
ones until it resolves the request. A code changed by another grown-up replaces
an earlier offer when the device collects the change.

The code makes the recovery key. Each new household key is sealed to the recovery key. Whoever holds it can rejoin,
so it changes whenever a grown-up's phone is removed, including when a phone is replaced side by side and the old
one removed: the new phone then writes a new backup and asks for the new words to be written down.

### What a shared device holds, and shows

A shared device holds the whole household, like every device: everything it collects is sealed with the
household's key, which it holds. So private to-dos and notes, account numbers, VINs and codes are in its copy.
They're **never shown on a shared device**: its core leaves private to-dos out of everything it reads, refuses to
open the home's pages, notes, search, history and Ask, and shows each calendar no more than its phone shares, less if
its family-screen settings say so. A person's device shows that person what they'd see on their phone, family
screen or not. Keeping such things off a screen
altogether would need entries for grown-ups only, sealed with a key a screen doesn't hold (`log.audience`).

## 9. Copies of the household

Every device holds the whole household, so one device can hand another a copy: the record up to a point, sealed
to the device it's for and signed by the one that made it. The device that loads it adds what it lacks, deletes
nothing, works out every table from all of it, all at once or not at all, and collects from there. A copy older
than what a device holds changes nothing. Who belongs and the household keys never come from a copy: a device
checks those itself.

A device gets one in one of three ways:

- **Side by side.** The new phone shows a code; a phone in the household scans it, the two open a channel on the
  local network, and the new phone says who it is. After the person says yes, the new phone is admitted (by a
  grown-up's phone, as an invite lasting ten minutes) and the copy goes across, then the photos. Nothing is stored
  anywhere. The same refills one of the household's own phones.
- **With the invite.** A link invite carries one copy, left at the mailbox sealed with the invite's code, and gone
  once used or after a day.
- **On request.** A device that needs one asks through the mailbox, naming what it's missing; the next device of
  the household that holds any of it leaves one sealed to it, kept for a day, even if that device is behind
  itself.

**Backups.** A backup is a copy sealed to the recovery key, as one file, without photos. The app keeps it where
the family's own things go: the phone's cloud folder, or a file saved by hand. A household with one phone and no
other device needs it if the phone is lost. Loaded onto a phone that already holds more, it changes nothing. A
backup excludes changes without mailbox confirmation. Export reports local
omissions, gaps and concurrent changes. Save a fresh copy after syncing.
The current recovery key must match. The core verifies the maker's current
membership or a valid signature by that recovery key.

**Photos** aren't in a copy. Side by side they follow it over the same channel, and until they have all arrived
the app doesn't offer to remove the old phone. Otherwise a device fetches each from the mailbox; one the mailbox
no longer has is asked for, and a device that has it stores it again. A photo nobody has is shown as missing.

## 10. What household sync excludes

Household sync excludes the local chat and model settings tables. It carries
saved household changes, including changes made through Ask. Events from
calendars a person hasn't switched on aren't stored.

Model requests travel separately. A [configured hub](home-node.md) can send
the question, earlier turns, household names and lookup results to its
chosen model endpoint. That endpoint can be a remote HTTPS service.

## 11. Optional home server

A [home node](home-node.md) joins as another member. It has its own copy of
the household and can run [the mailbox](home-node.md#the-mailbox-in-the-hub).
The hosted mailbox handles sealed changes. A home node can read household
content because the family invited it as a member. Background wakes are
optional. Without wakes, phones can catch up when the app is open.

## What's promised, and tested

| Promise | How it's tested |
|---|---|
| The same entries give the same tables on every device | Several copies, changed separately, compared |
| The order entries arrive in doesn't matter | The same entries delivered in every order |
| Applying an entry twice changes nothing | Entries delivered twice |
| Undo never takes back someone else's work | Undo mixed in with other people's changes, in every order |
| Undoing an add removes the row | An add undone after someone else edited the row |
| Values that belong together stay together | Two people changing a to-do's timing at once |
| A device can tell when it's missing something | Entries withheld |
| A clock set ahead doesn't win for long | A device whose clock is an hour ahead |
| Nothing new is sealed with a removed device's key | A device removed while another is offline with unsent changes |
| A device restored from a backup can't pose as the old one | A copied database with no keys |
| An older version holds what it doesn't understand | An entry marked as needing a newer version |
| A new device ends up the same as the others | A device that joins late, from the invite's copy, from a copy asked for, and side by side |
| A device far behind catches up and loses nothing it made | A device away past the queue's limit with unsent changes |
| A copy is all or nothing | Copies cut short, changed, swapped, cut off part way through fetching |
| A copy never takes anything away | Older copies and backups loaded onto fuller devices; refills either way |
| Nobody waits for ever | Random edits, offline spells, months passing, prunes and refills over 200 seeds |
| A removed phone can't let itself back in | A grown-up's phone removed, then trying its kept key |
| Private tables never leave the device | Every bundle sent in a test, inspected |

See [the simulator](../crates/sim/README.md) for the peer and recovery tests.
