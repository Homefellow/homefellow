# The full schema

Every table and every column. [What's stored](data-model.md) explains the same tables with example rows.
[The exact formats](formats.md) says how each value, id and group is written.

## How to read it

| Type | Means |
|---|---|
| text | words |
| number | a whole number |
| date | a day. Where noted, the year or the day may be left out. |
| date and time | for an event, the time on the wall, with the event's `time_zone`. Otherwise a moment, in UTC. |
| length of time | days, weeks, months or years: 8 weeks |
| yes/no | |
| one of: … | a word from a list. The list shows labels; what's stored is the word's id, lower case with underscores (`air_conditioner`). Lists grow. A device that meets a word it doesn't know shows "other" and keeps the word. |
| → table | the id of a row in that table |
| document | named values |

How a column changes over time: a list grows by words, and a date's form may widen (a full date to one that may
lack its day), never narrow. A device that meets a form it doesn't know keeps the value and shows it as it can
("2027-03" reads "March 2027"); it doesn't send it back unless the family changes it.

Rules that hold for every shared table:

- **`id` is text,** 32 characters. Most ids are random, made on the device that adds the row. The ones made
  from other values are listed in [The exact formats](formats.md) and marked "made from" below, so two devices
  adding the same thing make the same row. The parts an id is made from never change afterwards.
- **Some tables have no `id` of their own.** A detail table (`person`, `animal`, `vehicle`, `appliance`,
  `provider`) uses its entity's id. A `change` row is known by its log entry and its place in it.
- **An empty cell means nobody has said,** except where a column says what empty means.
- **Nothing is deleted.** A row that's no longer wanted has its `gone` set. Every shared table whose rows can be
  removed has a `gone`, and every add writes it as no. `household`, `device`, `log`, `change` and the detail
  tables have none: a detail row follows its entity, and a device has `removed_at`.
- **A row is there** when its anchor line has a change that stands and its `gone` isn't yes. The anchor line of
  each table is in [The exact formats](formats.md). A detail table's row is there when its entity is.
- **No column holds a list.** A list is rows in another table.
- **No table records who last changed a value.** That's in `log` and `change`.
- **Some columns travel as a group.** A group is saved as one line, with every value in it, and wins as one.

| Table | Group | Columns |
|---|---|---|
| `entity` | `left` | `gone`, `gone_on`, `gone_why` |
| `event` | `time` | `starts`, `ends`, `all_day`, `time_zone`, `repeats` |
| `event_change` | `time` | `starts`, `ends` |
| `todo` | `timing` | `due`, `before_event`, `before_occurrence`, `before_todo`, `days_before`, `repeats_every`, `first_due`, `appointment` |

## At a glance

| | Tables | Count |
|---|---|---|
| **The household and its entities** | `household`, `household_app`, `entity`, `person`, `animal`, `vehicle`, `appliance`, `provider`, `entity_name`, `uses`, `service`, `note`, `guided_answer`, `file` | 14 |
| **The calendar** | `calendar`, `event`, `event_source`, `event_change`, `event_for` | 5 |
| **To-dos** | `todo`, `todo_about`, `todo_done` | 3 |
| **Lists** | `list`, `list_item` | 2 |
| **Chores** | `chores_chore`, `chores_for`, `chores_done`, `chores_reward`, `chores_given` | 5 |
| **Address book** | `contacts_household`, `contacts_tag`, `contacts_card_year` | 3 |
| **Photo picks** | `photos_collection`, `photos_pick`, `photos_vote` | 3 |
| **Devices** | `device`, `device_settings`, `screen_calendar` | 3 |
| **The record** | `log`, `change` | 2 |
| **This device only** | `chat`, `chat_owner`, `chat_message`, `chat_pending`, `chat_turn`, `setting`, `unsent`, `winner`, `taken_back`, `calendar_read`, `calendar_write`, `notification`, `device_state`, `entry_state`, `held`, `device_seq`, `save_token` | 17 |
| **After version 1** | `way`, `source`, `app` | 3 |

Forty shared tables including the record, and fifteen local ones in version 1.

## The household and its entities

### `household`

One row.

| Column | Type | Holds |
|---|---|---|
| `id` | text | always `household` |
| `name` | text | The Riveras |
| `time_zone` | text | America/Chicago |
| `address` | text | optional |
| `people_list` | one of: unknown, none, complete | whether everyone has been added |
| `animals_list` | one of: unknown, none, complete | "we have no pets" is `none` |
| `vehicles_list` | one of: unknown, none, complete | |
| `new_events_calendar` | → calendar | where an event added in Homefellow is written, asked at setup. Empty: kept in Homefellow only. |
| `week_starts` | one of: sunday, monday | which day a week starts on, taken from the phone that starts the household |
| `weather_place` | text | optional coarse town/city name for local weather (never a street address): `Chicago, Illinois` |
| `weather_lat` | text | optional coarse city latitude rounded to 0.01° (~1.1 km) at the core door |
| `weather_lon` | text | optional coarse city longitude rounded to 0.01° at the core door |
| `weather_unit` | one of: f, c | temperature scale (`f` or `c`); empty follows device locale |

### `household_app`

One row per optional built-in household app chosen by a grown-up. The founding
entry records Lists and, with a child on the initial roster, Chores. Joining,
restoring a copy and editing people never repeat this choice.

Its `id` is deterministic (`made_from("household_app", &[app])`), so toggling different apps on two devices merges cleanly. Turning an app off hides its UI across every phone and Family Screen without deleting any rows; before a grown-up sets a toggle, an app defaults to off unless the household already holds live rows for it.

| Column | Type | Holds |
|---|---|---|
| `id` | text | made from `app` |
| `app` | one of: lists, chores, contacts, photos | which optional household app this row governs (`contacts` is the address book, `photos` shared photo picks) |
| `enabled` | yes/no | whether the app is turned on for the household |
| `gone` | yes/no | |

### `entity`

One row for each person, animal, vehicle, appliance and provider.

| Column | Type | Holds |
|---|---|---|
| `id` | text | random |
| `type` | one of: person, animal, vehicle, appliance, provider | which table has its other columns |
| `name` | text | what the family calls it: Eli, the Honda |
| `picture` | text | a painted face's name, a vehicle's drawing by its body style (`body-suv`), or the id of a row in `file`. A phone that doesn't know a name shows the letter. |
| `details` | document | named values: typed entries from the list below, and free-form ones. Each entry is its own line. |
| `gone` | yes/no | no longer part of the household: a car that's sold |
| `gone_on` | date | when it left, if known |
| `gone_why` | text | sold |

`gone`, `gone_on` and `gone_why` are the `left` group. An entity that's gone leaves the household's lists, and
its page can still be opened, with when and why it left.

**Departure and deletion.** An ordinary departure rejects the reserved
reason `added_by_mistake` after trimming surrounding whitespace. Older
writers may still send it. Readers keep its existing meaning. Only the
explicit deletion command includes cleanup of the known links.

**Deleting something added by mistake.** As a to-do added by mistake is marked `gone`, an entity added by mistake
is marked gone with `gone_why` `added_by_mistake`, and such an entity isn't there at all: it's left out of the
`entity` table, so its detail rows go with it, and it's in no list, page, search, Ask lookup or No longer here.
It's one entry, an edit, that Undo takes back whole. It also marks the links known to the writer gone, including its `uses` rows
(either side), `entity_name`, `service`, `note` and `event_for` rows; a `todo` about it alone (and only it) goes, while one
about it and something else keeps that and loses only its `todo_about` row; a person's `photos_vote` rows (their
likes); the `person` of any `contacts_household` linked to them is emptied (the household stays, a contact of its
own); and its picture's `file` row, unless another entity shows the same file or a live photo pick in a collection
that isn't gone does (each phone then forgets the file it holds). A like or a link saved on a phone that hadn't heard
of the deletion yet is left out where it's read: a deleted person's like never counts, and a household linked to
them reads as unlinked. Someone who left (moved out) is still in Home: their likes count and links stand. Refused on a child's device, and
for a person whose phone is in the household or who is deleting: "Someone moving out" is their way. A phone from
before this rule shows such an entity under No longer here. Deleting takes it out of the household, not out of the
log: the entries that added and deleted it stay, as every entry does. Erasing from the log is a separate thing,
not built.

**Merging two people.** A person who joins or recovers before the household's copy arrives may add themselves by
name, and the copy then brings a person of the same name. A grown-up can merge one person (the first)
into another (the second). Undo takes back the whole edit in one entry.

- Live references to the first move to the second in this device's own `device.person`, `todo.who`,
  `todo_done.by`, `note.entity`, `note.by`, `guided_answer.by`, `calendar.whose` and `uses.entity`.
  A job the second already has from the same provider stays one row, so the first's is marked gone.
- Each live `contacts_household.person` link moves even when Contacts is off. Mailing details, tags, card
  years and authors of past entries stay as recorded. An open editor that reviewed the old link must
  review it again to change it to a third person. An independent label edit still applies.
- The ids of `todo_about`, `event_for`, `entity_name`, `chores_for` and `chores_done` include the person.
  The merge marks the first's live rows gone and adds or restores the second's where needed. An existing
  live tick for the second on the same chore and day keeps its stars and position in the replay.
  The first's name, when it differs, becomes one of the second's other names so search still finds it.
- `chores_reward.child` moves even for retired goals so their past resets follow. If the second already
  has a live goal, the merge retires the first's goal.
- The first's `picture` goes to the second if the second has none. The first is marked gone with
  `gone_why` "the same person".

The entry is by the second when this device's person was the first (so Undo is theirs), and otherwise by whoever
merges. Another device's row changes only by that device's own entries, so a device whose person was the first
keeps it until that device says its person again. What another device saves about the first at the same time as
the merge stays with the first. The merge leaves photo votes alone. Older writers omit the contact
link change. Their entries need not identify a destination, so upgrading leaves those links in place.
Anything but two different people is refused.

### Typed entries in `details`

A fact every entity of a type has is a column. A fact only some kinds have is a typed entry in `details`. This
is the list of typed entries. It ships with the app, and it grows.

| For | Entry id | Shown as | Type | What acts on it |
|---|---|---|---|---|
| A furnace, an air conditioner | `filter_size` | Filter size | text | the to-do says which filter to buy |
| A furnace, a water heater, an oven, a dryer | `fuel` | Fuel | one of: gas, electric, oil, propane | |
| A fridge | `has_water_filter` | Has a water filter | yes or no, absent until answered | An explicit no hides unfilled model and location prompts. Existing values stay available. |
| A fridge | `water_filter_model` | Water filter model | text | the to-do says which filter to buy |
| A smoke alarm | `battery_type` | Battery type | text | the to-do says which battery to buy |
| A smoke alarm | `alarm_count` | How many | number, 1 to 99 | the to-do says how many batteries to buy. One entry stands for all the house's alarms. |
| A dryer | `dryer_venting` | Dryer venting | one of `vented`, `ventless` | optional, changes the work choices |
| A water heater | `water_heater_type` | Water heater type | one of `tank`, `tankless` | optional, independent of fuel |
| Any appliance | `installed_between` | Installed | text, one of the three ranges asked, as an interval of years: `2021/` (since 2021), `2016/2021` (five years apart), `/2016` (before 2016); each year 1900 to 2100 | a page says "Between 2016 and 2021"; asked as a rough age ("5 to 10 years"), never a made-up year. The column `installed`, when known, stands in for it |
| A dog, a cat | `microchip` | Microchip | text | |
| A dog, a cat | `rabies_shot_due` | Rabies shot due | date | a to-do before it's due |
| A dog | `licence_renews` | Licence renews | date | a to-do before it's due |
| A car, a motorcycle | `inspection_due` | Inspection due | date | a to-do before it's due |
| A car, a motorcycle | `oil_change_every` | Oil change every | length of time | a reminder interval, separate from recorded visits |
| A car | `powertrain` | Powertrain | `gasoline`, `diesel`, `hybrid`, `plug_in_hybrid`, `electric` or `other` | Electric hides unfilled engine oil and engine air filter prompts |
| A car, motorcycle, bicycle or trailer | `tire_size` | Tire size | text | |
| A car or motorcycle | `oil_grade`, `engine_filter_model`, `battery_size` | Oil grade, Engine air filter model, Battery size | text | |
| A car | `cabin_filter_model` | Cabin filter model | text | |
| An insurer | `coverage_type` | Insurance type | `health_insurance`, `car_insurance`, `home_insurance`, `renters_insurance`, `dental_insurance`, `vision_insurance`, `pet_insurance`, `life_insurance`, `umbrella_insurance` or `other` | Policy label, search, add suggestions |
| An insurer | `plan_name`, `insurance_agent` | Plan name, Agent | text | |
| An insurer | `policy_renews` | Next renewal | year, year and month, or a full date | |
| An insurer | `claims_phone`, `roadside_phone` | Claims number, Roadside assistance | text | Call. Offer an unfilled roadside number for car insurance, other or unknown coverage. Keep any number already saved. |
| A doctor | `medical_specialty` | Type of doctor | `primary_care`, `pediatrician`, `family_medicine`, `internal_medicine`, `allergist`, `cardiologist`, `dermatologist`, `eye_doctor`, `obstetrics_and_gynecology`, `orthopedics` or `other` | Provider label and search |
| A dentist | `dental_specialty` | Type of dentist | `general_dentist`, `pediatric_dentist`, `orthodontist`, `oral_surgeon`, `periodontist`, `endodontist` or `other` | Provider label and search |
| A doctor, dentist or vet | `practitioner_name` | Preferred practitioner | text | independent of the office name |
| A doctor, dentist or vet | `practice_name` | Practice or clinic | text | |
| A doctor, dentist, vet or insurer | `office_hours` | Office hours | text | |
| A doctor, dentist or vet | `after_hours_phone` | After-hours phone | text | Call |
| A mechanic | `service_advisor` | Service advisor | text | |
| A groomer | `preferred_groomer` | Preferred groomer | text | |
| School or childcare | `office_contact` | Office contact | text | |
| Gas, electricity, water or internet | `outage_phone` | Outage number | text | Call |
| Any pet | `food` | Usual food | text | |
| A dog or cat | `care_instructions` | Grooming preferences | text | |
| A fridge | `water_filter_location` | Where the filter is | text | |
| A furnace or air conditioner | `filter_location` | Where the filter is | text | |
| Solar panels | `panel_count`, `system_size` | Number of panels, System size (kW) | positive whole number, text | |
| An inverter | `inverter_type` | Inverter type | `string`, `microinverter`, `hybrid` or `other` | |
| A home battery | `storage_capacity` | Capacity (kWh) | text | |
| Solar panels, an inverter or a home battery | `monitoring_app` | Monitoring app | text | |
| An oven, dishwasher, fridge, washer, dryer, water heater, air conditioner, furnace, inverter or home battery | `circuit` | Breaker label | text | |

Provider details use `provider.does`. Other equipment and pet details use `kind`. A changed kind can hide
a saved detail without erasing it. A missing kind leaves the options open.

- **Each entry has an id, a label, a type and the kinds it's for,** and some a rule beyond their type (a count of
  1 to 99, one of the ranges asked). The core checks it on save, as it checks a column, and refuses a value its rule
  doesn't allow by that name (`detail_out_of_range`). A date here is a full date.
- **Each entry is its own line,** written `details/` and its key: `details/filter_size`. An add-on's entries are
  keyed with the add-on's id, such as `meals:diet`. A free-form entry is keyed `free:` and its name as typed,
  such as `free:Shoe size`.
- **An entry is listed only when something acts on it,** or soon will.
- **Anything else in `details` is free-form:** a name and a value the family typed.
- **Each kind other than "other" can have a read-only view,** named after the kind's id (`furnace`,
  `air_conditioner`, `dog`), showing the shared columns and its typed entries as ordinary columns. The core
  makes the views from this list, and they store nothing. They aren't part of the first build.
- **A kind that grows many facts or its own links** becomes a type, with its own table.

### `person`

| Column | Type | Holds |
|---|---|---|
| `entity` | → entity | this row's id |
| `birthday` | date, year optional | March 3, or May 9, 2018 |
| `role` | one of: adult, child, other | |
| `lives_here` | yes/no | a grandparent who visits is `no` |
| `phone` | text | |
| `email` | text | |
| `colour` | one of: teal, violet, orange, blue, rose, brown, green, plum, red, slate | theirs everywhere: the line beside their events, the ring round their face, their chores. Empty: the first colour nobody has picked, in the order people and animals were added, so nobody's changes when someone is added |

### `animal`

| Column | Type | Holds |
|---|---|---|
| `entity` | → entity | this row's id |
| `kind` | one of: dog, cat, bird, fish, rabbit, other | |
| `breed` | text | |
| `born` | date, day optional | June 2022 |
| `colour` | one of: the words of `person.colour` | as for a person: Biscuit's grooming has his colour |

### `vehicle`

| Column | Type | Holds |
|---|---|---|
| `entity` | → entity | this row's id |
| `kind` | one of: car, motorcycle, bicycle, boat, trailer, other | |
| `make` | text | Honda |
| `model` | text | CR-V |
| `year` | number | 2019 |
| `plate` | text | |
| `vin` | text | shown masked |
| `registration_expires` | date, day optional | March 2027: the month it runs out. It sets the to-do "Renew the Pilot's registration", made by the rule `vehicle.registration` (its id made from the rule and the car), due two weeks before the month ends (or before the day, when a day is said). The to-do follows it in the same entry: moved when it changes, removed when it's emptied. |

### `appliance`

Appliances and the house's systems.

| Column | Type | Holds |
|---|---|---|
| `entity` | → entity | this row's id |
| `kind` | one of: furnace, air conditioner, water heater, fridge, dishwasher, oven, washer, dryer, smoke alarm, solar panels, inverter, home battery, other | |
| `make` | text | |
| `model` | text | |
| `serial` | text | |
| `location` | text | basement |
| `installed` | date, month and day optional | 2019 |
| `warranty_until` | date | a reminder before it ends |

### `provider`

Any company or person outside the family that the household relies on.

| Column | Type | Holds |
|---|---|---|
| `entity` | → entity | this row's id |
| `does` | one of: vet, groomer, doctor, dentist, school, childcare, insurer, internet, electricity, gas, water, phone, landscaping, cleaning, mechanic, plumber, electrician, handyman, heating and cooling, other | its main line of work |
| `phone` | text | |
| `email` | text | |
| `website` | text | |
| `address` | text | |
| `account` | text | an account or policy number, shown masked |

### `entity_name`

Another name an entity goes by. "Mom" is Jo. "The dog" is Biscuit.

| Column | Type | Holds |
|---|---|---|
| `id` | text | made from the entity and the name in its plain form |
| `entity` | → entity | |
| `name` | text | can't be changed: to rename, the row is marked gone and a new one added |
| `gone` | yes/no | |

### `uses`

Which provider looks after which entity, and what for. Any entity can have many providers, a provider can look
after many entities, and one provider can do several jobs for the same entity: a row for each.

| Column | Type | Holds |
|---|---|---|
| `id` | text | random |
| `entity` | → entity | who or what is looked after. Empty: the household as a whole. |
| `provider` | → entity | must be a provider |
| `for` | one of: the words of `provider.does` | vet, groomer, insurer. So a rule can find "a dog with a groomer". |
| `gone` | yes/no | |

### `service`

One row per kind of work completed on an item or care given to a pet. The entry that added the row
records who logged it and when. A visit with several jobs adds the rows in one undoable entry.
Each row can be corrected or removed independently. A grown-up can include a `todo_done` row for
each explicitly selected repeating to-do in the same entry as a new visit with a known day. Undo
reverses the entry together. No persistent association is inferred between a job and a to-do.
Correcting or removing a service row leaves any completions intact.

| Column | Type | Holds |
|---|---|---|
| `id` | random id | |
| `entity` | → entity | the vehicle, appliance or animal |
| `work` | text | one stable option id from the page, such as `oil_change`, `brakes`, `filter` or `vet_visit` |
| `on` | date, month and day optional | the known year, month or day of completed work, or empty if unknown |
| `odometer` | text | whole reading and unit together, for example `43750 mi` or `70400 km`. Concurrent edits keep the unit and value together |
| `note` | text | optional detail, up to 8 KiB |
| `gone` | yes/no | removed |

Histories stay off family screens and out of external lookups. A removed record stays in the log.
Moving an item to No longer here keeps its history readable.

The device-local `commands.sqlite` journal can keep one `pending_visit` per
`(access, entity)`. It holds the delivery `id` and the typed `draft`,
including selected occurrences. `command_owner` binds the ID to the
request digest and access revision. Keep its `command` reply while
unresolved. Acknowledgement removes the draft. Forgetting the household
clears all three tables. The journal stays outside household sync and
backup. The ordinary save token, log and changes prove a committed visit.

### `note`

A dated note about an entity.

| Column | Type | Holds |
|---|---|---|
| `id` | text | random |
| `entity` | → entity | what it's about |
| `on` | date | |
| `text` | text | Serviced, $180 |
| `by` | → entity | the person who wrote it |
| `private` | yes/no | never shown on a family screen. Empty: not private |
| `gone` | yes/no | |

### `guided_answer`

An answer to one of Home's questions that isn't a row anywhere else: "we don't have a vet".

| Column | Type | Holds |
|---|---|---|
| `id` | text | made from the question |
| `question` | text | which question |
| `answer` | one of: none, skipped | "we don't have one", or "don't ask again" |
| `by` | → entity | the person who answered |
| `at` | date and time | |
| `gone` | yes/no | the answer was taken back |

### `file`

A photo or other file. The file itself is sealed and passed through the mailbox. This row says it exists.

| Column | Type | Holds |
|---|---|---|
| `id` | text | made from the file's contents, so the same photo added twice is one file |
| `kind` | text | photo |
| `size` | number | in bytes |
| `gone` | yes/no | marked only when nothing shows it any more, in the same entry as what stopped showing it: deleting someone marks their picture's file gone, and taking a photo out of a collection (or removing the collection) marks its proof gone, unless an entity's picture (one that left included) or a live pick in a collection that isn't gone still shows it. Each phone then lets go of the file it holds; Undo brings it back |

## The calendar

### `calendar`

A calendar that one device sends to the household.

| Column | Type | Holds |
|---|---|---|
| `id` | text | random |
| `name` | text | Family |
| `colour` | text | |
| `whose` | → entity | the person it belongs to. Empty: shared. An event on it that names nobody (no `event_for` row) is shown as this person's everywhere: the agenda's `for_whom` carries them, marked as from the calendar. |
| `account` | text | where it's from: iCloud, Google |
| `sent_by` | → device | the one device that sends this calendar's events |
| `shown_as` | one of: everything, busy only, off | the sending device's own setting, reported here, and set only by it. For "busy only", the device sends times and nothing else. Its events' titles, places and notes show only while it's everything. |
| `read_from` | date | the start of the range the sending device last read |
| `read_to` | date | the end of that range |
| `read_at` | date and time | when it last read it, so the app can say how fresh it is |
| `gone` | yes/no | |

### `event`

| Column | Type | Holds |
|---|---|---|
| `id` | text | random, and permanent. An event made by a rule: made from the rule and what it's about. |
| `title` | text | not sent for an event from a "busy only" calendar |
| `kind` | one of: appointment, practice, game, class, birthday, birthday party, trip, other | optional, picked by the family |
| `starts` | date and time | or a date, if all day |
| `ends` | date and time | for an all-day event, the day after the last day |
| `all_day` | yes/no | |
| `time_zone` | text | |
| `repeats` | text | the pattern, in the calendar standard's form |
| `place` | text | |
| `note` | text | the family's own note |
| `calendar_notes` | text | the calendar event's own notes, at most 4,000 characters. Not sent from a "busy only" calendar, and shown only while its calendar is shown as everything |
| `calendar_notes_cut` | yes/no | yes when the calendar's notes were longer and were cut |
| `status` | one of: confirmed, cancelled, gone from its calendar | |
| `calendar` | → calendar | empty: Homefellow's own |
| `made_by` | text | empty, or the rule or app that made it. In version 1: `person.birthday_event`, from a person's birthday. |
| `changed_at` | date and time | when the sending calendar last reported the event changed |
| `gone` | yes/no | an event of Homefellow's own that the family removes |

`starts`, `ends`, `all_day`, `time_zone` and `repeats` are the `time` group. The calendar owns `title`, `time`,
`place`, `status`, `calendar_notes` and `calendar_notes_cut`: only the device that sends the calendar sets them.
The family owns `kind` and `note`.

An event Homefellow adds to a calendar carries a link back to itself in the calendar event's URL field, so any
device that meets it there knows which event it is. How a sending device matches events, and when it marks one
gone from its calendar, is in [The exact formats](formats.md).

### `event_source`

The calendar's own id for an event that started in the calendar. This table is how the sending device finds the
event again, so its permanent id, and everything attached to it, stays put.

| Column | Type | Holds |
|---|---|---|
| `id` | text | made from the calendar and the calendar's own id for the event |
| `event` | → event | |
| `calendar` | → calendar | |
| `source_id` | text | the calendar's own id for it |
| `gone` | yes/no | |

### `event_change`

One occurrence of a repeating event that's skipped or different.

| Column | Type | Holds |
|---|---|---|
| `id` | text | made from the event and the occurrence's original start |
| `event` | → event | |
| `original_start` | date and time | when that occurrence would have started. A date, for an all-day event. |
| `what` | one of: skipped, moved, changed | |
| `starts` | date and time | if moved. A date, for an all-day event. |
| `ends` | date and time | |
| `title` | text | if that one occurrence has its own |
| `place` | text | |
| `calendar_notes` | text | if that one occurrence has its own in the calendar, at most 4,000 characters |
| `calendar_notes_cut` | yes/no | yes when they were cut |
| `gone` | yes/no | |

`starts` and `ends` are the `time` group.

### `event_for`

Who an event is for.

| Column | Type | Holds |
|---|---|---|
| `id` | text | made from the event and the entity |
| `event` | → event | |
| `entity` | → entity | |
| `gone` | yes/no | |

## To-dos

### `todo`

| Column | Type | Holds |
|---|---|---|
| `id` | text | random for every to-do a person adds. A to-do made by a rule: made from the rule and what it's about. |
| `title` | text | |
| `who` | → entity | the person doing it. Empty: anyone. |
| `due` | date | filled if it's due on a date |
| `before_event` | → event | filled if it's timed from an event |
| `before_occurrence` | date and time | for a repeating event, which occurrence |
| `before_todo` | → todo | filled if it's timed from another to-do's due date: "book the grooming" before "the grooming" |
| `days_before` | number | with `before_event` or `before_todo` |
| `repeats_every` | length of time | filled if it repeats from when it was last done: 8 weeks |
| `first_due` | date | with `repeats_every`: when it's first due, if it has never been done |
| `appointment` | → event | for a repeating to-do, the event booked for this time round. It counts only while it's after the latest tick, so nothing has to clear it. |
| `shows_before` | length of time | how far ahead it appears and notifies: 2 weeks |
| `status` | one of: open, not needed | "not needed" ends the to-do, and a repeating one stops repeating |
| `note` | text | |
| `made_by` | text | the rule that made it: `vehicle.registration` for a car's renewal. Empty for a to-do a person adds. |
| `private` | yes/no | never shown on a family screen: "Call Dr. Osei about the results". Empty: not private |
| `gone` | yes/no | no longer wanted: added by mistake |

At most one of `due`, `before_event`, `before_todo` and `repeats_every` is filled, and none is allowed: "Buy
stamps". Those four, with `before_occurrence`, `days_before`, `first_due` and `appointment`, are the `timing`
group.

A to-do timed from another to-do follows it: when the grooming comes round again, so does booking it. A to-do
can't be timed from itself, directly or through others.

When a repeating to-do is next due:

1. its `appointment`'s day, if it has one that's after the latest tick, skips included;
2. otherwise the latest tick, skips included, plus the gap. This is a target, shown as "the week of";
3. if it has never been done, `first_due`;
4. if that's empty too, it shows with no date until it's first done.

The exact rules, including a to-do timed from a repeating one, are in [The exact formats](formats.md).

### `todo_about`

| Column | Type | Holds |
|---|---|---|
| `id` | text | made from the to-do and the entity |
| `todo` | → todo | |
| `entity` | → entity | |
| `gone` | yes/no | |

### `todo_done`

One tick on a to-do.

| Column | Type | Holds |
|---|---|---|
| `id` | text | random. Each tick is its own row. |
| `todo` | → todo | |
| `on` | date | the day it was done, which can be in the past |
| `by` | → entity | the person |
| `skipped` | yes/no | "skip this time": moves a repeating to-do on without counting as the last time it was done |
| `gone` | yes/no | |

A to-do that doesn't repeat is done when it has a tick that stands. If Sam and Jo both tick it, there are two
rows, and taking one back leaves the other. A repeating to-do is never done: each tick moves it on.

## Devices

### `device`

The household's own record of its devices. The mailbox's member list decides who belongs; see
[How devices stay in step](sync.md).

| Column | Type | Holds |
|---|---|---|
| `id` | text | random. A device restored from a backup takes a new one. |
| `name` | text | Sam's iPhone |
| `person` | → entity | whose it is |
| `adult` | yes/no | whether it's an adult's device. A child's device can't add or remove devices. |
| `signing_key` | text | the public half of the key it signs with |
| `sealing_key` | text | the public half of the key new household keys are sealed to |
| `added_by` | → device | empty for the first |
| `added_at` | date and time | |
| `removed_at` | date and time | |
| `rules_version` | number | the rules version this device understands (set only by the device itself) |
| `app_version` | text | the app version this device last ran (set only by the device itself) |
| `type` | one of: phone, tablet, computer, frame | what kind of device it is, as it says itself when it starts, joins or recovers (or later, `set_device_type`); set only by the device itself. Empty: unknown (a device from before devices said). A family screen is refused for a phone or a computer |

### `device_settings`

What the household can see and set about a device, beyond its own row: whether it's a person's, the household's,
shared, or the household's always-on home hub, and its family-screen layout. Every device is the same kind of member,
with the same data; these settings are about whose it is, how it shows things and what a hub may write, never what it
can hold.

| Column | Type | Holds |
|---|---|---|
| `id` | text | the device's id |
| `device` | → device | the same |
| `shared` | yes/no | the household's, shared, with no person: the kitchen iPad. Said when it joins by the phone that adds it, and changed later from a grown-up's phone. Empty: a person's |
| `name` | text | a shared device's name: The kitchen screen. A person's device keeps its own row's name |
| `family_screen` | yes/no | shows the family-screen layout, set on the device or from a grown-up's phone. Empty: on for a shared device, off for a person's |
| `chores` | yes/no | the layout shows chores and stars. Empty: yes |
| `lists` | yes/no | shows lists. Empty: yes |
| `todos` | yes/no | shows to-dos due today. Empty: yes |
| `rests_after` | number | minutes untouched before it rests, 1 to 120. Empty: 5 |
| `night_from` | number | when night starts, in minutes after midnight. Empty: 9:00 pm |
| `night_to` | number | when night ends. Empty: 6:30 am |
| `code` | text | the grown-ups' four-digit code a shared device asks for, as `s1:`, a random salt and the SHA-256 of the salt and the code, in hex. Never the code. Empty: none set |
| `events_edit` | one of: off, code, anyone | who may add or change Homefellow-owned events on this family screen: `off` (view only), `code` (grown-ups' code required), or `anyone` (anyone can add; changing or removing still needs the code). Empty: `code` |
| `today_board` | text | optional JSON Today Bento board (`preset`, `widgets` with `id`, `on`, `variant`, `size`). Empty: household default computed from enabled household apps and whether children live here |
| `node` | yes/no | the household's always-on home hub (`homefellow-node`, "Home hub" in the apps), with no person: it reads everything and writes only what the four columns below allow. Set from a grown-up's phone; a hub that joined as one knows it from its own joining. Empty: not an always-on hub |
| `node_write_lists` | yes/no | a hub may add to lists and tick items (never remove one). Set from a grown-up's phone. Empty: off |
| `node_write_calendars` | yes/no | a hub may take its own calendar feeds' readings: the calendars it sends itself (`sent_by` the hub), their events and occurrences. Never another device's calendar, nor taking one over through `sent_by`, and never removing a calendar or an event. Empty: off |
| `node_write_todos` | yes/no | a hub may add to-dos, change them and say they're done (never remove one). Empty: off |
| `node_write_home` | yes/no | a hub may set the details of the household's entities (`details`, never their name, picture or whether they're gone) and add or change notes (never remove one). Never adds or removes an entity. Empty: off |
| `gone` | yes/no | |

A device is a grown-up's or a child's by the signed member list, the household's always-on home hub by `node`, and
the household's, shared, by `shared` (before a grown-up's phone has said so, a device that joined as a hub or as
shared knows it from its own joining). The member list comes first: a grown-up's device is a grown-up's whatever
`node` or `shared` say, so no device writing either for a parent's phone can make it less. A hub that's also marked
shared (side by side, a phone marks the household's devices shared) is a hub. A shared device and a hub are admitted
as ones that aren't a grown-up's. Whatever the `node_write_*` columns say, a hub never changes devices' settings, a
screen's calendars, a calendar another device sends, the household's apps, chores, the address book or photo picks,
and never removes anything: these
are guardrails at the hub's own door against a connector gone wrong, not a lock against the computer it runs on
(every member holds the household's key). What each may change is in [The exact formats](formats.md), section 9.
What a device can offer (a camera, waking, a small model, staying on) it finds out for itself; none of it is stored.

### `screen_calendar`

What one device's family screen shows of one calendar. It never shows more than the calendar's phone shares.

| Column | Type | Holds |
|---|---|---|
| `id` | text | made from the device and the calendar |
| `device` | → device | |
| `calendar` | → calendar | |
| `shown_as` | one of: everything, busy only, off | |
| `gone` | yes/no | gone: as its phone shares |

## Lists

Things to get or pack, with no dates and no reminders. Each item is its own row, so two people adding at once
both keep theirs.

### `list`

| Column | Type | Holds |
|---|---|---|
| `id` | text | random. Groceries: made from `groceries`, so two phones making it make one list |
| `name` | text | Groceries, Costco, Packing for the lake |
| `icon` | one of: cart, basket, box, bag, gift, home, list | its picture |
| `private` | yes/no | never shown on a family screen. Groceries can't be private. Empty: no |
| `gone` | yes/no | |

### `list_item`

| Column | Type | Holds |
|---|---|---|
| `id` | text | made from the list and the words in their plain form: "Milk" added on two phones is one item |
| `list` | → list | |
| `text` | text | Milk, as first written. To change it, the item is marked gone and another added |
| `ticked` | yes/no | ticked off. Empty: not |
| `gone` | yes/no | removed or cleared. A cleared item that was ticked before is still offered to add again |

Who added an item is read from the record: the entry that last added it, by a person, or on a family screen.

## Chores

Children's chores with stars, an add-on's own tables ([Add-on apps](extensions.md)). Stars are worked out from
the ticks, never stored as totals.

### `chores_chore`

| Column | Type | Holds |
|---|---|---|
| `id` | text | random |
| `title` | text | Feed Biscuit |
| `icon` | one of: bed, bowl, dish, music, table, shoe, plant, blocks, basket, tooth, bin, book, star | the picture a child who can't read goes by |
| `days` | number | the days it comes back on: Monday 1, Tuesday 2, Wednesday 4, Thursday 8, Friday 16, Saturday 32, Sunday 64, added up. Every day is 127 |
| `stars` | number | 1 to 3 |
| `gone` | yes/no | |

### `chores_for`

| Column | Type | Holds |
|---|---|---|
| `id` | text | made from the chore and the child |
| `chore` | → chores_chore | |
| `child` | → entity | a person whose role is child |
| `gone` | yes/no | |

### `chores_done`

One tick.

| Column | Type | Holds |
|---|---|---|
| `id` | text | made from the chore, the child and the day, so the same tick on two devices counts once |
| `chore` | → chores_chore | |
| `child` | → entity | |
| `on` | date | |
| `stars` | number | what it earned: the chore's stars when it was ticked |
| `gone` | yes/no | a star taken back |

### `chores_reward`

| Column | Type | Holds |
|---|---|---|
| `id` | text | random |
| `title` | text | Movie night |
| `icon` | one of: gift, film, star, game, book, treat, park | |
| `stars` | number | the stars that reach it, 1 to 999 |
| `child` | → entity | whose own reward it is. Empty: the family's, together |
| `gone` | yes/no | no longer saved for. A new reward for the same child (or the family) takes its place |

### `chores_given`

| Column | Type | Holds |
|---|---|---|
| `id` | text | random |
| `reward` | → chores_reward | |
| `on` | date | |
| `stars` | number | how many stars giving it reset |
| `gone` | yes/no | |

A child's own stars and the family's are worked out by walking the ticks (`chores_done`) and resets (`chores_given`)
in clock order, clamping the running count at zero on each reset so concurrent offline resets or stars taken back
never leave a hidden debt below zero.

An ordinary tick uses the effective clock of the entry that last made it live. A reset uses the effective
clock of the entry that set its star count. A new person merge retiring a live tick needs rules 1001.
A replacement tick carries the original earning's replay position through each verified move. Undo of
that earning removes the credit. The chart still names the destination add for review and taking back.
Missing or conflicting proof withholds credit until the log verifies it. Later reticks earn at their own time.

The signed merge contains a log-only `chores_done.earning_source` change on each destination add.
Read it by entry and row, never as a projected column. It names the source row and its exact live add,
both people, chore, date and stars. An older merge without that evidence keeps its original balance and
chart. A merge that would copy an unverified tick is refused as a whole. Keeping a tick the survivor
already has requires no copy. See [ADR 010](adr/010-chore-earnings-across-person-merges.md).

## Address book

The family's addresses for cards and invitations: one row per household or mailing unit ("The Miller Family",
"Alex & Priya Miller"), with no person in Home needed, its tags, and its holiday cards year by year. The household
app `contacts` turns its screens on and off; turned off, nothing here is removed (before a grown-up sets it, it is
on only when the household already has a household here that isn't gone). A grown-up's phone reads and
changes it; a child's phone reads it and changes nothing; a family screen neither reads nor changes it, so
mailing addresses never show on the wall. CSV import and export are in [the FFI reference](ffi.md#address-book).

### `contacts_household`

| Column | Type | Holds |
|---|---|---|
| `id` | text | random when added by hand, so a rename never changes it. Added by a CSV import: made from the label in its plain form and the postal code (letters and digits, upper case), so two phones importing the same file make the same rows |
| `label` | text | the name on the envelope: The Miller Family, Alex & Priya Miller |
| `greeting` | text | how a card greets them: Alex & Priya |
| `members` | text | who's in it, as words: Alex, Priya, Leo, Maya |
| `person` | → entity | a person in Home it's for: Grandma Rose. Emptied when that person is deleted, and read as empty if they were (a link saved on a phone that hadn't heard). Empty: a contact of its own |
| `street1` | text | 12 Oak St |
| `street2` | text | Apt 3 |
| `city` | text | Springfield |
| `region` | text | the state, province or region: IL |
| `postal_code` | text | 62704 |
| `country` | text | Empty: the household's own country (left empty in an export, which a printer reads as domestic) |
| `phone` | text | |
| `email` | text | |
| `notes` | text | at most 8 KB; every other text column at most 1 KB |
| `verified_on` | date | when the mailing address was last confirmed |
| `gone` | yes/no | removed. Its tags and cards stay, and come back with it |

A household without a `street1`, `city` or `postal_code` is shown as missing its address.

### `contacts_tag`

One row per tag, so tags added on two phones at once both stand, and taking one off takes off only that one.

| Column | Type | Holds |
|---|---|---|
| `id` | text | made from the household and the tag |
| `household` | → contacts_household | |
| `tag` | text | in its one form: trimmed, compatibility-composed, lower case, each run of spaces or of `,` `;` `\|` `_` one `_`, at most 64 bytes. "Holiday Cards" is `holiday_cards`. A household has at most 32 |
| `gone` | yes/no | |

### `contacts_card_year`

One household's holiday card in one year.

| Column | Type | Holds |
|---|---|---|
| `id` | text | made from the household and the year, so a year's card marked on two phones is one row |
| `household` | → contacts_household | |
| `year` | text | four digits, 1900 to 2999: `2026` (text, as every part an id is made from is read) |
| `include` | yes/no | on that year's card list. Empty: not |
| `sent_on` | date | when ours was sent. Empty: not yet |
| `received_on` | date | when theirs arrived. Empty: none received |
| `gone` | yes/no | |

## Photo picks

Collections of photos the family picks together ("2026 holiday card picks"), what's picked into each, and who likes
each. The household app `photos` turns its screens on and off; turned off, nothing here is removed (before a
grown-up sets it, it is on only when the household already has a collection that isn't gone).

Phones are enough: every phone holds every live `file`, and the mailbox's room is the household's, so a pick's
photo is a small proof kept as a `file` (at most 1 MiB, about 2048 pixels on the long side), with at most 60 picks in
a collection; the original stays on the phone that picked it. A photo kept somewhere else, such as a home hub's
library, is picked by its reference and may carry a proof of its own.

A grown-up's phone does everything. A child's phone reads every collection, picks photos and likes them as
themselves; making, changing or removing a collection, and taking a photo out of one, are a grown-up's. A family
screen changes nothing and reads only the collections made for it (`kind` `frame`).

### `photos_collection`

| Column | Type | Holds |
|---|---|---|
| `id` | text | random |
| `title` | text | 2026 holiday card picks |
| `kind` | one of: collection, holiday_card, frame | `frame` is what a family screen shows |
| `year` | text | four digits, 1900 to 2999 |
| `note` | text | |
| `external_source` | text | where its photos come from besides the family's phones, such as a home hub's album. Empty: picked on the family's phones |
| `gone` | yes/no | removed. Its picks and their likes stay; in the same entry, each pick's proof `file` that nothing else shows is marked gone. A pick in a gone collection keeps no file |

### `photos_pick`

One photo picked into one collection.

| Column | Type | Holds |
|---|---|---|
| `id` | text | made from the collection and the reference, so the same photo picked on two phones is one pick |
| `collection` | → photos_collection | |
| `ref_key` | text | the photo's reference in its one form, `<source>:<id>`: `file:<file id>` for a proof kept as a household file, or a photo kept elsewhere (`immich:<asset id>`). The source is a lower-case word; the id has no spaces; at most 256 bytes |
| `file` | → file | its proof. Empty: none kept (a photo kept elsewhere) |
| `caption` | text | |
| `taken_on` | date | a day, a month or a year |
| `gone` | yes/no | taken out. In the same entry its `file` is marked gone too, unless an entity's picture or a live pick in another collection that isn't gone shows it. Picked again with no proof, a pick whose proof went has none (`file` empty) |

Who picked it is the record's: the entry that added it.

### `photos_vote`

One person liking one pick.

| Column | Type | Holds |
|---|---|---|
| `id` | text | made from the pick and the person, so a person's like counts once however many phones they tap on |
| `pick` | → photos_pick | |
| `person` | → entity | who likes it. A person deleted as added by mistake never counts, even for a like saved after they were deleted on a phone that hadn't heard |
| `gone` | yes/no | they don't any more, or they were deleted |

## The record

### `log`

One entry for each thing that happened.

| Column | Type | Holds |
|---|---|---|
| `id` | text | random |
| `kind` | one of: add, edit, done, undo, calendar, join, remove | how it came about. Later: reading, accept, app. |
| `by` | → entity | the person. Empty for a calendar. |
| `actor` | text | empty when a person did it directly. Otherwise what did: a calendar, a rule, Ask, an app, a model and which one. |
| `device` | → device | where it was made |
| `number` | number | this device's own count of its entries: 1, 2, 3, with no gaps. A hole in another device's numbers shows something is missing. |
| `at` | date and time | by that device's clock, for showing to people |
| `clock` | text | decides which change is later. See [How devices stay in step](sync.md). |
| `undoes` | → log | for an undo, the entry it takes back |
| `needs` | number | which version of the rules a device must know to apply this entry. A device that knows an older one holds the entry whole and applies it after an update. |
| `audience` | one of: household | who it's for. Only "household" in version 1. |
| `rank` | number | 0 for every entry in version 1. Later it lets a value typed by hand outrank a model's reading. |

### `change`

One row for each line a log entry set.

| Column | Type | Holds |
|---|---|---|
| `log` | → log | |
| `seq` | number | its place within that entry |
| `table` | text | `vehicle` |
| `row` | text | the row's id |
| `column` | text | `plate`. For a group, the group's name: `timing`. For an entry in `details`, `details/` and its key: `details/filter_size`. |
| `value` | text | the new value, written as JSON. For a group, every value in it. |

The examples elsewhere show `table`, `row` and `column` together as one "line": *vehicle 7, plate*.

**For each line, the table shows the latest change that hasn't been taken back.** A change is taken back when an
undo that counts names its log entry.

## This device only

Household sync excludes these tables. Ask can still include previous turns
and lookup results in a [model request](sync.md#10-what-household-sync-excludes).

### `chat`

| Column | Type | Holds |
|---|---|---|
| `id` | text | |
| `title` | text | |
| `started_at` | date and time | |

### `chat_owner`

The chat ID is the primary key. `owner` is an opaque digest of household,
device, role and person. An older chat with no provable owner stays on disk
without a mapping. Both listing and opening require a matching mapping.
The same owner scopes `ask.model` and `ask.changes_policy` in `setting`.

### `chat_message`

| Column | Type | Holds |
|---|---|---|
| `id` | text | |
| `chat` | → chat | |
| `from` | one of: person, homefellow | |
| `text` | text | |
| `at` | date and time | |
| `looked_up` | document | which lookups it ran, for showing where an answer came from |

### `chat_pending`

Each open `chat` has one `question` message ID, the full `access` revision
and an `applied` document with the cards for saved automatic additions.
A tool and its card commit together. The final or stopped line takes over
the cards before deletion. An access change ends the question without
publishing partial answers or pending drafts to the new person.

### `chat_turn`

The model conversation can resume on a native device. An unreadable cache
can restart a current question only if no automatic addition was applied.
Otherwise finish as stopped with the applied cards. The browser worker does
not survive a reload. Reopening ends that turn with its saved cards.

| Column | Type | Holds |
|---|---|---|
| `chat` | → chat | one row per chat |
| `library` | text | the agent library's version; a row from another version isn't used |
| `conversation` | document | the conversation so far, as the library keeps it |
| `state` | document | what was looked up, how many model calls were made, whether the one retry was used |

### `setting`

| Column | Type | Holds |
|---|---|---|
| `name` | text | which model Ask uses, whether it's downloaded, this device's id, what each of its calendars is shown as, and how it keeps in step: how far it told the mailbox it has stored, that it is too far behind and the copy it asked for, a copy part fetched, the hello it sent side by side, the recovery key still to set after starting |
| `value` | text | Keys are in the device's secure storage, not here: its own keys, the household keys, and the recovery key (the one item that may follow the person). A copy being fetched is a sealed file beside the database, never in a table. |

### Local SQLite Schema Versioning (`PRAGMA user_version`)

`household.sqlite` records a monotonic `PRAGMA user_version` (`SCHEMA_VERSION`, starting at `1`; `2` added
`device.type`, `3` added `device_settings.today_board`, `4` added `service` and `5` protects personal chat ownership), written atomically inside the same transaction that creates and backfills missing tables and columns. Projection indexes follow the column additions. An interrupted upgrade restarts from the prior version. See the [compatibility guide](compatibility.md). `Store::open` checks both
`PRAGMA user_version > SCHEMA_VERSION` and unsupported `device_state.rules_version` **before** running any
DDL, column backfill, or rights recomputation, failing closed with `schema_too_new` / `rules_version_lower` without
modifying the file. The migration repeats these checks after acquiring the
write lock. This prevents a late opener from replacing a higher `user_version` committed by a
different process between the initial check and schema work.

When another connection changes a projection, SQLite can recompile a query on its first step.
The store takes column names and counts from the returned row so this first read sees the complete
projection. This also applies to cached queries, read-only lookups and rebuild comparisons.

**Bump policy:** Bump `SCHEMA_VERSION` whenever a release adds a column or shared table (or changes materialization)
such that an older binary's `INSERT OR REPLACE` into known columns only would silently NULL out newer columns on
downgrade. Also bump when a previous reader would bypass a new privacy boundary. Downgrading a desktop/hub binary across a `SCHEMA_VERSION` bump refuses to open until updated back.

### `unsent`

One row for each log entry the mailbox doesn't have yet. A row is removed when the mailbox confirms it.
Status counts the rows joined to `log`, so a stray queue marker cannot inflate the count. Sending
still loads each entry and checks the payload.

| Column | Type | Holds |
|---|---|---|
| `log` | → log | |

### `winner`

For each line, which change is winning, so a change that arrives is compared with one row.

| Column | Type | Holds |
|---|---|---|
| `table` | text | |
| `row` | text | |
| `column` | text | |
| `log` | → log | the entry whose change is winning |

### `taken_back`

The ids of entries that an undo that counts has taken back.

| Column | Type | Holds |
|---|---|---|
| `log` | → log | |

### `calendar_read`

What this device last read from its own calendars, so it sends only what has changed and can tell which event
holds a link.

| Column | Type | Holds |
|---|---|---|
| `calendar` | → calendar | |
| `source_id` | text | the calendar's own id for an event |
| `changed_at` | date and time | the calendar's "last changed" for it when this device last read it |
| `link` | text | the link back to Homefellow the event carried, if any |
| `starts_at` | date and time | its start as an exact moment |
| `ends_at` | date and time | its end as an exact moment |

### `calendar_write`

An event this device is about to write to one of its calendars. The device records the intent first, then looks
for an event already carrying the link back. So stopping halfway and starting again never writes it twice.

| Column | Type | Holds |
|---|---|---|
| `event` | → event | |
| `state` | one of: to write, written | |
| `source_id` | text | the id the calendar gave it, once written |

### `notification`

This local table records the last accepted schedule. The device-only
`notification.pending` setting holds the latest installation version while
the corresponding session has the reviewed plan. A fresh plan replaces
the version. Recording an installation clears it in the same transaction.
The schedule has no receipt for delivery to a person.

| Column | Type | Holds |
|---|---|---|
| `id` | text | |
| `todo` | → todo | |
| `fires_at` | date and time | |

Events from calendars a person hasn't switched on aren't stored at all.

## After version 1

Not built in version 1. Listed so the whole shape is in one place.

### `way`

How this family does things. See [What Homefellow works out](rules.md).

| Column | Type | Holds |
|---|---|---|
| `id` | text | made from the rule and what it's about |
| `rule` | text | `party.gift` |
| `about` | → entity | empty: the whole household |
| `answer` | one of: always, never | |
| `gone` | yes/no | |

### `source`

One raw thing that was read. See [Add-on apps, and things to read](extensions.md).

| Column | Type | Holds |
|---|---|---|
| `id` | text | made from the message's own id |
| `kind` | one of: email, photo, voice note, chat | |
| `whose` | → entity | the person it belongs to |
| `received` | date and time | |
| `device` | → device | where its text is kept |

The text itself, and what each reading step produced, stay on that device in local tables.

`log` gains two columns with it: `source` (→ source) and `standing` (one of: suggested, accepted, declined). An
entry with a standing has a higher `needs`, so a version 1 device holds it and doesn't show a guess as fact.

### `app`

An add-on app the household has turned on.

| Column | Type | Holds |
|---|---|---|
| `id` | text | `chores` |
| `version` | text | |
| `on` | yes/no | |
| `package` | document | its tables, lookups, actions and guidance |

An add-on defines its own tables. They're named after it, such as `chores_chore`, and follow every rule on this
page.
