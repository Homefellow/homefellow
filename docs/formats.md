# The exact formats

This page is for whoever builds it. The other pages say what the design is. This one fixes the details that get
stored or sent, because once a family has data those can't easily change.

The V1 format uses `log.needs = 1` for ordinary edits. Devices advertise rules 1001
to read [chore earnings moved between people](adr/010-chore-earnings-across-person-merges.md).
Versions 2 through 1000 are reserved for older simulator data. The only supported
requirements are 1 and 1001. The protocol, bundles and backups keep their existing versions.

## Contents

1. [Values](#1-values) · 2. [Ids](#2-ids) · 3. [Lines, groups and details](#3-lines-groups-and-details) · 4. [When a row is there](#4-when-a-row-is-there) · 5. [The clock](#5-the-clock) · 6. [A log entry](#6-a-log-entry) · 7. [Which change wins](#7-which-change-wins) · 8. [Keys](#8-keys) · 9. [Who belongs](#9-who-belongs) · 10. [A bundle](#10-a-bundle) · 11. [The mailbox's requests](#11-the-mailboxs-requests) · 12. [Events from a calendar](#12-events-from-a-calendar) · 13. [Repeating to-dos](#13-repeating-to-dos) · 14. [The mailbox is a queue](#14-the-mailbox-is-a-queue) · 15. [A copy of the household](#15-a-copy-of-the-household) · 16. [Three ways to get a copy](#16-three-ways-to-get-a-copy) · 17. [Files on the queue](#17-files-on-the-queue) · 18. [Waking](#18-waking)

## 1. Values

Every value in `change.value` is written as JSON: a string, a whole number, `true`, `false` or `null`.

| Type | Written as | Example |
|---|---|---|
| text | a string, in Unicode's composed form (NFC) | `"the Honda"` |
| number | a whole number, no further from zero than 9,007,199,254,740,991 | `2019` |
| yes/no | `true` or `false` | `true` |
| date | `"YYYY-MM-DD"` | `"2018-05-09"` |
| date, year left out | `"--MM-DD"` | `"--03-03"` |
| date, day left out | `"YYYY-MM"`, or `"YYYY"` | `"2022-06"` |
| date and time, of an event | the time on the wall, with no zone: `"YYYY-MM-DDTHH:MM"`. The zone is the event's `time_zone`. | `"2027-01-14T09:00"` |
| date and time, of a moment | UTC, to the millisecond | `"2026-11-20T14:02:07.120Z"` |
| a length of time | ISO 8601: one unit (days, weeks, months or years) and a count from 1 to 9,999 | `"P8W"`, `"P2D"`, `"P3M"` |
| one of a list | the word's id: lower case, underscores | `"air_conditioner"` |
| → another row | that row's id | `"7f3a…"` |
| emptied | `null` | |

- **Words in a list have an id and a label.** `air_conditioner` is stored. "Air conditioner" is shown. Ids are
  never renamed.
- **Text is always in composed form.** A value that isn't is refused when it's saved, so what's signed is exactly
  what arrives.
- **A line that has never been set has no change.** A line that was set and then emptied has a change whose value
  is `null`. Both show as empty.
- **Where a column says what empty means, that's what it means.** `uses.entity` empty is the household.
  `todo.who` empty is anyone. Elsewhere, empty means nobody has said.

## 2. Ids

**A random id** is 16 random bytes, written as 32 lower-case hex characters.

**A made-from id** is the first 16 bytes of the SHA-256 of the table's name and its parts, joined with the byte
`0x1F`, written the same way.

| Table | Made from |
|---|---|
| `entity_name` | the entity, and the name in its plain form (below) |
| `event_for` | the event and the entity |
| `todo_about` | the to-do and the entity |
| `event_change` | the event and the occurrence's original start |
| `event_source` | the calendar and the calendar's own id for the event |
| `file` | the SHA-256 of the file's contents |
| `guided_answer` | the question |
| an event or a to-do made by a rule | the rule's name and what it's about. A rule that makes two things has a name for each: `animal.grooming` and `animal.grooming.booking`. |
| `list_item` | the list, and the item's words in their plain form |
| the Groceries `list` | `groceries` |
| `chores_for` | the chore and the child |
| `chores_done` | the chore, the child and the day |
| `screen_calendar` | the device and the calendar |
| a `contacts_household` a CSV import adds | the label in its plain form, and the postal code's letters and digits in upper case |
| `contacts_tag` | the household, and the tag in its one form (schema.md) |
| `contacts_card_year` | the household and the year's four digits |
| `photos_pick` | the collection, and the photo's reference in its one form (schema.md): `file:<file id>`, `immich:<asset id>` |
| `photos_vote` | the pick and the person |

- **Each part is written as its value's text,** in UTF-8. A file's part is its SHA-256 in lower-case hex.
- **The plain form of a name:** trimmed, Unicode-compatibility-composed (NFKC), then lower-cased by Unicode's
  simple rule, which is the same in every language setting.
- **The parts an id is made from never change afterwards.** The door refuses a change to them. To "rename" an
  other name, the old row is marked gone and a new one is added.
- **Every add writes `gone` as `false`.** So adding "for Eli" again after it was removed brings the same row back.
- **Everything else has a random id,** including every to-do a person adds.

The detail tables (`person`, `animal`, `vehicle`, `appliance`, `provider`) have no id of their own: their row is
the entity's id. The one row of `household` has the id `household`. `change` rows are known by their log entry and their place in it.

## 3. Lines, groups and details

A change names a line: `table`, `row`, `column`.

**A group is one line.** Its `column` is the group's name, and its value is one JSON object holding every member,
with `null` for the empty ones.

| Table | Group | Members |
|---|---|---|
| `todo` | `timing` | `due`, `before_event`, `before_occurrence`, `before_todo`, `days_before`, `repeats_every`, `first_due`, `appointment` |
| `event` | `time` | `starts`, `ends`, `all_day`, `time_zone`, `repeats` |
| `event_change` | `time` | `starts`, `ends` |
| `entity` | `left` | `gone`, `gone_on`, `gone_why` |

So moving the dentist is one change: `event`, row 21, `time`, `{"starts":"2027-01-15T09:00","ends":"2027-01-15T10:00","all_day":false,"time_zone":"America/Chicago","repeats":null}`.

**An entry in `details` is its own line.** The `column` is `details/` and the entry's key.

| Kind of entry | Key | Example line |
|---|---|---|
| Typed, from the core's list | the entry's id | `details/filter_size` |
| Typed, from an add-on | the add-on's id, a colon, the entry's id | `details/meals:diet` |
| Free-form | `free:` and the name as typed | `details/free:Shoe size` |

Typed entries have an id and a label, like words in a list. Removing an entry is a change whose value is `null`.

An entry that doesn't fit the entity's kind any more is kept and not shown. If Biscuit's kind is changed from
dog to cat while Jo is filling in his licence, the licence stays in `details` and reappears if the kind is put
back.

## 4. When a row is there

A row is there while at least one change that **added** it still stands. A change adds a row when it sets the
row's `gone` to `false`, which every add does, and so does bringing a removed row back. In a table with no
`gone`, a row is there while its **anchor line** has a change that stands.

So if Sam adds a row, Jo adds the same row again, and Sam undoes his add, the row is still there, because Jo's
add stands. If Sam adds a row, Jo only edits it, and Sam undoes his add, the row isn't there.

A row that's there and whose `gone` is `true` is left out of lists and lookups. An entity that's gone can still
be opened: the Sienna's page shows that it was sold, and when.

| Table | Anchor line |
|---|---|
| `entity` | `type` |
| `event` | `time` |
| `todo` | `title` |
| `uses` | `provider` |
| `note` | `text` |
| `calendar` | `name` |
| `todo_done` | `todo` |
| every other table | the first column after `id` |

A detail table's row is there when its entity is and at least one of its own lines is set. A row whose anchor has been taken back isn't shown, whatever
else has been written to it. The other changes stay in the history.

## 5. The clock

A hybrid logical clock. Each device keeps two numbers: `time`, in milliseconds since 1970 in UTC, and `counter`.

**Making an entry:**

1. `now` is the device's clock.
2. If `now` is greater than `time`: set `time` to `now` and `counter` to 0.
3. Otherwise: add 1 to `counter`.

**Receiving an entry** whose clock is (`t`, `c`):

1. Take the greatest of `time`, `t` and `now`.
2. If that's `now` alone: `counter` is 0. If it's `time` and `t` together: `counter` is the greater of the two
   counters, plus 1. If it's `time` alone: `counter` plus 1. If it's `t` alone: `c` plus 1.
3. Set `time` to it.

If `counter` would pass its largest value, `time` moves on by one millisecond and `counter` starts again at 0.

**One entry for each number.** If two different entries claim the same device and number, the one in the bundle
with the lower mailbox number counts, and every device ignores the other. The mailbox refuses such a bundle in
the first place, so this is a backstop.

**A device can meet its own entries.** If a device is handed an entry of its own that it doesn't have (it lost
its last save in a crash, after sending it), it takes the entry as its own and carries on counting from after
it.

**A device's clocks only go up.** Each entry a device makes has a later clock than its last. Devices take a
device's entries in the order of their `number`s, and ignore any entry whose clock isn't later than the last
one they kept from that device. Every device sees the same numbers, so every device ignores the same entries.

**Across a gap that won't fill.** An entry whose earlier entries a device doesn't hold waits for them. Two things
end the wait (section 14): once the device has carried on past a recorded gap, or once the entries' device has
been removed, that device's entries are taken from the first one held after the hole, in order, as if the hole
were not there; the clock rule above still holds from the last entry kept. An entry from the hole that arrives
later (a copy that fills it) is taken in its place, and the device's entries are worked out again from all of
them.

**Written as** 12 hex characters of `time`, 4 of `counter`, a hyphen, and the device's id: `019ab3f2c1d0-0003-7f3a…`.
Compared as plain text, the later clock sorts last, and two can never be equal.

**A clock set ahead.** The mailbox stamps every bundle with the time it received it, and every device sees the
same stamp. An entry's *effective* time is its own, or the stamp plus five minutes, whichever is earlier. Entries
are compared by effective time first, and then, where that's equal, by their own clocks as written. Before its
bundle has been stamped, an entry is compared by its own clock.
The store records the earliest stamp even if the effective clock stays
the same. Only a changed effective clock needs a new comparison of the
affected lines. Bundle numbering is checked independently.
**Receiving never carries a clock past the cap.** When an entry's time is beyond its stamp plus five minutes, the
receiving device treats it, for moving its own clock, as that capped time with a counter of 0. Receiving never
moves a device's time beyond the latest of its own time, `now`, and the stamp plus five minutes. If the counter
is already full at that time, the device leaves its clock as it is.

Receiving any entry moves the clock, whether the entry is applied or held.

## 6. A log entry

```json
{
  "id": "…",
  "kind": "edit",
  "by": "…entity id, or null",
  "actor": null,
  "device": "…",
  "number": 41,
  "at": "2026-12-02T19:10:44.031Z",
  "clock": "019ab3f2c1d0-0000-7f3a…",
  "undoes": null,
  "needs": 1,
  "audience": "household",
  "rank": 0,
  "changes": [
    {"table": "vehicle", "row": "…", "column": "plate", "value": "ABC 123"}
  ]
}
```

- **`number`** counts this device's own entries from 1, with no gaps.
- **`rank`** is 0 for every entry in version 1, and an entry under either supported rule with any other rank is
  refused. It's there so that, later, a value typed by hand can outrank a
  model's reading: the winner of a line is the highest `rank`, then the latest clock.
- **Written out for signing** with keys in alphabetical order and no spaces (RFC 8785).
- **One save is one entry.** An entry is applied whole, in one transaction, or not at all.
- **An entry sets each line at most once.**
- **Only an undo has `undoes`,** and an undo always has it.
- **What's signed** is a line naming what kind of thing it is, then the canonical JSON. So a signature made for
  one kind of message can't be passed off as another.

### A person merge moving chore ticks

Retiring a live source tick requires `needs = 1001` for the whole merge. A new
destination tick writes all four fields (`chore`, `child`, `on`, `stars`), `gone = false`
and one `earning_source` text value on that row. Its JSON object contains exactly
`source` (row ID), `source_add` (entry ID), `from`, `into`, `chore` (row IDs),
`on` (full date) and `stars` (integer 1 through 3). The same edit retires
the named source tick and person. A tick already live on the survivor needs
no new add or binding. Validate the [complete chain](adr/010-chore-earnings-across-person-merges.md)
against standing changes before counting the original earning. Unmarked
rules-1 edits keep their prior meaning.

## 7. Which change wins

For each line, among the changes whose entries are **applied** and **not taken back**: the highest `rank`, then
the latest effective clock, then, should two ever be equal, the greater entry id. The last step is a backstop
so that every device picks the same winner whatever it's handed.

**Applied.** The device must support the specific rules named by `needs` to apply an entry.
Otherwise it's **held**: kept exactly as it came, not written to the tables, and applied when the app is
updated. Its clock still counts for keeping that device's entries in order.

**Taken back.** An undo entry names another entry in `undoes`. It counts only if all of these hold:

- the two entries have the same `by`;
- the entry it names is an `add`, `edit` or `done`.

An undo that doesn't meet them is ignored by every device. So is an undo that was itself ignored because its
clock didn't go up. An undo that arrives before the entry it names waits
for it. Undoing an undo isn't possible: to redo, make the change again.

**Calendar lines.** For an event on a calendar, the calendar's lines (`title`, `time`, `place`, `status`,
`calendar_notes`, `calendar_notes_cut`) are set
by entries of kind `calendar` from the device that sends that calendar. So the ordinary rule orders them
correctly. The one exception is the `add` that first makes an event in Homefellow: it sets those lines so the
event shows at once, and the sending device's entries follow once the calendar has it.

Each device keeps two small local tables to do this quickly: for each line, which change is winning; and the ids
of entries that have been taken back.

## 8. Keys

| Key | What it is | Where it lives |
|---|---|---|
| A device's signing key | Ed25519 | On the device, in secure storage, never backed up. The public half is in the member list. |
| A device's sealing key | X25519 | The same. Used to receive a new household key. |
| The household's key | 32 random bytes, numbered from 1 | On every device that belongs |
| The recovery key | A signing key and a sealing key, both made from the recovery code | The secret halves exist only as the code. The public halves are in the member list. |
| An invite's key | A signing key made from the invite code | Exists only as the code. Its public half is in the signed authorisation. |

- Bundles and files are sealed with XChaCha20-Poly1305 under the household's key, with a random 24-byte nonce.
- A sealing key that would give a shared secret anyone could work out is refused, before a device is let in and
  before anything is sealed to it.
- Sealing something to one device, or to the recovery key, uses an X25519 sealed box.
- These come from well-known libraries. Nothing here is a new cipher.

## 9. Who belongs

The mailbox keeps the **member list**: each device's id, its two public keys, whether it's an adult's, and the
numbers, in the household's one count, at which it joined and was removed. The list also holds the recovery
key's public halves, and the version at which the household's key last changed. The order members or keys are
listed in never matters: two lists with the same members are the same list. Written out, members are in the
order of their ids. The list has a version number that goes up by one with every change, and the
household's key number.

The mailbox can't read anything, but it's the one place that orders who joined and left. Every membership
request from a device that belongs is refused unless it names the current version of the list, so two can't
happen at once. A join names the version through its authorisation. A device recovering first asks the mailbox
which household its ticket is for, and is told the household and the list's version.

**The mailbox orders membership; it can't forge it.** Every join and removal is passed to every device with the
signatures that justify it, and each device checks them itself. A device ignores a join or a removal that
doesn't check out, ignores everything from a device that joined that way, and tells the family.

**Starting.** The first device sends the household's id and its public keys. It's the first adult.

**Inviting.**

1. The inviting device makes a code: 20 random bytes. What it shows, as a link or to scan, is the mailbox's
   address, the household's id and the code.
2. From the code it works out three values that can't be worked back: a **ticket**, a **wrap key** and the
   **invite's signing key**.
3. It seals a welcome package with the wrap key: the household's id, every household key so far, and the member
   list as the inviting device knows it. So the new device starts from a list a member vouched for, not from
   whatever the mailbox says.
4. It signs an authorisation: the ticket's hash, the public half of the invite's key, adult or child, and an
   expiry a day away.
5. It sends the package, the ticket's hash and the authorisation to the mailbox, naming the list's version.

**Joining.** The new device works out the three values from the code. It makes its own keys, signs their public
halves with the invite's key, and sends the ticket, its public keys and that signature. The mailbox checks the
hash, the expiry and that the ticket is unused, adds the device to the list and hands back the package. If the
answer is lost and the same device asks again with the same ticket and the same keys, it's handed the package
again. The package is deleted once that device has made its first signed request, or when the invite expires.

**An invite lets in one device.** The member list remembers every invite that's been used, and a second join on
the same invite is refused, by the mailbox and by every device.

Every other device then checks the chain for itself: an adult's device that belonged signed the authorisation,
the authorisation names the invite's key, and the invite's key signed the new device's keys. The mailbox never
sees the code, so it can't make that last signature.

**Removing.** An adult's device sends, signed: which device to remove, and a new household key sealed separately
to each device that remains, and to the recovery key. In one step the mailbox marks the device removed, moves
the key number on by one and stores the sealed keys.

- From then on the mailbox refuses any bundle sealed with an older key number.
- A device that was offline finds its bundle refused, collects the removal, takes the new key from it, seals its
  unsent entries again and sends them. So nothing new is ever sealed with a key a removed device holds.
- **A device takes a household key only from something signed by a member:** a welcome package, a removal it has
  checked, or keys sealed to the recovery code in a change an adult signed. It never trusts a key merely because
  the mailbox handed it over.
- An entry from a device is accepted only if its bundle came after the device joined and before it was removed.
- Invites still waiting are cancelled, since their packages hold only the old keys. A device refuses a join
  whose authorisation is older than the last change of key.

**Setting the recovery code.** An adult's device makes the 24 words, and from them the recovery key. It sends,
signed by the device: the recovery key's public halves, and every household key so far, each sealed to the
recovery key. It also sends a second signature, made with the recovery key itself, over the household's id, the
member list as it stands, and those sealed keys. Only a device holding the words can make that second
signature. This changes the member list like a join or a removal does: it takes a number in the count and moves
the list's version on.

The first device sets one as soon as it has its household: a new recovery key is made when a household is
started, never one kept from before. **Every adult's device holds the recovery key:** setting the code sends its
words for each adult's device on the list beside the signed change, never inside it (`words_for`: for each, the
device and the words in a sealed box to its sealing key), so a device from an earlier build still checks the
change; a box is checked by opening it and comparing the key it makes with the one the change sets. A new adult's
device gets them the same way once its join has been collected: the next adult's device holding the words that
collects it sets the same code again with a box for it (the key doesn't change, so nothing else does); until they
arrive, the new device says "The recovery key will arrive from another phone". The words never travel in an
invite's welcome package, so a link and a kept package are never standing admission. A device that recovers has
them. A child's device never does. So the 24 words can be shown on any adult's device, whenever asked; they are
the same key written down.

A device keeps the key in its secure storage as the item `recovery_key`, the one item marked to follow the person
to their other devices where the platform offers that. The item holds JSON, one key for each household (a person
may be in more than one): `{"keys": [{"household", "name", "number", "words", "set_at", "set_by_device", "set_by"}]}`, with the
household's id, its name as last known (kept up to date when it changes, so the app can ask "Bring back the
Riveras?"), the number of the change that set the key, the words, when it was set (when the mailbox received that
change, or, for a device given the words later, the change that gave them; while it isn't yet seen, when it was
made), and the id and name of the device that set it (the name filled in once that device's row arrives). The same words kept again keep when and by whom they were first set.
The app lists them newest first, so several households of the same name are told apart: "The Riveras, set up
November 24 on Sam's iPhone"; a key kept by an earlier build says neither, and comes last. A key is used only for
its household, and only while that household's member list names it: a device that collects a later change of
recovery key drops that household's key (or keeps the new one, if it is an adult's). **A key the device knows is
stale is dropped:** one for its household, set no later than the last membership change it has collected, while
the list names another recovery key. An adult's device checks at every sync, when it collects its own removal,
and before it forgets the household; only that entry goes, so a newer key the person's other devices put in the
item stays. Starting a household adds its new key beside the others.

**Removing an adult's device replaces the recovery key in the same request,** so a lost phone that held the words
can't let itself back in: the removal carries a new code (with its words for the adults' devices that remain, not
the one being removed), and the mailbox applies the two together or not at all: first the change of code, then the
removal, made against the list the change leaves, so the new household key is sealed only to the new recovery key.
A retry makes both again from the list as it then stands, so no other change of code in between (another adult's,
or one the removed device makes) can leave the new household key sealed to a code the removed device holds. The
mailbox refuses the removal of an adult's device without one while the household has a recovery key
(`bad_request`). A device that is no longer a current member never shows the words, and its kept key opens nothing the
household made after its removal: the ticket it names is gone from the mailbox, and no later key is sealed to it.

**Changing the recovery key is never silent.** On any change of the recovery key (a code set again, or one made
by an adult's removal), the device that made it writes a new backup at once where the app keeps one (the app is
told: `backup_wanted`), and every adult's device says, until the person has seen it, that the words written down
have changed, and why: a phone was removed (which), or someone chose new words (who) ("The recovery words changed
when Sam's iPhone was removed. Write down the new ones." or "Jo chose new recovery words."). A backup sealed to an
earlier key is
refused by its own name, `backup_from_earlier_key` ("This backup is from before the recovery words changed").
Setting the same code again to share it with a new adult's device is not a change.

**A kept key is never used on its own.** Recovering with the key kept in secure storage (it followed the person) is
done only after the person chooses it, and the app asks first which household (by the name kept beside the key),
which person they are, and "Is this phone a grown-up's?": the device refuses to recover with a kept key unless
that answer, yes, is passed in. A key that reached a child's device through a shared keychain must not make it an
adult's.

**Only a current adult's device writes or deletes the kept item,** except that an adult's device removed drops its
household's stale key (above). A child's device that sees it through a shared keychain, and a removed device (one
that removed itself included), never otherwise change it: they could overwrite or delete the adults' newer key on
every device the keychain reaches. Whether the item really follows
the person (the platform's syncing is on) is what the app reports, and nothing else. If the person isn't said yet, the device recovers first and asks "Which one are you?" after, as it does
when joining side by side.

A household started by an earlier build has a recovery code only if an adult set one, and its devices keep no key
until an adult sets one again.

**Recovering.** A device that has only the words can trust only what the words can check.

1. It asks the mailbox which household its ticket is for, and is told the household and the list's version.
2. It signs its public keys, with the household's id, using the recovery key, shows the ticket, and is added as
   an adult.
   The words can come from the person, or from the recovery key kept in the device's secure storage (it followed
   the person from another device of theirs), with nothing typed.
3. It reads the household's membership changes alone (section 14): numbers rise, and bundles between them may be
   left out. It finds the change that set this recovery code and checks
   the second signature with the key its own words make. That proves the member list as it stood then, and the
   household keys sealed then.
4. From that list, it checks every later join and removal in turn, as any device does. Each names the list's
   version it was made against, so one left out makes the next fail to check. Keys from later removals come
   sealed to the recovery key inside removals signed by adults on that checked list.
5. Only then does it treat the list and the keys as the household's, and only then does it seal anything.

Nothing the mailbox says is taken on trust: not the first device, not the list, not a key. A mailbox that makes
up a history can't make the second signature, so the device refuses it and says so.

**What the words can't show** is whether the history handed over is complete. A mailbox can leave off everything
after some point, anywhere from the change that set the code onward, and do so consistently. The recovering
device then gets a household that was true at that point, with the keys from then.

- If what was left off includes a removal, what the device seals next can be read by the device that was
  removed.
- If the removed device was an adult's, that device and the mailbox together could go on to sign changes the
  recovering device accepts.

Both need a dishonest mailbox. Closing them needs something beyond the words, such as another member confirming
the recovery.

**A recovery that's refused can be abandoned.** The device forgets what it collected and its own keys, and can
try again with other words or be invited. The mailbox still lists the device it admitted, and the family removes
it like any device they don't recognise.

**When someone leaves, the code is changed first, and their devices removed second.** A removal seals the new
key to the recovery key, so the recovery key must already be one the leaver doesn't know: removing an adult's
device does this itself (above); removing a child's device leaves the key as it is, since no child's device holds
it.

The code changes when an adult's device is removed, so moving to a new phone side by side and then removing the
old one changes it: the new phone writes a new backup and shows the new words. Other devices
check a recovering device's signature against the recovery key in the member list.

**Abandoned devices.** A device admitted whose join or recovery was then given up (its answer lost and never asked
again, or an abandoned recovery) stays on the list, an adult's or a child's. While it has never acknowledged, it
holds off grace-period pruning for items after its join (section 14), though it never pins items past the mailbox's
limit (`limit_ms`, default 30 days). The family sees which device that is and since when (`holding_back`), and an
adult removes it like any device. If an unacknowledged device later collects from before what's held, the mailbox
answers `too_far_behind` so it catches up from a copy.

**A child's device** holds the same household key and the same data as any other, and makes changes like any
other: it adds, changes, ticks, removes and undoes, and sends the readings of its own calendars. Every device takes
its entries as it takes anyone's. **What it can't do is manage who belongs:** the mailbox refuses membership
requests from it (inviting, removing a device, setting the recovery code), and every device ignores a membership
change it signed. So it never holds the recovery words, and it's always a child's.

**A device's own row.** A `device` row is made by its own device's `join`, and a `remove` records another's
`removed_at`. An ordinary entry counts only for its own device's `name`, `person`, `rules_version`, `app_version` and
`type` (phone, tablet, computer or frame: what it says it is, in its `join` and afterwards); a device's `adult`, and
every other device's row, are never taken from one. A build from before `type` keeps its lines in its record and
shows them once it's updated. Who belongs, and who is an adult's, goes by the signed member list.
A device's `device_settings` row (its id the device's) says whether it's the household's, shared, and how it
shows the family screen. `shared` and a shared device's `name` and `code` count from any device's entry like other
lines; each device's door keeps them to grown-ups (below).

**A device is a person's or the household's.** A person's device acts with that person's powers: a grown-up's
anything, a child's everything but setting chores and rewards, giving them, taking a star back, making,
renaming or removing lists and their items, changing the `role` or `lives_here` of a person already here or marking
one gone (a person it adds is given them as sent), and ticking a chore on any day but the household's today (by the
device's clock in the household's zone, once it has one) (a child may turn their own device's family-screen layout
on and choose what it shows, including its own `screen_calendar` settings). **A shared device** (`device_settings.shared`, or before that is said, its own joining as shared,
kept on the device) has no person and is admitted as one that isn't a grown-up's. Its door refuses everything but
ticking chores, adding to lists and ticking them, and saying a to-do is done and by whom (including untying a
repeating to-do from its future appointment); taking a star back and
giving a reward only with the grown-ups' code; and taking back what it did in the last ten seconds, with the
opposite change (it makes no undo entries). No device makes itself shared, and no grown-up's device is made
shared. The family-screen layout (`family_screen`) changes what a device shows—hiding private to-dos, notes and lists
and applying `screen_calendar` visibility (with `busy_only` hiding event notes too)—never what it may do: a
person's iPad in it keeps that person's powers and access to Home, Ask and notes. Every device takes another's entries as it takes anyone's: these
limits hold on the device that makes the change, as a child's device's do.

**The household's home hub** (`limits::Role::Node`; "Home hub" in the apps, `homefellow-node` itself, see
[home-node.md](home-node.md)) is a device admitted as one that isn't a grown-up's, with no person, that
`device_settings.node` marks (or, before that is said, its own joining as one, kept on the device as
`device.node`). Which role a device has is decided in this order: a grown-up's, as the signed member list says,
first, whatever its settings say (so `node = true` written for a parent's phone changes nothing); then the home
hub; then shared; then a child's. The hub reads the whole household (it keeps a copy, answers copies, backs up and
runs lookups for Ask on the hub) and never shows a family screen. Its door refuses everything but what a grown-up
has let it write, each off until said (`device_settings.node_write_lists`, `_calendars`, `_todos`, `_home`): adding
to lists and ticking items (the Groceries list with its first item); a calendar feed's readings (its calendar,
events and occurrences, as a `calendar` entry); adding to-dos, changing them and saying they're done; the home's
details and notes. It never removes anything, never changes devices' settings (its own included), and makes no
undo. `node` and the `node_write_*` settings count from any device's entry like other lines; each device's door
keeps them to grown-ups. Like a child's device, the hub can't manage who belongs.

**Membership evolution & unknown items.** Membership record bodies (`Start`, `Join`, `Remove`, `SetRecovery`,
`Authorisation`, `Member`, `MemberList`) are frozen in v1 and never gain new fields. New membership semantics are
introduced as a new `DeliveryItem` `type` tag (and future bundle envelopes bump `Bundle.version` above 1). An older
build encountering an unknown `DeliveryItem` `type` or a bundle `version > 1` fails closed before advancing
`collected_to` or acknowledging past it, halting sync with `upgrade_required` until updated. A known membership item
whose signature or rules check fails is refused (`membership_rejected`), never applied, and never acknowledged.

## 10. A bundle

One device's entries, in order, sealed together.

| Part | Sealed? | Holds |
|---|---|---|
| Format version | No | 1 |
| Household | No | its id |
| Key number | No | which household key sealed it |
| Device | No | its id |
| First and last entry numbers | No | this device's `number`s inside |
| Entries | **Yes** | the log entries, as in section 6 |
| Signature | No | by the device's signing key, over everything above |

The mailbox adds two things: the bundle's **number** in this household, counting from 1, and the **time it was
received**. A device keeps both with every entry, since they're needed to work out which change wins. Membership changes take numbers from the same count, so every device sees joins, removals and
bundles in one order.

A bundle is at most 256 KB, measured as written out. Sending the same bundle twice gets the same number back,
even after its bytes are dropped (section 14): the mailbox keeps the head of each device's last bundle (its first
and last numbers, its fingerprint, its number and stamp) for good, so a device that lost the receipt learns its
bundle's number and never counts its own bundle as missing.
A different bundle under numbers already stored is refused. A device's entry numbers must carry on from the
last one stored; if they don't, the refusal says which number was last stored, so a device that never got its
answer can send only what's missing.
The parts that aren't sealed are bound to the sealed part, so none can be swapped.

In ordinary sync the sender loads just enough unsent entries to fill one
bundle in number order. It persists the sealed bytes before sending. A
retry after restart sends those same bytes. Older pending lists and lists
prepared to repair gaps keep every sealed bundle for retry. A receipt
or collect confirms it. Refusals such as a key change can require resealing.
Later entries stay in the unsent queue until their turn.

## 11. The mailbox's requests

Every request but the first two is signed by the device's signing key, and refused if the device isn't on the
member list.

| Request | Does |
|---|---|
| Start a household | Makes the member list |
| Join, with a ticket | Adds a device, returns the welcome package |
| Leave an invite | Stores a package, a ticket's hash and an authorisation |
| Remove a device | Changes the list and the key number; for an adult's device, with a new recovery code in the same request |
| Read the member list | Returns it, with its version and the key number |
| Collect my sealed keys | Returns household keys sealed to this device |
| Send a bundle | Stores it, returns its number and the time received |
| Collect bundles after a number | Returns them in order, or `too_far_behind` (section 14). Accepts an optional `ack_through` to acknowledge in the same transaction, and returns optional `has_wanted` and `holding_back` so caught-up devices can skip `/v1/wanted` |
| Say how far I've stored | Moves this device's position on (section 14); writes nothing once the device has acknowledged at least once and its position doesn't advance |
| Read who belongs after a number | Returns only the membership changes after it, never `too_far_behind` (section 14) |
| Cancel an invite | Deletes an invite this device left that hasn't been used (section 16) |
| Store or fetch a file | A sealed file, known by an address made from the household's first key and the file's id, so the mailbox can't tell whether it holds a photo it has seen elsewhere |
| Leave or fetch an invite's copy | One copy of the household per invite, in parts (section 16) |
| Say a copy is wanted; leave or fetch the answer; what's wanted | A copy on request, in parts (section 16) |
| Say a file is wanted | Asks whoever holds a file to store it again (section 17) |
| Set how to wake me | Keeps the device's wake address (section 18) |
| Set or use recovery | Stores the recovery key's public half and ticket, with each adult's box beside it; admits a device |
| Watch for changes (`GET /v1/watch`) | Optional WebSocket upgrade (`Upgrade: websocket`). Authenticated by `Homefellow-Household`, `Homefellow-Device`, `Homefellow-At`, `Homefellow-Nonce`, `Homefellow-Signature` over `("GET", "/v1/watch", at, nonce, household_text)` — the household never appears in the URL. Pushes a contentless `"poke"` text frame to other connected devices whenever a change is stored; `"ping"` is answered `"pong"` at the edge. Close `4003` (`removed`) ends watching after one sync; `4004` (`replaced`) ends watching for the older socket. Mailboxes without `/v1/watch` refuse non-POST requests with `400`, and clients fall back to polling |

**What it checks:** the signature, the member list, the key number, the list's version on membership requests,
and sizes. It never opens anything.

**A request is good for a few minutes,** by the mailbox's clock, and once. Mutating requests and `GET /v1/watch`
upgrades always persist their nonces so a captured request can never be replayed. On hibernating serverless
deployments (Cloudflare Durable Objects), idempotent read-only requests (`/v1/members`, `/v1/keys`, `/v1/collect`
without `ack_through`, `/v1/file/get`, `/v1/membership`, `/v1/copy/invite/get`, `/v1/wanted`, `/v1/copy/answer/get`)
enforce single-use nonces in memory between evictions and rely on the device signature plus the ±5-minute clock
window across isolate eviction, since every response is ciphertext only a member can open. A device whose own clock
is off is told the mailbox's time in the refusal, tries again using it, and remembers the difference for next time.
This is separate from the clock on entries.

**Retrying an invite.** If the answer is lost, the device signs a new request with the same authorisation and
sealed welcome package. The mailbox acknowledges an identical, unused invite from the same device without
changing its expiry or the copy attached to it. A different package or sender under that ticket is refused
with `already_exists`. Joining still consumes the ticket once.

**What's never refused for lack of room:** removing a device and changing the recovery key. A full household can
always shut out a lost phone.

**Every refusal has its own name,** so a device can act on it without reading a message: a stale key, a stale
list, a used ticket, numbers that don't carry on, a different bundle under the same numbers, too many tries, too
far behind, a request it doesn't know, an upgrade required (`upgrade_required`, HTTP 426), temporary maintenance
(`maintenance`, HTTP 503 with optional `retry_after_secs`), or a retired household (`household_gone`, HTTP 410 —
strictly advisory; an untrusted mailbox never causes a device to delete local data). Clients decode refusals by the
JSON body's `"error"` tag first and fall back to the HTTP status only when no structured `"error"` tag is present;
an unrecognized `"error"` tag is preserved as `unknown` rather than misclassified as `unknown_request`, and an
unreadable HTTP 2xx body surfaces as `unreadable_response` rather than `transport`. Clients also send advisory
`Homefellow-Protocol: 1` and `Homefellow-App: <version>` headers.

**Signature verification on the wire** hashes the raw HTTP request body bytes once (`SHA-256`) rather than
re-serialising the parsed request struct.

**What it keeps** is in section 14: bundles and files only until everyone has them, and never past a limit.

**A request the mailbox doesn't know** (an older mailbox, asked for a copy) is refused by that name,
`{"error": "unknown_request", "path": "/v1/copy/want"}`, never as a bad request; over HTTP it is a 404 with that
body, and a 404 with no body counts the same. Only that refusal tells a device the mailbox is an older one; it then
carries on without what it asked for (no copy left with an invite, nothing acknowledged). Any other refusal of a
queue request (section 14) is handled as that refusal.

## 12. Events from a calendar

**An event Homefellow adds carries a link back.** Its URL field in the calendar is `homefellow://event/` and the
event's id. Any device with that calendar may write it.

**The sending device, meeting an event in one of its calendars, finds which event it is in this order:**

1. the link in its URL field. The event is the one the link names, even if this device hasn't yet received the
   entry that added it;
2. a row in `event_source` for the calendar's own id for it, on any calendar this device sends. So an event moved
   between two calendars the same device sends is still the same event, and its `calendar` is updated;
3. otherwise it's new: a random id.

Every event read gets a row in `event_source`, linked ones too, so a later change of the calendar's id for it is
followed.

**One link, one event.** If two events in a phone's calendars carry the same link (someone duplicated an event,
or pasted a link), the link belongs to the one already mapped to that event in `event_source`, or failing that
to the one whose calendar id sorts first. The other is treated as having no link. The answer doesn't depend on
the order the calendar lists them in.

**A reading** says which calendar, the range read, whether the device had permission, whether the read finished,
and the events found. The range, and each event's start and end, are given as exact moments as well as the time
on the wall and its zone, so "inside the range" means the same on the phone and in the core whatever zone an
event is in.

**An event's own notes** in the calendar ("Bring insurance card. Ask about sealants.") come with it, and an
occurrence's own notes where they differ from the event's. They're stored as the calendar's notes
(`calendar_notes`), apart from the family's `note`, and follow the calendar's rules like its other lines. A phone
sends at most 4,001 characters of an event's notes (Unicode scalar values), and `""` for every event of a calendar
shown as busy only; the core keeps 4,000, cut at a character boundary, and `calendar_notes_cut` says they were
longer. Notes that are blank once cut are none. In a reading, text is the notes, and empty text or `null` is none;
a reading that leaves `notes` out says nothing about them, and what was read before is kept. An occurrence with no
notes of its own shows the series' notes. A long reading is sent in parts small enough for the core to take each
whole.

**A long range can be read in parts.** The parts of one pass each say the pass's whole range, and the last says
it's the last. What's gone is judged once, when the last part arrives, over everything seen in the pass.

**A reading that didn't finish, or had no permission, changes nothing:** no events, no "last read", and it
doesn't make the calendar.

**A device sends only what changed** since it last read. A reading that changes nothing makes no entry, except
that `read_at` is refreshed once it's more than a day old, so other devices can see the calendar is still being
read.

**Before writing an event to a calendar,** a device records the intent in `calendar_write`, then looks for an
event already carrying the link, around the event's own date. So stopping halfway and starting again never
writes it twice. A reading that meets the link settles the intent. An event is written with its zone and its
repeat, so it reads back as it was written.

**Gone.** An event is marked gone from its calendar only when the read finished, the device had permission, the
event falls wholly inside the range read, and the event wasn't there. A repeating event is judged by whether any
of its occurrences falls wholly inside the range: if one does and the calendar no longer has the event, it's
gone, wherever its first occurrence was.

**Skipped occurrences.** A reading lists, for each repeating event, the occurrences the phone's calendar
returned, as exact moments. One the pattern would make and the calendar didn't return, inside the range, is
recorded as skipped. Nothing is judged if the list is empty, holds a start the pattern doesn't make, or the
pattern isn't understood; the reading says so.

**Who may set what.**

- A calendar's `sent_by` is set by the device that first sends it. Afterwards a device can only set it to
  itself: that's how another device takes over.
- An event's `calendar`, and its calendar lines (`title`, `time`, `place`, `status`, `calendar_notes`,
  `calendar_notes_cut`), are set by `calendar`
  entries from the device that sends that calendar, and by the `add` that first makes an event in Homefellow.
- **The calendar outranks the add.** For those lines, if any `calendar` entry from the sending device stands,
  the latest of those wins. Only if there's none does the latest add that made the event win. So an add for an
  event the calendar already has can't change its time, and the result is the same whatever order things
  arrive in.
- An `event_source` row is made only by the device that sends that calendar.
- An occurrence's `event_change` row (skipped, moved, or with its own title, place or notes), on an event on a
  calendar, counts only from `calendar` entries by the device that sends that calendar, every line of it. So after
  a take-over the earlier sender's late reading loses, for occurrences as for events.
- A calendar's `shown_as` counts only from the device that sends it.
- A change that breaks these is refused when it's made. One that arrives from another device is kept in the
  record and never wins. Every device leaves out the same changes.

**When another device takes over sending a calendar,** it matches by the link, then by the calendar's own id as
the earlier sender recorded it, then by an exact match of title and start. What it can't match becomes a new
event. Only what its own finished reading shows absent is marked gone. At the moment it takes over, it says again each
event's calendar lines and each occurrence's `event_change` row as the earlier sender left them, and its own
shown-as, so no event falls back to an older time.

**An event moved to a calendar that a different device sends** is matched by its link if it has one. If it was
made outside Homefellow and has none, it becomes a new event on the second calendar and is marked gone from the
first, and what was attached to it stays with the first.

**"Shown as"** is kept on the sending device, against its own calendar, and only that device sets the calendar's
`shown_as`. For "busy only" the device sends times and whether the event is cancelled, and nothing else; for "off",
nothing. A calendar's events show their title, place and notes only while it's shown as everything: on every
device and in every answer, busy only and off hide them, even ones sent before. Switching stops them showing; it
doesn't unsend them, and they stay in every device's record.

**A birthday's event** is all day, yearly, and for the person. A birthday with no year starts from the year 2000.
February 29 falls on February 28 in other years.

**A second phone and a shared calendar.** A phone's first reading of a calendar that looks like one the
household already has (the same name and account, sent by another device) is refused, unless the person has
said it's a different calendar. The app asks: the same one, or a different one? Saying it's the same links it.
If a second copy was already made, linking merges it back: events are matched by the link, then the calendar's
own id, then title and start, keeping everything attached.

**A device that has a calendar but doesn't send it** (Jo's phone and the shared Family calendar that Sam's phone
sends) can be told which of its own calendars is that one. The link is kept on the device. It may then write
events Homefellow adds to that calendar. How two phones recognise a shared calendar as the same one without being
told is still to be checked on real phones.

**Undoing the add of an event that's already in a phone's calendar** takes it out of Homefellow, and the next
reading brings it back, because it's still in the calendar. Removing it for good means deleting it in the
calendar.

## 13. Repeating to-dos

A repeating to-do is never "done". Each tick moves it on.

- **Last done** is the latest `on` among its standing ticks that aren't skips.
- **Moved on from** is the latest `on` among all its standing ticks, skips included.
- **Next due:** its appointment's day, if it has one that's after "moved on from". Otherwise "moved on from" plus
  the gap. Otherwise `first_due`. Otherwise no date.
- **An appointment counts only while it's after "moved on from".** One that has passed needs no clearing.
- **A tick or a skip dated before the appointment's day unties it,** in the same entry: `appointment` is cleared
  with the rest of the `timing` group unchanged. The round ends there and the next is counted from the tick. The
  event itself isn't touched. Undoing the entry brings back both the round and the appointment.
- **A to-do timed from a repeating one** is due that many days before its next due date. It counts as done for
  this round if it has a standing tick after the other's "moved on from".
- **Adding months or years keeps the day of the month,** or takes the month's last day where it has fewer: a
  month after January 31 is the last day of February.
- **A to-do can't be timed from itself,** directly or through others. If two devices make a loop at the same
  time, the link with the later clock is ignored.

A to-do that doesn't repeat is done when it has a standing tick made since its timing was last set. So a
repeating to-do changed to a date isn't done at once because of its old ticks.

**A to-do timed from a repeating event, with no occurrence named,** is due before the event's next occurrence
after the to-do was last ticked, or after it was made if it never has been. "A week before Eli's birthday"
comes round every year.

**A to-do timed from an event that's cancelled or gone, or from a to-do that's ended,** stops showing. It's
still listed with all to-dos, with the reason.

**The first due date is a day,** shown as that day. Only a date worked out from the last time and the gap is a
target, shown as "the week of". Which day a week starts on is the household's setting.

**Chains are short.** A to-do can be timed from another, which is timed from another, at most eight deep; a
longer chain is refused when it's made.

## 14. The mailbox is a queue

The mailbox holds the household's changes until every device has them, and no longer. It isn't a history: every
device holds the history itself.

**What it keeps, and for how long.**

| Kept | How long |
|---|---|
| A bundle | Until every device that belongs has stored it, plus a grace period; never past the limit, stored or not |
| A file | Until every device that belongs has fetched it or said it holds it, plus the grace period; never past the limit |
| Membership changes: starts, joins, removals, recovery set | Always. They hold device keys and sealed household keys, no names, and every device needs them to check who belongs |
| The member list, the household keys sealed to devices and to the recovery key | Always |
| An invite, and its copy (section 16) | Until it's used, cancelled (by a removal, or by the device that left it), or past its expiry (a day; 10 minutes side by side) |
| A wanted copy and its answer (section 16) | A day from being asked for |
| Each device's position, and its wake address | While the device belongs |

The **grace period** (default 3 days) and the **limit** (default 30 days, counted from when the mailbox received
the item) are the operator's settings. A family's own mailbox may set "keep everything": no limit and nothing
dropped. The settings never change what a device does; they only change when `too_far_behind` happens.

A bundle "stored by every device" means every device that belongs, not removed, has a position at or past its
number. A device that joined counts from its starting position (below), so it never holds back what came before
it. While an invite's copy or a wanted copy waits at the mailbox, nothing numbered after that copy's position is
dropped before the limit.

**Unacknowledged devices never pin storage past the limit.** A device says how far it has stored before its first
collect (even at 0). Until a device has acknowledged, its position stays at its starting position, so grace-period
pruning does not drop newer items early; however, the limit clock always runs from when the mailbox received each
bundle or file, so an abandoned device cannot pin mailbox storage past `limit_ms`. Devices that have never
acknowledged are listed in `holding_back` so grown-ups can remove them.

**Numbers never restart.** Dropping items leaves holes below a point; the next bundle carries on the household's
count.

**A device's position** is the last number in the household's count up to which it needs nothing more from the
mailbox: every item at or below it is in its own database, durably (applied, held, or waiting for an earlier entry
of its device), or is a membership change it has checked, or is one of its own bundles, or is in a **gap** it has
recorded (below). A bundle it skipped for any other reason is never covered: a bundle it refused (it didn't check
out) is recorded, and the device never acknowledges at or past it while it stands. It moves only by the device saying
so, signed:

| Request | Fields | Answer |
|---|---|---|
| Say how far I've stored (`/v1/ack`) | the household, `through`: a number | nothing. A number lower than the device's position changes nothing; one past the household's latest number is a bad request |

Collecting doesn't move it. A device can collect, fail to store (it stops, its storage is full, an entry doesn't
check out) and collect the same again; if collecting counted, the mailbox would drop what the device never kept.
So a device says how far it has stored after each round it has saved, and never further. An acknowledgment says
"I need nothing at or below this from you", not "I hold all of it": numbers in a recorded gap are covered because
the device has given them up, and nothing it has merely skipped is.

A device's **starting position** when it joins is the position of its invite's copy, if the invite had one, else
the number of its own join. A recovering device starts at the number of its admission.

**Too far behind.** The mailbox keeps, for the household, `held_after`: every bundle numbered above it is still
held; some at or below it may be gone (0 while nothing has been dropped). Collecting after a number lower than
`held_after` is refused, with the household's last number:

```json
{"error": "too_far_behind", "held_after": 4120, "last": 4188}
```

The device doesn't take `held_after` on the mailbox's word alone. It refuses the claim (a fault, and it stops)
unless `held_after` is at most `last`, and keeps every claim it accepted, with when, so the app can show where a
gap came from. The next collect after `held_after` must hand over `held_after + 1` or say there's nothing yet, as
any collect must (a gap otherwise). A collect that later comes back empty while the device is still below a `last`
it accepted is a fault it records (`short_collect`), since the mailbox said it held that much.

**A false claim never sticks.** "Too far behind" ends whenever a collect after the device's position succeeds (the
mailbox holds what comes next after all) or its position reaches `held_after`. Whatever state it is in, a device
with a recorded gap keeps asking for it, so a gap made by a false claim is filled by any device that holds it.

What the device does next, in order:

1. It reads the membership changes it lacks (below), so it knows every number in between that was a membership
   change.
2. It works out what it is **missing**: the numbers after its position and up to `held_after` that are neither a
   membership change, nor one of its own bundles (it holds those, whether or not it collected them back; it knows
   their numbers from the mailbox's receipts), nor an entry it already holds. If nothing is missing, it simply
   carries on from `held_after`: there is no gap.
3. Otherwise it asks for a copy naming what it is missing (section 16), and loads any answer (section 15). Each
   answer shrinks what's missing; while something is, it asks again.
4. It **carries on without it** when its request has gone a day unanswered, at once when it is the only device
   that belongs, or when the person says so: it moves its position to `held_after` keeping everything it has,
   and records the numbers still missing as its **gap**. It keeps a request standing (asking again whenever one
   expires) for as long as it has a gap, so a device that turns up later and holds any of it fills it.

A gap is a recorded fact, not a fault. After one, each other device's entries carry on from the first bundle of
theirs the mailbox hands over: nothing is refused as "doesn't carry on" across a recorded gap, and once the device
has carried on, a device's entries after a hole in them are applied from the first one held after it (section 5),
so nothing it holds is hidden; a copy that later brings the hole's entries puts them in their place. The app shows
one of three states: **waiting** (asked, not yet carried on), **carried on with a gap** ("Some changes from before
November 3 may be missing", the date being the stamp of the first item it collected after the gap), and **filled**
(no gap). Membership changes are never dropped, so a device can always read them:

| Request | Fields | Answer |
|---|---|---|
| Read who belongs after a number (`/v1/membership`) | the household, `after` | the membership changes after it, in order, as `collect` gives them, with `more`. Never `too_far_behind` |

A device that is too far behind reads them from its own last checked list onward, checks each as it does when
collecting (section 9), and takes any household key sealed to it from the removals, before it loads a copy.

## 15. A copy of the household

A copy is the household as one device holds it, so another device can start from it instead of from the first
bundle.

**What's in it:** the record (every entry the making device took from the mailbox up to its position, applied or
held, each with the number and stamp of the bundle that brought it; and the making device's own numbered entries
above its position too) and the position. From the record a device
works out every shared table exactly as it does when it rebuilds (formats section 7: replaying the record gives
the same state). **Never in it:** the making device's keys, its tables only it has (chats, settings, calendar
read state, unsent entries, notifications), files' bytes, or entries of its own not yet numbered by the mailbox.

The member list isn't in it either: the loading device checks who belongs itself, from the mailbox's membership
changes (section 14), and refuses a copy whose header names a list version it hasn't reached.

A backup carries no photo bytes. Side by side they travel after the copy over the
same channel (section 16). The local export receipt reports the record selection,
including omitted and unconfirmed local entries, known gaps and waiting state.
It uses the same SQLite snapshot for membership, position, body plan and sealing.
It adds no fields to the encrypted file. The app keeps a refresh due for partial
exports and concurrent changes. It tracks destination delivery separately.
A lost acknowledgement leaves an entry unconfirmed until the device learns
its real number and stamp. A backup cannot predict what another offline
member has changed.

**Its bytes**, in order:

1. The 8 bytes `HFCOPY1` and a newline.
2. The header's length, 4 bytes big-endian, at most 16 KB, then the header: canonical JSON of a signed message
   (section 9's signing, context `homefellow/v1/copy`), signed by the making device:

   | Field | Holds |
   |---|---|
   | `version` | 1 |
   | `household` | its id |
   | `made_by` | the making device; the same as the signer |
   | `made_at` | when, by its clock (a moment) |
   | `position` | the last mailbox number in it |
   | `list_version` | the member list's version as the making device had checked it |
   | `key_number` | the household key in force when it was made |
   | `records` | how many records follow |
   | `bytes` | how many bytes of records follow, before sealing |
   | `chunks` | how many chunks follow |
   | `body_hash` | SHA-256 of the records' bytes, in hex |
   | `gaps` | the making device's recorded gaps at or below its position (section 14), as `[first, last]` pairs in order; left out when it has none |
   | `seal` | how the copy key is given (below) |
   | `recovery_signature` | optional Ed25519 signature (context `homefellow/v1/copy/recovery`) over canonical JSON of this header with `recovery_signature` omitted, made with the household's current recovery signing key (`RecoveryCode::signing_key`) when an adult device holding the recovery words writes a backup |

3. The chunks: each the sealed length (4 bytes big-endian), then the 24-byte nonce and the sealed bytes
   (XChaCha20-Poly1305 under the copy key). Each chunk holds at most 64 KB of the records' bytes; every chunk but
   the last holds exactly 64 KB. The associated data of chunk *i* (from 0) is
   `homefellow/v1/copy/chunk`, a newline, the SHA-256 of the header's bytes in hex, a newline, *i*, a newline,
   and `last` or `more`. So no chunk can be moved, dropped, or put after another header, and a copy cut short
   never reads as whole. A copy with no records has one empty chunk.

**The records** are lines: canonical JSON and a newline each, at most 512 KB a line, in order of the mailbox
number, then the device, then that device's number:

```json
{"entry":{...the entry as it came...},"mailbox":4117,"stamp":"2026-12-02T19:10:44.031Z"}
```

`entry` is the entry exactly as a bundle carried it (section 6), so an entry needing newer rules travels unread,
as it does in a bundle.

**The copy key** is 32 random bytes, made for each copy. `seal` says how it's given:

| `seal` | Who can open it | How |
|---|---|---|
| `{"to": "device", "device": id, "key": ...}` | one device | the copy key in a sealed box (section 8) to that device's sealing key, as in the member list. Side by side adds `"pairing"`: the SHA-256, in hex, of the hello the device sent (section 16), and the device refuses a copy that doesn't name its own |
| `{"to": "invite", "ticket_hash": ...}` | whoever has the invite's code | the copy key is worked out from the code, like the wrap key, with the label `homefellow/v1/invite/copy`; `ticket_hash` names the invite |
| `{"to": "recovery", "recovery_key": ..., "key": ...}` | whoever has the recovery key | the copy key in a sealed box to the recovery key's public half: a backup |

**Limits.** A copy is at most 1 GB. At the mailbox, a copy travels in parts of at most 1 MB each, at most 4,096
parts (`too_large` past it), and the operator sets the most a copy there may be (default 64 MB; `too_large` past
it) and how many copies may wait for one household at once (default 8; `full` past it). **The first part holds the
whole header** (the 8-byte magic, the 4-byte length and the header: at most 16 KB and 12 bytes): the mailbox reads
it on arrival and refuses the copy as a bad request unless its household is the household, its maker is the
device leaving it, it is sealed to the one it's left for (the invite's ticket, or the asking device), and its
position is at most the household's last number.

**Bounded before anything is written.** A device takes a copy of at most 1 GB and a file handed over side by side
of at most the file limit sealed; it says both to its app, so a carrier refuses a bigger offer before writing a
byte, and it refuses a copy file past the cap before reading it.

**What the cap means for a large household.** Every answer and every invite's copy is the whole household. Once a
household's copy is past the mailbox's cap, none can be left there: an answer is refused as `too_large`, the
request is marked so, and the asking device is told (`copy_too_large`) to get the household side by side or from
a backup; an invite is left without a copy, and the joining device asks, and is told the same.

**Loading a copy is a union.** Nothing a device holds is ever deleted by a copy or a backup. The device:

1. reads the header, and refuses it unless the version is 1, the household is its own, the device's list has reached
   `list_version`, and authenticity checks out: either the signer belongs and isn't removed on the member list the
   device has checked (from the mailbox, or from its invite's welcome) and the device signature verifies, or (for a
   backup sealed to the household's current recovery key) `recovery_signature` verifies under the household's current
   recovery signing key;
2. opens the copy key, then each chunk in turn, refusing anything that doesn't open, a chunk out of place, or a
   copy that ends before its last chunk;
3. checks the records' count, length and hash against the header, and each record's entry as it checks an entry
   from a bundle;
4. only then adds the records it lacks to its own record (an entry it holds already keeps what it has, learning
   only a bundle number or stamp it didn't know) and works out every table from all of it, as a rebuild does, in
   one step: all of it or none of it. Stopped part way, nothing has changed, and loading can start again from the
   first byte;
5. takes the larger of its own position and the copy's, never moving back. Its gaps become the numbers missing
   from both: a number is still in its gap if it was in its own gap (or above its own position) and is in the
   copy's `gaps` (or above the copy's position), and it holds no entry from it. It says how far it has stored
   (section 14) and collects after its position. Each other device's entries carry on from the last of theirs it
   now holds.

So a copy older than what the device holds changes nothing; a refill never needs the receiving device to be behind;
two devices that each hold what the other lacks end with the union; and loading the same copy twice is loading it
once.

Household devices trust each other: a copy is as true as the device that made it. The member list and the
household keys never come from a copy, so a copy can't let anyone in or hand out a key.

**A device that already holds the household** keeps all of it: its keys, its tables only it has, every entry it
held (its own and every other device's), numbered or not. After loading it sends those of its own it hadn't sent,
as always. Nothing it held is lost.

**Any failure to load is a refusal.** A copy that fails to load for any reason (it doesn't check out, it doesn't
open, the database refuses a record) is dropped and counted; the device asks again after a pause that doubles
with each refusal (1 minute, then 2, 4, ... up to a day), and the app shows the count after three.

**As a file.** A copy is written whole to a file, beside it first and renamed when whole, with its length and the
SHA-256 of its bytes, so a carrier knows both before it starts, can send from any offset, and can check what
arrived. The file is the sealed form: nothing unsealed is ever on disk. A device deletes a copy file once it has
loaded it or refused it; the device that made one for another deletes it once sent.

**A backup sealed to an earlier key** (the recovery key has changed since it was made) is refused by its own name,
`backup_from_earlier_key`, before anything is read; the app says "This backup is from before the recovery words
changed".

**A backup** is a copy sealed to the recovery key, as one file, with no photos. Any device that belongs can write
one; only the recovery key opens it. Adult devices holding the current recovery words also sign the header with the
recovery signing key (`recovery_signature`), making the backup cryptographically self-authenticating under the 24
words even offline or if a non-rotating member change occurs. It is loaded like any copy: a union, so an older backup
onto a fuller device changes nothing. Because removing an adult device rotates the recovery key, a person replacing a
lost phone still loads the backup **before** removing the old phone. The app can read a backup's header without
opening it (who made it, when, its position, whether its maker still belongs, and whether `recovery_signature`
verifies) to say so. If the mailbox no longer holds everything after the backup's position, the device carries on
with a gap (section 14), and a device that still holds what came between fills it.

## 16. Three ways to get a copy

**Side by side.** The new device shows a code to scan (`hfnear2:<payload>`, base64url of compact JSON carrying its
ephemeral iroh endpoint key `k`, a 16-byte one-time `secret` `s`, its useful local `ip:port` hints `a`, and
optionally its relay URL `r`, defaulting to `https://relay.homefellow.org`). Both devices use iroh (QUIC / TLS 1.3,
ALPN `homefellow/near/2`, with no third-party discovery lookup): the member device dials the endpoint directly on the
local network when possible and falls back to the relay when it can't. Before the new device sends anything, the
member proves it holds the code by sending `HMAC-SHA256(secret, "homefellow/v1/near/knock\n" || member_iroh_id ||
new_iroh_id)` on the stream, and the listener replies with one zero byte (dropping wrong or idle attempts). Inside
that channel, the new device first sends its **hello**: canonical JSON of a message signed by itself (section 9's
signing, context `homefellow/v1/near/hello`), at most 4 KB:

| Field | Holds |
|---|---|
| `version` | 1 |
| `keys` | its device id and its two public keys, as a join carries them (section 9) |
| `name` | what the person called it, 1 to 64 characters, to show before admitting it |
| `secret_hash` | the SHA-256, in hex, of the one-time secret its code showed |
| `made_at` | when, by its clock |

**A confirmation code** both screens show, committed then revealed. Once the member device has the hello, it sends
a fresh 16-byte random **nonce** back over the channel; only then do both work out six digits: the first four
bytes (big-endian, modulo 1,000,000) of the SHA-256 of `homefellow/v1/near/confirm`, a newline, the hello's length
(8 bytes, big-endian) and bytes, the secret's length and bytes, and the nonce, written as two groups of three
("481 205"). The member device's question includes them ("Add Nora's iPad to the Riveras? Check it shows 481
205."), and the new device shows them from the moment the nonce arrives until the transfer ends. **The nonce is
there** because the code (and with it the secret) can be photographed: without it, the digits depend only on what
the photographer has, and they could grind a hello of their own under a made-up name with matching digits in
seconds. The new device's hello is fixed before the nonce exists, so a hello ground to match one nonce's digits
matches another's only by chance, one in a million.

The member device refuses a hello whose signature isn't by the device and key it names, whose `secret_hash` isn't
that of the secret it scanned, made more than 10 minutes from its own clock, one it has already acted on, or that
names a device its list has with other keys or as removed. It shows the person who is asking ("Add Nora's iPad to the Riveras?") and
only on their yes does anything: for a new device, an adult's device makes an invite for it as usual (section 9);
for one of the household's own devices to refill, any member device skips that. The invite for a new device lasts
10 minutes, not a day, and the member device cancels it if the transfer fails:

| Request | Fields | Answer |
|---|---|---|
| Cancel an invite (`/v1/invite/cancel`) | the household, `ticket_hash` | nothing. Only the device that left it, while unused; an invite already used or gone is `not_found` |

It then writes a copy sealed to the device (`seal` `to: device`, `pairing` the SHA-256 of the hello's bytes, in
hex) and sends over the channel the copy and, for a new device, the invite's text in a sealed box (section 8) to
the hello's sealing key. The new device joins with that invite through the mailbox (with no person said yet, it joins first and asks "Which one are
you?" after), then loads the copy; one being
refilled loads it. One hello gets one invite: it opens only with the new device's own key. Nothing else is asked of
the mailbox, and nothing is stored there.

**After a failed or cut transfer** both sides can say the truth: the member device asks its member list (after
catching up) whether that device joined, and the new device whether it is in. A new device that isn't may join
again with the same invite while it lasts: the mailbox hands a device that already joined its package again.

**Photos follow the copy, over the same channel.** Once the copy is loaded, the new device lists the files whose
rows it holds and whose bytes it doesn't; the member device hands over each it holds, sealed as at the mailbox
(section 17) under the household's current key, with its length and SHA-256, and names those it doesn't hold. Until
every listed file has arrived or been named as not held, the new device says it is still owed files, and the app
doesn't offer to remove the old phone. A file stops being owed when it arrives by any route (side by side, from
the mailbox, asked for), when its row goes, or when the member device names it as not held. A device that belongs
can ask another side by side for "the rest" (every file its record lists that it doesn't hold) at any time,
with no admission.

This is as safe as an invite. The secret never leaves the two screens, and the channel is keyed by it, so nobody
else can join the conversation or read the hello, the invite or the copy. The admission is still an invite, signed
by an adult's device after a person said yes, and ordered by the mailbox like any join; the copy is sealed to the
device the hello named and names that hello.

**With the invite.** When an adult makes an invite to send as a link, the inviting device also leaves a copy at the
mailbox, sealed with the invite (`seal` `to: invite`):

| Request | Fields | Answer |
|---|---|---|
| Leave an invite's copy (`/v1/copy/invite/put`) | the household, `ticket_hash` (an invite this device left), `index`, `last`, `part` (at most 1 MB) | nothing. Parts go in order from 0; the same part again is fine; a different one under an index already stored is `already_exists` |
| Fetch my invite's copy (`/v1/copy/invite/get`) | the household, `index` | `{"index", "last", "part"}`, or `not_found` while there's none or it's incomplete |

Only the device that left the invite may leave its copy, and only while the invite waits: a copy for an invite
this device didn't leave (or one that doesn't exist) is `unknown_ticket`, one for an invite already used is
`ticket_used`, one past the invite's expiry is `expired` (or `unknown_ticket` once tidying has deleted it). Fetching is signed by
the device that joined with that invite; the mailbox knows which invite admitted it. The copy goes when the joining
device first says it has stored at least as far as the copy's position, or when the invite is used without it,
cancelled, or past its expiry; until then a fetch that was cut off can be made again.

**On request.** A device that belongs and needs a copy (too far behind, or it joined and the invite's copy is gone)
asks for one:

| Request | Fields | Answer |
|---|---|---|
| Say a copy is wanted (`/v1/copy/want`) | the household, `gaps`: what the device is missing, as `[first, last]` pairs in order (at most 256 pairs) | `{"request": id, "expires": moment}`. Asked again while one waits, the same request, its `gaps` replaced |
| Leave a wanted copy (`/v1/copy/answer`) | the household, `request`, `index`, `last`, `part` | nothing; `already_exists` once another device's answer is complete; `expired` for a request past expiry, gone, or that never was |
| Fetch the answer (`/v1/copy/get`) | the household, `request`, `index` | a part, or `not_found` while no answer is complete; `expired` for a request past expiry, gone, or that never was; `too_large` once an answer was refused as past the cap |

Every other device learns of a wanted copy when it collects: with each round of collecting it also asks what's
wanted:

| Request | Fields | Answer |
|---|---|---|
| What's wanted (`/v1/wanted`) | the household | `{"copies": [{"request", "device", "expires", "gaps"}], "files": [address], "holding_back": [{"device", "since"}]}`: the copy requests still waiting that this device may answer (never its own, none yet answered), the files wanted, and each device that belongs and has never said how far it has stored, with since when (it holds back the queue: section 14) |

A device answers a request when it holds any entry numbered in the request's `gaps`, whether or not it is itself
behind (two devices too far behind that each hold what the other lacks end with the union). It answers with a copy
sealed to the asking device (`seal` `to: device`), made from what it holds at that moment, and leaves it in parts,
streamed from the file. Each device answers a request once: it counts as answered when its last part is taken (or
the mailbox says `already_exists` or `expired`), so an answer cut off part way is tried again, as a new copy: a
first part with other bytes, before a copy is whole, starts that device's copy again (what it left goes). If two devices answer at once, the first whose last
part arrives is the answer; the other's parts are dropped. The asking device fetches it, loads it, and says how far
it has stored; the answer stays until the asking device, having fetched its last part, says how far it has
stored, so a fetch cut off can be made again (an acknowledgment before that fetch doesn't count); the copy then
goes. Asking
again after an answer is a new request. Everything about a request goes a day after it was asked.

The asking device shows "Waiting for another device in your home" until an answer comes, a day passes, or the
person says to carry on without it (section 14). A household whose only device is the one asking carries on at
once; a backup, loaded at any time after, fills its gap.

## 17. Files on the queue

A file is kept on the same rule as a bundle (section 14). Each device says it holds a file when it has fetched it
or stored it, by fetching it (the mailbox notes the fetch) or by storing it again. A device that can't find a file
at the mailbox asks for it:

| Request | Fields | Answer |
|---|---|---|
| Say a file is wanted (`/v1/file/want`) | the household, `address` | nothing. A note lasts a day; at most 256 per household (`full` past it); the same address again changes nothing |

What's wanted (section 16) lists the addresses still wanted to every device. A device that holds one stores it
again (the existing request) and the wanted note goes. A file nobody holds is shown as missing, never
as an error. Side by side, files the new device lacks follow the copy over the same channel (section 16).

## 18. Waking

A device's **wake address** is an `https://` URL of at most 512 bytes, opaque to the mailbox. A device sets it,
changes it, or clears it with an empty address (set how to wake me, section 11). The mailbox keeps a wake address
only if it passes the wake relay's check against the operator's list of relays (`https`, under `/w/`, a listed
origin, never a private host); otherwise `bad_request`. An empty list means no waking. When the mailbox stores
something for the household (a bundle, a membership change, a wanted copy or its answer, a wanted file), it sends
each other device that belongs an HTTP `POST` with an empty body to its wake address: once for each item stored,
with no coalescing in the mailbox (the relay limits how often an address may be rung). It sends nothing else,
never says why, and ignores how the address answers. A device with no wake address catches up when it's opened
and when its system lets it run.

The device keeps its wake address itself (it outlasts starting over as a new device) and sends it whenever the
mailbox doesn't hold it yet: once set, after joining another household, and after changing mailbox. A mailbox that
refuses it (not at a relay it rings) isn't asked again until it changes. The app sees both: the address it gave,
and the one the mailbox holds.
