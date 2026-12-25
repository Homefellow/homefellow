# What we're building

Homefellow is a free, local-first app for families. It brings calendars,
to-dos, shopping lists, chores and records about the home together.
Family members can make changes offline and use Ask to find answers
on their phones. The source code is open so people can adapt the app
and run their own services.

These pages describe the system as built and designed across the shared Rust core (`crates/`), the iOS/iPadOS app
(`apps/ios/`), the native macOS app (`apps/macos/`), the Android app (`apps/android/`), and the self-hostable services (`services/`).

The [browser preview](../apps/web/README.md) is a local development tool for exploring these flows
with invented records. It keeps the simulated household in one browser profile.

## Who it's for

A family with phones and nothing else to set up. Walkthroughs use the fictional Riveras. Tests and benchmarks also include other invented families.

| | |
|---|---|
| **Sam and Jo Rivera** | two parents, a phone each |
| **Eli** (8) and **Nora** (5) | their children |
| **Biscuit** | the family dog, groomed every eight weeks |
| **The Honda** | a 2019 CR-V |
| **Paws & Claws** | Biscuit's vet and groomer |

Sam and Jo can install the app, set up their home in a few minutes, and have every family phone and tablet show
the same thing — with no computer at home and no account with us.

## What Homefellow does today

1. **Set up & side-by-side joining.** Name the household, add the people, connect the calendars on the phone, and
   invite another phone by link or add a device side-by-side over iroh (`hfnear2:` QR code).
2. **The home.** Add and edit people, animals, vehicles, appliances, and providers, and record how they relate
   (Biscuit's vet is Paws & Claws), with guided questions that keep "unknown" distinct from "none".
3. **The calendar.** Everyone's calendars as one family view, by day, week, and month. Add events and tag who
   each event is for.
4. **To-dos and reminders.** A to-do with a date, with none, before an event, or repeating from the last time it
   was done ("take Biscuit to the groomer every eight weeks"). Done, skip, undo, and local notifications.
5. **Shared lists & kids' chores.** Groceries and custom shared lists (plus private lists hidden from shared
   screens), and a kids' chore chart with stars and rewards.
6. **Family Screen.** Turn an iPad or Android tablet into a shared kitchen display for Today, Week, Month, and optional Chores and
   Lists, with idle resting, night dimming, and a grown-up PIN.
7. **Ask.** A local assistant that looks things up and proposes changes across the home, calendar, to-dos/chores,
   shared lists, and address book. People can confirm, edit or undo changes on cards in the chat.
   Ask always needs approval for calendar events. Other eligible additions can be automatic.
   Ask uses a small on-device model (`llama.cpp`) or a model running on a computer at home.

**Sync.** Sam can add groceries offline. After the devices sync, Jo’s
phone and the kitchen tablet show the shared changes. The app seals
household content end to end before sending it through the mailbox.
[Background delivery](sync.md) depends on connectivity and the platform.

**Optional home hub.** A [home node](home-node.md) joins as a member device.
It can answer requests for a copy, make scheduled backups, serve Immich
photos, run Ask or host a mailbox.

## What comes next

These are ideas for future work. They have no promised release date.

| Later | Notes |
|---|---|
| To-dos that Homefellow works out itself | "A birthday party is on the calendar, so buy a gift." Needs no model. |
| Changing any event from Homefellow | Currently an event on a phone calendar is edited on a device that has that calendar. |
| Native Linux and Windows interfaces | Build desktop clients on the shared core. |
| Reading email | Extract household facts and events from a person's mail with explicit provenance. |
| Photos of documents | Extract appliance models, policies, and receipts locally. |
| Add-on apps: meals, budget | Built on the same declarative schema and change log. |
| Shared group chats | Household sync excludes Ask history. A [hub](home-node.md) can send earlier turns to its model. |

## What we're holding to

- **Phones are enough.** Nothing requires an always-on computer at home. A family that adds a home node later
  can use scheduled backups and a model on that device.
- **One app.** There is no separate "server version" or "kiosk product". A home node or Family Screen is one more
  copy of the household.
- **People stay in control.** People can enter and correct everyday records
  by hand, even without Ask. Make it
  clear what a suggestion would change, who can see it and how to correct
  a mistake. Ask requires review before adding a calendar event.
- **Reliable offline work.** A saved household change should survive a restart,
  reach the other devices after reconnecting and appear once after a retry.
- **Easy to use.** Someone shopping, carrying a child or using a screen
  reader should be able to find the next action and tell whether it worked.
- **Everything remembers where it came from.** Every value records who or what set it, from the first day.
- **Household content stays sealed in transit.** The mailbox handles signed requests
  and delivery metadata. A home hub holds a copy as a member device. Optional
  integrations such as weather and model hosts have separate data paths.
- **A choice of services.** A household can run its own mailbox and pairing
  relay, use local Ask, and sync without background push.

## The pages

| | |
|---|---|
| [What a family does](flows.md) | Every flow step by step |
| [How the app looks and works](app.md) | Every screen, its look, Family Screen, motion, and voice |
| [What's stored](data-model.md) | The tables, with example rows |
| [The full schema](schema.md) | Every table and every column |
| [The exact formats](formats.md) | How values, ids, the clock, log entries, keys, and bundles are written |
| [How devices stay in step](sync.md) | Copies, the mailbox, undo, calendars, and who belongs |
| [How it's built](architecture.md) | The core, the apps, the services, and Ask |
| [What Homefellow works out](rules.md) | Current schedules and possible future suggestions |
| [Add-on apps, and things to read](extensions.md) | Built-in apps and ideas for future extensions |
| [Architecture Decision Records](adr/) | Key technical decisions and trade-offs |
| [Clients and tests](clients.md) | How the interfaces share records and handle interrupted work |
| [Family AI benchmark](benchmark.md) | How the example households exercise Ask |
