# Household schedules and proposed suggestions

This is a product design note. “Rule” below means a possible household
automation. For device compatibility, see [the versioned replay rules](compatibility.md#chore-earnings-and-device-rules).
For contributor instructions see [Working on Homefellow](../AGENTS.md).

A household can schedule a reminder after an event or repeat it from
the last completion. The [appliance planner](../crates/core/src/home/appliance.rs)
can suggest an initial schedule. [Birthdays](../crates/core/src/tests/birthdays.rs)
can appear each year. The app does not automatically infer a shopping
task from a party invitation.

The examples below explore how additional rules could work. Treat the
rule IDs, suggestions and future ranking policy as design examples.
The [schema](schema.md), [commands](ffi.md) and [flows](flows.md)
describe what clients can actually use.

## Design examples beyond current scheduling

Each of these is two separate things.

| Half | What it is | Where it lives |
|---|---|---|
| **The schedule** | "Replace the furnace filter, every 3 months, last done July 5" | An ordinary row in `todo`, with its `todo_done` rows |
| **The rule** | "A household with a furnace probably wants that to-do" | A short list that ships with the app |

The schedule is already in version 1: a family can add that to-do by hand. A rule only saves them the trouble,
by offering it.

So nothing new is needed to *hold* upkeep. What rules need is a way to *recognise* what the family has.

## Why things can't all be generic

A rule about furnace filters has to know which entity is a furnace. So animals, vehicles, appliances and
events each have a `kind`, picked from a list. A provider has `does`, and a person has `role`. The full lists are
in [The full schema](schema.md). A few of their words, and the rules they unlock:

| Table | Words such as | Example rule it unlocks |
|---|---|---|
| `appliance` (its `kind`) | furnace, air conditioner, water heater | Replace the filter |
| `animal` (its `kind`) | dog, cat | Grooming, yearly vet visit |
| `vehicle` (its `kind`) | car, motorcycle | Registration, oil change |
| `provider` (its `does`) | vet, groomer, dentist | Six-monthly dental check-up |
| `event` (its `kind`) | birthday party, appointment | Buy a gift |

- **`kind` is what a rule recognises.** It must come from a list. So must `uses.for`, which takes the same words
  as a provider's `does`: that's how a rule finds "a dog with a groomer".
- **A rule can also use a kind's typed details.** The filter rule reads the furnace's filter size, so the to-do
  can say "Buy a 16x25x1 filter". Those are listed in [The full schema](schema.md).
- **"Other" always works.** A family with a pizza oven adds it as "other" and adds its to-dos by hand. They lose
  the suggestions and nothing else.
- **Events get a kind too.** Picked by hand at first. Later a model can set it when it reads an invitation.

## Example rules

A rule says three things: what it applies to, what it offers, and its usual timing.

| Rule | Applies to | Offers | Usual timing |
|---|---|---|---|
| `appliance.filter` | an appliance of kind furnace | Replace the furnace filter | every 3 months, from when it was last done |
| `animal.grooming` | a dog with a groomer | The grooming, and booking it | every 8 weeks, with booking due 2 weeks before |
| `animal.checkup` | an animal with a vet | Yearly check-up | every 12 months |
| `vehicle.registration` | a vehicle with a registration date | Renew the registration | due that date, shown 30 days before |
| `person.birthday` | a child with a birthday | Plan the birthday | 3 weeks before |
| `person.birthday_event` | a person with a birthday | A yearly event on the calendar | every year, on the day |
| `party.gift` | a birthday party that isn't ours | Buy a gift | 2 days before |
| `party.reply` | an invitation with a reply-by date | Reply | due that date. Needs a reply-by date, which is still to settle. |

- **The list is ours, and short.** Ten or fifteen to begin with, written by hand.
- **Rules are code with no model.** They run on the phone, instantly.
- **A rule writes only what a person has agreed to:** a tap on Yes, or a standing "Always". Until then it works
  out what to offer at the moment the screen is shown, and saves nothing.
- **With "Always", the device that sees the trigger adds the to-do,** as an entry whose actor is the rule. The
  to-do's id is made from the rule and what it's about, so if two devices both add it, there's one row.
- **Birthdays are an existing example.** A person's birthday makes a yearly event:
  Eli's birthday on May 9.
- **An add-on app can bring its own rules,** in the same shape.

## What a rule produces

When the family taps Yes, an ordinary to-do, marked with the rule that offered it.

**`todo`**

| id | title | timing | shows before | status | made by |
|---|---|---|---|---|---|
| 35 | Replace the furnace filter | every 3 months | 1 week | open | appliance.filter |
| 36 | Take Biscuit to the groomer | every 8 weeks | 1 week | open | animal.grooming |
| 37 | Buy a gift | 2 days before event 23 | | open | party.gift |

**`todo_done`**

| todo | on | by | skipped |
|---|---|---|---|
| 35 | July 5 | Sam | no |

"Last changed on July 5" is a `todo_done` row. The next one is due three months after the latest of those.

**The to-do's id comes from the rule and what it's about** (the filter rule and this furnace). So if Sam and Jo
both tap Yes on their own phones, they make the same row, and it appears once.

## Offered, not imposed

A rule that fills Today with things nobody asked for is worse than no rule. So a rule offers.

1. Sam adds the furnace.
2. The furnace's page shows: "Most people replace the filter every 3 months. Keep track of it?"
3. Sam taps **Yes**, and is asked one thing: when it was last changed. "July 5", or "Not sure".
4. The to-do exists from then on.

For a party: the event shows "Bringing a gift?" Sam taps **Yes**, or **Always**, or **No**.

## Making it theirs

Three levels, from the narrowest.

| The family says | What changes | Where it's kept |
|---|---|---|
| "Every 6 weeks, not 8" | That one to-do's `repeats every` | The to-do's own row |
| "Never for this car" | The rule stops offering for the Honda | `way` |
| "We always bring a gift" | The rule stops asking. When a party appears, the device that sees it adds the gift to-do. | `way` |

**`way`** (how this family does things)

| rule | about | answer |
|---|---|---|
| party.gift | | always |
| vehicle.registration | 7 (the Honda) | never |

A rule writes a to-do once and doesn't write it again, so it never puts back a value the family changed. If Sam
changes grooming to six weeks, it stays six weeks.

Later, a value typed by hand will outrank one a model read, through each entry's `rank`. In version 1 every
entry has the same rank, and the latest change to a line wins.

## When things change

| What happens | What the rule does |
|---|---|
| The party moves to Sunday | The gift to-do is timed from the event, so it moves by itself |
| The party is cancelled | The gift to-do stops showing, because its event is cancelled |
| The Sienna is sold | Its to-dos stop showing, because what they're about is gone. The history stays. |
| A task arrives from another phone after its subject was deleted | Confirmed deletion hides the subject from the task. The task leaves Today and reminders if all its subjects are gone or deleted. Undo restores the link. A subject still arriving does not count as deleted. |
| The registration date is corrected | The rule offers to move the to-do to the new date |
| The filter is marked done | The next one is due 3 months later |

## Growing the lists

Kinds and rules are both lists, and both grow without touching what's stored.

- **A kind is stored as a word.** Adding "water softener" changes no existing row.
- **A phone that hasn't updated** shows a kind it doesn't know as "other" and keeps the real word.
- **Something already filed as "other"** isn't moved by itself. When "pizza oven" becomes a kind, Homefellow can
  ask once: "Is the Ooni a pizza oven?"
- **Kinds are added, never renamed or removed.** Old rows and old rules still use the old word.
- **A kind is added only when a rule or a screen uses it.** Otherwise the lists grow into something nobody can
  hold in their head.

A new *type* is a bigger step than a new kind. "Water softener" is a kind of appliance. "Subscription" would be a
type, with its own table, its own columns and its own list of kinds (streaming, software, membership). That's
supported the same way an add-on app's table is, and it's a design decision each time.

## Where the timings come from

- **To begin with:** our own list of sensible defaults.
- **Later:** Homefellow looks up the family's actual furnace, finds its manual says every two months, and offers
  to change it, with the page it read as the source.

## Open design questions

Before a party can prompt a useful suggestion, the family would need
a way to say whether they’re attending, who’s hosting and when a reply
is due. Sam might want the reminder without accepting the invitation.
The distinction matters when changing or undoing a suggestion.
