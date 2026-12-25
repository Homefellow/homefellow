# Add-on apps, and things to read

Chores, lists and other built-in apps already share the household.
See [registration and access](clients.md#built-in-household-apps),
[the schema](schema.md) and [chore earnings](adr/010-chore-earnings-across-person-merges.md)
for current behavior.

This design exercise uses chores to explore how additional apps and
inputs such as email could fit. The examples are illustrative, including
their table names, conflict rules and approval choices. There is no
general plug-in or email ingestion interface here.

## What an add-on app brings

| It brings | Example, for a Chores app |
|---|---|
| **Its own tables** | chores, and each time one was done |
| **Typed fields on things the core already has** | Eli's weekly allowance |
| **New things Ask can do** | "Whose turn is the dishwasher?" |
| **Its own screens** | the chore chart |

The core stays the calendar, the to-dos and the home. An add-on never changes the shape of the core's tables. It
can save rows to them through the door, like anyone, marked as the add-on's.

## An app's own tables

The app describes its tables: their names, their columns, each column's type, and which columns point at the
core. The core makes the tables, adds an `id` and a `gone` to each, and treats them like its own.

Chores is built this way: its tables are `chores_chore`, `chores_for`, `chores_done`, `chores_reward` and
`chores_given` ([The full schema](schema.md)).

**`chores_chore`**

| id | title | icon | days | stars |
|---|---|---|---|---|
| c1 | Empty the dishwasher | dish | 21 (Mon, Wed, Fri) | 2 |
| c2 | Feed Biscuit | bowl | 127 (every day) | 1 |

**`chores_for`**

| chore | child |
|---|---|
| c1 | Eli |
| c2 | Nora |

**`chores_done`**

| chore | child | on | stars |
|---|---|---|---|
| c1 | Eli | November 20 | 2 |

- **The names start with the app's name,** so two apps can't collide with each other or with the core.
- **`child` points at an entity** in the core. So does anything else that needs to: a recipe's "cooked for" is an
  event, a bill's "payee" is a provider.
- **They're real tables.** "How many chores did Eli do in October?" is an ordinary query.

## How an app's data stays in step

The person who writes an app never writes any syncing. They do two things: describe their tables, and save
through the core. The core does the rest, the same way it does for the calendar and the to-dos.

### What the Chores author writes

**A description of the tables:**

```
chores_chore   title: text
               icon: one of a list of pictures
               days: number
               stars: number

chores_for     chore: a chores_chore
               child: an entity
               one row for each chore and child

chores_done    chore: a chores_chore
               child: an entity
               on: date
               stars: number
               one row for each chore, child and day
```

**Screens,** which call the core for two things only:

- **read:** "give me the chores for Eli today";
- **save:** "add this chore", "mark this one done".

That's all. There's nothing about phones, the mailbox or other devices in the app.

### Sam sets up a chore

1. On Sam's phone, the Chores screen saves a new chore: Empty the dishwasher, for Eli, every day, 2 stars.
2. The core checks it against the description, makes up a random id (c1), and writes one log entry and its
   changes:

| log | row | line | value |
|---|---|---|---|
| 120 | chores_chore c1 | title | Empty the dishwasher |
| 120 | chores_chore c1 | icon | dish |
| 120 | chores_chore c1 | days | 127 |
| 120 | chores_chore c1 | stars | 2 |
| 120 | chores_chore c1 | gone | no |
| 120 | chores_for c1·Eli | chore | c1 |
| 120 | chores_for c1·Eli | child | Eli |
| 120 | chores_for c1·Eli | gone | no |

3. The core adds row c1 to `chores_chore` on Sam's phone. Sam sees it at once.
4. The core seals the log entry and its changes and sends them to the mailbox.
5. The mailbox wakes Jo's phone and the kids' iPad.
6. Each collects the bundle and opens it. Its core sees the changes for `chores_chore` and `chores_for`, finds no
   row c1, and makes it.
7. The Chores screen on Jo's phone and on the iPad now shows the chore.

Steps 2 to 6 are the core's. They're the same steps, and the same code, as adding the Honda.

### Eli taps Done on the iPad

A child's device ticks chores; setting them, rewards and taking a star back are a grown-up's.

1. The Chores screen on the iPad saves: c1 was done today, by Eli.
2. The iPad's core writes one log entry and its changes:

| log | row | line | value |
|---|---|---|---|
| 130 | chores_done c1·Eli·Nov 21 | chore | c1 |
| 130 | chores_done c1·Eli·Nov 21 | child | Eli |
| 130 | chores_done c1·Eli·Nov 21 | on | November 21 |
| 130 | chores_done c1·Eli·Nov 21 | stars | 2 |
| 130 | chores_done c1·Eli·Nov 21 | gone | no |

3. The mailbox passes it on. Sam's phone and Jo's phone each add the row.
4. Both phones show the tick. Eli's stars are added up from the rows in `chores_done`.

A family screen is one more device doing the same thing.

### Eli and Jo both tick it

Eli taps Done on the iPad. In the same minute Jo, not knowing, ticks it for him on her phone.

The description says there's one row for each chore, child and day. So both devices make the row's id from the
chore, the child and the day (c1, Eli and November 21), and when the two arrive there's one row, not two. Eli gets
his 2 stars once.

### What the author does have to respect

Three rules, and they're about how to shape the tables, not about syncing.

| Rule | Why | In Chores |
|---|---|---|
| **A list is rows, not one value** | Two people adding at once both keep theirs | Each tick is a row in `chores_done` |
| **Store what happened, and work out totals** | A stored total that two phones each add to would lose one | Stars are added up from the ticks, never kept as a number |
| **Say what makes two rows the same row** | So the same thing done on two devices counts once | One row for each chore, child and day |

### When one phone doesn't have the app yet

Sam sets a chore. Jo's phone hasn't updated. Jo's phone still receives the Chores entries and applies them: their
lines go into its record (`change` and the winner of each line) with no table to show them, and everything it
already knew shows as before. Once it's updated, it makes the new tables and fills them from its record. Nothing is
lost and nothing has to be sent again. An entry that changes what an older version would get wrong says it needs
a newer version instead, and is held whole until then.

The list of apps a household has turned on is itself shared, along with each app's description of its tables. So
normally every device knows the tables as soon as one of them turns an app on.

## Typed fields on what the core already has

A meal planner wants to know that Eli is vegetarian. That's a fact about Eli, and only the meal planner
understands it.

It goes in Eli's `details` (see [What's stored](data-model.md)), keyed with the app's id, and the app says what
type it is:

| entity | line | value |
|---|---|---|
| Eli | `details/meals:diet` | vegetarian |
| Eli | `details/chores:allowance` | 5 |

- The app's description says `meals:diet` is one of a fixed list. The door checks it, as it checks a core column.
- The core's own typed entries work the same way and are listed in [The full schema](schema.md). Anything in
  `details` that isn't on a list is free-form: for people to read and for Ask to use as background.
- Each entry merges by itself, so Sam setting Eli's diet while Jo sets his allowance keeps both.

## What Ask gains

An app adds lookups and actions to Ask, and a page of guidance for when to use them.

| Chores adds | Ask can now answer |
|---|---|
| A lookup: chores, by person and day | "What does Nora still have to do today?" |
| A lookup: stars by person | "Who's ahead this month?" |
| An action: mark a chore done | "Eli did the dishwasher" |

A lookup is a named query over the app's tables. An action is a change that goes through the door like any
other, recorded as coming from Ask on someone's behalf.

## How an app touches the core

- **It reads through the same lookups Ask uses.**
- **It writes only through the door.** Its log entry is marked with the app's name, so the history says "Chores
  added this".
- **It can put things on Today** by adding a to-do or an event marked as the app's. Removing the app removes
  them.
- **A list isn't a to-do.** A grocery list is the meal planner's own table, not a row in `todo` per item.

## Turning an app off

Its tables stop being shown. Its entries in the documents stay, unread. Its to-dos and events are withdrawn. The
`change` rows stay, so turning it back on brings everything back.

## Who can write an app

Two styles, and the data model has to carry both.

**Ours, built in.** Chores, meals and the rest ship inside Homefellow. They're off until a household turns them
on.

**A family's own.** A family wants something we don't have. Their model writes it from our documentation and
examples, and they start using it straight away, with no release to wait for. They might share it with other
families.

Both are the same four parts. Only the last differs.

| Part | Built in | A family's own |
|---|---|---|
| The description of its tables | Data | Data |
| Its lookups and actions for Ask | Data | Data |
| Its guidance for Ask | Text | Text |
| Its screens | Written by us, part of the app | Drawn by Homefellow from the description, or web pages |

**Screens for a family's own app,** simplest first:

1. **None.** The app is tables and things Ask can do. "Add chicken to the freezer list." "What's in the
   freezer?" Useful, and nothing to design.
2. **Drawn from the description.** Homefellow shows any table as a list and a form, the way it would show its
   own. A model that can write the description has written the whole app.
3. **Web pages inside Homefellow,** for an app that wants its own look. They read and save through the same two
   calls and nothing else.

Apple doesn't let an iPhone app download code that adds features. It does allow add-ons written as web pages,
with conditions. The first two kinds have no code at all, so they're the safe ones to start with.

**Why saving through the core matters here.** A family's app can't run SQL. It can read what it's been allowed
to, save to its own tables, and save to the core's tables only through the door, marked as its own. So an app
someone's model wrote in five minutes can't damage the calendar.

**A family's app reaches every device by itself.** The app's package (its description, its guidance, any pages)
is household data like anything else. Sam adds it, and it arrives on Jo's phone and the iPad through the
mailbox. Sharing with another family is sending them the package.

**What the design needs for this:** the core makes tables, checks values and runs lookups from a description,
and does it for its own tables too. The same access and compatibility questions apply.

## Things to read

An email, a voice note, a photo of a registration card, something said in a chat. Each is free-form, and each
should end up as the same rows a person could have typed.

**One more table: `source`.** One row for each raw thing.

| id | kind | whose | received | device |
|---|---|---|---|---|
| s1 | email | Jo | December 1 | Jo's iPhone |
| s2 | photo | Sam | December 3 | Sam's iPhone |
| s3 | voice note | Sam | December 4 | Sam's iPhone |

**Reading it** is a log entry that points at its source:

| id | kind | source | actor | standing |
|---|---|---|---|---|
| 90 | reading | s1 | the model, and which one | suggested |

**What was understood** is `change` rows, as always:

| log | row | line | value |
|---|---|---|---|
| 90 | event 23 | title | Alex's birthday party |
| 90 | event 23 | time | Dec 12, 2:00 to 4:00 pm |
| 91 | vehicle 7 | plate | ABC 123 |
| 92 | note n8 | text | Eli won't eat mushrooms |

- **A fact with a column** goes in the column: the photo's plate.
- **A fact with no column** becomes a note about the entity it concerns: Eli and mushrooms. It's kept, Ask can
  find it, and when a meal planner arrives it can be moved into `meals:dislikes`.
- **What it's allowed to do:** it's a suggestion until accepted. When something read is simply applied instead,
  and whether a suggestion goes to every device or stays with the person until they accept it, are open design questions.
- **A value typed by hand outranks a reading** through each entry's `rank`. In version 1 every entry has the same
  rank.

**What's sent to the other phone, and what isn't:**

| | Sent |
|---|---|
| The log entry and its `change` rows, once accepted | Yes. Before that, still to settle. |
| The source's row: its kind, whose it is, when | Yes, so the app can say "from an email to Jo" |
| The email's own text, the photo, the recording | No. They stay with the person they belong to. Whether the other parent sees the words a reading came from is still to settle. |

**Reading again with a better model.** The sources are kept, so they can be read again. The new reading is a new
log entry. Where the family has accepted or changed something by hand, that stands, and the difference is shown.

## An email, step by step

Where it runs: on whichever device reads that person's mail. That's their phone when it's opened or woken, or a
home server if they've allowed it. The steps and the code are the same in both places.

| Step | Done by | What comes out | Kept where |
|---|---|---|---|
| **1. Fetch** what's new since the last check | Code | A `source` row for each message | The reading device |
| **2. Clean:** pull the text out, mark quoted replies and signatures, read any calendar attachment directly | Code | Tidy text | The reading device |
| **3. Worth reading?** | Rules first, then a small model | Read it, or skip it | The reading device |
| **4. What could it change?** | A small model | Which tables to look for: events, to-dos, facts about an entity, an app's tables | The reading device |
| **5. Pull out what it says,** each with the words it came from | A model | Values, each with a quote | The reading device |
| **6. Fit it to this household:** which Eli, is this party already on the calendar, what date is "next Saturday" | A model for who and what, code for dates | Proposed changes | The reading device |
| **7. Save** through the core | Code | A log entry and its changes | Shared |

Only step 7's result, and the `source` row from step 1, are sent to the other devices. The email, its text and
its quotes stay where they were read.

What keeps this safe to run again and again:

- **A skipped email still has its `source` row,** so it can be read later if the rule for skipping changes.
- **Every value has a quote, and code checks the quote is really in the email.** A value with no quote is
  dropped.
- **Reading the same email twice changes nothing.** The rows keep the same ids: rows it makes get ids made from
  the message, so a second reading lands on the same rows. A better reading later is a new entry.
- **What each step produced is kept,** so the code steps can be run again without calling a model.
- **One reader for each mailbox.** If Jo's phone and a home server could both read her mail, only one is given
  the job.

## Things to read, for an app

A budget app wants bills found in mail: who it's from, how much, when it's due.

It doesn't need its own reader. Its description of `budget_bill` already says what a bill is: a payee, an
amount, a due date. That description is what the reader is asked to fill in. The result goes through the same
door, into the app's own table, as a suggestion.

So an app that brings typed tables gets reading for those tables without bringing a model.

## Checks for an extension

How will a second device learn about a record, correct it or undo it?
Which data can a shared screen read? What can an earlier reader keep
while it waits for an update? Exercise the [command boundary](ffi.md)
and [peer compatibility](compatibility.md) with fictional examples.
