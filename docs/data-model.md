# What's stored

Plain tables, one for each kind of thing, in one SQLite file on every device. This page shows the main tables
with the Riveras' rows in them. Every column of every table is in [The full schema](schema.md), and how each
value is written is in [The exact formats](formats.md).

## The tables at a glance

| Table | One row is | Example |
|---|---|---|
| `household` | the household itself (one row) | The Riveras |
| `entity` | anyone or anything the household keeps track of | Eli; Biscuit; the Honda |
| `person` | the details of an entity that's a person | born May 9, 2018 |
| `animal` | the details of an entity that's an animal | a beagle |
| `vehicle` | the details of an entity that's a vehicle | Honda CR-V, 2019 |
| `appliance` | the details of an entity that's an appliance or a system of the house | the furnace |
| `provider` | the details of an entity that's a company or a person the family relies on | Paws & Claws, a vet |
| `entity_name` | another name an entity goes by | "Mom" is Jo |
| `uses` | which provider looks after which entity, and what for | Biscuit → Paws & Claws, vet |
| `service` | one job on a vehicle, appliance or pet, with as much of the date as is known | Biscuit was groomed in October |
| `note` | a dated note about an entity | the furnace: serviced, $180 |
| `guided_answer` | an answer to one of Home's questions that isn't a row elsewhere | "We don't have a vet" |
| `file` | a photo or other file | Sam's picture |
| `calendar` | a calendar a device sends to the household | Jo's work calendar |
| `event` | something on the calendar | Soccer practice, Tuesdays at 5 |
| `event_source` | the calendar's own id for an event | the dentist, as iCloud knows it |
| `event_change` | one occurrence of a repeating event that's skipped or different | no practice on December 22 |
| `event_for` | who an event is for | practice → Eli |
| `todo` | something to do | Book Biscuit's grooming |
| `todo_about` | what a to-do is about | grooming → Biscuit |
| `todo_done` | one tick on a to-do | October 3, by Jo |
| `device` | a device that belongs to the household | Sam's iPhone |
| `device_settings` | per-device layout, Family Screen toggles, resting/night hours, and grown-up PIN hash | Kitchen tablet: Family Screen on |
| `screen_calendar` | per-device calendar visibility override for Family Screen mode | Work calendar: busy only |
| `list` | a shared or private list (Groceries, Hardware store, Packing) | Groceries |
| `list_item` | one item on a list, open or ticked off | Milk |
| `chores_chore` | a recurring kid's chore with days of week and star value | Make your bed, 1 star |
| `chores_for` | which children a chore belongs to | Make your bed → Eli |
| `chores_done` | one completed chore star for a child on a day | Eli, Make your bed, today |
| `chores_reward` | a star goal for one child or the whole family | Movie night, 20 stars |
| `chores_given` | a reward marked given (resets that goal's star count) | Movie night, given |
| `contacts_household` | one household or mailing unit in the family's address book | The Miller Family, 12 Oak St |
| `contacts_tag` | one tag on an address-book household | The Miller Family: holiday_cards |
| `contacts_card_year` | one household's holiday card in one year | The Miller Family, 2026: sent December 5 |
| `photos_collection` | photos the family picks together | 2026 holiday card picks |
| `photos_pick` | one photo picked into a collection | the lake photo, in the 2026 holiday card picks |
| `photos_vote` | one person liking one pick | Jo likes the lake photo |
| `log` | one thing that happened, kept as given | Sam's edit at 7:10 pm |
| `change` | one value that a log entry set | the Honda's plate ← Sam's edit |

Thirty-eight tables. The first thirty-six are the household. The last two are the record of how it got that way.

## Entities

Every person, animal, vehicle, appliance and provider has one row in `entity`, which gives it its id, type, name
and picture, and one row in its own table for its details.

There's an `entity` table because a to-do can be about Eli, about Biscuit or about the Honda. Without it, "what
is this about" would have to point into five different tables.

**`entity`**

| id | type | name | picture | left | details |
|---|---|---|---|---|---|
| 1 | person | Sam | photo | | |
| 3 | person | Eli | face 9 | | Shoe size: 3 |
| 6 | animal | Biscuit | face 41 | | Microchip: 985112004 |
| 7 | vehicle | the Honda | | | |
| 8 | vehicle | the Sienna | | gone, January 10, 2027, sold | |
| 9 | provider | Paws & Claws | | | |
| 10 | appliance | the furnace | | | Filter size: 16x25x1 · Fuel: gas |

Ids are shown as small numbers to keep the examples readable. Real ids are long random strings, made on the
device that adds the row, so two devices never give two different things the same id.

"Left" is three columns that travel together: `gone`, `gone_on` and `gone_why`. A car that's sold is gone, with a
date and a reason. It leaves the household's lists, and its page can still be opened.

**`person`**

| entity | birthday | role | lives here | phone |
|---|---|---|---|---|
| 1 | March 3 | adult | yes | 555-0101 |
| 3 | May 9, 2018 | child | yes | |

**`animal`**

| entity | kind | breed | born |
|---|---|---|---|
| 6 | dog | beagle | June 2022 |

**`vehicle`**

| entity | kind | make | model | year | plate |
|---|---|---|---|---|---|
| 7 | car | Honda | CR-V | 2019 | |

**`appliance`**

| entity | kind | make | model | location | installed | warranty until |
|---|---|---|---|---|---|---|
| 10 | furnace | Carrier | 59SC5 | basement | 2019 | August 31, 2029 |

**`provider`**

| entity | does | phone | website | account |
|---|---|---|---|---|
| 9 | vet | 555-0142 | | |
| 11 | internet | | | ••••4471 |

A provider is any company or person outside the family: the vet, the groomer, the pediatrician, the landscaper,
the school, and also the internet company, the electricity company and the insurer. `account` is shown masked.

A detail table's row has no id of its own. Its `entity` is the entity's id, and the row is there whenever the
entity is.

### Other names

**`entity_name`**

| entity | name |
|---|---|
| 2 (Jo) | Mom |
| 6 (Biscuit) | the dog |

People and things go by more than one name. Adding or searching finds an entity by any of them, so typing "Dr
Lee" shows the Dr. Lee who's already there before a second one is made.

### Who looks after what

**`uses`**

| entity | provider | for |
|---|---|---|
| 6 (Biscuit) | 9 (Paws & Claws) | vet |
| 6 (Biscuit) | 9 (Paws & Claws) | groomer |
| 7 (the Honda) | 13 (Allstate) | insurer |
| (the household) | 11 (the internet company) | internet |

Any entity can have many providers. A provider can look after many entities. And one provider can do more than
one job for the same entity: Paws & Claws is Biscuit's vet and his groomer, in two rows.

`for` is a word from the same list as a provider's `does`. So a rule can find "a dog with a groomer".

### Details: what only some kinds have

One question decides where a fact about an entity is kept: does every entity of that type have it?

| The fact | Where it's kept | For appliances |
|---|---|---|
| Every entity of the type has it | A column | kind · make · model · serial · location · installed · warranty until |
| Only some kinds have it, and something acts on it | A typed entry in the entity's `details` | The furnace: filter size, fuel |
| Nothing acts on it | A free-form entry in `details`, or a note | "Rattles when it starts" |

So a table has no columns that sit empty for most of its rows. The dishwasher has no blank "filter size".

A kind that grows many facts of its own, or its own links to other things, gets its own table. An insurance
policy has an insurer, the things it covers, a premium and a renewal date: that's a table, not a kind of
provider with a long list of details.

Every entity has a `details` column: a small document of named values.

| entity | details |
|---|---|
| 10 (the furnace) | **Filter size:** 16x25x1 · **Fuel:** gas · Rattles when it starts: since October |
| 6 (Biscuit) | **Microchip:** 985112004 · **Rabies shot due:** March 1, 2027 · Favourite toy: the green ball |
| 3 (Eli) | Shoe size: 3 |

The entries in bold are typed. The others are free-form. The tables here show each entry's label, such as
"Filter size". What's stored is its id, `filter_size`, which never changes.

**Typed entries.** A short list says which entries each kind of entity can have, and what type each one is: a
furnace has a filter size (text) and a fuel (one of gas, electric, oil, propane). The list is in
[The full schema](schema.md).

- **The core checks a typed entry when it's saved,** the same as it checks a column.
- **Something can act on it.** A rule can say "buy 16x25x1 filters". A form shows a date picker for a date. A
  model reading a receipt has an exact target to fill.
- **Nothing outside the core sees where a fact is kept.** A rule, a screen or Ask asks for "the furnace's filter
  size" and gets it, whether it's a column or a typed entry.
- **The list grows,** the way the list of kinds does.
- **An entry is added to the list only when something acts on it.** That keeps the list short enough to hold in
  your head.

**Each kind can be read as a plain table.** The core can make a read-only view for each kind other than "other",
named after the kind's id, with its typed entries as ordinary columns beside the shared ones. The views aren't
part of the first build.

**`furnace`** (a view)

| entity | name | make | model | location | installed | filter_size | fuel |
|---|---|---|---|---|---|---|---|
| 10 | the furnace | Carrier | 59SC5 | basement | 2019 | 16x25x1 | gas |

Nothing is stored twice. The view is another way of looking at `entity`, `appliance` and `details`, made from
the same list of typed entries. It's what a query, a report or Ask's lookups read.

**Free-form entries.** Anything the family types as a name and a value. They're for people to read and for Ask to
use as background. Nothing depends on them.

**Each entry keeps in step by itself.** Each entry in `details` is its own line, such as `details/microchip`. So
Sam adding Biscuit's microchip while Jo adds his rabies shot keeps both.

### Notes

**`note`**

| id | entity | on | text | by |
|---|---|---|---|---|
| n1 | 10 (the furnace) | November 3 | Serviced, $180 | Sam |
| n2 | 6 (Biscuit) | October 3 | Groomed. Asked for a shorter cut next time. | Jo |

A note is something that happened or was said, with a date and an author. `details` holds what's true about an
entity now. Notes are a running record.

### Unknown is not none

An empty cell means nobody has said, except where a column says what empty means. "We have no pets" is different,
and Homefellow should stop asking. So `household` records, for people, animals and vehicles, whether the list is
`unknown`, `none` or `complete`.

**`household`**

| name | time zone | people list | animals list | vehicles list | new events calendar |
|---|---|---|---|---|---|
| The Riveras | America/Chicago | complete | complete | unknown | 1 (Family) |

## The calendar

**`calendar`**

| id | name | whose | account | sent by | shown as | read at |
|---|---|---|---|---|---|---|
| 1 | Family | | iCloud | Sam's iPhone | everything | today, 7:02 am |
| 2 | Work | Jo | Google | Jo's iPhone | busy only | today, 6:40 am |

One device sends each calendar, and the row says which. "Shown as" is that device's own setting, and the row
only reports it.

**`event`**

| id | title | kind | starts | ends | repeats | place | calendar |
|---|---|---|---|---|---|---|---|
| 20 | Soccer practice | practice | Sep 1, 5:00 pm | 6:00 pm | weekly on Tuesday | Field 2 | 1 |
| 21 | Dentist | appointment | Jan 14, 9:00 am | 10:00 am | | Dr. Lee | 1 |
| 22 | Eli's birthday | birthday | May 9, all day | | yearly | | |
| 23 | Alex's birthday party | birthday party | Dec 12, 2:00 pm | 4:00 pm | | Alex's house | 1 |

Times are shown the way the screen shows them. `starts`, `ends`, `all_day`, `time_zone` and `repeats` travel
together as the event's `time`.

**`event_source`**

| event | calendar | the calendar's own id |
|---|---|---|
| 20 (Soccer practice) | 1 (Family) | 5F2A…91 |

**`event_change`**

| event | original start | what | starts |
|---|---|---|---|
| 20 | Dec 22, 5:00 pm | skipped | |
| 20 | Dec 29, 5:00 pm | moved | Dec 30, 5:00 pm |

**`event_for`**

| event | entity |
|---|---|
| 20 | 3 (Eli) |
| 21 | 3 (Eli) |

- **An event keeps one id for good.** An event Homefellow adds to a calendar carries a link back to itself in the
  calendar event, so any device that meets it knows which event it is. For an event that started in the
  calendar, `event_source` holds the calendar's own id for it, so the sending device finds it again and "for Eli"
  stays attached.
- **A repeating event is one row** with its pattern. Single occurrences that differ are rows in `event_change`.
- **The calendar owns the title, the time, the place and whether it's cancelled.** The family owns who it's for,
  its kind and any note. When the calendar moves the dentist, "for Eli" is untouched.
- **An event with no calendar** is Homefellow's own. Eli's birthday above is one: it comes from the birthday on
  his page. An event someone adds is another, when the phone it's added on doesn't have the calendar for new
  events.
- **Deleted from its calendar** is recorded in the event's status as gone from its calendar, which isn't the
  same as cancelled. An event of Homefellow's own that the family removes is marked gone.

## To-dos

**`todo`**

| id | title | who | due | before | repeats every | shows before | status |
|---|---|---|---|---|---|---|---|
| 30 | Buy stamps | | | | | | open |
| 31 | Renew the Honda's registration | Sam | Mar 31 | | | 30 days | open |
| 32 | Buy a gift | Jo | | event 23 (Alex's party), 2 days | | | open |
| 33 | Take Biscuit to the groomer | Jo | | | 8 weeks | 1 week | open |
| 34 | Book Biscuit's grooming | Jo | | to-do 33, 14 days | | | open |

**`todo_about`**

| todo | entity |
|---|---|
| 31 | 7 (the Honda) |
| 33 | 6 (Biscuit) |
| 33 | 9 (Paws & Claws) |
| 34 | 6 (Biscuit) |

**`todo_done`**

| todo | on | by | skipped |
|---|---|---|---|
| 33 | October 3 | Jo | no |

Jo can record Biscuit's grooming in `service` with just a month. If she knows it was October 3,
she can also select to-do 33 while recording the visit. One entry adds both the job and the tick
above. Undo takes both back. A tick alone never adds a service record, and a later correction to
the record leaves the tick alone.

A to-do's timing is one of these, or none at all (Buy stamps):

- **on a date** (`due`);
- **some days before an event**, so it moves when the event moves;
- **some days before another to-do is due**, so it follows that one;
- **a while after it was last done** (`repeats every`).

At most one is filled in. They travel together as the to-do's `timing`, along with the appointment a repeating
to-do is booked for.

**Booking and doing are two to-dos.** "Take Biscuit to the groomer" repeats every eight weeks, and ticking it
records that he was groomed. "Book Biscuit's grooming" is due two weeks before that, each time it comes round,
and ticking it records only that it was booked. So "when was Biscuit last groomed?" has a true answer.

**A repeating to-do's date is a target until it's booked.** Eight weeks after October 3 is November 28, but the
groomer may not have that day. So until there's an appointment, it shows as "the week of November 23".

| When | What happens | What shows |
|---|---|---|
| October 3 | Biscuit is groomed | Next grooming: the week of November 23 |
| November 14 | "Book Biscuit's grooming" comes due. Jo calls and books December 2 at 10. The appointment goes on the calendar, and the grooming to-do is tied to it. | The to-do now shows on December 2. |
| December 2 | Jo takes him and ticks it | Next grooming: the week of January 25, counted from December 2 |

The appointment is an ordinary event, and the to-do points at it for this one time round. If the groomer moves
it, the to-do moves with it. Once the to-do is ticked, the appointment is before the tick and no longer counts,
so nothing has to clear it. How the two get tied together (asked when booking is ticked, picked from the
calendar that week, or offered when a matching event appears) is a choice for the screens. The tables allow any
of them.

**When a repeating to-do is next due:**

1. If it's been booked, the day of the appointment.
2. Otherwise its gap after the latest tick. Biscuit was groomed on October 3, so the next is the week of
   November 23.
3. If it has never been done, its first due date. When Jo sets it up she's asked "When was it last done?" and
   can give a date, which is recorded as a tick on that day. Or she can say "Not sure" and pick when the first
   one should be.
4. If there's none of these, it shows with no date until the first time it's done.

**Done is a tick, and each tick is its own row.** A to-do that doesn't repeat is done when it has a tick that
stands. If Sam and Jo both tick it, there are two rows, so Sam taking his back doesn't undo Jo's. A repeating
to-do is never done for good: each tick moves it on. "Book Biscuit's grooming" counts as done for this round when
it has a tick after the grooming's latest one.

**Skip this time** is a tick marked skipped. It moves a repeating to-do on without counting as the last time it
was done. **Not needed** ends a to-do; a repeating one stops repeating.

"Shows before" is how far ahead it starts appearing on Today and notifying.

A reminder isn't a row. Each device works out its notifications from these dates. The exact rules for repeating
to-dos are in [The exact formats](formats.md).

## How it got that way

**`log`**

| id | kind | by | device | number | at |
|---|---|---|---|---|---|
| 40 | add | Sam | Sam's iPhone | 12 | Nov 20, 8:02 am |
| 44 | edit | Sam | Sam's iPhone | 41 | Dec 2, 7:10 pm |
| 60 | calendar | | Sam's iPhone | 42 | Dec 3, 6:00 am |
| 61 | done | Jo | Jo's iPhone | 3 | Oct 3, 4:20 pm |

**`change`**

| log | row | line | value |
|---|---|---|---|
| 44 | vehicle 7 | plate | ABC 123 |
| 60 | event 21 | time | Jan 14, 9:00 to 10:00 am |

- **Everything that happens is one entry in `log`:** an answer, an edit, a tick, a calendar change. It's kept as
  given and never changed afterwards.
- **`change` has one row for every value a log entry set.** A "line" is one column of one row: the Honda's plate.
  A group, such as an event's time, is one line, and its change holds every value in it.
- **`number` counts each device's own entries,** 1, 2, 3, with no gaps.
- **Each line shows its latest change.** "Latest" is by the entry's clock, which [How devices stay in step](sync.md)
  explains.
- **The history is kept.** Every value a line has had is still there, with who set it and when.

### Adding something new

A new row isn't a special case. Here is Sam adding the Honda.

1. Sam's phone makes up a new random id for it. Call it 7.
2. It records one log entry and one `change` row for each line Sam filled in:

| log | row | line | value |
|---|---|---|---|
| 40 | entity 7 | type | vehicle |
| 40 | entity 7 | name | the Honda |
| 40 | entity 7 | left | not gone |
| 40 | vehicle 7 | make | Honda |
| 40 | vehicle 7 | model | CR-V |
| 40 | vehicle 7 | year | 2019 |

3. Sam's phone writes those into `entity` and `vehicle`.
4. Jo's phone receives the same log entry and the same six rows, and does the same thing. It ends up with the
   same row, with the same id, because the id came from Sam's phone inside the `change` rows.

Every add writes "not gone", so adding something again after it was removed brings it back. A row is shown once
its anchor line (for an entity, its `type`; for a to-do, its `title`) has a change that stands, and while it
isn't gone. Nothing is made
up on the receiving device: ids, values and times all travel.

### Taking something back

Undo is one more log entry. It names the entry it takes back, and that entry's changes can no longer be what's
shown. Each line then shows its latest change that hasn't been taken back.

| What happened | What shows |
|---|---|
| Sam ticks a to-do by mistake, then taps Undo | The to-do is open again. |
| Sam changes the plate, Jo corrects it, then Sam taps Undo | Jo's correction. |
| Sam adds "Biscut" by mistake, then taps Undo | Nothing. The add is taken back, so the row isn't shown. |
| Sam adds "Biscut", Jo fixes the spelling, then Sam taps Undo | Nothing. The add is taken back, so the row isn't shown. Jo's edit stays in the history. |

- **An undo counts only if it's the same person's** add, edit or tick.
- **Joining, removing a device and calendar changes can't be undone.**
- **There's no redo.** To get it back, make the change again.

### Is the database rebuilt from these?

Not in ordinary use. When a change arrives, the device checks whether it beats the change that's winning that
one line and, if so, writes it. One cell, in place.

It *could* be rebuilt: working through `log` and `change` gives exactly the tables above. That's used as a test
and a repair tool, and it's why two devices with the same entries always show the same thing.

### One mechanism, three jobs

1. **History:** who set each value, and when.
2. **Keeping devices in step:** log entries and their `change` rows are what one device sends another. See
   [How devices stay in step](sync.md).
3. **Room for a model and for add-on apps later:** what a model reads, and what an app stores, become `change`
   rows too. See [Add-on apps, and things to read](extensions.md).

## Devices

**`device`**

| id | name | person | adult | type | added by | removed at |
|---|---|---|---|---|---|---|
| a | Sam's iPhone | Sam | yes | phone | | |
| b | Jo's iPhone | Jo | yes | phone | Sam's iPhone | |
| c | Kitchen iPad | | no | tablet | Sam's iPhone | |

Each device also has two public keys: one it signs with, and one that new household keys are sealed to. Its type
(phone, tablet, computer or frame) is what the device itself says when it starts, joins or recovers; a device from
before devices said is unknown. A family screen is for tablets and frames, never a phone or a computer.

## Shared, or this device only

It's one database file. Each table is marked as one or the other.

| Shared with every device | This device only |
|---|---|
| Every table above | Ask's chats |
| | The model chosen for Ask |
| | The notifications the device has scheduled |
| | What the device last read from its own calendars |

A table marked "this device only" is never sent, so there's nothing for the other devices to hide. Events from
calendars a person hasn't switched on aren't stored anywhere.
