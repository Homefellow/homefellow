# How the app looks and works

This guide describes today's screens and the design choices behind them.
The examples follow iPhone. [Larger windows](#on-a-large-screen) and
[native controls](adr/005-native-first-chrome.md) adapt to each platform.
When a different interaction works better, check it with the people, devices
and access needs it affects. Keep the [household behavior](flows.md) and
[stored data](data-model.md) in mind.

For hands-on design review, the [browser preview](../apps/web/README.md) offers phone, tablet,
desktop and shared layouts with a fictional household or a fresh setup. Its [coverage record](../apps/web/COVERAGE.md)
lists the interactions checked against these screens and the differences from the release apps.
From Welcome, **Explore the Riveras** introduces Sam, Jo, Eli, Nora and Biscuit in five
illustrated pages. The last page suggests moving the museum trip to see its linked lunch
reminder move. **Skip intro** opens the same demo. Starting a household and resuming
a saved one bypass the slideshow.
The links to Ask (`?scene=ask` or `?scene=tryAsk`) and Photos
(`?scene=photos`) open the same Rivera household as **Explore the Riveras**.
They skip the introduction and select the requested screen. Changes, chat
history and device settings stay in this browser. The first visit starts
in the week of Eli’s museum trip. Sam’s suggested questions play saved
oi-kit runs against the current records. If the trip or lunch reminder
changes, Ask can offer the lake packing list instead.
A separate **Draft** button can fill the composer with a question about
the previous page. Submitting a draft, typed question or follow-up opens
model setup when needed.
First-time visitors confirm the download before it starts.
On phones, the conversation shows
each completed lookup as it happens. Tap **Sources** to open the records
Ask consulted. On larger screens, the record cards appear above the answer.
Approval and Undo stay beside the proposed change.
For a live question, the browser offers setup in chat. On iPhones and iPads
it recommends Compact. A previous Standard download stays available under
**Ask uses**. If the browser restores an interrupted tab, Ask can suggest a
lower-memory retry. The visitor chooses whether to ask again.
A dot on the personal Ask tab marks work in progress and unread replies. Tapping a
returned calendar, home, to-do or list card opens the relevant household view.
The preview’s text size control applies to personal phone and tablet layouts. At enlarged sizes,
Today uses a scrolling column, and Lists, Address book and Photos show one page at a time.
The largest size shows family portraits in two columns on Home. On a phone with very
little height above the keyboard, form sheets put the save action beside Cancel.
In Customize Today, drag a card handle on a phone or tablet, tap for arrows or use
the keyboard. Home pages can fit a bundled sample inside the portrait circle.
`Use photo` returns to the editor. Saving sends the picture to the other simulated devices.
Each page has its own Ask draft. Remove the topic with × to ask about the whole home.
Closing the sheet returns to the page and leaves the previous Ask tab draft intact.
On Mac, **Open in Ask** moves the conversation and its follow-up draft into Ask.
On a shared display, opening a day keeps the board underneath. The browser adds
date controls, linked tasks and an event inspector when there is room.
The shared Apps menu follows its button between the rail and the dock.
Resting from the clock, the photo card or Apps follows Kitchen's night hours.
The dark clock replaces pictures even if night starts while already resting.
The Today schedule labels the next appointment in the hour before it starts.
On Mac, an appointment in progress carries its own Now label. Tomorrow shows up
to four appointments, with a link to the whole day when there are more.
On phones, tablets and Family Screen, each occupied day shows an all-day event
and only its start day shows a timed event. Mac uses its Calendar day index.
On personal phones and tablets, Today, Home and All to-dos each keep a separate household
search. The tablet puts search in the toolbar. On a wide tablet All to-dos opens its first
task in an inspector. Selecting a different result replaces the inspector contents.
The browser edits a repeating event from its first occurrence in household time.
After a time zone change, renaming the event preserves the original times. Moving
the series sets the new times in the household’s current zone.
In the browser, birthdays and partial dates use menus. In the full vehicle editor, Make
and Model accept catalog choices or typed names. Changing the make clears the old
model and year in the draft. A vehicle’s registration month sets
its linked renewal through the same rule as on a phone. The browser previews reminders
in Settings. Hold a reminder to act on the task. It does not schedule system alerts.

## Contents

- [What it's for](#what-its-for) · [The places](#the-places) · [The look](#the-look) · [On a large screen](#on-a-large-screen) · [Motion](#motion)
- [The screens, in the order a family meets them](#the-screens-in-the-order-a-family-meets-them)
  - Setup & joining: [1. Before there's a household](#1-before-theres-a-household), [2. Meet the family](#2-meet-the-family), [3. Pets and cars](#3-pets-and-cars), [4. Your calendars](#4-your-calendars), [5. Invitations](#5-invitations), [6. The recovery code](#6-the-recovery-code), [7. Joining from an invite](#7-joining-from-an-invite)
  - Daily use: [8. Today](#8-today), [9. A day](#9-a-day), [10. An event](#10-an-event), [11. Adding an event](#11-adding-an-event), [12. To-dos](#12-to-dos), [13. Reminders](#13-reminders)
  - Home & Ask: [14. Home](#14-home), [15. A page](#15-a-page), [16. Adding to the home](#16-adding-to-the-home), [17. Who looks after what](#17-who-looks-after-what), [18. Home's questions](#18-homes-questions), [19. Ask](#19-ask)
  - Settings, Family Screen & extras: [20. Settings](#20-settings), [21. When something isn't ordinary](#21-when-something-isnt-ordinary), [22. The family screen](#22-the-family-screen), [23. Lists](#23-lists), [24. Chores](#24-chores), [25. Address book](#25-address-book), [26. Photos](#26-photos), [27. Share handoff](#27-share-handoff)
- [The words](#the-words) · [Interaction design review](#interaction-design-review) · [Shared design assets (`assets/`)](#shared-design-assets-assets) · [Android](#android) · [Not designed yet](#not-designed-yet)

## What it's for

Homefellow is where a family sees what matters today and this week: the family's calendars as one week, the
to-dos that need someone, and the people, pets, cars and companies of their home. Sam opens it in the morning and
sees Tuesday: the dentist at nine for Eli, Biscuit's grooming to book, soccer at five. It should leave him feeling
that the family has the week in hand. Let people skip optional questions
and get back to their day.

The first thing the family sees is the day. Each person has their own colour on the schedule.
Home puts the household’s portraits first. The painting appears during setup and on a resting Family Screen.

## The places

Personal devices currently show five places in a consistent order. Turning household apps on or off
changes the contents of Apps. Settings opens from the household’s picture on a phone.

| Place | Symbol | What opens |
|---|---|---|
| **Today** | `sun.max` | The weekday and date, family filters and the cards chosen on this device |
| **Planner** | `calendar` | The calendar and access to to-dos |
| **Ask** | Homefellow crane | The last chat, or the household’s faces, question field and suggestions |
| **Household** | `house` | The household’s name and portraits, saved items by area and a personal Later list |
| **Apps** | `square.grid.2x2` | A searchable library of the household apps available to this person on this device |

- **Settings** opens from the household's picture, a round painting of the lit house (`faces/thing-01.jpg`), at
  the right of the toolbar on Today and Household. On a phone it opens as a sheet; on a large screen it is never a
  sheet ([On a large screen](#on-a-large-screen)).
- **Add** is a `+` in the current page's toolbar. On Today it offers a new event, a new to-do and,
  when available, **Add to Home**. Planner offers events and to-dos. On Household it opens the chooser
  for adding someone or something.
- **How things open** on a phone (from medium width up, things open in columns, popovers and inspectors instead:
  [On a large screen](#on-a-large-screen)). A page about someone or something (Biscuit, the Honda, Paws & Claws) is pushed, with the
  back button and the edge swipe. The calendar lives in Planner. Household apps open in Apps.
  Events, to-dos, Add and Settings open in sheets that slide up and can be swiped down to close. Ask's
  chats (19): a drawer from the leading edge over the chat, never over the tab bar, since that's what people know
  from every AI chat app, and the tab bar there is the way out of Ask. Ask also opens from a page, as **Ask about
  Biscuit** (15): a sheet over the page, not the Ask tab, so closing it returns to the page and Back still works.
- **The tab bar** keeps its labels visible while a list scrolls. It has no badges. Every list has room
  at its foot to scroll clear of it. On a pushed page it gives way to the page's own glass bar (15), as Contacts'
  does, and comes back with Back. Tapping the tab you're on returns it to its start: the page that was pushed goes,
  and the list scrolls to its top. Tapping Ask again closes its drawer, lowers the keyboard and returns to
  the start of the chat. An Undo note leaves the tabs beneath it available.
  In an open list the folded **Ticked off** control stays available too.
- **A page already open isn't pushed again.** Biscuit's page opens the groomer's, whose Looks after opens
  Biscuit's: rather than a third page (and a fourth, and so on), opening a page that's already on the tab's stack
  goes back to it, as Back would. The same for a day, All to-dos and a page opened from Ask's chips or a note.
- **On a child's device** everything works as on a grown-up's, except that there is no Invite someone, no Remove
  on a phone, no Someone moving out and no recovery code, and it can't change the household's name, address, time zone,
  weather or first day of the week, or anyone's role or whether they live here. It can add to lists and tick them and tick its
  chores, but not set chores or rewards, take a star back, or make, rename or remove lists or their things. It
  can't add a to-do, a note or a detail from a page (a page has no + there). On
  Today, the child's Chores card shows their own chores, stars and goal. Each chore can be ticked there.

## The look

### Colour

Use the shared [design tokens](../assets/design/tokens.json). The iPhone follows the system appearance.

| Name | Light | Dark | Used for |
|---|---|---|---|
| Ink | `#14203A` | `#FFF6E5` (cream) | All text on the sheet, the selected segment, a ticked check |
| Ink 2 | `#5A6275` | cream at 68% | Second lines, dates, where something came from and custom text field prompts on iPhone and iPad |
| Ink 3 | `#8C92A1` | cream at 45% | Quiet symbols, Android placeholders and an Android sheet's drag handle |
| Hairline | ink at 13% | cream at 14% | Between rows, under a group's heading; one device pixel thick (Surfaces) |
| Sheet | `#FFFDF7` | `#14203A` | The surface everything is read on |
| Paper | `#F5F0E4` | `#10173A` | The ground under a grouped list |
| Row | `#FFFFFF` | `#1C2A4A` | A grouped list's rows, text fields |
| Sun | `#FFD766` | `#FFD766` | Accent for the main action and moments of feedback |
| Sun pale | `#FFF1C2` | `#3D3620` | A just-added flash, Homefellow's own events behind their title in a row (on the event's own sheet, the gold rule alone) |
| Gold | `#C99700` | `#E0B42A` | The rule beside Homefellow's own events |
| Capsule | `#9A6634` | `#C99A6A` | On an iPhone and an iPad, the tint of an inline capsule button (Connect, Invite, Show): the system's bordered button draws it as a quiet warm tan fill under ink words. The brown of the person colours; a Mac's and Android's capsules are an ink hairline instead (Surfaces) |
| Error | `#A8322A` | `#F08A80` | Words that say something failed, and the words of a button that removes something for good (Delete, Remove Jo's iPhone); nothing else |
| Night | `#1A2150` | `#1A2150` | The sky in setup and behind the paintings |
| Wash | the page's picture, blurred, at 58% | the same at 36% | Behind the top of a page (15): its own picture spread softly, fading into paper; for a letter, a drawn car or something at home's symbol, its pastel as a glow from the top left. It's an image, not a colour, so its colours are the picture's own |

**The sun means "Homefellow has it".** The current design uses this accent sparingly.

1. the one main button on a screen (on a large screen, in a window);
2. the ring of light when a face is chosen: a gold stroke under a sun glow;
3. the pale flash on something just added;
4. Homefellow's own events (ones kept in Homefellow only, and birthdays from people's pages): a pale ground behind
   the title in a row, the same size on every platform, and a gold rule when they're for no one. On the event's own
   sheet there's no pale box behind the title: the gold rule beside it says it's Homefellow's own. On a page (15) only
   a birthday has them; another event of Homefellow's own there has an ink 3 rule;
5. stars: a chore's, a child's count, a goal's track (24).

**Selection.** The current palette reserves sun for emphasis. A quiet wash
and ink text distinguish the selected row, place, tab or chip from the next
action. Each platform renders the wash differently.

| Platform | A chosen thing | Light | Dark |
|---|---|---|---|
| iPhone, iPad | ink on the hairline wash as it falls on the paper, one warm tint whether the row stands on the paper or a white card | `#D8D5CE` (ink at 13% over paper) | `#313652` (cream at 14% over paper) |
| Mac | in the sidebar and Settings' sidebar, the system's sidebar selection in the app's accent (night, slate in dark; grey when the sidebar isn't focused); for chosen content (a row on a board, a cell), an ink wash | the wash: ink at 9% | the wash: cream at 12% |
| Android | ink on a warm wash, for a chosen rail item, a tab's indicator, a list's or Settings' row, a chip | `#ECE4D2` | `#2A3A62` |

**Each person and animal has their own colour,** theirs everywhere: teal, violet, orange, blue, rose, brown, green,
plum, red or slate, a little lighter in dark mode. Until someone picks one, each gets the first nobody has, in the
order they were added. A 3 pt line beside an event shows the colours of the people it’s for.
A busy-only event can use the owner’s colour. Otherwise an imported event keeps its calendar’s colour
and Homefellow’s own events use gold. The dots in the week strip and Month use the same colours.
A person’s colour also appears in the ring around a child's face and the fill of their ticked chores.

| Colour | Light | Dark |
|---|---|---|
| Teal | `#23897D` | `#4FC0B2` |
| Violet | `#7E55CC` | `#A88BE6` |
| Orange | `#D96A28` | `#F09A5E` |
| Blue | `#2F6FD6` | `#6FA0F0` |
| Rose | `#C9446F` | `#E7799B` |
| Brown | `#9A6634` | `#C99A6A` |
| Green | `#3F8A3A` | `#79C273` |
| Plum | `#8E3B78` | `#C679B0` |
| Red | `#B8483B` | `#E58A7E` |
| Slate | `#5B6B82` | `#9AA8BC` |

**A calendar keeps its own colour,** the one Apple Calendar gives it, on the event's own sheet and as a dot beside a
calendar's name. A calendar's colour is never a background, and never marks a day.

**A person or animal without a picture** gets a letter on one of six pastel fills, chosen from their id so it
never changes when someone joins: peach `#F7D9BF`, sage `#D3E3C8`, sky `#CADCF0`, lilac `#DED6F0`, rose `#F2D3DA`,
sand `#EBDDC4`. The letter is ink in both modes. On a Mac, someone who has a colour of their own has their letter in
it instead (On a Mac), so a letter is never on one colour inside a ring of another.

### Type

Two typefaces, both in `assets/fonts`: **Gloock** for the one thing a screen is about, **Onest** for
everything read. The system's controls keep their own shape and behaviour and take the type where the platform
offers it through public settings: an inline navigation title is Onest SemiBold and a large one Gloock, a button's
words and a segmented control's are Onest Medium, and Material's type roles are the table's styles. The tab bar, menus,
pickers, switches, alerts and keyboards keep the system font.

| Style | Font | Size and line | Follows (Dynamic Type) | Used for |
|---|---|---|---|---|
| Display | Gloock | 34/38 | Large Title | The day's name on Today, the household's name on Home, a page's name, a setup question on the sky |
| Title | Gloock | 28/32 | Title 1 | An event's or a to-do's title on its sheet |
| Lead | Onest SemiBold | 20/26 | Title 3 | Home's question, the empty line of a day |
| Heading | Onest SemiBold | 15/20 | Subheadline | A group's heading ("What needs you", "Getting around") |
| Item | Onest Medium | 17/22 | Body | A row's title |
| Body | Onest Regular | 15/22 | Subheadline | A row's second line, a sentence |
| Small | Onest Medium | 13/18 | Footnote | Names under portraits, times in the week strip |

- **One Gloock per screen,** and on a large screen one per window, on what the window is about: a list column has
  the system's title, and an inspector or a popover has Onest Lead. If a screen seems to need two, one of them is
  Onest.
- **Every style scales with Dynamic Type,** up to the largest accessibility sizes. At those sizes rows stack (the
  time above the title, not beside it), portrait rows wrap to two across, and nothing is cut off.
- Prefer sentence case for labels and respect the spelling of names.
- **Numbers in times and dates** use Onest's tabular figures where they stand in a column (the agenda's times, a
  grid's day numbers, a day's hours, the recovery words' numbers), so "9:00" and "11:00" line up; in running text
  (a row's second line, a sheet's sentence, a fact) they're proportional, so "11:00" never reads as "1 1:00".
- **A time in a column keeps its size.** One too long for its column ("4:30 to 5:15 pm") breaks after its "to",
  never inside a time and never shrunk; a Mac's column beside the month grows to hold it instead (On a Mac).
- Prefer breaks between phrases. In a narrow row, put independent facts
  on separate lines. Let long names and larger text wrap so people can
  still read the whole entry.

### The paintings

Six paintings of the same house, in `assets/paintings`. Each is wide; the phone shows the part with the
house, placed about 62% across.

| Painting | When it shows |
|---|---|
| `hero-plate.jpg` | Morning, from 5 am |
| `plate-day.jpg` | Late morning, from 10 am |
| `plate-midday.jpg` | Afternoon, from 1 pm |
| `golden-plate.jpg` | Evening, from 5 pm |
| `plate-night.jpg` | Night, from 9 pm; also setup's sky |
| `ending-night.jpg` | Night, when nothing needs you: the stack of the day's things set down by the porch, the dog asleep |

The painting follows the household's time zone. It appears in setup, on the removed-device
screen and on Family Screen, including while resting. The Photos card on Today can show the house
when there is no suitable picture. The forecast uses a daytime or night
painting behind the current conditions.

**Setup has no drawn pictures of its own.** Beside the painting, a setup page is made of the family's own faces,
in their rings and colours: who lives here, their week, and who is still to come in.
Each says nothing its page doesn't, so VoiceOver passes over it.

Under a toolbar the painting is as wide as the screen (on a large screen, as the content, beside the sidebar) and sits low enough that the house's roof starts below the
toolbar's row, so the toolbar's buttons are always on sky. Words on the painting wrap before the house.

### Faces

88 painted faces, in `assets/faces`: 56 people (grown-ups, teenagers, children, babies, older people, with
six skin tones, glasses and without), 16 animals, 8 vehicles, and 8 things (the lit house, the moon, a lantern, a
teapot and others). `avatars.json` gives each one's file, kind, group and a description for VoiceOver ("Long red
hair, freckles and a navy jumper").

A person's or animal's picture is one of three, and a photo always comes first:

1. **a photo**, from the library or the camera, fitted into the circle with one drag and pinch;
2. **a painted face**;
3. **their letter**, which is what everyone starts with and is a finished choice.

On a personal Household page, **Use photo** returns to the picture tray.
**Save** applies the reviewed choice and offers **Undo**. Cancel leaves
the picture alone. If the page changed while the tray was open, reopen it
to review the new picture. **Automatic** lets the household assign
the colour. Picking the same swatch explicitly keeps that colour even
when the automatic assignment changes.

Pictures are always round. Sizes: 96 pt on a page, 84 pt on setup's page (64 pt from five members on), 64 pt in
Home's portrait row, 56 pt in the face tray, 44 pt in a picker, 28 pt in a row, 20 pt beside an event.

### Surfaces

- **The sheet** is the background for reading. Home and Today group related information in cards.
- **Groups** are a heading over a hairline with rows beneath, separated by space and hairlines. Where rows are
  links to pages (Home's lists, Settings), they're the iPhone's own inset grouped `List` on the paper, rounded groups
  on the 20 pt margin.
- **A hairline** is one device pixel thick, whatever the screen: a third of a point on a 3x iPhone, half a point on
  a 2x iPad or Mac, one pixel on Android. Never a fixed fraction of a point, which falls between pixels and draws
  some rules and loses others.
- **Where what scrolls meets a bar,** each platform does it its own way, and the last row always scrolls clear. On
  iOS 26 the floating tab bar uses the system's automatic scroll edge. Cards soften under the glass without a
  full-width cutoff. A form's main button and a page's glass bar (15) use a hard edge to keep their words legible.
  Below iOS 26, what scrolls fades into the screen's ground (wholly the ground from 8 pt above the
  bar, fading over the 32 pt above that, with 48 pt of room at the foot). On Android the app runs edge to edge:
  content goes to the window's edges under the transparent status and gesture bars and ends at bars, the foot
  keeping room for the gesture bar and 24 dp more; nothing fades, under the status bar or above the gesture handle. A
  Mac window's foot is the window's edge; on macOS 26 the system softens what runs under its bars.
- **Today** uses rounded cards on warm paper. On a phone the cards share one vertical scroll.
  Home on a large screen uses panels on the sheet. Ordinary lists use rows.
- **Space** comes from one scale: 4, 8, 12, 16, 24, 32, 48, 64 pt, nothing between. Side margins on a phone are
  20 pt; a large screen's are in its table (Widths).
- **The main button** is a flat sun capsule with ink words, no glass and no shadow, the same in both looks, at
  least 54 pt tall, on a phone the full width of the margins; on a large screen it is the size of its words (Where
  actions live). A to-do's **Done** is the one exception on a phone: a split button the size of its words, 48 pt
  tall (48 dp on Android), under the title as on a large screen (12). One per screen, and one per window. It is the
  one button drawn by hand, and always as a style on the platform's own button (a `ButtonStyle` on `Button`, a
  Material `Button` in sun), so it keeps the system's press, focus, keyboard and VoiceOver. Every other button is the
  platform's own, plain or bordered, tinted ink (Where actions live).
- **The waiting sun.** While the main button waits for something (an Add with no title yet), it is the same sun at
  40% with its words at 70%, in both looks and on every platform (never an outline, never grey), so it still reads
  as the button it will become. It is solid, never see-through: the sun mixed 40% into the ground it stands on, so
  nothing shows through it (on an iPhone and an iPad, docked at a form's foot, the rows scroll under it and stay
  hidden). It says what it still needs: on a phone in its own words ("Give it a title"), on a
  large screen in Small ink 2 under the form's first field, on the field's edge (an iPad's form sheet, a Mac's sheet
  and an Android dialog alike).
- **Inline secondary actions** (an offer's Connect, Invite or Show, a question's Add) are capsules in ink: on an
  iPhone and an iPad the system's bordered button as a capsule, tinted capsule (a quiet warm tan fill), its words ink
  in Onest Medium (error red for one that removes, the system's grey while it can't be used); on Android Material's `OutlinedButton` (Where actions live); on a Mac the app's ink hairline capsule, the
  one it shares with answers and chips. On a large screen only an offer's one button is a capsule; the rest are as in
  Where actions live. Glass is only for the system's bars, the note at the foot, and Ask's question box,
  drawn as the iPhone's own (Messages' is glass).
- **A sheet's heading** is Gloock Title wherever the sheet is opened from, setup included.
- **The toolbar over a painting** is three 44 pt discs with a night fill (night at 58% over a blur, never glass
  that takes the painting's colour), a cream hairline and cream glyphs: `+`, search, and the household's picture
  in a matching ring. They look the same at every hour. They are the brand drawn on the platform's own buttons (on
  Android Material's `FilledIconButton`, with its ripple, focus and hover). Once the painting has scrolled away they
  are the system's own. On a tablet, Add and Search stay on Home. Settings moves to the rail or dock.
- **The status bar** uses light ink over the launch screen and the night painting in setup. Over Home and Today’s
  paper the ink follows the device's appearance. The phone's root controller sets the status bar style.

### What stays the iPhone's own

The look lives in the content; the chrome and the controls are each platform's own, themed with Homefellow's colours
and type (`assets/design/tokens.json`). On the iPhone and the iPad these are the system's, used as they come, tinted
ink where they take a tint:

- the tab bar, navigation bars and toolbars (Liquid Glass), the back button and its swipe, a place's search in its
  toolbar;
- `List`, `Form`, sections, swipe actions, context menus, `Menu`. A row in a list or a form is the list's own row,
  with its pressed highlight, the iPad's pointer and keyboard focus: a row that pushes is a `NavigationLink` with the
  system's chevron, and a row that opens a sheet has no chevron;
- buttons: the system's `Button`, bordered or borderless, tinted ink (an inline capsule tinted capsule, Surfaces),
  its words in Onest, with the system's roles
  (a destructive one keeps its role for VoiceOver and its words in Homefellow's error red); plain words keep a 44 pt
  tap;
- sheets with their detents and drag indicator, the iPad's form sheet as it meets the keyboard, alerts and
  confirmation dialogs;
- a place with nothing in it: the system's `ContentUnavailableView`, with a symbol, its line in Onest Lead, and the
  one way to start;
- the date and time pickers, the segmented control, switches, steppers, `PhotosPicker`, `ShareLink`,
  `PasteButton`, the camera for scanning;
- SF Symbols for every symbol;
- Dynamic Type, Bold Text, Increase Contrast, VoiceOver, Reduce Motion, dark mode;
- haptics on supported phones and tablets. Choosing a face on Today gives selection feedback.
  Adding an event, a to-do or a grocery, checking off an item and earning a star give success
  feedback once the local save succeeds. Returning to a page stays quiet. A newly earned star
  lifts briefly alongside the updated count. Reduce Motion keeps the star still.

A Mac's own controls are in On a Mac, and Android's Material components in Android.

The iPhone tab bar uses the system colours for unselected symbols and the Liquid Glass rim. The Mac
keeps the system's grouped form fill in Settings and the way controls dim in a background window.

**Drawn by hand, because it is the brand:** the sun main button (a style on the platform's button), the paintings
with the night discs and the veil over them, the to-do check (a style on a `Toggle`, which VoiceOver reads as a
toggle with the to-do's title), faces and the face row, the person and calendar rules, stars and goal tracks, the
boards' panels and groups, the motion moments, and the note at the foot with **Undo** on the iPhone and the iPad
(iOS has no snackbar). Anything else starts from the platform's own control and a style; one drawn by hand needs a
reason.

### Checking a screen

Try the task with large text, dark mode and a screen reader. Check the
accessibility audit on Apple platforms. Keep targets at least 44 by 44 pt
on Apple and 48 dp on Android. Make sure a person can find the next action
and distinguish it from a selection or a destructive action.

Start with public platform controls for navigation, text entry, choices
and alerts. [ADR 005](adr/005-native-first-chrome.md) explains the focus
and scaling problems that motivated this choice. The [shared design assets](#shared-design-assets-assets)
define the current palette, type, hairlines and button states. A single
prominent action usually helps people decide where to start.

## On a large screen

An iPad, a Mac and an Android tablet show the same household, the same screens and the same words as the phone,
laid out by the window's width, never by the device or which way it's turned. Width becomes columns, panes and
panels, never margins round a phone column; only running text and forms inside a pane stop at a reading width.
Resizing keeps what's chosen, where it's scrolled to and what's open. The colours, the two typefaces, the
paintings, the faces and the motion are the phone's. The chrome is the system's; the warmth is in the content.

### Widths

| Platform | Tier | Window width | Shape |
|---|---|---|---|
| Phone, iPad Slide Over or a narrow split | **Compact** | iOS compact, under 600 dp | The phone, as the rest of this guide describes it |
| iPad | **Medium** | 600 to 1099 pt at regular width | Rail or dock, list and item, a 340 pt inspector for an event or to-do |
| iPad | **Wide** | 1100 pt and over | Rail or dock, optional landscape sidebar, list and item, inspector |
| Android | **Medium** | 600 to 839 dp | Rail or dock, one pane. Settings and Lists split the space in half |
| Android | **Expanded** | 840 to 1199 dp | Rail or dock, list (360) and item, supporting pane (360) |
| Android | **Large** | 1200 dp and over | Rail or dock, list (412) and item, supporting pane |
| Mac | **Medium** | 900 to 1199 pt (the window's least is 900 by 640: there is no narrower shape) | Sidebar or rail and content; items in popovers |
| Mac | **Large** | 1200 pt and over (a new window is 1240 by 800) | The inspector opens on selection in Today, Home and individual pages |

Moving between tiers changes the number of columns, the navigation (bar or sidebar, bar or rail) and how an item
opens (popover, inspector or pushed). Margins and type stay as they are.

| | iPad | Android | Mac |
|---|---|---|---|
| Margin | 20 in a pane under 500 wide, 24 wider, 32 at a dashboard's edges | 24 | 20 |
| Gutter between columns and panels | 24 | 24 | 20 |
| Sidebar or rail | 84 to 112, expanded 220 | 84 to 112, expanded 220 | sidebar 220, rail 84 |
| List column | up to 320 for Lists | 360, or 412 at large | 260 (240 to 320) |
| Inspector or supporting pane | 340 | 360 | the system's inspector, 320, fixed (it can't be dragged wider or narrower), 360 for Ask about, so its question box, questions and download each keep one line; its buttons sit in the inspector's part of the window's toolbar, and beside it at large the toolbar's search folds to its magnifier (⌘F) |
| A row, one line or two | 44 / 60 | 48 / 64 | 28 / 44 |
| A panel's corners | 20 | 16 | 12 |
| Longest line of text or form | 640 | 600 | 560 |
| Display / Title (Gloock) | 34 / 28 | 36 / 28 | 26 / 22 |
| Lead / Heading (Onest SemiBold) | 20 / 15 | 20 / 14 | 15 / 13 |
| Item / Body / Small | 17 / 15 / 13 | 16 / 14 / 12 | 13 / 13 / 11 |

Touch targets are at least 44 pt on iPad and 48 dp on Android.

### The shell

On iPhone and Android the bottom bar shows **Today**, **Planner**, **Ask**, **Household** and
**Apps**. Ask is a regular destination with the crane in the center. Asking about a particular person
or thing still opens a sheet over that page. The Calendar link on Today selects Planner.

**Apps** shows Lists, Chores, Address book and Photos when enabled and permitted. Search matches
app names, descriptions and individual list names. A shortcut from Today or Household opens the same app as its
tile in the library. Open Groceries, switch to Household and come back to Apps to resume Groceries.
Select Apps again to go straight to the library. Back from a list goes to the Lists index first.
An empty library keeps its place in the bar. Android windows under 480 dp high keep the phone bar.

On personal devices each tile describes what the app does. Searching for “contacts” or “holiday
cards” finds **Address book**. Up to three active lists show their remaining counts and open
directly. Search includes lists with nothing left to get. On a grown-up's personal device, **Add to
your household** shows the apps that are off. Enabling one asks for confirmation before it
changes the household. Turning it off in settings preserves its data for the next time it is
enabled. Shared devices and children's devices only show apps already available to them.

Tablets put a labelled icon rail on the left when the window is wider than it is tall. A square or taller
window puts the same places in a dock below the content. This follows the available window, including
split view. In landscape from 1100 pt or dp the sidebar button expands the rail to 220. The preference
stays on this device and returns when there is room again.

The tablet rail, dock and folded Mac rail keep the same five destinations. Apps is selected while
a household app is open. The expanded sidebar also shows each permitted app, with the favorites first,
and highlights the open app. Lists opens its index beside the selected list. A narrow split keeps that
list as a page. An open event moves with Planner when the tablet turns.

Use **Shortcuts** in Apps on iPad, **Edit shortcuts** in Apps on Android or the Mac sidebar’s
shortcut editor to change the first two apps on this device. Tap a numbered app to swap their order,
or choose another app and the shortcut to replace. The household’s access settings stay the same.

- **iPad** shows the household picture at the head of the rail and Settings at the foot, or Settings at
  the end of the dock. The dock and compact rail keep each label on one line at larger text sizes.
  Settings opens over the window. Today and Household keep their own search and add controls.
  Lists shows the total still to get. ⌘1 through ⌘5 select the five main places. ⌘6 through ⌘9 select
  Lists, Chores, Address book and Photos respectively when available.
  ⌘K opens Ask, ⌘, opens Settings, ⌘N starts an event and ⇧⌘N starts a to-do.
- **Android** keeps Add and Search in the page toolbar on phones and tablets. Today and Planner
  use an ink `+` beside the other controls. Household keeps its Add and search actions in its own toolbar.
  The gear at the end of the rail or dock opens Settings in the content pane. The household picture
  also opens Settings on a tall enough rail. Ctrl+1 through Ctrl+5 follow the five main places,
  Ctrl+, opens Settings and Ctrl+F opens search.
- **Mac:** one navigation column at the window's leading edge, on a ground a shade apart from the paper (the paper
  under a light wash of the ink) with one hairline between it and the place. It is the sidebar (220 pt: your face,
  the household's name and the status line at its head, then the places, each a row) or, folded, the icon rail
  (84 pt: your face, then each place as a tile with its name under its symbol). The place you're on is a small white
  card on the column's ground in both. The window's three buttons stand inside the column either way (in the rail,
  in its middle), and the button that folds and unfolds it is in the column too: at the trailing end of the sidebar's
  head, and at the rail's foot above Settings. View's **Hide Sidebar** and **Show Sidebar** (⌃⌘S) do the same. The
  choice is kept per Mac at every width the window goes: it never folds by itself. A place's header is in the place, not the
  window's toolbar: its name in Gloock with one line under it, and what it adds or switches at its trailing end
  (On a Mac). The menu bar holds every command; File has New event, New to-do, Add to home, Import CSV and Catch Up
  Now. Settings is the Mac's Settings window (⌘,), also opened from a **Settings** row (the gear and the word) at the
  sidebar's foot and the gear at the rail's; it is never marked chosen.

### How things open

Deeper is a column: choosing fills the next column, and the choice stays marked. Something is pushed only inside
a column, and only to what belongs to the chosen thing. A sheet is for a short task (making, a quick change, a
confirmation), never for reading or finding your way, never one sheet on another, never a hierarchy inside one.

| What | iPad medium | iPad wide | Android medium | Android expanded and large | Mac |
|---|---|---|---|---|---|
| An item of a list (a list, a household, a chat, a collection, a Settings page, a to-do in All to-dos) | the next column | the next column | pushed (Settings and Lists half and half) | the item pane | the next column |
| An event or a to-do from Today or Calendar | an inspector, 340 | an inspector, 340 | the whole pane, with a back arrow | the supporting pane, 360 | the inspector at large, a popover below; a double-click opens it in its own window |
| A page (Biscuit, the Honda, Paws & Claws) | pushed in the content | pushed, its facts in a side column | pushed | content and supporting pane | the content, its facts in a side column; **Open in New Window** |
| New to-do, new event | a form sheet, 540 | a form sheet, 540 | a dialog, up to 560 | a dialog | a sheet, 480; a new event also from a popover on double-clicking a day |
| Add to home | a form sheet with steps and Back | the same | a dialog with steps | the same | a sheet with steps |
| Changing a page | in place | in place | in place | in place | in place |
| Settings | the whole window, as at wide | over the whole window, a split view: its sections in a sidebar, and the page | half and half | sections 360 and the page | the Settings window |
| The recovery words, Invite | a form sheet | a form sheet | a dialog | a dialog | a sheet |
| Ask about Biscuit | a sheet | an inspector beside the page | the whole pane | the supporting pane | the inspector beside the page at large, a sheet below; leaving the page closes it |
| A short pick (Repeats, New events go to) | a menu | a menu | a menu from the field | a menu | a pop-up button |
| Something done that can be undone | a note with **Undo** | the same | Material's snackbar with **Undo** | the same | a note with **Undo**, and ⌘Z |
| Something that can't be undone | an action sheet from its button | the same | a dialog, two buttons | the same | an alert sheet |
| Setup, joining, coming back with the 24 words | the whole screen | the whole screen | the whole screen | the whole screen | the window itself, whole (1240 by 800 when new) |

- **A sheet** has Cancel at the leading edge and its sun verb at the trailing edge; Return does the verb and Escape
  cancels. On a Mac they stand together in the sheet's own foot under a hairline, Cancel then the sun at the
  trailing edge, with a round close at the sheet's top trailing corner (On a Mac); on Android, a sheet's bar is
  Material's `CenterAlignedTopAppBar` (Android).
- **A popover** saves as it closes. It hangs from the edge of the row it came from, at the click's height, on the
  side with room (from a row in the window's trailing half it opens toward the leading side), so the row stays in
  sight. **An inspector** stays open or shut as it was left; where something came from (an event's calendar line, a
  to-do's "Added by Jo, November 23") stands at the inspector's foot, under what scrolls, whatever its height.
- **A form sheet on an iPad** (New event, New to-do, Add to home) is the system's form sheet, and meets the keyboard
  the system's way, keeping the field being typed into and its verb in sight.
- **Upright on an Android tablet** (medium), an event or a to-do opens as a card on the paper, held to 560 and as
  tall as what it holds, never a pane-tall white field.
- **As a window narrows,** the iPad inspector gives way to the phone sheet at compact width. On Android the
  supporting pane becomes the whole pane and then a phone sheet. On Mac the inspector becomes a popover.
- **Undo, not "are you sure?".** Something that can be undone happens at once, with Undo: Not needed on a repeating
  to-do, a star taken back, a list deleted, a household removed. Only what nothing brings back asks first: making
  a new recovery code, removing a phone, someone moving out.

### Where actions live

At the top trailing edge, in the toolbar, never left at the foot of a big window; the one exception is a flow's
Continue. Each has a second way in: a shortcut, a right-click menu, drag and drop. Whatever is in a right-click menu
is also somewhere to be seen.

- **The sun:** one button in a window. In a sheet or dialog, the trailing button. On a page, a button under the
  title the size of its words (a to-do's **Done**, **Connect calendars**, **Send address check**). In a flow,
  Continue, 280 to 360 wide.
- **Everything else is ink:** toolbar symbols (Edit, Ask about…, Share), "+ Add …" rows at the foot of the group
  they add to, and the toolbar's More (`…`) menu.
- **Removing for good** is the last item in More after a divider, or a row alone in a group at the foot of a
  Settings page: a button with the destructive role, its words in error red (alerts and menus keep the system's
  red). Never the default, never beside the sun.
- When actions compete for space, try rows or move less common actions
  to a menu. Keep the selected item distinct from the main action.

| | iPad | Mac | Android |
|---|---|---|---|
| The sun | the prominent glass button tinted sun, ink words, a 50 pt capsule the size of its words (at least 200) | the prominent button tinted sun, ink words: large in a flow, regular in a sheet | Material's filled `Button` in sun, ink words, 48 dp; waiting, its disabled colours are the waiting sun's |
| Secondary | the system's bordered button as a capsule, tinted capsule (a warm tan fill), ink words in Onest Medium | the quiet capsule: the row's white with an ink edge at 20%, ink words in Onest Medium, the sun's height | Material's `OutlinedButton` as a capsule: an ink hairline at 35%, ink words (Onest Medium 15), 40 dp tall with its 48 dp touch target, wherever a secondary action stands |
| Plain | the system's borderless button, ink words | words or a link | a Text button |
| Toolbar | borderless SF Symbols, ink | borderless symbols, ink | icon buttons, at most one emphasised |

| A choice | iPad | Mac | Android |
|---|---|---|---|
| A view (Agenda, Week, Month) | the segmented control in the toolbar | the same | the Calendar's segmented track: one tan track, fully round, the chosen choice an ink pill in it, the others its quiet words |
| A day (Today, Tomorrow … Another day) | the segmented control; Another day shows a date row | a "Today ⌄" pop-up and a date picker | the same track, spanning the form's width (every one-of choice, the card year too) |
| A kind (Dog, Cat … Something else) | a menu row | a pop-up button | single-choice filter chips |
| A setting of five or fewer | a menu row | rows to choose from, the chosen one ticked, or a pop-up | Material's exposed dropdown: a read-only outlined field with its ⌄ |
| Who it's for, who's doing it | the face row | the face row | the face row |

**Forms.** On an iPad, the grouped `Form` in a 540 pt form sheet, or in place up to 600. On a Mac, making
something (a chore, a reward, an event, a to-do) is a columns form on the sheet's paper: ink 2 labels aligned right
on the left, the controls on the right, 16 pt between rows, its menus and day fields in the text field's own white
box. A long change in a sheet (a person's Edit, a household in the address book, a device) is a form of cards: each
group a heading over the row's white card, a label and its control to a row with a hairline between rows, a switch
the small navy one, a menu its words and chevrons with no bezel, and one quiet line under a card where it needs
saying. A sheet's cards, its name and its foot stand on one 24 pt edge. Settings' own pages are the system's grouped
form. On Android, Material's outlined fields up
to 560 dp, exposed dropdowns for picks, the confirming button trailing; a form whose body scrolls marks more below
with a hairline above its footer, as Material's dialogs do, not a fade.

### The layouts

**Today** uses the same cards on a tablet, Mac and Family Screen (8). In landscape a tall schedule
can sit beside two rows of cards. A wide schedule sits across the top. A portrait tablet puts the
schedule across the width and smaller cards in pairs. Card widths share the available space. A long
list scrolls inside its card. When more rows are needed, they scroll together. On iPad and Android tablets,
rows grow with the largest standard text sizes. A narrow window or large accessibility text can
switch the board to a single column.

Opening a detail narrows the available space and the board lays itself out again. Rotation, opening an
inspector and switching between rail and dock leave the device's saved card choices intact.

**Household** starts with the household name and family portraits, followed by the area browser (14).
Cards sit side by side when there’s room and stack for smaller widths and larger text. Selecting
a person or a thing opens their page.

**A panel** is paper on the cream sheet, with its tier's corners, no shadow, never one inside another; in dark on a
Mac it is the row's navy (`#1C2A4A`), so it stands apart from the sheet. Panels are for Home on a large
screen; everywhere else the groups are a heading over a hairline, as on the phone. A panel's row rules start at the
rows' words and end where its heading's rule ends, in both of a two-column panel's columns; in a white grouped card
(a page's groups, Settings) they run on to the card's trailing edge, as the system's grouped lists draw them.

**Lists, Address book and Photos** open an index and its selection together when there’s room for both.
The index folds away at narrow widths or large text sizes. On a phone the selected page opens with Back.
The address book includes each household’s card history. Photos groups collections, holiday cards and frames.
The list detail keeps the add field, suggestions, items to get and ticked items together. The open list and
the list index share one place in navigation.

**Chores** shows each child’s portrait, chores, stars and progress towards a reward. The cards wrap as the
available width changes. Grown-ups can manage chores and rewards. **Ask** puts chat history beside
the conversation on wide screens and behind a button on smaller ones.

**Calendar** opens from the schedule on a phone and from navigation on larger devices. The phone keeps
the selected day and its agenda within reach. Week and Month adapt from lists or compact grids to a time
grid and a selected-day column when width allows. A person’s colour comes first on an event. An imported
calendar with no person keeps its own colour. Events created in Homefellow without a person use gold.
See [On a Mac](#on-a-mac) for the desktop controls.

**The Address book** pairs an index with the selected household when space allows. The households column has "Address book" as its title and `+` in its
header, the search field (on an iPad, the toolbar's search for the place, "Search"), the filter chips (**Missing an address**, **On the list**, the tags) in one row that
scrolls sideways (never wrapping into ragged rows), fading at an edge only where more of it lies beyond that edge,
so chips that all fit show whole at full strength and a chip running past the edge plainly fades away, "Holiday cards" with
the year as a segmented control (2025, 2026, 2027), the year's line ("7 on the list · 1 missing an address · 4 sent
· 3 received"), then each household with where they are and the year's three ticks. The household fills the rest:
"The Miller Family" in Gloock, the address as it goes on the envelope with "Address checked March 3, 2026", **Send
address check** (sun), "About them" as label and value rows, and "This year's card, 2026" with its three switches.
The toolbar has Edit, Share and More. On a Mac the address and About them are a columns form with the labels on the
left, **Copy address check** (sun) and **Copy address** sit under the address, the year's card is three checkboxes,
and "Holiday cards" lists each year's.

**Settings** is in the style of the system's own settings. On an iPad, upright or sideways, it fills the window as
the system's split view, in place of the app's sidebar: Settings' sections in a sidebar that chooses with the
system's selection, the system's close button (**Back**) at its head, then the household's picture, "The Riveras"
and "Sam, on this iPad", then a row with a symbol for each page, in the groups of 20 (Household, Household apps, Weather; Calendars; Devices, Invite someone,
Someone moving out; Recovery code; Reminders, Ask uses, About). The chosen page fills the rest: its name in Gloock,
then grouped rows, two groups side by side where there's room. On a Mac it is the Settings window (it opens 900 pt
wide), on the system's split view as System Settings has it: a 230 pt sidebar with the system's search field at its top, the
household's picture and name, and the pages, chosen with the system's sidebar selection; the page's name in the
window's toolbar after the system's back and forward (the unified toolbar); the page is a grouped form. On Android
it is Material's list-detail scaffold, list and page from expanded (sections 360), half and half at medium, its rows
Material's `ListItem`. Every platform opens on the first page, **Household** (Name, Time zone, First day of the
week), whose Name field waits for a tap rather than raising the keyboard as the page opens; a device that can't
change the household opens on the first page it can. A page starts at the top, as the system's own settings do,
however short, and its first group has no heading that repeats the page's name ("About" under About).

**A page.** It opens in the content, beside the sidebar or rail, never over it. The wash, then a 96 pt portrait at
the leading edge with the name in Gloock. From 760 pt of content width it has two columns: the main one with the
next task, Coming up and Notes. The side column (320 on iPad, 300 on Mac) holds About
as label and value rows, one fact per row, and Who looks after. Narrower, one column up to 640, the facts two across. A Mac does the same in its content, as an
iPad does; on Android from expanded the side column is the supporting pane (360), the page's details pane. The
toolbar has Edit, Ask about Biscuit, `+` (a menu of the details: Birthday, Phone, Picture, Who looks after; on a Mac
also **Add to home…** ⌘N) and More, each a symbol; About ends with "+ Add a detail".

**A form.** An iPad form sheet has Cancel, the title in Gloock, and its sun verb, which waits for a title, with
what it still needs in Small ink 2 under the first field, as on a Mac and in an Android dialog. New event:
the title, **Day** as a segmented control, **Starts** and **Ends** on one row, **All day**, **Repeats** as a menu,
the face row, **Place**. New to-do: "When?" is one menu row, "No particular day ⌄", which shows its date when there
is one. Add to home is one sheet: its first step is the list of kinds, and its second has Back where Cancel was. A
Mac's is a columns-form sheet whose Cancel and sun verb stand in its foot, trailing. Android's
is a dialog.

**Setup and joining.** On an iPad, the night painting fills the screen and the words sit in a 480 pt column over its
leading third, clear of the house; **Start a household** is 360 wide, and **I have an invite**, **Use a recovery
code** and **Make this a family screen** are rows with a symbol, the sun's width and on its trailing edge. On a Mac,
the window itself: the painting in a column at the left, a third of the window (300 to 520 pt), and the steps in one
560 pt column in the middle of the page beside it (Setup on a Mac). On Android from
expanded, as on an iPad: the night painting fills the screen and the words and steps stand in one column over its
sky (up to 480), clear of the tree and the house, the sun and the rows sharing the iPad's 360; only a window too
narrow for that column beside the house splits, the painting taking 40% and the steps 60%. The 24 words are a grid
of fields that takes a paste, Tab moving to the next.

**The family screen** (22) is its own layout and has no tiers: four columns sideways, two by two upright, no
navigation, the only layout with bigger type and targets of 64 pt and more.

### On an iPad

A person's iPad runs the same app as their iPhone, turned any way, in a window of any size, laid out as above.

- **A device with its family screen on** shows the family screen (22), not the places: a shared iPad always (it has
  no way to turn it off; to use it as the full app, a grown-up makes it someone's), or someone's own iPad once the
  **Family screen** switch on its page in Settings, Devices, is on. On someone's own, **Back to the app** at the top
  right turns it off again. An iPhone is never a family screen, and has no switch.
- **Asking out loud** (Ask's mic, the family screen's **Say it**) needs iPadOS 26; on an older iPad there is no mic,
  never one that shows and then fails.
- **With a trackpad or mouse,** at medium and wide, rows, buttons and links are the system's and take its pointer
  effects as they come; what the app draws (capsules, faces, cards and photos) takes the system's highlight or lifts;
  touch alone shows none of it. The family screen takes none.
- **The tab bar upright and the sidebar when wide** are the system's, as it draws them (The shell).
- **The note at the foot** stands centred in the content column, beside the sidebar wherever the system has it.

### On a Mac

The Mac app is the same household in one window, with a sidebar where the iPhone has tabs, laid out as above.

- **The sidebar** shows Today, Planner, Ask, Household and Apps (⌘1 to ⌘5), followed by the enabled
  household apps Lists, Chores, Address book and Photos (⌘6 to ⌘9). Settings is the Mac's own Settings window (⌘,),
  also opened from the **Settings** row at the sidebar's foot.
- **The colours are the table's,** under the same names, light and dark, and each person's colour is the same as on
  their phone. The typefaces, paintings and faces are the same files. The system's own switches, ticked boxes,
  chosen radios, segments and sidebar selection take the app's accent colour (an `AccentColor`: night, `#1A2150`, in
  light and a lifted slate navy, `#7783B4`, in dark, light enough to carry their white knob and tick) and behave as
  the system draws them, greying in a window that isn't in front. Buttons and headings are in sentence case (the
  menu bar keeps the Mac's own title case).
- **Controls.** Every button that isn't the sun is the quiet capsule (Cancel, Back, Change picture): the row's
  white with an ink edge at 20%, ink words in Onest, the sun's height, so a foot's Cancel, a header's quiet capsule
  and a button in a form are one family and never the system's grey bezel. A destructive action set apart is
  borderless words in error red. The system's own stay where they are the Mac's way: `Toggle` checkboxes, Settings'
  radio group, the toolbar's search field, and the system's inspector. A text field is the app's own box, drawn as
  its surfaces are (below), and a menu or a day standing on the paper is in that same box. Space and Return press a
  focused button. Two recorded
  macOS 26 workarounds stay, and are re-tested on each macOS release: the toolbar's search is AppKit's own search
  field (the SwiftUI search item crashed the toolbar), and an event's or a to-do's popover is AppKit's own (SwiftUI's
  duplicated the toolbar's items).
- **A modal on a Mac** (every sheet, and a popover that asks) is drawn from one kit, so none is a screen's own
  copy. It stands on the paper, as a place does. **Its head** is its name in Gloock Title, one quiet line under it
  where there's something to say (when a device was last here, how many photos), and a round close (×, 28 pt, 14 pt
  from the top and the side) at its top trailing corner. **Its middle** is white on the paper: a text field, a
  menu and a day in the field's box, capsules and picture tiles in the row's white, and groups as the row's white
  cards (Forms). **Its foot** stands under a hairline: what's set apart at the leading edge (**Remove…** in error
  red, **Back**, **Change role**), then quiet words that go on another way (**Skip**, **Save now**), **Cancel** and the
  sun at the trailing edge. Escape cancels and Return does the verb. What went wrong is said in the foot, over its
  buttons, in error red after its mark. A sheet with something to choose and nothing to save (All faces, Time zone,
  Invite someone, Who looks after) has no foot: its close takes Escape. One whose changes are kept as they're made
  (a device's sheet, This Mac, How Ask works, More questions) has only **Done**, the sun, with Return. An event's
  and a to-do's own sheet has **Edit** and **More** as round buttons beside its close, as their popovers do. While a
  home is going across to a new device there's no close.
- **Choosing in a modal.** A face to choose (who a chore, an event or a to-do is for, who someone looks after) is
  ringed in their own colour once chosen, with a tick in an ink disc at its lower trailing side and their name in
  SemiBold; **Anyone** is ringed in ink. A picture to choose (a list's, a chore's, a reward's) is one 40 pt tile, the
  row's white with the field's edge, filled ink and lifted a little once chosen.
- **A sheet is as tall as what it holds:** a to-do's or an event's sheet fits its fields, up to 680 with its head
  and foot, with no band of empty ground above the foot; a person's Edit, a household's, a device's and the card
  kit's sheets too. A card of rows to choose from (Who looks after, Coming up, the collections to save to) is as
  tall as its rows, then scrolls inside itself. Once a sheet's middle has scrolled, its head draws a hairline under
  itself.
- **The window, from its least to a wide one.** A new window is 1240 by 800: the large tier, and whole on a
  13-inch MacBook's screen under its menu bar with the Dock showing. Its least is 900 by 640, the medium tier's own
  edge, so a family's home is never squeezed into a phone's column and every size above it is laid out on purpose.
  What a wider window gets is more beside what's there, never one thing stretched:
  - **A glance place's page** (Today, Planner, Household, Chores, Ask) fills the window up to 1560 pt of page, then
    stands in the window's middle. Every window a MacBook's own screen holds is narrower than that.
  - **Today** is its bento at every size: at the least, with the sidebar open, the schedule beside one column of
    cards that scrolls; with the rail, or from about 1100 pt, the whole grid. Only a place too small for two cards
    (under 620 pt wide or 340 high) stacks them.
  - **The Calendar's day** has a second card beside its hours once there's room for both (a place 896 pt wide: a
    new window): **Coming up**, the six days after that have something on, each under its own heading, as the
    month has the chosen day beside its grid. A click on a heading opens that day. With nothing on, "Nothing on in
    the six days after."
  - **A collection place's open pane** (a list, a household, a to-do) keeps what's read to a 680 pt measure in the
    pane's middle, its buttons at the measure's trailing end; the pane's white runs on to the window's edge on both
    sides. A list's rules run the measure's width. Photos' grid takes the pane's whole width instead, with more
    pictures across.
  - **A page in Home** is on a card no wider than its two columns (1064 pt), in the place's middle.
  - **Home's portraits** share the card's width, up to 176 pt each. **Chores' rewards** stand three across in a new
    window; where only two fit, a third runs the card's width under them rather than leaving a hole beside it.
- **The sidebar** is 220 pt wide and folds to an 84 pt icon rail (The shell); neither is dragged. The window has
  the system's compact toolbar, so its three buttons stand 12 pt inside the column's edge, and in the rail 12 pt
  clear of each side.
- **A place's page** starts 30 pt from the window's top with the sidebar and with the rail alike, so nothing moves
  when one becomes the other, and a header's controls stand clear of the window's toolbar band, which takes the
  clicks over it. An item's own page (Biscuit's) and the inspector keep their buttons in the window's toolbar.
- **Two kinds of place on a Mac.** A glance place (Today, Planner, Household, Chores, Ask) is cards on the warm paper
  under its own header. A collection place (Lists, Photos, Address book, All to-dos) is a split, edge to edge: beside
  the navigation column an index column on the paper, a hairline, and the open item on white to the window's top,
  trailing edge and foot, so three grounds step lighter from the leading edge to the trailing one and no paper shows
  round or under anything. The index's head has the place's name in Gloock 30 pt from the window's top (where every
  place's name stands), one line under it, and the place's one `+` on their centre line; nothing is offered twice.
  The row that's open is a small raised white card on the index's paper. The open pane's own head (a list's or a
  household's name) has its buttons at its trailing end. Every button at the top of either starts 41 pt down, under
  the toolbar's band. In a narrow window a collection place puts its header and a row of capsules over the open pane
  (Lists under 780 pt, Photos under 820), or the list alone (All to-dos under 760); the Address book keeps both
  columns, the index narrowing to 220 pt.
- **Lists on a Mac:** the index is 268 pt: "Lists", "2 lists · 3 to get", `+` (the sun, New list), then each list
  with its picture, how much is to get and the faces of who added it, and its ••• for a grown-up. The open list has
  its picture, name and "2 to get · 1 ticked off" with Share and •••; the "Add to Groceries" field with the mic;
  right under the field, **Add again** and the chips ("+ Bread"); then **To get** on a ruled sheet, each thing 42 pt
  with a faint warm rule under it, the rules running on under a short list to the pane's foot; and pinned at the
  foot, on a quieter ground, **Ticked off** with **Clear**, shown only once something is ticked off (a long one
  scrolls in its own few rows). One click on a ticked row puts it back. With nothing to get, the sheet says "All
  clear" beside a tick in the sun's wash (for a new list, "Nothing on this list yet" beside the list's own picture),
  with how to add under it.
- **Photos on a Mac:** the index is 284 pt: "Photos", "3 collections · 11 photos", a quiet white `+` (New collection:
  **Add photos** in the open collection is the place's sun), then the collections under **Holiday cards**,
  **Collections** and **Frames**, and the home library where there is one. The open collection has its name, •••
  and **Add photos**, the holiday card's strip, the order and what shows, and the grid.
- **The Address book on a Mac:** the index is 300 pt: "Address book", the year's cards in a line ("3 sent · 3
  received"), `+` (the sun, Add household), the filter field, the chips in a row that scrolls sideways (**On the
  list** and **Missing an address** each with how many, then the tags), and the households with their marks for the
  year. The open household has its name and place with the card year's pill ("2025 | 2026 | 2027") and ••• at its
  head's trailing end (under the name where the pane is narrow), then its groups at a reading width.
- **All to-dos on a Mac:** the index is 340 pt: "To-dos" with **Today** (⌘[) beside it, "4 open · 1 overdue", `+`
  (the sun, New to-do), then the open to-dos in their groups and **Done lately**. The open to-do is beside it, its
  name in Gloock with Edit and ••• at its head's trailing end.
- **Ask on a Mac, before anything is asked,** is a welcome on the paper, not a card: the household's faces, "Ask
  about the Riveras" in Gloock, "Your calendars, to-dos and the family's pages. Chats stay on this Mac.", then the
  question box as a card in the middle of the place with the mic and Send both in it (Send is the sun, and ink while
  **Download** is), the three starter questions as cards under it, and under them one line while the model isn't
  here ("A download, about 16.7 GB. Nothing you ask leaves it." with **A computer at home…** and **Download**). The
  column is 660 pt at most. With chats from before, they stay in their card beside it under the place's header, and
  the greeting is in Onest. The first question sent, the chat takes its card and the box goes to the card's foot.
- **Talking with Ask on a Mac.** In builds with local voice, the question box shows **Voice** beside the
  dictation mic. It appears in a small lit capsule. Before the voice pack is on this Mac a click says what Voice is and what it
  needs ("Ask listens and answers out loud, all on this Mac. It needs its voice pack first: a download of about 230
  MB, once.") with **Voice settings**.
  - **A spoken turn has the place to itself.** The Ask place gives way, in one short fade, to a stage beside the
    navigation column: the parchment with a morning's warmth in the light look, the house's night with a few faint
    stars in the dark one. In its middle is Ask's light, a small sun (the sun button's own yellow, cream at its
    heart, warm orange toward its edge; never a cold machine's glow), which shows what Ask is doing before the
    words do. **Listening,** rings of light leave it and fine arcs round it lengthen with the voice it hears.
    **Understanding,** it gathers inward inside a halo that turns, amber into indigo. **Thinking,** three beads of
    light go round it, each with its trail, passing behind it and in front. **Speaking,** it swells and settles in
    the rhythm of speech. One becomes the next over half a second. With Reduce Motion it is still and only
    brightens.
  - **Under it, the turn in words:** "Ask about the Riveras" in Gloock and "Listening…"; "Understanding…"; then
    the question as it was heard, in Gloock in its quotation marks, with **Looking** and the chat's own chips as
    Ask looks things up ("Thinking…" before the first); then the answer as it's spoken, in Onest 19 at a 560 pt
    measure (the end of a long one, so the newest words are always in sight), with "Speak anytime to interrupt".
    The words keep one room, so the light stands in one spot through a whole turn.
  - **At its foot,** while it listens: **Cancel** (⌘.) and **Send** (the sun; Return, with no need to wait for a
    pause). Otherwise the way back to the chat and **Stop** (⌘.). **Back to chat** is also a quiet pill at the
    stage's top trailing corner (Escape): the written chat is under the stage the whole time with everything in
    it, and shows again with the turn carrying on in a bar over the question box (what it's doing, **Back to
    voice**, and Send or Stop). When the turn ends the stage fades away onto the chat.
  - **"Hey Homefellow" being listened for never takes the place:** a small pill over the question box with a
    light that breathes, "Say “Hey Homefellow”" and "or click to talk", and its own × to stop listening for now.
  - **What went wrong** is a card over the question box, with what puts it right first: "Ask can't hear you yet"
    with **Open System Settings** (the microphone's switches) and **Try again**; "Voice needs its download first"
    with **Voice settings**; anything else, "Voice couldn't start" with **Voice settings** and **Try again**. Its ×
    puts it away.
  - In Ask about (a sheet, the inspector) the stage stands over the chat itself.
- **A text field on a Mac** is typed in Onest on the row's white in a box with continuous 10 pt corners and 12 pt
  of room at its sides (7 pt over and under body type, 9 pt round Lead: a sheet's title, a list's quick-add field,
  Home's question field), its placeholder ink 3. Its edge is ink at 20%, so the box shows on the paper, on a card's
  white, on a sheet's cream and on the sun's pale alike; while it is typed in the edge is ink at 50%, 1.5 pt. A click
  anywhere in the box starts typing.
- **A face on a Mac.** Someone with a colour of their own and no picture has their letter in that colour on a soft
  wash of it (18%, 28% in the dark look) with a quiet edge of it, so the letter, its ground and any ring round it are
  one colour. The letter or paw mixes in 30% black in light appearance and 38% white in dark
  appearance so small initials stay legible. An animal with a colour of its own and no picture
  has a paw there in place of its letter, in the face
  tray's first tile too ("A paw"). A ring round a photo or a painted face is set off the picture by a thin band of
  the card's white. What has no colour of its own (a car, something at home, someone who helps, a household in the
  address book) keeps its ink letter on one of the six pastels.
- **New list on a Mac** opens in a popover from the `+` that asked for it, 370 pt wide: **Name** over its field,
  **Picture** over the seven pictures (the chosen one filled ink), **Private**, then a modal's foot: **Cancel** and
  **Add list** (the sun). A click outside it, Escape or Cancel closes it. **Edit list** is a sheet of the same form.
- **The Calendar on a Mac** says what's in view under its title ("5 events · 2 to-dos", or "Nothing on the
  calendar"), so its title stands where every place's does. In Month each event is a small pill washed in its
  people's colour (or its calendar's own) with its rule on the leading edge and its title on one line, three to a
  day, then "2 more"; a cell too narrow for a title keeps its dots. Saturday and Sunday carry a faint wash of the ink
  down their columns in Week and Month, cooler than today's wash of the sun and never over it. In Week the day's
  to-dos are white pills with an edge beside the events' tinted ones.
- **A place with nothing in it yet** says so in one card of its own width in the middle of the place, never a
  window-wide white sheet: a symbol in a soft disc, a few plain words, one line on what belongs there by example,
  and what to do next as quiet capsules (the place's header keeps the sun). The address book: "No households yet",
  with **Add household** and **Import CSV…**. Photos: "No collections yet", with **Holiday cards** and **New
  collection**; a collection with no photos is a dashed place to drop them, "Drop photos here", with the three ways
  to bring them in. All to-dos: "All caught up", with **New to-do**. Today with every card off: "All cards are
  hidden.", with **Customize Today**. A card on Today's board with nothing in it says so in its middle with one
  thing to do ("A clear day ahead." with **New event**; "Nothing needs you right now." with **New to-do**). Home's
  groups each say what belongs in them over their add row until something does ("The furnace, the water heater, the
  smoke alarms, the fridge."). Chores with no children yet points to Home; with no rewards, Saving for says what
  stars add up to, with **New reward**. The Calendar's empty day keeps "Nothing on Thursday." in a small card over
  the hours, with **Add to Thursday** and, while the household has no calendars, **Connect calendars**.
- **Type** is the Mac's size: display 26 and title 22 in Gloock, lead 15 and heading 13 in Onest SemiBold, item and
  body 13 and small 11. A second line is ink 2 at the same size. The sidebar follows the system's icon size.
  macOS has no text size of its own for an app to follow; the system's zoom and the Accessibility settings still
  apply.
- **A wait** is said in ink 2 ("Catching up…"), never with a spinner; a download or a copy shows a thin track.
  Settings' rows are the row colour on paper.
- **A letter, stars and dates** are the iPhone's: an ink letter on the pastel fill their id chooses, sun stars and
  goal tracks with ink numbers, and dates picked from month, day and year menus (a birthday's year can be left out).
- **Setup** is four screens with one job each, the house painted beside them (Setup on a Mac, below). What it
  keeps is the iPhone's: the same household, people and animals, the same calendars and the same invite.
- **"Not connected" and "Catching up…"** sit at the head of the sidebar, under the household's name, so they
  can be seen from every place, with the same words and the same timing as on the iPhone.
- **An event or a to-do** opens in the inspector, or a popover in a window under 1200 pt; a
  double-click opens it in a window of its own, as does a page's **Open in New Window**.
- **Planner** (⌘2) shows the calendar beside Today, with the week and the month; its **New event** opens on the
  day the view is on (today in the week first shown, the same weekday of a week paged to, the 1st of a month). Its
  week is an hour grid with an "All day" strip across the top, which suits a wide window; its **Today** button (or
  **This week**, **This month**) is always there, and ⌘T goes back to now. A block too narrow for its time ("4:30 to
  5:15 pm") shows its title whole, wrapping, and leaves the time to its tooltip and its sheet; the day and the week
  open as a day does (9), on an hour that takes in whole any block that would otherwise peek in as a sliver at the
  top. The month's column beside the grid goes on through the rest of the chosen day's week (The layouts, Calendar),
  and its cells drop to dots below a word's width. An empty day's **Add to Thursday** is a bordered capsule, not the
  sun.
- **The agenda's time column** is 80 pt, so "10 to 11 am" fits in Onest 13. Beside the month it fits the column's
  longest time on one line (up to 112), and the month's day column grows by the same, so the titles keep their room.
- **With no calendars on this Mac,** the calendars' page and sheet say "This Mac has no calendars yet." and "Add an
  account in System Settings, Internet Accounts, or carry on: your week fills in when there's something to show.",
  with **Open System Settings** (sun), which opens Internet Accounts, beside **Not now**: the way to where the line
  says, as when access is refused. "Your Mac keeps these up to date for everyone." is said only once there are
  calendars.
- **Scroll bars** show only while something scrolls, unless the person chose Always in System Settings. A window's
  foot is its edge (Surfaces).
- **Typing in Ask:** **Return** sends and **Shift-Return** starts a new line; the send button is the ink disc, as on
  the iPhone. ⌘N starts a new chat and ⌘F searches the chats.
- **Ask has no Use mobile data,** since a Mac has none: while it waits it says "Waiting for a connection".
- **Ask uses on a Mac** says On this Mac by its download, as the chat offers it ("A download, about 16.7 GB. Nothing
  you ask leaves it."), never "a small model" for many gigabytes; until Ask is kept ready, that offer is one row
  with **Download** at its trailing end, and the size is said there once: On this Mac's own line is left out while
  that row shows, and the footnote under Keep Ask ready says only "On this Mac it's off until you choose Download."
- **A Mac's own words,** where a Mac does it its own way: the year menu's "Earlier", "Search" at the top of the
  Settings sidebar and in a toolbar field too narrow for the household's prompt ("Search the Riveras' home", which
  stays the field's tooltip), ellipses on what asks before it acts ("Start fresh…", "Remove
  Kitchen…"), and the common chores in a menu labelled **Common chores ⌄** beside a new chore's name.
- **Reminders while the app is open:** a Mac keeps its reminders right while Homefellow is open, catching up about
  every 15 minutes. Once Homefellow is quit, the reminders already set still come, but a change made on another
  device reaches them only when Homefellow is opened again.
- **A pointer, not a finger:** a right-click menu, or a button, wherever the iPhone swipes or long-presses; **Catch Up
  Now** in the File menu (⌘R) where the iPhone pulls down; no haptics. The arrow stays over buttons, rows and cards,
  as in every Mac app; only a text link takes the pointing hand, and is underlined (an ink 2 link deepens to ink).
  System controls keep the system's behaviour: checkboxes and radios don't hover, and sidebar and list
  rows select as the system's do. What the app draws itself answers the pointer: a row on a board, a card, face or
  tile under the pointer takes the selection's wash at half strength (always lighter than a chosen row), as do the
  Settings and New list rows at the sidebar's foot; a capsule deepens by the same wash; a lone symbol takes a soft
  disc; pressed, each takes the full wash. In 0.1 s, out 0.15 s; with Reduce Motion, at once. So nothing clickable
  ever looks inert.
- **No camera.** An invite's or side by side's code is pasted, never scanned; a VIN is typed, then **Read VIN**; a
  label's photo is chosen from files; the face tray has **Choose a photo** and no Take a photo.
- **No family screen.** A Mac never shows the family screen or rests on photos; in its Settings, Devices, the
  **Family screen** switch is there for a tablet, never for the Mac itself.
- **Photos and files come from the desktop:** **Add photos** has From Apple Photos…, From files… and Curate a
  folder… (26); a CSV is opened with Homefellow or dropped on its Dock icon (27); files can be dropped on the
  address book's list and on Photos.
- **Send address check** is the phones'; a Mac has **Copy address check** and **Copy address** (25).
- **Ask on a Mac** recommends a model for the Mac's memory. Downloads over 4 GB need a click to start.
  **A computer at home** opens Settings. **Cancel download** stops a download and keeps what arrived.
  Settings lists the [models that fit this device](architecture.md#ask).
- **Open in Ask:** a chat started with **Ask about Biscuit** has **Open in Ask** once a question is asked, which
  moves it to the Ask place in the sidebar.

#### Setup on a Mac

One window: the night painting in a column at the leading edge, the cream page beside it. Four screens, each with
one job, and never a count of steps. Everything said is kept as it's said: quitting part-way and opening again
returns to the same page ("Welcome back." once), and **Back** from the family's page keeps the page as it was.
One screen gives way to the next in a fifth of a second, a fade and nothing that slides; nothing is waited for.

**Every page is made the same way,** setting up, joining, coming back with the 24 words, and on a Mac that was
removed or restored alike:

- **The painting is only the painting.** Nothing is written on its sky, on any page.
- **The page says its own name:** in Gloock at 30 pt, with at most one quiet line under it (Onest 15, ink 2, kept to
  a 380 pt reading measure, each sentence starting its own line when they don't fit on one).
- **The painting's column is a third of the window** (34%, from 300 pt to 520), so the house grows with the window
  and the page beside it is always the larger part.
- **The name stands at the same height on every page,** so it never moves from one step to the next: 64 pt from the
  window's top at the window's least height (640), and lower by three tenths of whatever height a taller window adds
  (48 pt more in a new window), 120 pt more at most.
- **One measure, in the page's middle.** The name, what's under it and the strip's buttons share one column, at most
  560 pt wide, that stands in the middle of the page beside the painting: at the window's least it is all but the
  page's width, and in a wider window the same room is on both sides of it, never bare page on one. **Back**, where
  a page has one, is over the column's leading edge. What a page offers stands on lifted white cards as wide as the
  column (the week, the invites, a link to paste, a code, the 24 words); a choice to click through is a row on one,
  with its symbol.
- **One strip at the foot,** under a hairline that runs the page's width: the page's one sun button, 300 pt wide,
  on the column's leading edge, and beside it a quiet capsule when there's a second answer. Something that removes
  for good is plain red at the far end of the same row, on the column's trailing edge (a long household's name lets
  the sun hug its own words before the red would ever drop under it). A page with nothing to ask at its foot has no
  strip.
- **The household's faces are in their rings** wherever a page stands them, six to a row at every window width.

**Welcome** is the one cover: the painting takes a little over half the window (56%), the house lit. In the middle
of the page beside it, one block on one edge (at the window's least, exactly the page's width):

- "Homefellow" in Gloock, and "Your family's week, to-dos and home, in one place.";
- **What do you call your household?** and a field, "The Riveras" in it while it's empty. It can be left for the next
  page, where the name is the title;
- the sun button **Start a household** (Return);
- **I have an invite** and **Use a recovery code**, as rows with a symbol on one card;
- one line in Small ink 2: "No account, no password. It lives on your family's devices."

**Who lives here.** The household's name is the page's title, in Gloock, typed in place (pale "Your household's
name" until there is one), with "Who lives here?" under it. Then three rows: **Grown-ups**, **Children**, **Pets**.

- **Each row ends in a dashed circle:** "You" in Grown-ups until this Mac's person is on the page, then "Add a
  grown-up"; "Add a child"; "Add a pet". A click turns it into a field: the circle shows the letter as it's typed, in
  the colour they'll have; **Return** adds them to that row and the field stays for the next; Escape, or Return with
  nothing typed, puts it away.
- **The row says who someone is.** Nothing else is asked: no grown-up or child question, and nothing is written that
  nobody said. The first grown-up is this Mac's person ("You" under their name), whoever was typed first.
- **Everyone gets a colour** as they're added, the next of the ten nobody has. It is the ring round their face.
- **Every row adds the same way.** A grown-up, a child and a pet alike: typed, Return, and they're in the row.
  Nothing opens by itself, so several can be typed one after another.
- **A pet with no picture yet is a paw** in its colour, where a person has their letter.
- **A click on a portrait** opens their card: their name; for a pet "Biscuit is a" with the kinds to tap (one tap
  says it, a second takes it back); **Picture**, the face tray (a pet's opens on the animals); **Colour**, all ten,
  one somebody else has marked with a dot; **Move to Children** or **Move to Grown-ups** (never for this Mac's
  person); **Remove Jo** in red; **Done**. Once someone is on the page, one line in Small at the end of "Who lives
  here?" says so: "Click any face to pick a picture or colour."
- **Pets left alone stay unsaid,** and Home may ask. **No pets**, a capsule beside an empty Pets row, records that
  the household has none; "No pets." then stands in the row with **Change**, which takes it back. A pet on the page
  never says it's the only one. Cars and birthdays aren't asked here: Home has them.
- **The house lights up as the family moves in:** its porch lantern is lit from the start; the door's window lights
  for the first one on the page, the front window for the second, the attic for the third. With Reduce Motion each
  is simply lit.
- **The strip:** the sun button, **It's just me** with only this Mac's person on the page, otherwise **That's
  everyone**; waiting until there's a name and this Mac's person, with what's missing said beside it ("Give your
  household a name to carry on.", "Add yourself to carry on."), and once nothing is, nothing beside it. A name still
  in a field is added first. The household is started here, as on the iPhone (3).
- **The order they were added in is kept** on this Mac for the rest of setup: this Mac's person, then the other
  grown-ups as they were added, then the children as they were added. The week's columns, every calendar's faces
  and the invites all stand in it.

**Your week.**

- **First, one page with one job:** the heading **See everyone's week together** in Gloock, at the size the
  family's page says the household's name (30 pt); one sentence, "Bring in Apple, iCloud, Google or Outlook calendars from this Mac, private to your family.",
  kept to two even lines; then **the family's week as it will stand,** a card named "The Riveras' week": a column
  for each person who lives here, in the order they were added, and one for **Everyone** (the house), each headed
  by their face in their ring (44 pt) with their name under it, over a thing or two in their colour ("Dentist", "Tue
  9 am"), drawn with the next page's own columns and event cards. What's in it is an example in the family's own
  names (a child's week the fullest, the pet's vet by its name under Everyone), each on its weekday within the
  next seven days, and one small line under the card says so: "An example, with your family's faces." As many
  people as the card has room for (four in setup's own measure, fewer in Today's narrower sheet), always with
  Everyone. Then one sun button, **Connect calendars on this Mac**, with **Not now** beside it. Refused, or with
  no calendars on this Mac, it says what the iPhone says (4), with **Open System Settings**.
- **Connected,** the page's name is the week's own, **The Riveras' week**, exactly where the first page's heading
  stood, with "Click a face to bring a calendar in. Click it again to leave it out." under it; and where the example
  stood, on the same card in the same place, "The next seven days": a column for each person who lives here, in the
  order they were added, and one for **Everyone** (the house), each event a small card in its person's colour,
  "Nothing yet" where there's none. In its header, one quiet field, "Your town, for the weather": the places it could be come under it as it's typed, and Return or a
  click chooses one. Only the town is used. Once chosen, the town's name with **Change**.
- **Which calendars, and whose are they?** Every calendar on this Mac, under its account, every one off. Beside each
  are the family's faces, the house first, then everyone in the order they were added. **A click on a face switches
  the calendar on and says whose it is,** in
  one go; its events come into that person's column at once, in their colour. A click on another face hands it over;
  a click on the chosen one switches it off. At the row's end: "Off", "Everyone's", "Jo's".
- **A face a calendar's name points to has a dotted ring:** someone whose name is in it ("Eli school"), the house for
  one that's everyone's by its name or only subscribed to, otherwise this Mac's own person. It is a hint only:
  nothing is switched on and nothing is said until someone clicks.
- **A calendar that's on has a quiet menu:** **Everything** or **Only when I'm busy** ("Times only" shows in its
  place once chosen).
- **Where new events go is one line,** never a step: "New events go to Family." when a calendar named Family is on
  and this Mac can add to it, otherwise "New events you add here stay in Homefellow.", with **Change**. A Mac that
  joined is never asked.
- **The strip:** **Next** once a calendar is on; until then **Not now** stands in its place.

Setup doesn't ask about household apps or how Today is laid out. A household starts with Lists, and with Chores and
stars where there's a child; Today's cards follow from those. Settings has them all, and Customize has Today.

**Bring everyone in.** One page with one job, made as the calendars' first page is: **Bring everyone in** in
Gloock, one sentence, "Each grown-up gets their own way in.", then a card for each of the household's grown-ups,
every one the same size, in the order they were added, this Mac's own person first.

- **Two grown-ups stand side by side,** each card half the page's measure (274 pt, 12 pt between), so together they
  are exactly as wide as the week's card on the page before. More stand two across; a page too narrow for two
  stands them one to a row. A row's cards are one height, their two ways in on one line.
- **Every card is made alike:** the face in its ring at 96 pt, larger than the family's page drew it; what the card
  is for, in Onest SemiBold 17; one line under it; and at its foot two ways in alike, one over the other, **Send a
  link** (the Mac's share menu) and **Scan a QR code**, both the quiet capsule.
- **This Mac's own person's card is for their own phone:** "Add your phone" (the first-day card's words) and "Take
  your home with you."; at the card's corner, quietly, "This Mac" with a tick, because they're in here already.
- **Each other grown-up's is an invite by name:** "Invite Jo" and "The invite works once, for a day."
- **Each card's invite is its own,** a grown-up's, made the first time it's needed. Once the link has gone the line
  says so ("Sent. It works once, for a day.", or copied, "Copied. Paste it where Jo will see it."; on this person's
  own, "Copied. Open it on your phone."). Nothing else is on the page: no other way in, no kitchen screen, no small
  print. Children's devices are Settings', never setup's.
- **Someone on their own has the one card,** lying across the whole measure: their face at its leading edge, the
  words beside it from their own edge, the two ways in side by side under them.
- **Scan a QR code** opens a sheet named for whose phone it is, "Scan with Jo's phone" ("Scan with your phone" for
  this person's own), the code, and one line: "Open the camera on Jo's phone and point it at this code to join the
  Riveras." **Done** closes it.
- **Once their device joins** and says whose it is, the card says so: their face is ticked, in a ring of light as
  it happens, it says "Jo is in" and "Jo's iPhone joined." with "Joined" at its corner, and its two ways in go.
  This Mac's own person's says "Your phone is in" and "Sam's iPhone joined.", still "This Mac" at its corner.
- **The strip:** **Enter your home**, the page's one sun button. Nobody has to be invited now; Settings has
  invites, and a screen for the kitchen, whenever they're wanted.

**Then** Today is there (6), with its first-day card (8): at once, in the same fifth of a second's fade. Nothing
plays first.

**Joining on a Mac** (7) is made of the same pages.

- **Join your family,** with **Back**, has two cards. The first is the link, the likelier way in on a Mac: "Open the
  link you were sent", "Open it in Messages or Mail, or paste it here.", a field to paste it into and **Paste
  invite** (a pasted link joins by itself). The second is "Or hold your devices together": this Mac's code, and
  beside it what to do with it and "Can't scan? Show it as text".
- **While the household arrives** the page is named for it, "Bringing in the Riveras' home…", over a bar. One that
  came across side by side says it's here, with **Next** in the strip.
- **Which one are you?** with "Your family's already here." under it, over the household's faces, each in their
  ring: those without a phone first, and among them **Someone else**, the family's page's dashed circle with its +;
  those with one under "Already has a phone". Someone else goes to **And you?**, a field and **Add me**.
- **Hi, Jo.** over the whole household, "That's you." under theirs; or, if theirs is still their letter, **A picture
  for you** with "Hi, Jo." under it and one card: their face at 96 pt in its ring beside the face tray. Both have
  **Next** and **Not Jo?** in the strip.
- A joiner's calendars are chosen with the same faces; with no name to go by, the dotted ring is on the joiner's own.

**Coming back with the 24 words on a Mac** (21) is **Enter your recovery code**, with **Back**, and one card: "Your
24 words" with **Paste** at its head, then the 24 numbered fields in three columns of eight, so the whole code is in
view at once; the word list's suggestions come under the field being typed in. **Attach a backup file (optional)**
is a quiet capsule under the card, and **Recover** the strip's sun. While the household comes in, the page is named
for it over a bar, as joining's is, with no strip.

**A Mac that was removed, restored or can't open** (21) is one of these pages too, with the iPhone's words. Removed:
the house's windows dark, "This Mac was removed from the Riveras." and "What's on it stays. Nothing new will
arrive.", **See what's here** as a row on a card, and in the strip **Join again with an invite** (sun) with **Remove
the Riveras from this Mac…** in plain red at the far end of the same row. Restored: **Recover with 24 words** as the
card's row, **I have an invite** (sun) and **Start fresh…** in red at the far end. Can't open: **Try again** (sun)
and, only after confirmed local damage, **Start fresh…**. Locked storage
and unrecognized failures keep the local copy for a retry. A newer database
requires an update. A confirmed reset removes local drafts, unsent changes,
the app’s own photo frame copies and device keys. Original photos and
external backups stay. An interrupted removal offers **Finish reset…**.

## Motion

Use motion to show what changed. Keep text readable and give one change
visual emphasis at a time. Check the same action with Reduce Motion on.

| Moment | What moves | How long | Curve |
|---|---|---|---|
| The hour turns while the app is open | The new painting dissolves over the whole old one; the day's words are swapped, out then in | 1.2 s; words out 0.25 s, in 0.4 s after 0.55 s | ease in out |
| A name is typed in setup | Its letter fills its circle | 0.25 s | `(.3,.7,.2,1)` |
| Someone joins setup's page | The row makes room and their circle slides in, then their line fades in | 0.48 s, then 0.35 s | `(.3,.7,.2,1)` |
| A face is chosen | It paints into the circle, then a ring of light (a 2.5 pt gold stroke under a 10 pt sun glow) grows from it and fades | 0.52 s; ring 1.25 s, peak at 18%, scale 0.12 to 1.3 | `(.2,.7,.3,1)` |
| Setup begins on a phone or tablet | The cream page slides up over the painting, which stays under it | 0.82 s | `(.42,0,.6,1)` |
| Setup turns to the week on a phone or tablet | The page slides towards the leading edge with the week underneath | 0.82 s | `(.42,0,.6,1)` |
| Setup on Mac | Fade between pages. Reduce Motion also keeps the selected calendar face and new events at their usual size | 0.2 s | ease out |
| Setup ends | The night sky dissolves into the household's hour, the page rises into Today's sheet, the day's words fade in last | 1.2 s; page 0.82 s; words 0.4 s after 0.8 s | ease in out; `(.3,.7,.2,1)` |
| The week fills in | Each day's events appear, day by day | 0.5 s a day, 0.18 s apart | `(.3,.7,.2,1)` |
| Done | The check fills, a line strikes through the title, the row dims to half and holds. In All to-dos the list then closes over it; on Today it stays, struck, until the day ends | strike 0.45 s, hold 0.9 s, close 0.55 s | `(.3,.7,.2,1)` |
| Something is added | Where it lands, its title's ground flashes sun pale and fades | 1.7 s, held for the first quarter | ease out |
| A row arrives or leaves | The list makes room, then the row fades in | 0.5 s, row after 0.1 s | `(.3,.7,.2,1)` |
| Home's question is answered | The answer fills with sun for a moment (a typed or chosen provider instead shows what was filed, held for 0.6 s), then the card lifts up and away and the next one is there beneath | 0.2 s, then 0.6 s | `(.45,0,.7,.6)` |
| Nothing needs you | One window in the painting breathes once, on the house's lit ground-floor window, placed from each painting's own coordinates: its glow rises from 0.18 to 0.40 and rests at 0.30 | 2.8 s, once | ease in out |
| An Ask answer arrives | Words appear as the model writes them, laid out in place so nothing reflows | as they come | none |

- **Setup with less motion.** Reduce Motion on iPhone and iPad replaces the two slides with a 0.2 s fade.
  On Android, Remove animations changes the page immediately. Only the current page takes input.
- **What never moves:** headings, sentences, labels, buttons, the tab bar, a row that's being read. No entrance
  animation on any text, no scroll reveals, no staggered sections, no bounce on navigation.
- **Nothing loops** on Today, Home or Settings, or on Ask while it's idle. The only repeating motion in the app is
  a few stars twinkling on setup's night sky (six to ten, each on its own slow cycle of 3.8 to 7 s), paused when
  the screen is covered or the app is in the background, and Ask's "Looking at…" line breathing while an answer
  is being worked out (still, with Reduce Motion), since that wait can be half a minute. A phone left on Today
  does no work.
- **Pushes, sheets, tab switches and swipes** are the system's own. No custom transitions. On an Android phone a
  sheet is Material's `ModalBottomSheet` as it comes, its motion Material's; one closed by its Cancel or Save puts
  the keyboard away and slides down as a drag or Back takes it.
- **Launch is one reveal.** The launch screen stays, whole, until Today's first read (the board's, on a tablet or a
  Mac) is drawn beneath it, then goes in one fade, so nothing assembles in view. A slow read never strands it: it
  waits at most 2 s after the household opens on an iPhone or an iPad, 2.5 s on Android and 1.5 s on a Mac.
  On iPhone and iPad a direct destination, such as a reminder, can open without waiting for Today in another tab.
  The app exposes the controls to accessibility when the launch screen goes away.
- **An opening inspector arrives filled.** On a Mac, opening a shut inspector reads what it shows first (waiting
  0.4 s at most), then the system's inspector opens with it filled; with Reduce Motion it appears at once. The row
  clicked shows chosen at once.
- **A board that changes its number of columns** (on an iPad as the inspector comes or goes; on a Mac as the
  inspector comes or goes, or as the window is made larger or smaller across Large) cross-fades in place, once: the
  old arrangement and the new one cross in a single fade, rather than the panels moving, so no panel or row passes
  over another, and there is never a frame of an empty board (it never fades out and then back in). Where the
  arrangement stays, the panels move with the column. While a Mac window is dragged by its edge, the columns follow
  at once, and a drag that crosses into a new arrangement cross-fades the same way. Both Apple boards use
  [BoardFade](../apps/apple/Sources/Controls/BoardFade.swift) to keep the departing layout under the new paper.
  An update inside the same arrangement keeps the current controls. A wider Mac board waits for the moving
  inspector to clear. With Reduce Motion the new layout fades in immediately.
- **On an Android phone the keyboard comes after the sheet:** a new sheet's first field takes the cursor once the
  sheet has come to rest open (1.5 s at most), so the keyboard comes up as its own move, never in the middle of the
  slide. A tablet's card takes the cursor at once.
- **No spinners and no skeletons** over content. What was last shown stays on screen while anything new arrives.
- **Reduce Motion** gets a designed still: the end state of each moment, reached by a 0.2 s fade. A chosen face
  is simply there, the page fades to the week, the week is filled, a done row is struck, held, and goes without
  sliding, the window glows at 0.30, the stars stay still, and the hour changes at once. On Android, with Remove
  animations on, the end states come at once: the system's setting is honoured, and no 0.2 s fade is forced past it.

## The screens, in the order a family meets them

The Riveras throughout: Sam sets up on a Tuesday evening, November 24; Jo joins the next morning.

The phone and tablet walkthrough follows Sam. See [Setup on a Mac](#setup-on-a-mac) for the desktop layout.

### 1. Before there's a household

The night painting sits above the form on a phone and beside it on a wide tablet. The welcome page asks
what to call the household. **Start a household** opens the family page with that name. **I have an invite**
and **Use a recovery code** lead to joining and recovery. A tablet also offers **Make this a family screen**.

The form scrolls independently of the keyboard. The active name field and its actions move into view together.
Back before creation returns to the welcome page with the draft intact.

### 2. Meet the family

**Who lives here?** keeps the household name editable and groups people into Grown-ups, Children and Pets.
**You** adds the first grown-up. Sam can add Jo, Eli and Biscuit in any order. Tap a face to change its name,
picture or colour. A letter works without a photo. The house lights up as family members are added.

Sam needs a household name and a name of their own. **It's just me** or **That's everyone** starts the
household. The app remembers what has been saved so an interrupted setup can resume. New households start with
Lists. Adding a child during setup also turns on Chores and stars. Grown-ups can change these
choices and enable Address book and Photos in Settings. A joining device uses the existing household’s choices.

### 3. Pets and cars

**Add a pet** adds a pet to the same family page. **No pets** records an explicit answer and can be undone.
Leaving the row alone keeps the answer unknown. Cars and bikes can be added later from Home. Vehicles
already in a saved draft stay with that draft.

### 4. Your calendars

**Your week** shows a labelled example with the family’s names. Sam can choose the calendars already on the
device. The system asks for permission when needed. Each calendar can belong to someone or to the household.
Sam chooses which calendars to share and whether to share the details or only busy times. A busy event
shows its time and who is busy. The private title and location stay out of the family view.

After selection, the week shows actual events. Setup can continue without granting calendar access.
**Not now** skips the review and calendar connection stays available from Today and Settings. A joining
device can finish here. A new household continues to invitations.

### 5. Invitations

**Bring everyone in** has a card for each grown-up. Sam can add another device or invite Jo by link or
code. A grown-up invite grants the ability to remove devices and make a new recovery code. It works once
and lasts a day. A child’s device and side-by-side pairing are available in Settings.

**Go to Today** finishes setup even when no invite has been sent. During the first week the device used for setup
can show a welcome card with remaining steps. If the first day's schedule and to-dos are empty
and no calendars are connected, it asks “What’s coming up first?” with **Add an event** and
**Add a to-do**. **Not now** dismisses it. The card stays local to the
grown-up’s device and never appears on a shared display.

### 6. The recovery code

The recovery code isn't part of setup, and nothing asks about it early on: Today never offers it. It lives in
Settings, Recovery code (20), and it's made the first time someone asks for it there. Until the 24 words have been
kept, a quiet banner sits at the top of Settings on every grown-up's phone, "Keep your recovery code somewhere
safe.", in ink 2 on the row colour, never red and never a badge, opening Recovery code; its Recovery code row says
"Not kept yet" in ink 2. Both go once someone has kept the words. Setup ends after the invite: the sheet goes down,
the night sky dissolves into the household's hour (1.2 s), the page rises into Today's sheet, and the lit window
breathes once.

**The words** are shown after Face ID (or Touch ID, or the passcode), asked each time they're made or shown:

- the heading "Your recovery code";
- one line: "If every phone is lost, these 24 words bring your home back. Keep them somewhere safe.";
- the 24 words in two columns of twelve, numbered 1 to 24, in Onest Item with tabular numbers;
- **I've kept them safe** (sun), after which this phone forgets the words and the banner goes from Settings;
- **Save or print** (plain): the share sheet with the words as text, so they can go to a password manager or
  the printer;
- **Later** (plain).

**Later** leaves the words waiting: Recovery code shows them first next time, and the banner stays. Making a code
needs a connection, and says so in one line.

**On a large screen:** the words are in a numbered grid, four across and six down (three by eight on a Mac and at
medium), with **I've kept them safe** as the sheet's sun, **Save or print** as the share symbol in its toolbar, and
**Later** as its Cancel.

**The iPhone gives:** Face ID, the share sheet with Print, password managers' share extensions.

### 7. Joining from an invite

**Jo taps Sam’s invite.** The native apps share their own app link and a code that can be
scanned or pasted. An HTTPS invitation can open the installed app if the system recognizes its
association. Otherwise the [optional web page](../services/links/README.md) lets Jo copy the code.
She can return to the message after installing. On the first screen (1), Jo taps **I have an
invite**, which opens on side by side:

- "Hold your devices together", with this phone's code for a phone of the family to scan (20);
- then "Or open a link you were sent": **Paste invite** (the iPhone's paste button, which needs no permission) and
  **Scan the code** (the camera);
- with a link or code given, it goes on by itself.

The app reads one invite from the join link or pasted text. It ignores extra household and person fields in
older links. A different destination, a nonstandard port, a username or conflicting invite values stop the link
before joining. The core checks the invite itself. Jo chooses who she is after joining, from the household's
own faces.

**A link tapped by someone already in the household** opens the app, which says once "You're already in the
Riveras."

**The phone joins first.** While the household arrives: the cast page, with the household's name and the faces
filling in as they come, and "Bringing in the Riveras' home…" with a progress bar in the strip.

**Then "Which one are you?"**, above the faces, which are its answers: a tap on Jo. The grown-ups are the
answers (on a child's device, the children), the people who have no phone yet first, and those who already have
one after them under "Already has a phone", since an invite is most likely for someone who hasn't. A dashed
**Someone else** among the faces adds a new person by name. Until it's answered the phone stays on this
question, even if the app is closed and opened again.

**Then** "Hi, Jo." and, if her picture is still her letter, "A picture for you" with the face tray and **Next**;
under them **Not Jo?** goes back to the question if the wrong face was tapped. Then her calendars, as in 4, with
"Already here, from Sam's iPhone" on the shared ones. Then Today, with the same week Sam sees, plus her own
calendars. On a child's device the answer goes straight to Today.

**On Sam's phone,** a notification: "Jo's iPhone joined the Riveras." Tapping it opens Settings' Devices,
where he can remove a phone he doesn't recognise.

**When the invite can't be used:**

| What happened | It says | Buttons |
|---|---|---|
| Used already, or more than a day old | "This invite has been used or has run out. Ask for a new one." | **Paste another** |
| No connection | "Joining needs a connection. Try again when you're online." | **Try again** |
| Not an invite | "That isn't a Homefellow invite." | **Paste another** |

### 8. Today

The weekday in Gloock and the date lead the page. Tap a face to focus the schedule, to-dos and
chores on one family member. Tap it again or tap **All** to return. Groceries, the photo and the
note stay in view. When household weather is on, tap the temperature for the forecast.
The forecast shows the current conditions, the next eight available hours,
precipitation chances and each day's low and high on the same temperature scale.

On Today, the schedule stripe and tint use the source calendar's colour when
available. Faces still show who the event is for. Busy-only events and events without a
calendar colour use the owner's or first person's colour, or gold when there is no person.
The Family Screen clock and the schedule's current time both follow the household time zone.

On iPhone, a second tap on **Today** lowers the grocery keyboard and scrolls to the top.
**Hide keyboard** keeps the words in the grocery field. The same draft appears in **Lists**.
At large text sizes the calendar and invitation prompts place their actions below the message.
At accessibility sizes the card actions also move below the heading and Groceries uses one column.
Past events keep their text contrast with a quieter background and lighter title weight.
Above the default text size, the time goes above the event title.

On the Mac, the chosen face stays selected when moving between pages. The schedule uses the
owner for busy-only events. The to-do card filters by assignee before choosing its first five
rows. A person without chores gets an empty card. The timeline shows a countdown in the last
hour before the next event.

**Customize Today** opens this device's layout. Choose a starting layout or edit the cards
individually. Turn them on and off, move them, choose a style and set a size. Save applies the
changes together. The Mac keeps the last saved layout if a change fails and shows the error. Automatic returns to the layout chosen by the core. It follows the enabled apps,
the people living here and the device's visibility settings. On a phone the cards follow their saved
order. The size setting takes effect when there is room for a grid.

| Card | What it shows and does |
|---|---|
| Schedule | A timeline with a line at the current time, a quieter look at tomorrow, or a schedule grouped by person or across three days. Tap an event to open it. **Calendar** opens Agenda, Week and Month. |
| To-dos | This person's and unassigned to-dos for today, with a due line or in a compact list. Tap a circle to finish one, its title for details or **All to-dos** for the whole list. |
| Chores | Chores grouped by child, with stars and tappable icons or a checklist. **Stars** opens the chart. |
| Groceries | Today's shopping list in one or two columns. Tick things off, add an item or open the list. |
| Photos | A family picture, with the house painting as a fallback. |
| Family note | A sticky note kept on this device. A filled note says “Only on this Mac” or “Only on this screen”. A tablet's personal note stays separate from its Family Screen note. |

On a personal device **Calendar** in the schedule opens **Planner**. If you hide the schedule,
a calendar button appears beside the family filters. Planner stays in the main navigation.
The full calendar has its own view switcher. Hiding the To-dos card on a personal phone or tablet
puts **All to-dos** beside the filters. Search and Add remain in the personal shell. Personal
offers appear above the cards.

The offers, while they're true, are each a row with its own button (an inline secondary capsule, Surfaces):

| Offer | Its button | Goes |
|---|---|---|
| Connect your calendars | **Connect** | The calendars' page (4) |
| Homefellow can't see your calendars | **Open Settings** | The Settings app |
| Invite Jo | **Invite** | Screen 5's sheet |

Only the first available offer shows. A child's device never offers an invite. **Not now** puts the
offer away. The recovery code lives in Settings (6).

**The first-day card (on a Mac).** For the first week on the Mac that set the household up or joined it, one card
stands where the offer would, on the sun's pale ground:

- everyone's faces, people then animals, overlapping, each in their ring;
- the two first-day actions for an empty household (5), or “Welcome home, Riveras.” with up to
  two of the following actions to bring people and devices in. **Invite Jo** (a
  grown-up with no device yet; with several, **Invite family**), **Add your phone** (while this Mac is the
  household's only device: a code to scan, "Scan with your phone"), **Connect calendars** (while the household has
  none and this Mac could connect some). The first two that are true show, in that order;
- **Not now**, which puts it away for good.

It is one row and nothing else: no lists, no chores, no line about which apps are on.

It goes by itself after seven days, and after its first day once nothing is left on it. It is drawn by the app from
what the household holds and is kept on that Mac only: nothing of it reaches anyone else's device. It never shows
on a family screen, a shared device or a child's.

**Agenda.** A week strip stays pinned under the segmented control, over a line naming its month ("December 2026"),
or, for a week across two months, its span with the months in full ("November 29 – December 5"); the Mac's strip
says the same. Seven days, each
a letter for the day and its date ("T 24"), today in an ink circle, the chosen day in a thin ink circle, and up to
three dots under a day in the colours of the people its events are for (gold for Homefellow's own, ink 3 for no
one). The strip follows the agenda: it shows the week of the day at the agenda's top. Swiping the strip moves a
week; it has no arrows. Tapping a day scrolls the agenda to it.

Under the strip, day after day from today: a heading for each day ("Today", "Tomorrow", then "Thursday, November
26"), then its events and to-dos. Tapping a day's heading opens the day (9). Days with nothing are left out. The next five weeks are listed day by day; then
a "Later" heading, and each later month by name over its days.

An event row: the time in a 72 pt column ("9:00 am", "All day", "5 to 6 pm"), a 3 pt rule in the colour of each
person it's for (The look, Colour), the title, and a second line with who it's for (20 pt faces and names) and the place. A to-do on its day
is a to-do row under that day's all-day events. An event from a calendar shown as busy reads "Jo is busy", with
the time and no title.

**Week.** The seven days of this week as seven rows, each with the day and date on the left ("Tue 24") and its
events as short lines on the right (time and title). The seven share the screen's height under the controls (each
at least 52 pt, at most 104), so the week fills the screen rather than ending over a band of empty paper, each day's
words centred in its row. Today's date is in an ink circle. Swiping sideways moves a
week. A day with nothing is simply empty. Tapping a day opens it (9): on a large screen anywhere on its row, with no
chevron standing a window's width from the day's words.

**Month.** The month's name in Onest Lead ("November 2026"), then the grid of days, today in an ink circle, dots
under days for what's on. Swiping moves a month. Tapping a day puts its events and to-dos under the grid, with
**Add to Thursday** at the end. Tapping it again opens the day (9).

**Taps.** An event opens its details (10). A to-do's circle marks it done. Tap the rest of the row
for its details (12). The personal Add menu includes **New event** and **New to-do**. Search finds
people and things in the household, to-dos and events by title (14).

### 9. A day

Pushed from a long press on a day in the week strip, a day's heading in the agenda, a day in Week, or a second tap
on a day in Month.

**Shows:** the title "Thursday, November 26" (inline, system font), then the all-day events, then that day's
to-dos, then the hours from 6 am to midnight, scrolled to the first event; if it's today, to the first event while
it and now both fit on the screen, else to an hour before now (the same for a week's hour grid). Each timed
event is a block at its time, tinted 14% with the colour of the first person it's for (sun pale for Homefellow's
own, ink 3 for no one), the 3 pt rule on its leading edge, its title
and time. Overlapping events sit side by side. Today has a thin ink line at the current time.

The compact iPhone title includes the weekday, month and date, such as “Thu, Nov 26”.
At accessibility text sizes, a day with entries shows the full date
above a single scrolling list with all-day events, to-dos and then timed events in order. Each event has room
for its time and title on separate lines.

Swiping left and right moves a day. `+` adds to this day.

**Empty:** "Nothing on Thursday." in Onest Lead, and **Add to Thursday** (sun) under it (on a Mac, a bordered
capsule: On a Mac).

### 10. An event

A sheet at medium height, draggable to large. At accessibility text sizes on iPhone it opens large with
**Directions** below the place.

**Top to bottom:**

1. the calendar's colour dot and its name in Small ("Family");
2. the title in Gloock, Title ("Dentist"), with no pale box behind it (Colour);
3. "Thursday, November 26, 9 to 10 am", then the place ("Dr. Lee") with **Directions** beside it, which opens Maps
   (Apple Maps on an iPhone, iPad or Mac; the phone's maps app on Android), then the calendar's own notes if there are
   any, under "From the calendar" (plain text, links and phone numbers tappable; when they were cut short, "The
   rest is in Apple Calendar."), then how it repeats ("Every Tuesday");
4. **Who's it for?**: the chosen faces and names in a row, or "Nobody yet" in ink 2. Tapping it opens the picker.
   With nobody said, an event on a calendar that's someone's is theirs (its calendar's person stands in, on every
   device): it carries their colour, and shows under their name on Today and on a family screen. Saying who it's
   for, here, takes it out of the calendar's hands;
5. **To-dos for this**: to-do rows timed before it, then **+ Add a to-do before this**, an ink add row;
6. **Note**, the family's own note, under its own heading (an event has one note; a page's several keep
   "Notes"), with who wrote it and when ("Sam, November 23"), or **+ Add a note**;
7. at the foot, in Small ink 2: "From the Family calendar. Sam's iPhone keeps it up to date." and, for an event
   someone added in Homefellow, "Added by Jo."

**The toolbar:** **Edit** at the right, when this iPhone has the event's calendar. It opens Apple's own event
editor. Changes go to Apple Calendar, and come back into Homefellow from there. When this iPhone doesn't have the
calendar, there's no Edit, and the foot adds "To change it, use Apple Calendar on Sam's iPhone."

An event kept in Homefellow only shows "Kept in Homefellow" at the foot, a gold rule beside its title, and Edit
opens the New event form filled in, with **Remove event** in plain red at the bottom. An event of several days keeps
its length: saving a new title or place leaves its time as it is, and a new day or time moves its end with it.

**The picker** ("Who's it for?") is a sheet: the household's people and animals as 44 pt portraits in a grid, then
the cars, appliances and companies as rows, each with a check when chosen. Taps choose with the selection haptic.
**Done** at the top right. If the calendar later moves the event, who it's for stays.

A busy event's sheet shows only "Jo is busy" and the time.

Each group is its heading over a hairline.

**On a large screen:** the event is an inspector or a popover, not a sheet, its title in Onest Lead (Gloock in a
column or a window of its own). **Add a to-do before this** and **Add a note** are "+" rows at the foot of their
groups, as on the phone, and are also in More; **Edit** is in the toolbar.

### 11. Adding an event

A large sheet. **Cancel** at the top left; the title "New event".

**Top to bottom:**

1. the title field, Onest 22, placeholder "Dentist", with the keyboard up;
2. **Day**: taps in one row: **Today**, **Tomorrow**, the next two days by name and date ("Sat 28", "Sun 29"),
   and **Another day**, which opens the iPhone's calendar picker in place;
3. **Starts** and **Ends**: the iPhone's compact time pickers, starting at the next hour and lasting an hour;
4. **All day**: a switch, off;
5. **Repeats**: a menu, **Never**, **Every day**, **Every week**, **Every 2 weeks**, **Every month**, **Every
   year**;
6. **Who's it for?**: the household's faces in one row, tapped on and off;
7. **Place**: a field, placeholder "Optional";
8. one line in Small ink 2 saying where it goes: "Goes on Family." or, when this phone doesn't have that
   calendar, "Stays in Homefellow. This iPhone doesn't have Family.";
9. **Add to Thursday** (sun), pinned above the keyboard, naming the day chosen.

The form has no note: a note is added afterwards from the event's own sheet (**Add a note**, 10).

**After adding,** the sheet closes, the schedule refreshes, and a short note
at the foot above the tab bar says "Added to Thursday" with **Undo**. On iPhone it stays for eight seconds, or twenty with VoiceOver.

On iPhone the action reads **Give it a title** until the title is filled in. When an event or to-do has
changed since the form opened, Cancel and swiping down both ask before discarding it. Changing only the
schedule or the people counts. Restoring the original values lets the form close without asking.

From a day, Month, or an event's "Add a to-do before this", the form opens with the day or the link already set.

### 12. To-dos

**A to-do row:** a round check (an empty ink circle, which VoiceOver reads as a toggle with the to-do's title, on
or off, never a "Mark done" button), the title in Onest Item, a second line in ink 2 saying when
and what for ("Due today", "By March 31", "Wednesday, 2 days before Alex's birthday party", "Every 8 weeks, next
the week of November 23"), and the face of whoever's doing it on the right.

- **Swipe right:** **Done**.
- **Swipe left:** **Skip this time** (repeating ones only) and **Not needed**.
- **Long press:** Done, **Done by** (a menu of everyone in the household, for a to-do someone else did), Skip this
  time, Not needed, and Edit.

**All to-dos** is pushed from the last row of What needs you. Its title is "To-dos".
Groups: "Today" (due today or before), "This week", "Later", "Anytime" (no day), and "Done lately" folded at the
bottom. `+` adds one.

**Done.** Tapping the circle starts the save and strikes the row. A second tap during the save
cannot repeat it. Success feedback and **Undo** follow the save. If it fails, the row returns,
the error appears and any open to-do details stay in place. In All to-dos the list then closes over it; on Today it stays, struck through, until the day
ends. A note at the foot says "Done" with **Undo**, for eight seconds (twenty with VoiceOver). For a repeating one
it says "Done. Next: the week of January 25." and the to-do comes back on its next date. In All to-dos, "Done lately" (the last two
weeks) lists done ones, and tapping a filled circle there takes the tick back.

**Skip this time.** The note says "Skipped. Next: the week of January 25, 8 weeks from today." with **Undo**.

**Not needed.** For a one-off: it goes, and the note says "Not needed" with **Undo**. For a repeating one, a
confirmation first: "Stop 'Take Biscuit to the groomer'? It won't come back." with **Stop it** and **Cancel**.

**A to-do's sheet:**

1. the title in Gloock, Title;
2. the timing as a sentence ("Every 8 weeks. Last done October 3, by Jo. Next: the week of November 23."). The
   to-do or event it's timed from is named in quotes, so a title reads as a name mid-sentence ("A week before
   'Take Biscuit to the groomer'."). Once its day has passed and it's still open, the sentence says so as its row
   does, in place of "By …" or "Next: …": "Was due Monday.";
3. **Done** (sun), a split button the size of its words on every width, the phone too, 48 pt tall, on the
   content's leading edge, with **Done by…** in its attached ⌄ menu (who did it, when it wasn't the person holding
   the phone);
4. **Who's doing it**: a face, or "Anyone";
5. **What it's about**: faces and names (Biscuit, Paws & Claws);
6. for a repeating one, tap **Not booked yet** under **Booked?** to choose an event. Start in the due week or
   this week if it’s overdue. Use **Previous week** and **Next week** to find an appointment that moved. The
   displayed date and time distinguish events with the same name. **Add the appointment** opens New event
   with "Biscuit's grooming" and Biscuit filled in. Once booked the row reads "Booked: Wednesday, December 2,
   10 am" and the to-do shows on that day.
7. the history: "Done October 3, by Jo", "Skipped August 8, by Sam";
8. who added it and when, in Small ink 2 ("Added by Jo, November 23"); in an inspector, at its foot (How things
   open).

On a phone the sheet opens as tall as what it holds, and pulls up to full height; it is never a full-height sheet
holding half a page.

**Edit** is at the top right, beside More (`…`): **Skip this time** (repeating ones), **Not needed**, and last, in
red, **Remove to-do** (for one added by mistake; it asks first for a repeating one). Skip and Not needed are also
every row's swipe actions. Once it's done, its done line leads with **Not done after all** (**Not skipped after
all** for a skip), which takes the tick back, and **Done by someone else…** in its menu changes who did it.
If someone or the hub marked it done early, the appointment may still be on the calendar. Take back the tick,
then choose that appointment under **Booked?** to link it again. Cancelling the picker keeps the correction.
Only the original author can use Undo on the original entry.
Changing the name keeps the day it was done. Taking back a repeating task reopens only the most recent round.
When two people tick the same one-off task, a correction applies to both ticks together.

**On a large screen** the to-do is an inspector or a popover, with the same Done and the same More. **Not needed**
on a repeating one stops it at once, with **Undo**, rather than asking.

When "Book Biscuit's grooming" is ticked, the sheet asks: "Is it on the calendar?" with **Choose it**, **Add it**
and **Not yet**.

**Adding a to-do.** A large sheet, "New to-do".

1. the title field, placeholder "Buy stamps";
2. **When?**: five rows; a tap chooses one and opens what it needs beneath it:

| Row | Then asks | Reads, once set |
|---|---|---|
| **No particular day** | nothing | No particular day |
| **By a day** | the calendar picker | By March 31 |
| **Before something on the calendar** | the coming events as rows to choose, then **How long before?**: **The same day**, **The day before**, **2 days before**, **A week before**, **Another…** (a stepper in days) | Wednesday, 2 days before Alex's birthday party |
| **Before another to-do** | the open to-dos as rows to choose, then **How long before?** as above | 2 weeks before Take Biscuit to the groomer |
| **Again and again** | **How often?**: **Every week**, **Every 2 weeks**, **Every month**, **Every 3 months**, **Every 6 months**, **Every year**, **Another…** (wheels: a number and weeks or months); then **When was it last done?**: the calendar picker, or **Not sure**, which asks **When should the first one be?** | Every 8 weeks, last done October 3 |

3. **Who's doing it?**: everyone's faces, the children's too, and **Anyone** (chosen to start);
4. **What's it about?**: the picker, optional;
5. **Start showing it**: **On the day**, **The day before**, **A week before** (chosen to start), **A month
   before**; shown only when it has a day;
6. **Add to-do** (sun).

A to-do before an event moves when the event moves. After adding, the note "Added" with **Undo**, and the to-do
flashes where it now shows.

### 13. Reminders

A reminder is the iPhone's own notification, scheduled on the phone ahead of time, so it comes with no signal.

- **Asking:** the first time a to-do gets a day, wherever that happens (New to-do, a repeating one, Edit, a page's
  To-do about Biscuit, an event's Add a to-do before this), after it's added, a small sheet of the app's own:
  "Homefellow can remind you the morning something is due." with **Turn on reminders** (sun) and **Not now**.
  Turn on reminders brings iOS's own permission alert. Not now asks again a week later. Not in setup.
- **When:** at 8:00 am (changeable in Settings) on the morning a to-do starts showing, and on the day it's due.
- **Who:** the person doing it, or every grown-up if it's anyone's.
- **What it says:** the to-do's title, then "Due today" or "Due March 31". Repeating: "Due this week".
- **Its actions,** on a long press: **Done**, and **Skip this time** for a repeating one. Tapping it opens the
  to-do's sheet. A late alert works only for the same task and due date. If someone has already finished
  it, the alert cannot finish the next one.
- **A reward reached** (24) is told to every grown-up's phone, posted from the background whether the app is open
  or not, on by default and under the same permission, with no switch of its own.
- **Events** keep the alerts their own calendar gives them. Homefellow adds none.
- **Checking reminders.** When the device cannot confirm the schedule, Settings warns that some
  reminders may be missing or out of date. Homefellow checks again when it opens. Permission and
  the phone's notification settings still control what appears.

**The iPhone gives:** notifications on the lock screen and in Notification Center, grouped under Homefellow,
with actions, and Focus.

### 14. Home

The household name and family portraits come first. Tap a portrait to open the person or pet (15).
When the family outgrows a row, iPhone, iPad and Android offer **Show all** with the family count.
It reveals the full group in place, including pets. At accessibility text sizes the first two
portraits stay visible in the collapsed view. On Mac the portraits wrap when needed.
**Person or pet** at the end of the portraits offers those two choices. **Add to Household** in the
toolbar opens the full catalog. Settings stays in the toolbar.

**Household areas** are Kitchen, Home systems, Vehicles, Family care, Pets, Insurance, Home services and
Utilities. On iPhone and iPad, the grid adapts to available width and text size. Tap an area to open it.
Android expands an area on the board. On Mac the panels keep saved items visible and expand
suggestions in place. Android and Mac assign panels to columns in a fixed order. Expanding a
panel moves only the panels below it in that column.

The heading suggests searching by name, room or model. On Mac it includes **⌘F**. On a phone,
starting a search shows examples such as “kitchen fridge” and “mechanic”. Until the first list
read succeeds there is no empty-household message. With no records in any area the board suggests
picking an area and saving something useful, like a filter size or a vet’s number. Empty areas
offer an example such as “Add a fridge or oven.”

Each area counts distinct saved items, including partial ones. Vehicles and Pets count their
providers separately, so a car with a mechanic reads “1 car · 1 mechanic”. Collapsed areas name
one or two items, showing the room when known. Identical names use the year or provider focus
when available. Larger areas with a mix of kinds preview up to three groups. For instance,
Home systems might show “Cooling · Laundry · Heating”. The board uses the existing
`home_lists` reply. No area needs an individual page read. Read-only browsing omits empty areas,
suggestions and creation controls.

Pets appears when there’s a pet or a saved pet provider. Vehicles stays available while the answer is
unknown and hides when the family has explicitly said it has none and there are no records in that area.
On iPhone and iPad the most recent addition outside the portraits has a shortcut during this session.

An area shows saved records first, then **Later** when needed, then suggestions. **Start with one
thing** introduces suggestions in an empty area. Up to three appear before **Show all suggestions**.
The first available suggestion for each job or kind comes before repeats for another person. For example,
Family care can offer a doctor, a dentist and a child’s school. Suggestions open directly to the relevant
choice, like the fridge brand. A saved car or motorcycle can suggest its own mechanic. Choosing one car
leaves other cars available.

Insurance offers each type of policy separately. Car insurance appears among suggestions once there’s
a car or motorcycle, pet insurance once there’s a pet. The full picker still offers both types.
**Add by company name** leaves the type open. A company alone leaves all types available, and saving
health insurance still leaves dental and other coverage available. A second policy with the same
company can have its own record, number and renewal.

A provider with several jobs can appear in more than one area. Each link opens the same page. Care
suggestions follow individual people and pets. School and childcare are suggested only for children.
Only dogs and cats suggest a groomer. Each area’s add menu keeps repeated items available. Kitchen
and Home systems offer their own equipment, and provider areas list relevant jobs. **Browse all**
opens the full catalog, including choices outside the suggestions.

In Kitchen and Home systems, **Something else** opens a name field with an optional room.
The family’s name is enough. The form shows where the record will appear. A custom item
always belongs in Home systems. A room of “Kitchen” also shows it in Kitchen, ignoring case
and surrounding spaces. Opening the form from Kitchen leaves the room blank. The same
bookmark follows the item if the room changes or is cleared. Both views open the same
details, service contacts and history. A user can add a free detail even to a name-only item.
Searching Add for **Microwave**, **Freezer** or **Boiler** starts a named custom item.
No refrigerator filter or furnace service is implied.

A provider’s page shows custom details alongside its other details, even before a phone number
has been added. Doctors, dentists and vets can have both a practice name and a preferred
practitioner. Search and Ask can use either name. Tied matches require a choice for an edit.
Use the dedicated fields for account, policy or member numbers and vehicle identification
numbers. Earlier custom details with those names require device authentication to review
or remove. Ask excludes those custom values and masks the built-in identifiers. A protected
replacement card shows the masked saved number and its masked replacement.

If an earlier custom detail such as **Brand** is the only saved answer, Ask can still
read it. Once a built-in answer is saved, Ask uses that answer. The older value remains
on the personal page under **Earlier detail** for review or removal.

Ask maps structured field names such as `brand`, `serial_number` and `install_year` to the same
fields as the editor. Changing a built-in field requires confirmation. Conflicting values
for a single field require clarification. Renaming a custom detail and changing its value
together takes one save and one Undo. A rejected rename leaves the original in place.

Use a suggestion’s menu to move it to **Later** or **Doesn’t apply**. Restore it from the same area.
A saved record appears once in the area. Its bookmark adds a shortcut to Later on the board.
Within the area, Later only lists deferred suggestions. The area count includes
only current bookmarks and explicitly deferred suggestions that still apply to that exact subject.
The board’s **Later** shortcut appears only when needed. Expand it to see the same actions grouped
by area. A bookmarked record in several groups appears just once here. **Open** leads to an existing
item or detail. **Add** starts a new entry. A blank field alone never appears in Later. A resolved
suggestion drops out as the lists refresh. **Hide suggestions** and **Show suggestions** pause
and resume the area’s suggestions without hiding saved items or Later. These choices belong to the
current person and household on this device. They leave shared answers unchanged.

The toolbar’s search includes saved records, to-dos and events. For people who can make changes, up to
four matching **Add new** choices follow the results. On Mac, Command-F focuses the toolbar search.
The saved rows keep the core’s relevance order across kinds. A strong multiword match
such as “Oak Dental” drops weak matches such as “Oak Plumbing”. When a broader search
does show weak matches, open the page to call. Only current providers with a score of at
least 70 show a number in the results. Names appear before the extra reads for phone
numbers, open to-dos and events finish. A failed search offers a retry. Editing the
query clears obsolete rows, and a change to the household refreshes the current search. Opening a
saved result keeps the search available for the return. Selecting Household again clears it.
The plus opens creation directly (16).

**Back through related pages.** Open a furnace from search, then open its heating company.
Back returns to the furnace. Back again restores the search. Following the company’s link to
the same furnace returns to that earlier page in one step. Canceling an edit leaves the page
in place. If Undo or a household refresh removes a record, Back skips its ID and keeps other
visited pages, including a linked item still on screen. Moving a record to **No longer here**
keeps it available. Another record with the same name has its own page.

Android keeps the query, scroll position and area disclosures for the current membership.
On Mac, the toolbar Back button and **⌘[** follow the same path. Returning to results focuses
search and brings the selected record into view when it still matches. The Mac keeps up to
32 visited records in memory. A link into Household from elsewhere starts a fresh path.

Family who don’t live here and the folding No longer here group follow when applicable. The latter opens
the first time something leaves. **More questions** offers all open questions on demand.
Household searches include equipment makes, models,
appliance locations, filter locations, air and water filter sizes or codes, vehicle cabin and engine
filter codes, insurance types and provider specialties. A filter match on an appliance includes
the unit’s room when known. “Basement filter” can also find a unit by the filter’s own location.
“Filters”, “HVAC filter”, “filter size”, “washing machine” and “medical insurance” work with the
corresponding saved details or kinds. “Honda insurance” finds the insurer linked to the Honda,
even if the family named the car Bluebird. A linked match names its subject. Multiple matching
providers stay separate. Choosing one opens its page without changing the links.
“Jo health insurance” requires a current link to Jo and health coverage. A practitioner called
Jo does not qualify. A year can distinguish two vehicles of the same model. An item and its room
work in either order, including the parenthesized form from a saved page.
A fridge explicitly without a water filter and an electric vehicle keep their prior details for
correction but omit the corresponding filter from search and shopping. A provider
can show its explicit specialty or coverage beside its name. Shared screens omit these extra labels.
Search insurance by carrier, coverage or a linked person or vehicle. Plan names and policy
numbers stay out of general search. When two provider pages have the same label and the
open page has one linked subject, its Ask question can include that subject. For example,
“Rivera Mutual (Car insurance, Bluebird)” distinguishes the policy from Silver’s.

### 15. A page

A page is pushed from Home, search, an event, a to-do or another page, as drawn in `site/page-mock.html`. It is
read first and changed by tapping. Its bar has Back and **Edit**, and for a person on a grown-up's phone **•••**
with **Put two people together…**, for someone added twice: choosing the other makes the two one page. The name
appears in the bar once it has scrolled under.

The page, **Edit** and **Add a detail** use the same groups on iPhone, iPad, Android and Mac.
A group appears only when it has something to show or offer. Each kind supplies its own fields,
jobs and shortcuts. The groups answer the same questions across the household.

| Family question | Where to look | Examples |
|---|---|---|
| Which one is this? | Name and summary, then **Details** or **About Biscuit** | Make, model, room, breed |
| Who can help, and what do they cover? | **Contact**, **Policy** and links between records | Vet’s phone, insured car, covered people |
| What do I need to know or buy? | **Specifications**, **Parts & supplies**, **Registration & inspection**, **Installation & warranty** or **Care & records** | Powertrain, filter size, renewal, installation estimate, microchip |
| What have we done, and what’s next? | **Maintenance** or **Care history**, then upcoming tasks and events | Oil interval, last change, next appointment |
| What else should we remember? | **Other details** and **Notes** | A custom label and value, or a dated note |

A newly linked provider or first recorded visit fills its existing section without changing
the section order. On wide pages the main column holds policy, supplies, work or care,
upcoming commitments and notes. Contact, links and grouped facts sit alongside them.

**The header** uses a blurred version of the picture as its background.

1. the picture, 112 pt, ringed in paper; tapping it opens the face tray;
2. "Biscuit" in Gloock, Display;
3. one plain line in ink 2, made only from what's recorded, never with he or she: "Cocker spaniel, 4 years old."
   for a pet; "41. Turns 42 on August 14." for a grown-up, "9 years old. Turns 10 on March 3." for a child,
   "Birthday March 3." with no year, "Doesn't live here." when that's said; "2019 Honda Pilot. Plate 7KLM204."
   for a car; "Carrier, in the basement. Put in between 2016 and 2021." for something at home; "Biscuit's vet."
   for someone who helps (their line of work with nobody yet);
4. "Also called the dog", when it has other names.

**The next thing** shows the soonest to-do about the item or event for it, with the calendar’s
color. A repeating to-do has a bar for each week or month of its gap, filled as time passes
since it was last done. Ticking it fills the check, resets the bars and shows the next time
with **Undo**.

On a current appliance or provider page the answers come first. On a phone, a smaller picture
sits beside the name when there is room and stacks above it at large text sizes. The appliance’s
part and linked service provider, or the provider’s contact details and linked subjects, come
before the next task or event. In two columns, the part leads the main column and the contact
and links are in the supporting column. The next commitment stays visible in the main column.

On a current person or pet, **Who looks after** shows each provider once with their jobs.
A grown-up on a personal device sees the main phone number from that provider’s record.
Open the provider for calling, after-hours numbers and corrections. A pet’s food and care
links come before the agenda. **Choose a provider** shows likely practices first, keeps
the rest searchable and offers **Add a new provider**. Nothing is linked until confirmed.
Practices and services with no main phone offer that correction first. Contact rows put
the main, after-hours and outage numbers before email and other fields.

An insurer’s **Policy** groups coverage, plan name, the masked policy or member number
and the renewal date. A year or a month stays that precise. **Contact** follows with support,
claims and roadside numbers first. Wide pages put **Policy** in the main column beside
**Contact** and the covered records. An active insurer offers one shortcut at a time.
**Choose coverage** comes first, then **Add policy number**, then **Add support number**
if neither support nor claims has a number. Each single-field correction offers **Undo**.

The policy number uses the provider’s protected account field. Search omits it. A tap uses the
device’s existing account unlock, then shows the number and a **Change** button on editable
pages. On a phone without a passcode or screen lock, the existing reveal works without a prompt.
Tap the number again to hide it. Leaving the page or app or receiving a changed number hides it
again. Leaving the app while editing a saved number locks the field until **Unlock to continue**.
The row menu offers no Copy action for this field.

On a current car or motorcycle, the linked insurer and mechanic come first, followed by
maintenance, filters and the next commitment. Wide layouts put the contacts alongside the work.
If a car is missing a make, model or year, the first unknown field has a shortcut below the name.
Make and model editors use the offline catalog and allow custom text. The model list favors the
saved model and models offered in the saved year. The full list stays available. A single-field
edit keeps the other answers and offers **Undo**. On iPhone and iPad, **All records** sits by
the vehicle’s Maintenance heading when there is more history. At accessibility text sizes,
linked names take the space of the small portraits while navigation and link controls remain
available.

**Then, each section only when it has something (or something to add):**

- **Supplies** appear by name on a grown-up’s current item page. A furnace
  or air conditioner offers **Add filter size** even if nothing is known yet. A fridge can start
  with just a positive answer or the filter’s location. A saved filter, replaceable alarm battery
  or pet food shows the value to tap and correct. On a fridge, furnace or air conditioner, the
  filter’s own location can be added or edited separately from the unit’s room. **Add filter
  location** works even before the size or code is known. **Filter location**
  labels that value even after saving. Room, filter location and air filter size each offer
  relevant offline choices and accept custom text. Editing one leaves the others alone. **Undo**
  reverts the correction. A part and its location shown here are omitted from Details, including
  in the supporting column. Copy and attribution remain available for saved values. For replaceable
  parts, the most recent matching job supplies **Last changed** with the precision recorded.
  **Log change** selects that job in a fresh visit with no date, notes, mileage or to-do selected.
  A later unrelated repair has no effect on this line. A car’s cabin and engine filters are
  separate choices. On current pages with a maintenance or care history section, existing
  provider links appear before the work history, or at the top of the supporting column on
  wider layouts. A new provider still requires an explicit link.
- **Coming up** (for a person, **What's on for Nora**): the three after the next thing, each with its leaf and its
  calendar's rule, a to-do with its leaf and then its check in the rule's place, then **See all 4**. A to-do's line
  is its when and who's doing it, two facts: "By December 1 · Jo", "Was due Monday · Jo". A person's own birthday is there however far off,
  from their birthday: "Nora's birthday", "Turns 10", the only yellow on the page (a gold rule, sun pale behind the
  title).
- **Who looks after Biscuit** (**Who helps with the furnace** for a car or something at home): each with its
  picture and what they do ("Vet and groomer"). Tap to open the provider or use **Choose a provider** to link another.
  On the provider’s page, **Looks after** lists the linked records. Use **Link people or items** to add more.
- **Contact** shows the main phone first, followed by any numbers specific to the job, such as
  after-hours or outage reporting. Then come Email, Website, Address with a small map, Account ("•••• 4471", shown
  after Face ID), each a label over its value with what a tap does at the right (call, write, Safari, Maps); then
  **Add a detail**. An account number is the only thing on any page hidden until unlocked; a VIN or a serial number
  shows as it is. The map is drawn until it's tapped; only then is the address alone looked up and shown on a
  map. Nothing is searched without a tap.
- **Details** and the other fact groups show known values only. **Add a detail** offers the
  remaining fields for this kind under their usual headings, then **Something else**. Custom
  fields appear under **Other details**. A part or interval featured in a dedicated section
  stays accessible there. When the section is unavailable, the saved fact remains in its group.
- **Oil change every** accepts days, weeks, months or years. Editing preserves the original
  count and unit. For vehicles with oil changes in their maintenance options, a saved **Oil change
  interval** appears in Maintenance, even before the first visit. Tapping it opens the detail
  editor on editable pages. Without a matching maintenance section it stays in the regular details.
  This preference is independent of the mileage on a visit and creates no task. Saving or
  removing the interval in the detail editor offers **Undo**.
- **Maintenance** on cars, motorcycles and appliances or **Care history** on pets shows up to three
  distinct recent jobs. On current cars and motorcycles, a place is reserved for the first record
  with an odometer reading in the store’s order, even if a newer job of the same kind has no reading.
  The reading stays with its own job, unit and date, including **Date unknown**. Dated records
  come before undated ones. Each row opens that exact record for editing when permitted. The
  vehicle’s logging controls follow the records. **All records** expands the rest.
  On iPhone, iPad, Android and Mac a grown-up
  can select several jobs from one visit, then give a year, month, day, vehicle odometer reading in
  miles or kilometres, or a short note. **Other** needs a note. Undo takes back the whole visit.
  Tapping a saved record changes or removes just that job. **Log again** starts a new visit with one
  previously recorded job selected. When a save was interrupted, the editor checks the
  original visit on this copy before opening another for the same item. **Finish**
  confirms a saved visit with its original Undo. **Retry visit** delivers the same
  visit and selected to-dos again when the result is uncertain. **Review visit**
  restores a refused draft for editing and asks for fresh to-do choices.
  Jobs with a **Log change** button on this page are omitted from
  **Log again**. Both start with the date, mileage and note empty. Work that no longer applies
  stays editable in history. A fridge explicitly marked as having no water filter omits water filter changes.
  A sealed smoke alarm omits battery replacement. The item determines the jobs offered.
  For example, a dishwasher keeps filter cleaning separate from spray arm cleaning. A washer
  offers a tub cycle, drain pump filter cleaning and hose replacement. A ventless dryer offers
  condenser cleaning and omits vent cleaning. A tankless heater offers descaling and omits
  tank work. An older general cleaning stays general, including in Ask's latest visit per job.
  After choosing the work and an exact day on a new visit, **Also mark done** offers eligible repeating
  to-dos about this item. Each starts off. Choosing one previews the next due date. Changing the day
  clears the choices. A month or year is enough for history alone. Saving marks only selected to-dos
  done on the day of the visit. Undo takes back those completions with the visit. On iPhone and
  iPad the visit confirmation and **Undo** sit with the logging controls so both **Log again**
  and the new visit remain accessible. Editing or removing
  an individual record later affects only history.
  The family screen omits this history. The personal view of a former item keeps it read-only.
- **Notes**, newest first, each with its writer's face, the date and the name ("October 3, Jo"), then **Add a
  note**.

**A thin page** has only a name and kind, like Gran just after being added. It shows the picture,
name and any useful summary. People and pets offer a provider link even with no contacts.
Birth date, phone where applicable and picture remain available from **Edit**.
A car offers the next missing make, model or year, with its picture and links still accessible.

An appliance summary uses the brand, model number and room when known, preserving leading zeros
in the model number. It omits a summary that would repeat its name. A missing part takes priority
on a page with a supplies card. Otherwise the page offers the first missing brand, model number
or room. For a custom appliance the room comes first so the family can place it in Kitchen.
The single-field brand and model editors offer **Undo** after a change.
A provider can prompt for coverage, specialty
or a phone number. The links section lets the family connect saved records. Notes still offers
**Add a note**.

**The bar at the foot**, in glass where the tab bar was: **Call** and **Message** when there's a phone number (a
person's or someone who helps'), **Directions** when someone who helps has an address, then **Ask about Biscuit**
("Ask" when the whole words don't fit), then **+**, a menu of **To-do about Biscuit**, **Note** and **Detail**. A
child's device and a page that's gone have no +; a gone page has no Call, Message or Directions.

**Ask about Biscuit** opens a new chat over or beside the page (19). The heading and removable
chip name the subject. When vehicles, appliances or providers share a name or kind, the
chip can include a room, vehicle description or specialty. The three starting questions cover saved details, linked records and
upcoming events or to-dos. A starting question uses the same subject as a typed or dictated
question. Removing the chip brings back the household questions. A chip in the answer that opens
a page or a day closes the sheet first. Closing the sheet returns to the page.

**Changing.** Tapping a detail opens a small sheet with that one value and its control (taps for a choice, the
calendar or birthday wheels for a date, a field for words), **Save** at the top right, and under the control a line
in Small ink 2 saying who set it and when: "Set by Jo on November 3", for every detail, the family's own included.
A long press on someone who looks after it, or a note, offers **Remove**.

On iOS a car’s Make, Model and Year open directly to tiles with manual entry. Missing choices have
shortcuts on the page. Registration opens the month and year with a preview of the existing renewal
to-do. Editing one saved field keeps the others, including an unlisted year. Electric is an explicit
powertrain choice. It hides unfilled engine oil and engine filter prompts and keeps existing records.
The iOS detail chooser separates basic fields from those specific to the kind. Claims, roadside,
after-hours and outage numbers have the same Call action as the primary phone. A saved pet
can open the vet or groomer picker with that pet selected.

When Lists is enabled, **Add to list** opens the destinations for that particular supply. The family
chooses explicitly, even with just one list. Groceries is offered before the first list has
been made. Private lists are marked. A new list can be made here
and must still be selected. The list receives just the supply text. A changed part must be reviewed
again. An open item already on the list stays there once. Undo reverses a new addition. Shopping
never records a change of filter or battery, completes a task or creates a reminder. A sealed alarm
has no battery shopping action.

With no furnace or air conditioner, Home systems suggests equipment first. **Air filter** in the
area’s add menu or Add search offers an explicit choice of which unit to add. Once a compatible unit
exists, the area has an **Air filter** shortcut independent of suggestions. It opens a single unit’s
size editor directly. With several, choose by name and room. The size belongs to that appliance.
Save alone sets no schedule. On iPhone and iPad, **Save and set a reminder** saves
the size first, then opens a to-do with the unit and size filled in. Dismissing that sheet keeps the size.

**The birthday wheels** are the iPhone's wheels, as Contacts asks a birthday: month, day, and a year column with
"No year" first, then this year and back. The month and day start on today and the year on a likely one: this
year minus 8 for a child, minus 38 for a grown-up. Nothing is recorded that wasn't chosen: **Save** is grey until
the month or the day wheel is moved, and the year counts only once it has been moved too. At the largest text sizes
they become three menus (Month, Day, Year) side by side, still picked, never typed. **Edit** (16, "Changing it later") opens the whole page as a `Form`: the name, other
names ("Also called": "the dog"), the picture, every detail, and at its foot **No longer here…** (a person's:
**Moving out…**, see 20) and **Delete…**.

**No longer here…** opens a sheet: "Biscuit is no longer here", **When?** (the calendar picker, today chosen),
**Why?** as taps, the kind's own reasons, always in one order so a word sits in the same place for a car and an
appliance: **Sold**, **Given away**, **Replaced**, **Stopped using it** (**Stopped using them** for someone who
helps), **Moved out**, **Passed away**. An animal has Passed away and Given away; a car, Sold, Given away,
Replaced and Stopped using it; an appliance the same; someone who helps, Stopped using them and Replaced; a
person, Moved out and Passed away. Then **Move to No longer here** (sun). The page stays openable from Home's No
longer here, its history intact, with **Change when and why** under its summary, which reopens this sheet on what
was said. The note at the foot says "The Subaru moved to No longer here." with **Undo** and **See it under No
longer here**.

**Delete the furnace…**, in red at the foot of the page's Edit, below No longer here and apart from it, is for
something added by mistake. It asks once: "Delete the furnace?", "It was added by mistake, so it goes from every
phone, with its to-dos and what links to it." **Delete** (red) or **Cancel**. Then it's gone from every list,
page, search and Ask's lookups, and from No longer here, on every phone: its own to-dos go, a to-do or event about
it and something else stays without it, and its photos go from the phone. The form closes, its page leaves every
tab, and the note at the foot says "The furnace was deleted." with **Undo**. Someone whose phone is in the
household, and the one deleting, have no Delete (Someone moving out is theirs), and a child's device has none.
Deleting takes it out of the household, not out of the household's history (docs/schema.md, `entity`).

A page that's gone has its picture and wash greyed, "No longer here since October 3, 2026. Sold." under its line
with **Change when and why**, nothing coming up, and **Bring back** at its foot.

**The iPhone gives:** the back swipe, the inline title that appears as the name scrolls under the bar, Liquid Glass
for the bar, tap to call, Messages, Safari, Maps and its map, Face ID, context menus.

### 16. Adding to the home

**One sheet for each thing.** Picking comes before typing. A direct suggestion starts at the first
question still needed. Close or Cancel returns to the originating area. Within the add sheet, Back
revisits only screens that were opened. Choosing Honda Pilot from search opens Year and Back returns
to the same search results. Choosing Fridge in Kitchen opens Brand directly. Changing the window width
on Android keeps the same draft. Closing a vehicle review leaves it unsaved. Only an explicit save or
add action creates the record.

**After saving.** Starting in an area keeps that area open and reveals the new row. If the
item belongs elsewhere, the note names its destination and offers **Open**. Starting with the
general plus or a new choice in Household search opens the saved page. Back returns to the
board or search that opened it. The save note offers **Undo**. Opening a saved match directly
creates nothing.

**At the top of every step, the thing takes shape:** a 60 pt picture (its letter once it has a name, before that its
kind's symbol, before that an empty dashed ring; on the colour it will have on Home and its page, made with its id
as the sheet opens), its name in Gloock Title (before anything is said, an example such as "Paws & Claws"; with a
kind but no name, what it will be called: "Your plumber", "The furnace", "The car"), and under it every answer that
will be saved, each as a chip ("Vet", "Biscuit", "How to reach them", "7KLM204", "Renews March 2027"). A chip's tap
goes back to its step, and what was said after it stays said, its chips too, unless the new answer makes it no
longer fit (a new make lets go of the model and year; a dishwasher lets go of a furnace's filter and of a brand
that doesn't make dishwashers), and then it's gone, chip and all.

**Already saved as.** A matching kind and name shows the saved name and summary. The family
decides whether the match is the same item.
**Open existing** closes the sheet and opens that item. **Add another** allows a separate record
for this match. Both early and final saves wait for that decision. Different known insurance
types at the same company are separate policies.

**Typing is never a dead end.** Every field opened by Other or Something else has a way back to the choices: **Back
to the makes**, **Back to the models**, **Back to the brands**, **Back to the list**.

**Save now** adds what’s known on optional steps. A common appliance or a car can start with
just its kind. A provider needs a name and a custom item needs its own name. Confirm typed choices
with **Next** or **Use year**. **Next**, **Skip** and **Review** only change the draft. On a step
where the main button already saves or links, that is the only save action.

**Leaving the sheet.** Back within the steps keeps the answers. An untouched sheet closes
immediately. Closing a changed draft offers **Keep editing** and **Discard**. This includes
pulling down the iOS sheet, pressing Escape on Mac and returning from a changed draft to Add
search. A search result’s preset choices alone don’t trigger the prompt. Keeping the draft restores
the picker and its answers. Discarding it returns to the same search results.
A failed add keeps the answers and retrying uses the same command ID. A new sheet gets a fresh ID.

**Adding.** `+` opens the sheet titled "Add to Household" on iOS with a search field, "Add a vet, a car, the fridge…", and under
it, before anything is typed, five rows: **Someone who helps** ("A vet, a plumber, the internet"), **A car or bike**
("Or a boat, a trailer"), **Something at home** ("The furnace, the fridge, smoke alarms"), **A pet**, **Someone**
("In the family, at home or not"). After the local lookup, **Saved** offers up to three current
matches in the same order as Household. Tap a match to open its page. **Add new** offers kinds
by their names or other words. For example, “daycare” finds Childcare, “wifi” finds Internet,
“boiler” offers a custom Boiler and “hvac” finds equipment and Heating and cooling. When a kind of help is found, **Or go straight to** offers **Search Apple Maps
for "vet"** ("Your words go to Apple") and **Choose one from Contacts**. If no kind matches, a person can still use the typed
name for something at home or someone who helps, even when a saved record has the same name. A pet, someone, a car or something at home opens the
form below, with the kind found already chosen.

**Someone who helps:**

| Step | Title | Content | Main button |
|---|---|---|---|
| What they do | Someone who helps | "What do they do?" Tiles, three across, each a symbol on its pastel over its word. **For the family:** Vet, Doctor, Dentist, School, Childcare, Groomer. **For the house:** Plumber, Electrician, Handyman, Heating and cooling, Mechanic, Cleaning, Landscaping. **Bills and cover:** Internet, Electricity, Gas, Water, Phone, Insurer. Then **Something else**. A tap moves on. | |
| Which one | the kind ("Vet") | **Saved in Household** offers practices doing this job, including pet clinics that can also groom. A suggestion such as **Choose Biscuit’s vet** carries the subject into the picker. New provider options follow the saved rows. | Choose a saved practice, use Contacts or business search, or type a name. Doctors, dentists and insurers have an optional specialty or coverage picker. |
| Who for | the kind | Only the subject of a specific suggestion starts selected. Choose several if appropriate. Where offered, **The whole household** is an explicit choice that stands alone. Mechanics offer vehicles, vets and groomers offer pets. Plumbers, electricians, handymen and heating and cooling providers show equipment first. The confirmation shows existing links for this job and previews new ones separately. | **Link provider** requires at least one new link. A new insurer, doctor or dentist offers **Save** even without a selection. Other jobs offer **Save now** and a way to continue with **Next** or **Skip**. |
| How to reach them | the kind | Name, Phone, Address, Website, Email, the source when picked from Contacts or Maps and an optional account number. An insurer labels the number **Policy or member number**. | **Add Paws & Claws** or the equivalent for this name. |

- **Insurance.** Pick a type for company tiles, enter any name, or search for a company directly
  from Add. The bundled names work offline. Choosing a company implies no coverage. **Save company
  only** keeps just the company when no type or subject is selected. Health, dental, vision and life
  insurance offer people. Car insurance offers cars and motorcycles, pet insurance offers pets, and
  home and renters insurance offer the household. Changing type in the draft clears the previous
  selections and policy number. **Add policy or contact details** opens the optional contact step.
  When starting from a known type, a saved company with no type offers **Open to add insurance
  type**. Choose the type explicitly on its page, or start a separate policy in the picker.
  Saved policies show known types and linked subjects without displaying account numbers.
  The page also accepts a plan name, agent, office hours and renewal as a year, month or full date.
- **Medical and dental care.** A specialty such as pediatrician or orthodontist can start the flow
  from Add. A clinic name is enough to save. The family can pick patients now or later. The page
  accepts practice name and office hours, also available to vets. **Add contact details** opens the
  optional contact step.
- **Contacts** is the iPhone's own picker: no permission is asked, and Homefellow sees only the contact chosen. It
  brings the name as Contacts shows it (or the company's), the first phone, address, email and website.
- **Find a business** opens over the sheet: the search field, filled with the kind ("vet"), and before anything
  else, "What you type goes to Apple, to search, when you tap Search. Nothing else about your home does." and
  **Search**. Nothing is sent as the sheet opens or while typing: only the keyboard's Search key or **Search** sends
  the words. No place is given with them (that would need the phone's location), so results lean on where Apple
  guesses the phone is, and can be in the next town. Results show on a small map and as rows (the name, the
  address). A tap fills in the name, phone, address and website.
- **What Maps or a contact brought belongs to that name.** A different name typed afterwards lets go of its phone,
  address, website and email, so they never follow another name; the same name typed again keeps them. Nothing found: "Nothing
  found for "plumb"."; no connection: "Apple Maps can't be reached. Check the connection, or type a name instead."
- **One change.** The provider, everything said about it and who it looks after are saved together, so one Undo
  takes back the lot. One already here gains only who it looks after.
- **After adding,** the sheet closes and the note at the foot says "Added Paws & Claws" with **Undo**.

**A car or bike.** Each is drawn by its body style (a navy body with lit windows; cream with sun windows in dark
mode), so a dozen drawings cover every model; the drawing is its picture until one is chosen. The drawing follows
the model chosen and is never picked itself; a scooter has a drawing of its own, the same on every device.

| Step | Title | Content | Main button |
|---|---|---|---|
| What it is | A car or bike | "What is it?" Tiles two across, each a drawing over its word: Car, Motorcycle, Bicycle, Boat, Trailer, Something else. A boat, a trailer or something else is enough to reach Review. Under the tiles, "Have the car handy? Scan the VIN and the phone reads its make and year." and **Scan the VIN** | |
| The make | the kind ("Car") | "What make?" The twenty most common makes as name tiles, three across, then **All makes** (cars). **Don't know** (enough to add) and **Other** (a field, "As it's written on the car"). A bicycle's make is its last question | **Next**, while typing |
| All makes | All makes | Every make, A to Z, with "Search all makes". "Not here?" **Type it** | |
| The model | the make ("Honda") | "Which Honda?" On iOS, illustrated tiles with a search field for longer lists. Recent lines come first. **Don't know**. "Not here?" **Search more** says first: "This asks a public list of models online (NHTSA, the US road safety agency). It sends the make, "Honda", and nothing else." with **Search** and **Not now**; what it finds that the list hadn't comes at the end, "From the online list". **Type it**. A motorcycle is asked "What kind of Harley-Davidson?": Street, Touring, Sport, Cruiser, Off-road, Scooter | **Next**, while typing |
| The year | Year | Choose a year or type four digits. Continue without choosing a year or use **Save now** to finish. | **Use year** when typing on a phone or iPad, **Review** on Mac |
| Review | Review | Choose a suggested name such as “The Pilot” or give the vehicle a nickname. Plate, registration renewal and VIN are optional. | **Save** |

- **Registration renewal (optional)** starts collapsed. Opening it explains that choosing a month
  adds a to-do two weeks before the end of that month. The date controls offer this year and the
  next three years. An existing date outside that range stays visible. The core supplies the
  first eligible year for each month and previews the same renewal day used on Save. Choosing a
  month without a year selects its next occurrence. Choose the month again or
  use **Clear** to leave it out.
- On Mac, a car’s year starts empty unless already known. **Don’t know the year** proceeds without it.
  **Review** keeps a way back and **Save** adds the vehicle.
- **Scan the VIN** opens the camera's own live scanner, which finds the VIN as a barcode or as printed text and
  checks its check digit, so a misread isn't offered. It shows "2019 Honda" (the maker and the year come from the
  VIN itself, on the phone) and the VIN, with **Use this**. The model is then asked with "From the VIN: 2019 Honda.",
  and **Find the model online**, under "The VIN doesn't say the model on the phone. NHTSA, the US road safety agency,
  can: this sends it the VIN, and nothing else." Where the camera can't scan, the VIN is typed.
- **One change.** The car, everything said about it and its renewal to-do are saved together on Save,
  so one **Undo** takes back the lot. Home says "Added the Pilot" with **Undo**; an Undo that
  doesn't work says "That couldn't be undone." and offers it again.
- **The renewal follows the registration.** Changing the month in Edit or on its detail moves the to-do's day, in the
  same change; clearing it removes the to-do.

**Something at home.** Start with a brand or jump straight to **Room**, **Air filter** or
**Water filter** where applicable. A room alone is enough. The name can be changed to distinguish
two of the same kind. On Android, **Room** scrolls to the room picker on the same form.
The first room suggestion is Kitchen for a fridge, oven or dishwasher and Laundry room for a
washer or dryer. Nothing is selected automatically. A custom room can be typed instead.
The filter has its own location field, so the furnace can be in the basement while its filter is
in the hallway. Entering a location or code by itself leaves reminders off.

Dryer venting and water heater type are optional and editable later. Only choosing a tank
in setup offers a tank flush reminder. Changing that answer before saving clears the draft
reminder. No history or reminders are created by selecting an equipment type alone.

Solar panels, an inverter and a home battery have separate offline brand lists, with manual
entry and **Don’t know**. On iPhone, iPad and Mac
the brand leads straight to a review with optional age, location and label details. Android keeps
these on the same screen as the brand. Each can be saved with just its kind.

| Equipment | Optional quick answers | Suggested locations |
|---|---|---|
| Solar panels | Number of panels and system size in kW, entered independently | Roof, ground mount, carport, garage |
| Inverter | String, microinverter, hybrid or other | Garage, utility room, basement, outside |
| Home battery | Storage capacity in kWh | Garage, utility room, basement, outside |

A second tap clears a quick answer. A count must be a positive whole number when supplied. System
size and capacity keep the entered precision and decimal separator. Nothing estimates one value
from another. Any of the three can have just a monitoring app name. This is a household detail
and does not connect an account or start a reminder. On a saved page, one missing energy detail
at a time is offered beside the usual actions. Tapping a saved measurement opens the same choices
and manual field. The initial details and equipment save together with one Undo.

| Step | Title | Content | Main button |
|---|---|---|---|
| What it is | Something at home | "What is it?" **The house's systems**, two across: Furnace, Air conditioner, Water heater, Smoke alarms (one entry for all of them, with a count), Solar panels, Inverter, Home battery. **Appliances**, three across: Fridge, Dishwasher, Oven, Washer, Dryer. **Something else** opens a field, "The sump pump" | **Next**, while typing |
| The brand | the kind ("Furnace") | "What brand?" A short list for the kind as name tiles. **Don't know**, **Other** (a field, "Brand"). Another kind afterwards keeps the brand if the new kind's list has it, or if it was typed | **Next**, while typing |
| Installation | the kind | “How long ago was it installed?” **Under 5 years**, **5 to 10 years**, **More than 10**, **Don't know**. Skip this when only the manufacture date is known. A label photo can supply the model and serial number. | |
| Reminders | the kind | Choose a furnace or air conditioner filter size or type it. A fridge asks whether it has a water filter and offers an optional code. Smoke alarms ask for a count and battery type. Water heaters ask about fuel and tank type. Last-change questions follow the corresponding reminder switch. Each proposed to-do shows its first due date. | **Next** |
| Where it is | the kind | **Where is it?** Basement, Garage, Utility room, Kitchen, Attic, Closet, Outside, **Other** (typed, "Under the stairs"). **Model number**: **Take a photo of the label** (on a phone without a camera, **Choose a photo of the label**), or once taken, the model number picked and **Pick from the label again**; and either way, fields to type the model number and serial number. The to-dos again | **Add the furnace** |
| The label | The label | The photo, then "Which line is the model number?" "Tap it." and the label's lines as the phone reads them, each a row; then "And the serial number?" "If you like. It helps with a warranty claim." with **Skip**. A line's name ("MODEL") is left off what's kept | **Not on the label**, then **Use these** |

- Android offers **Save now** in the header for all appliance kinds on the details step.
  It uses the same validation and duplicate check as the button below the optional questions.
  Changing Android’s system text size keeps the step and saveable answers such as brand
  while the sheet is open. Sensitive fields such as the serial number stay out of saved state.
- **Installed** shows one value. The summary labels a range as an estimate. In 2026, choosing **Under 5 years** shows "2021 or later"
  and **5 to 10 years** shows "Between 2016 and 2021". A known year, month or day
  replaces the estimate. Editing it on the page or approving a correction in Ask saves
  the replacement and removes the estimate together. Undo restores the previous value.
  A single valid installation date saved as an extra detail by older versions appears
  here automatically. Conflicting custom dates remain available for review.
- **Filter details and reminders are independent.** On iPhone, iPad, Android and Mac, a fridge can start
  with just **Yes**, **No** or neither. Choosing **No** hides empty code and location prompts. A code
  saved earlier stays readable and editable, and iOS omits it from shopping suggestions while the answer is **No**.
  Changing the answer to **No** or clearing it during setup clears the draft code, filter location and reminder.
- **Remind me to change the filter** starts off. Turn it on to choose a repeat interval from 1 to 12
  months. The initial choice is 3 months for a furnace or air conditioner and 6 for a fridge. The to-do
  includes the size or code entered during setup. Turning the reminder off still saves the part.
- **A rough answer sets only the first due date.** For a three-month interval, changing the filter
  1 to 3 months ago makes it due in a month. With no known change date the first reminder is in a week.
  Each then repeats from when it’s ticked.
- Monthly alarm tests, yearly battery changes and yearly tank flushing have independent switches
  that start off. Selecting a sealed battery clears the battery reminder in the draft. Changing
  away from a tank clears the flush reminder. Returning to the prior type leaves those switches
  off. This does not change tasks the household already saved.
- **The label is read on the phone** (Apple's text recognition); nothing is sent, and nothing guesses which line is
  which: the person taps it. The photo is used for reading and isn't kept.
- The thing, its details and its to-dos are one change: one **Undo** takes back the lot.

**Someone or a pet** are added with a large sheet titled for what's being added
("New pet"):

1. **The name**, Onest 22, placeholder by kind: "Biscuit", "Gran";
2. **What kind**, as taps, in these words:

| Adding | Taps |
|---|---|
| Someone | **A grown-up**, **A child**; then **Lives here** (a switch, on) |
| A pet | **Dog**, **Cat**, **Bird**, **Fish**, **Rabbit**, **Something else** |

3. **The picture** (someone, a pet): the face tray's first row;
4. **More about Biscuit**, folded: the rest of the kind's fields in the order a person would give them (a pet:
   breed, born). "Dog" also offers microchip and rabies shot due;
5. **Add Biscuit** (sun), named for what's typed ("Add it" for a long name).

Only a name is needed, and a kind alone names a pet: with no name typed, tapping **Dog** names it "The dog" (shown
in the field as it will be saved); **Something else**, and a
person's kind, name nothing. Until there's a name the button is grey, and a line over it says what it still needs:
"Type a name, or tap what it is." (for someone: "Type their name to add them."); where the sheet is short of room
(an iPad on its side with the keyboard up) the line sits beside the button instead, so the foot doesn't cover the
taps. **If the name is already there,**
under any of its names, a line appears under the field: "Dr. Lee is already here." with **Open Dr. Lee** and **Add
another**. The typed details save in the same change as the person or pet. A photo can be retried
separately on Apple devices. General Add opens the saved page. Adding a pet inside Pets reveals
the new row there. Both show "Added" with **Undo**.

**Changing it later.** A page's **Edit** shows every field on one screen, like Contacts' edit: ✕ and ✓ in the bar,
the picture with **Change picture**, the name, **Also called** (each other name, and an Add row; names added or
removed here are saved with ✓, like the rest), the thing's own
fields under its kind ("The car", "The furnace", "About Biscuit", "How to reach them"; a car's Make and Model open
the same lists as adding, with a search and a way to type one), its typed details
("Keeping it going" for a car or something at home, "Papers and shots" for a pet). Something at home has one
**Installed** row: its rough age picked as when adding, with **A date…** for an exact one, which then stands in for
it. A car's **Registration renews** is a month and a year (this year's past months aren't offered) or Not said; a
new make or model also brings its drawing when the picture is a drawing, **Who helps with the Honda** (for
a provider, **Looks after**) with **Choose a provider** or **Link people or items**, and at the foot **No longer here…** and, in red,
**Delete the furnace…** (15). ✓ saves only what changed. All changed fields, the drawing, colour and alternate
names on the form share one save and one Undo. A failed save leaves the draft open.
If another edit has changed the record, reopen it and review the latest values before
saving again. Single-detail editors use the same check. Notes track their own edits.
Their date, text and **Private** switch always save together. Each maintenance or
care record has its own check so adding another visit leaves the current correction usable.
When a guided answer splits a provider’s name and place, the address and link save
together. A different saved address must be reviewed on the provider’s page.

Each choice uses that field’s options, including coverage and fuel. Yes or no questions
in Edit also offer **Not said**. A single unanswered detail needs an explicit answer to save.
A birthday needs a month and day. A pet’s birth date, installation or policy renewal can
start with a year alone. Renewal years include the next ten years. An unfinished date
in Add or Edit must be completed or cleared before saving. On iPhone and iPad the
whole date row opens the wheels and puts away the keyboard. Android places the date
controls on separate lines when space or text size requires it.

On Android, closing a changed Edit form or leaving it for a picture, provider link or
move-out asks whether to discard the draft. **Keep editing** stays in the form. An
unchanged form closes directly.

### 17. Who looks after what

**From a person, pet, appliance or vehicle**, use **Choose a provider** or **Add someone else**.
Search the saved providers or use **Add a new provider**. Doctors and dentists appear first
for people, vets and groomers for pets. Confirm the job under **Provider role**. The provider’s
main job is the starting choice. Paws & Claws can be chosen twice, once as vet and once as groomer.

**From a provider’s page**, **Link people or items** opens the picker. Search uses names, kinds
and the details shown under each name. Try “attic furnace”, “2019 Pilot” or a specialty. Search
keeps existing selections. **Clear search** shows the selection count and restores the full
list. **The whole household** replaces individual selections, and choosing an individual clears
that option. Use the main job or **Change role**. Back restores the search and checked rows.
The saved provider page shows the room or vehicle information alongside the role. One save
links the selections together. **Undo** removes only the links added by that save.

On an insurer with only insurance links or no links yet, **Who or what is covered** shows
explicit links. **Link to policy** starts with the same choices as adding that type of insurance
and omits records already linked. **Show all records** opens the full picker, including other
jobs. A company with several jobs keeps the general **Looks after** list. Covered vehicles show
their saved description, such as “Honda Pilot”.

Biscuit’s page then lists “Paws & Claws, vet and groomer”, and Paws & Claws’ page lists
“Biscuit, vet and groomer”. The menu beside each row offers a separate removal action for each
job. **Remove groomer link** leaves the vet link, the practice and its other patients intact.
**Undo** restores that one link. Editing controls are hidden on read-only pages.

### 18. Home's questions

**More questions** opens the available questions together. They stay off the main board so that
an area suggestion and a question about the same provider don’t compete. Answer in any order
or close the sheet without answering. Each answer fills in the same records as adding by hand.
A provider answer can be undone. A name typed with a place (“Dr Okafor at Fernhill Vets”) offers
to split the name and address or save the entry whole.

A question is asked only when it applies and isn't already answered. In order:

| # | The question | The answers | What it fills in |
|---|---|---|---|
| 1 | Any pets? | Their names, one at a time; **No pets** | A pet for each name. No: the household has none. |
| 2 | Any cars or bikes? | Their names ("the Honda, Jo's bike"); **No cars or bikes** | A car or bike for each name. No: none. |
| 3 | Who's Biscuit's vet? | The providers already there as taps, a field for a new one; **No vet** | Biscuit uses them as vet (with several pets, which ones is asked) |
| 4 | Who's Biscuit's groomer? | As in 3; **No groomer** | Biscuit uses them as groomer (with several pets, which ones is asked) |
| 5 | Who's Eli and Nora's dentist? | As in 3; **No dentist yet** | Each child uses them as dentist |
| 6 | Who's Eli and Nora's doctor? | As in 3; **No doctor yet** | Each child uses them as doctor |
| 7 | Where do Eli and Nora go to school? | As in 3; **Not at school** | Each child uses them as school |
| 8 | Who's your internet with? | A field, placeholder "Company name"; **We don't have it** | A provider, internet, for the whole household |
| 9 | Who looks after the yard? | As in 3; **We do it** | A provider, landscaping, for the whole household |
| 10 | Who's your electricity with? | As in 3; **Not sure** | A provider, electricity, for the whole household |
| 11 | Who helps with cleaning? | As in 3; **We do it** | A provider, cleaning, for the whole household |
| 12 | Who insures the Honda? | As in 3; **Not sure** | The Honda uses them as insurer |
| 13 | Who services the Honda? | As in 3; **No one regular** | The Honda uses them as mechanic |

Guided provider questions name only those still missing a link. When there are several children,
pets or vehicles, the chips let the family choose which of the remaining names to link. If Eli already
has a dentist, choosing one for Nora leaves Eli’s link alone. Grooming suggestions skip pets known to
be neither dogs nor cats. Car insurance and mechanic questions skip vehicles known to be neither cars
nor motorcycles. A household-wide **No** or **Don’t ask again** still applies to the whole question.

**Not sure** puts away the electricity or car insurance question on this device. It leaves the
household’s answer open. If another person updates a provider while a name is being typed, the card
keeps the choices that still apply. A new name needs a tap to include it. If the question changed
before an answer reached the household, review the updated question before saving.

### 19. Ask

**Choosing the right record.** Two visible lists called Groceries require a
choice in Lists. Dropping the name later in the same turn cannot bypass
that choice. When “Feed Biscuit” names both a task and a chore, Ask needs
the family to choose before it prepares a card. The chore card shows the
child and the stars at stake. For a provider who does several jobs, the
card specifies the job and who it serves.

**What happened and what was ticked.** A grooming visit can appear beside
an unticked reminder. The visit supplies the recorded date and the reminder
keeps its own schedule. A page and a lookup about the last visit each have
a place in the trail. When asked about “parents”, Ask needs the family's
names for them. An adult role alone says nothing about parentage.

**The first time.** Ask opens on the chat. The app selects a model for the device's memory. Once a phone
or tablet joins a household, its recommended model downloads on Wi-Fi if it fits the automatic download limit.
A question asked meanwhile waits for it, and one quiet line in ink 2 in the chat says where it stands.
Where Ask runs, a computer at home and **How Ask works** are in Settings, Ask uses (20).

On mobile data it waits: "Waiting for Wi-Fi to get Ask ready", with **Use mobile data** (plain); a Mac, which has
no mobile data, says "Waiting for a connection" with no button (On a Mac). Downloading, the
line has the amounts ("Getting Ask ready… 220 MB of 535 MB", whole MB and GB to one place). It carries on with the
app closed and picks up where it stopped. There's no Cancel: turning **Keep Ask ready on this iPhone** off in Ask
uses stops a download under way and keeps what came. When it's done: "Checking the download…", then the waiting
question is answered.

| What happened | It says | Buttons |
|---|---|---|
| The download stopped | "Paused. It carries on by itself." | none |
| Not enough space (a download it started, or one started by hand) | "Not enough room on this iPhone: free up 1.2 GB to get Ask ready." | none |
| The file didn't check out | "The download didn't come through whole. It'll start again." | none |

**A new chat** shows the family’s faces, a heading such as “Ask about the Riveras”, where the conversation
stays, a question field and up to three suggestions. The field moves to the bottom for the conversation.
Asking from a person’s or pet’s page keeps the context of that page. The suggestions cover the
calendar, to-dos and, when there is a pet, a question about that pet. The main Ask page keeps
unsent text in memory per conversation. Changing tabs or switching chats preserves it. Sending
a question leaves any newer typing alone.

**Voice mode** uses the same conversation. Listening, understanding, thinking and speaking each have a
different motion and a text label. The stage can show the question, lookups and a caption of the reply.
The full reply stays in the transcript. **Back to chat** switches views without ending the turn. Cancel
stops listening and Stop interrupts a response. Reduce Motion keeps the light still. Moving the app into
the background releases the microphone. These controls require the appropriate local voice assets.

At accessibility text sizes on iPhone the empty chat opens at its heading. The question field takes up to
two lines and then scrolls, keeping the suggestions reachable above the keyboard.

- **The person's words** sit at the right, in an ink bubble with cream text, its lower trailing corner tucked.
- **The trail** sits between the question and the answer: what Ask looked at, one chip a lookup, under "Looking"
  while it works and "Looked at" after. A chip comes as its lookup starts and **breathes** (a soft hairline, still
  with Reduce Motion) while it runs, then settles. It carries the thing's own face (Biscuit, the Honda), or
  `calendar` for days, `checklist` for to-dos, `clock.arrow.circlepath` for when something was last done,
  `magnifyingglass` for a search. Its words are the thing's name or the days as asked ("Biscuit", "This weekend",
  "To-dos about Biscuit"). A chip opens what it names, and lowers the keyboard. A lookup that **found nothing** stays
  as a quiet dashed chip in ink 3 that opens nothing ("Nothing on Sunday", "Nothing about “flu jab”", "No to-dos
  about Ivy"); For testing has "Show lookups that found nothing" (on) to try the trail without them. Past five chips
  it shows four and "+3", which unfolds.
- **While it works,** one line in ink 2 under the trail says what's happening, in plain words, never a number:
  "Getting ready…" (the first question after launch: "Waking up. The first answer takes a little longer."),
  "Reading about your home…", "Working out where to look…", "Looking at Biscuit's page…" or "Checking this
  weekend…" while a lookup runs, "Reading what it found…", "Thinking it over…". After 20 seconds a second line:
  "Still working. Small models take their time." Once words come, they are the state. The send button becomes
  **Stop**.
- **The answer** is plain Onest Item on the sheet, at the left, no bubble, under the trail. The latest three
  answers are always whole; a long one further back is folded to its first few lines, with **More**, and **Less**
  folds it again. Long-press it for **Copy** and **Ask again**.
- **When it can't find something,** it says so: "I couldn't find that in your home." It never fills a gap with a
  guess. An answer that ran too long or out of time says so in red, with **Try again** as an inline secondary capsule (Surfaces).
- **Changes appear as cards.** Each card shows what will change. Review it, edit supported details, confirm
  or cancel. With two or more pending changes in an answer, **Confirm all** saves them in order. If one fails,
  the remaining cards stay available for review. **Undo** reverses the whole card, including every item on it.
- **Repeating events** can only be changed as a whole series through Ask. The card shows when the series
  starts and says that the change applies to all occurrences.
- **Calendar events always need your approval.** Check the date, time and people on the card.
  The model can suggest a time you didn't give it. You can edit or cancel the proposal.
  For an all-day range, the card shows the last day on your calendar. If you edit **Ends**,
  enter the date just after that day. Nothing reaches the family calendar until you approve it.
- **Ask before every change** is the default on each personal device. **Auto-apply additions** lets Ask save
  eligible items such as groceries straight away with Undo. Edits and removals always need confirmation.
  If two pets, vehicles, appliances or providers share a kind, you review
  new details, notes and links to those records too. When a lookup
  has several equally good matches, Ask needs a reply before it can draft a change to any of
  those records. Family Screens have no write tools.
- **Stop** keeps the Undo cards for additions Ask has already saved and drops any unconfirmed drafts.
- **If the app is closed mid-answer,** the answer stops there, and opening it again shows "Stopped when
  Homefellow closed." with **Carry on**.

**The question box** is glass, as the iPhone's own: the field, placeholder "Ask about your home or your week"; at
its right the mic (`mic`) with nothing typed, send (`arrow.up`, an ink disc) once there's text, **Stop** while it
answers. Return starts a new line, as its key says; only the send button sends. While typing, **Hide keyboard**
(`chevron.down`) sits at its left.

**Out of the keyboard,** with no aiming: Hide keyboard, dragging the chat down (a short chat too), a tap anywhere in
the chat, sending, opening the chats, or tapping a chip.

**Asking out loud.** The mic turns speech into words on this iPhone only (Apple's on-device speech, with the
family's names as words to expect), which needs iOS 26; a phone that can't do that alone, or has an older iOS,
shows no mic. Listening, the words come live in
the field (the quick guess in ink 2, settled words in ink), a small level meter beside **Stop**, and **Cancel**
(`xmark`) at the left; "Getting speech ready…" while Apple's speech model comes down, once. Stop leaves the words in
the field to edit; nothing is sent by itself. Nothing is recorded or kept.

**Voice conversations** need the local speech runtime. Only builds with it offer the voice pack, spoken
turns and hands-free listening, including on Family Screens. Settings lets people remove earlier downloads
in either build. System dictation works independently, and Android can still read typed answers aloud with
its system speech engine.

**The toolbar:** **Chats** (`clock.arrow.circlepath`, a history) at the left opens the drawer; a compose button at
the right starts a new chat. No title: the chat is the page. **New chat** shows only when there's something to
start over from: in an empty chat it isn't there at all, never a dimmed glyph that looks broken. The same in the
drawer and on every platform.

**The chats drawer** slides in from the leading edge over about 85% of the chat (fading in with Reduce Motion); the
chat behind dims and shifts a little, and the tab bar stays. It opens from Chats or a swipe in from the left edge,
and closes with a tap on the chat, a swipe back, or Escape; opening it lowers the keyboard. In it: **New chat**, a
search of the chats' titles and questions (the iPhone's own search field, with its clear button and Cancel, which
clears it and lowers the keyboard; closing the drawer clears it too), the chats grouped Today, Yesterday, Earlier this week and Earlier, each
with its title, the faces of who and what it was about (from its own chips) and when it was last asked (the time,
the weekday, or the day); swipe or long-press to delete. At its foot: "Chats stay on this iPhone." and "Ask runs on
this iPhone", which opens Ask uses. With no chats yet there is nothing to search: in place of the field and the
list, one quiet line in the middle, "No chats yet.", under a chat symbol in ink 3; the same in a large screen's chats
column. "Chats stay on this iPhone." is said once on a screen: beside an empty chat that says it, the column's foot
doesn't. On every width the empty chat's welcome and questions stand together, centred above the question box,
which stays at the foot, where it will be once the chat begins.

**Showing Ask's working** (For testing): the line gets its numbers ("Thinking… 412 tokens", "Reading your home's
details… 45%"), each chip a line with its lookup, arguments, time and rows, and under each answer the model, where
the time went, and **Copy the workings** (also on the long-press), which copies the whole trace for a bug report.
Off, none of it is drawn.

**Pointing it at another model** is in Settings (20).

**Ask through Home hub.** In a household with an always-on home hub, and only once this phone knows its **Home hub
address** (`http://`, `https://` or `iroh://`, 20), Ask uses offers one more switch, **Ask through Home hub**
("Leaves questions with your Home hub so they finish even when you put this iPhone down or head out."; this iPad, this
Mac, this phone), off until someone turns it on, kept on this phone alone (`hub.ask.enabled`). Without a hub, or
without its address here, there's no switch and nothing of it anywhere in Ask: phones are enough, and Ask answers as
above. With it on, a new chat is the hub's: each question is left with the hub (`hub_ask_start`, with this phone's
today and the chat's newest six earlier turns, each cut to 2000 characters), which answers it with the household's
own model and Ask's own lookups while the phone is locked, put away or out of the house. The moment the hub takes
it, the question waiting is kept on this phone (`hub.ask.pending`: its `job_id`, `question`, `hub_device_id` and
`started_at`), so coming back to Ask (from another tab, the background, or a closed app) asks after it again
(`hub_ask_poll`, about once a second and then every two, never past fifteen minutes) and shows the answer under its
trail. The trail is a chip for each lookup the hub ran, in the trail's own words ("The address book", "The
calendar", "To-dos"). While it waits: "Asking your home hub…", and after 20 seconds "Still working on it…"; **Stop**
stops waiting ("Stopped waiting for this one.", with **Try again**). Not reaching the hub is an ordinary wait, said
quietly, with the question still with the hub: "Can't reach your home hub right now. Your question is still with
it." A question the hub couldn't answer says so in red with **Try again** ("That took your home hub too long. Try
again.", "Your home hub couldn't answer that. Try again."). The answered turns are kept with it (the newest 20); the
pending question is let go once it's answered, fails, or a new chat starts. Under an empty chat: "Your questions go
to your home hub." A chat of this phone's opened from the drawer carries on here, as it began; a question left with
another hub than the household's is let go.

On Android the first personal membership to open an upgraded copy keeps the previous hub chat. Other members
and roles have separate chat histories on the device. Leaving that membership or switching to the Family Screen
stops waiting for its pending answer. Going back to the same person restores their answered turns.

**The iPhone gives:** the keyboard, glass, on-device speech, text selection and copy on answers, background
downloads.

### 20. Settings

A sheet from the household's picture, a `Form` in a navigation stack. **Done** at the top right. On a large screen
Settings fills the window as the system's split view, its sections in a sidebar and a page beside it, or is the Mac's
Settings window (The layouts).

**At the top:** the household's picture (the lit house) and "The Riveras", with "Sam, on this iPhone" under it.
Under that, on a grown-up's phone until the 24 words have been kept, the quiet banner "Keep your recovery code
somewhere safe." (6), which opens Recovery code.

| Section | Rows |
|---|---|
| The household | **Name** "The Riveras" (tap to change); **Time zone** "Central Time" (every zone, searchable); **Household apps** (turn optional apps like **Lists**, **Chores and stars**, **Address book** and **Photos** on or off for the household without deleting data — on mobile, Lists starts enabled and Chores and stars starts enabled when a child was added in setup); **Weather** (optional coarse town/city); **First day of the week**, **Sunday** or **Monday** |
| Calendars | **Connected calendars**, opens the calendars (below); **New events go to** "Family" (a menu) |
| People and devices | **Devices**; **People**: the household's people who live here, each with their face and role ("Grown-up", "Child"), then **Invite someone** and **Someone moving out** |
| Keeping it safe | **Recovery code** ("Not kept yet" in ink 2 until the words have been kept) |
| Reminders | **Reminders** (a switch); **Each morning at** "8:00 am" (a time picker) |
| Ask | **Ask uses** |
| About | Version (a test build says so: "0.1.0 (staging)"); **Last caught up** ("Today at 7:02 am", or "Not connected. Your changes will go out when you're back."); **Copy diagnostics**, which copies the version, the address this phone keeps up to date through, this phone's role, the devices it knows and when it last caught up, for a bug report; the licences: each of Ask's models with its maker and licence ("Homefellow Ask 0.8B, fine-tuned on Qwen3.5-0.8B by Alibaba Cloud. Apache License 2.0."), then the fonts ("Gloock, SIL Open Font License 1.1") |

About shows no address: the one a phone keeps up to date through is only in what Copy diagnostics copies, labelled
"Keeps up to date through". The licences are a page of their own on a phone and an iPad; on a Mac, whose Settings
window pushes nothing and never reads in a sheet, they are sections of About itself, each font's licence opening in
place.

The row is "Connected calendars" so it doesn't repeat its heading; the Mac's Settings window keeps its
**Calendars** tab. **People** shows who's here before anyone is invited or moves out; on a Mac it heads the Devices
tab.

A name or a setting that can't be saved says so in one line on its page, which stays open; nothing closes as if it
had worked.

**Calendars.**

- **From this iPhone:** each calendar this phone sends, with its colour dot, name, account ("iCloud") and
  "Read at 7:02 am", and a menu: **Everything**, **Only when I'm busy**, **Off**. Then **Add a calendar from this
  iPhone**, which lists the ones that are off; it is there only while one is (never a way in to an empty list), and
  with neither, the section isn't there.
- **From Jo's iPhone:** the calendars Jo's phone sends, each with how it shows ("Busy only"). These are Jo's to
  change, on her phone.
- **A calendar both phones have** shows under the phone that sends it, and on the other phone has **Keep it up to
  date from this iPhone** in its row's menu.
- **The footer:** "Each calendar comes from one phone, which keeps it up to date for everyone."
- **Without access:** the section says "Homefellow can't see your calendars." with **Open Settings**.
- **When the phone that sent a calendar has been removed,** the calendar's row on another phone that has it says
  "Sam's iPhone was removed." with **Keep it up to date from this iPhone**.

**Devices.** One list, a row for each, saying whose it is: "Sam's iPhone" ("This iPhone, Sam's"), "Jo's iPhone"
("Jo's"), "Eli's iPad" ("Eli's, a child's"), "The kitchen screen" ("Shared"), and, in a household that has one, its
always-on home hub ("Home hub", "Always-on Homefellow"), each with when it was last seen ("Here today", "Here 3 days
ago"). Above the list, **Set up a new phone of mine** ("Hold it next to this one: your home goes straight across."):
side by side, and the new phone becomes yours with no question. Then **Add a device side by side**, and, on a
tablet only, **Family screen on this iPad** (On or Off), which opens this device's own page. A household with no home hub (most, since phones are enough) sees no hub, no address and
no home library anywhere in Settings or Photos.

Every device joins the same way, side by side (7): the new one shows a code, this phone scans it, and asks **Whose
is this?** with the household's people as taps and **The household's, shared**. Choosing someone makes it theirs
(a grown-up's or a child's, by who they are); choosing shared asks its name ("The kitchen screen", "The hall
screen", "The family room screen") and says what a shared device can do. **Add** admits it.

**A device's page**, from its row: **Role** ("Shared by the household", "A grown-up's own" or "A child's own"),
**Shared by the household** (a switch, for a device that isn't a grown-up's: off makes it someone's, and it asks
whose it is), a shared device's **Name** (never saved empty), **Family screen** (on a shared device "Always on",
with no switch; on someone's own tablet a switch, off to start, the only way it's turned on; a phone or a Mac has
none), and while that's on: what it shows (each calendar's Everything, Busy only or Off, never more
than its phone shares; Chores and stars, Lists, To-dos due today; Never on a shared device), for a shared device what
it can do and the **Grown-ups' code** (four digits, twice, on the number pad, never shown again), and Resting and
night (Rests after, Night starts, Night ends). Then **Remove**, which asks first: "Remove Jo's iPhone? It will stop
getting anything new from the Riveras. What's on it already stays." (for a grown-up's phone, also "If you wrote
down the recovery words, they change. You can write the new ones down in Settings.") with **Remove Jo's iPhone**
(red) and **Cancel**; swiping left on a row gives the same question. Removing needs a connection; without one, the confirmation is
replaced by "Removing a phone needs a connection." Removing this iPhone leads to its removed
state (21). A child's device sees the list with no Remove, and the line "A grown-up can remove a phone."

A device that has a page is a row that opens it, with a chevron, on a Mac too (where **Open** is also in its
right-click menu, with **Remove**); never a column of buttons down the group's edge.

**The home hub's page**, from its row: "Always-on Homefellow", then, for a grown-up, **What
it can do**, four switches calling the core's `set_node_settings` one at a time, each off until a grown-up says:
**Lists** ("Can add to lists and tick them off"), **Calendars** ("Can keep subscribed calendars up to date"), **To-dos**
("Can add and tick to-dos") and **Home details** ("Can add details and notes"), with "It never removes anything."
Then **Home hub address** (`http://home.local:7420 or iroh://…`), "Where this iPhone finds the home hub: its address
at home, or its iroh:// address for when you're away. Kept on this iPhone only.": `http://` or `https://` on the
home network (or Tailscale), or the hub's `iroh://` address from its console's **Away from home**, which reaches it
from anywhere; typed or pasted, trimmed, `http://` put in front when it names no way in, and kept on this device
alone (`hub.address.<hub device id>` in the phone's own settings), never sent to the household. Anything else is
"That address doesn't look right. It starts with http://, https:// or iroh://.", and the hub not knowing this phone
yet is "The home hub doesn't know this iPhone yet. Try again in a moment." A child's phone can set the address but
not the switches; a phone that can't change anything (only looking) isn't offered the field; a family screen sets it
in its **Photo frame** sheet (22).
Then **Remove**, as for any device. The hub joins by itself; the apps only show it and say what it may write.

**Invite someone.** Titled "Invite someone", as on a Mac: "Who's it for?" with two taps: **A grown-up's phone**
and **A child's device**. Then the same screen as setup's invite (5): **Send a link**, **Show a code to scan**,
"It works once, for a day." Inviting needs a connection.

**Recovery code.** The page, called Recovery code, opens freely; Face ID (or Touch ID, or the passcode) is asked
each time words are shown or made. Words made and not yet kept come first, at the top, shown after Face ID as in 6.
With no code yet, the page says "No recovery code yet", "If every phone is lost, its 24 words bring your home back."
and **Make one**, which asks for Face ID, then makes it at once and shows the words as in 6. With a
code, it says "Your household has a recovery code." and who made it and when ("Sam made it on November 23."), then
"Making a new one stops the old
words working, for everyone: whoever keeps them will need the new ones." and **Make a new code**, which asks:
"Make a new recovery code? The old 24 words stop working, for everyone." with **Stop the old words, make new
ones** and **Cancel**, then asks for Face ID (or the passcode) and only then makes and shows the new words and
**I've kept them safe** (sun); not given, nothing changes and "Unlock to see the recovery code." offers **Unlock**.
Making one needs a connection. The page says where the household's key is kept on this device: "Its key is kept:
in this iPhone's keychain, and in iCloud Keychain if you use it" (on Android, on this phone only).

**Backups** shares the recovery page. About once a day an Apple device saves
to Homefellow in iCloud Drive. Android uses a folder the person chose.
**Save a backup** prepares a file by hand. **Bring in a backup** loads one.
The page explains that unconfirmed changes and photos are outside
the file. It warns before sharing a partial copy or a file of unknown coverage.
The previous automatic backup stays available while the next one is due.
The device checks the bytes in the destination file. Upload to the cloud and
a restore from there depend on the account and provider.
A child's device has no Recovery code.

**On a large screen,** Recovery code is grouped rows. A status group: "Made by Sam, November 30" and "Key kept in
this iPad's keychain", then **Show the recovery words**, which asks for Face ID and opens the words' sheet (on a
Mac, **Show words…** trails the status row). Backups: "Last backup yesterday, in iCloud Drive" (on Android, "Backup
folder: Google Drive", with a chevron), **Back up now** as an ink row, and **Bring in a backup…** with a chevron
(also in the Mac's File menu). **Make a new code…** sits alone in a group at the foot, in ink, and asks first.

**Someone moving out.** "Who's moving out?" with the grown-ups and children as faces. Choosing Jo shows "Jo is
moving out" and three steps, numbered because they happen in this order:

1. "Make a new recovery code", since Jo may know the old one;
2. "Remove Jo's phones": Jo's iPhone, each with a check, all checked;
3. "Mark Jo as not living here".

**Do all three** (sun) asks for Face ID or the passcode. Cancelling or
changing the current person stops the move. The app checks Jo’s devices
again before acting. If the first code was never registered, that must
succeed before removing anyone. Removing a grown-up’s device changes the
code again. Only the final 24 words appear, with **I've kept them safe**.
Jo's page then appears under "Family who don't live here". Needs a connection.

**A child's device.** Invited from Invite someone as a child's ("They'll see the family's week, to-dos and home,
and can add and tick things. They can't invite or remove phones."). On the child's device, setup is only joining
(7) with the children as answers. Its app works like a grown-up's, and its Settings has the same sections except
that there is no Invite someone, no Someone moving out and no Recovery code, Devices has no Remove, and
the household's name, time zone and first day of the week are shown with no way in. Nor can it change anyone's
role or whether they live here, a person's page has no Moving out, and no page has its + (To-do, Note, Detail).

**Ask uses.** First, **Where Ask runs**: **On this iPhone** ("A small model downloaded to this iPhone. Nothing
leaves it.") or **A computer at home** ("A model on your own computer, reached over your home network or a private
address."), one checked; laid out so another place (a private service) can join them. On this iPhone there's nothing
to pick: the model made for this iPhone's memory downloads by itself, and one section, **Ask's model**, says where it
stands in words ("Downloading…" over a progress bar, "Waiting for Wi-Fi.", "Ready. Your questions stay on this
iPhone."; downloading, the amounts too: "220 MB of 535 MB"), with "Keep Ask ready on this iPhone", which, turned
off, stops a download under way and keeps what came. Choosing **On this iPhone** again after a computer at home
uses the model here at once, or starts its download. A build with no download address offers only **A computer at
home**, and **How Ask works** says a model on this iPhone is coming. When a better model ships for this iPhone, it replaces the old one,
never sits beside it. Thinking stays as shipped (Short). At a computer at home: **Address**, placeholder "For example,
http://192.168.1.20:8080"; **Model**, placeholder "Model name"; a line saying what goes to it, naming the home's own
names ("Your question, the names of the people and things in your home (Eli, Jo, Nora, Sam and the rest), and what
Ask looks up…"); **Test** (sun). Test says "It answered in 1.2 s." or "Couldn't reach that address. Check it and try
again." With a home hub this phone knows the address of, **Ask through Home hub** (19). **How Ask works** is the last row of
Where Ask runs, beside the two ways it explains, a row with a chevron (no ellipsis): a page on the two ways, what kind
of computer and program a computer at home needs, and where to find its address. All of it is this iPhone's own, never shared with the household's other phones. For
testing (Settings → About → For testing → Ask's model): the models this iPhone can run, each with where it stands,
Thinking (Off, Short, Full) and Remove download.

**The iPhone gives:** `Form` and its sections, menus, the time picker, Face ID, swipe to remove, the Settings app
link.

### 21. When something isn't ordinary

**No signal.** Nothing changes on screen while the family looks around. When a change has been made and hasn't
gone out after 30 seconds, one line in Small ink 2 sits at the top of the sheet on Today and Home, with
`wifi.slash`: "Not connected. Your changes will go out when you're back." It goes when they've gone. Anything that
needs a connection (inviting, removing, a new recovery code, joining) says so at its button, in one line.

**Catching up.** Opening the app shows what was there, at once. If bringing in what's new takes more than two
seconds, the navigation bar's subtitle on Today says "Catching up…" until it's done. Nothing is covered, nothing
waits.

**A phone that was removed.** Full screen, the night painting with its windows dark:

- "This iPhone was removed from the Riveras." in Gloock;
- "What's on it stays. Nothing new will arrive.";
- **Join again with an invite** (sun);
- **Remove the Riveras from this iPhone** (plain red), which asks first: "Remove everything about the Riveras
  from this iPhone?" with **Remove** and **Cancel**.

The household's pages can still be read underneath, from **See what's here**.

**A phone restored from a backup.** Because Homefellow excludes both its local database (`Application Support/org.homefellow.app/` on Apple, `noBackupFilesDir` on Android) and device keys from OS backups, a restored device normally opens to setup (with iCloud Keychain recovery offered when available, plus 24 words, side-by-side transfer, or an invite). If a backup did carry a database without its keys, the app shows "This iPhone was restored from a backup." with **I have an invite** (sun), **Recover with 24 words**, and **Start fresh**.

**Recovering.** From **Use a recovery code** at 1: "Enter your recovery code", 24 numbered fields with the word
list's suggestions above the keyboard, and **Paste** for all 24 at once; nothing else is asked, and nothing counts
the words filled. Under the fields, **Attach a backup file (optional)**: a backup chosen there is loaded with the
same words right after recovering. **Recover** (sun). Then "Bringing in the Riveras' home…", then "Which one are
you?" as in 7.

| What happened | It says |
|---|---|
| The words don't open a household (typed wrong, or replaced by a newer code; the two can't be told apart) | "These words don't open a household. If someone made a new code, ask them for an invite." with **Try other words** and **I have an invite** |
| No connection | "Recovering needs a connection. Try again when you're online." |

The word that isn't in the list is underlined in error red as soon as the next field is reached.

**Calendar permission turned off.** The offer row on Today (8), the line in Settings' Calendars (20). The week
keeps what it had and says nothing alarming.

**An empty home.** The family portraits come first, followed by examples of what to save in
each area. See section 14.

**An empty day.** See 9: "Nothing on Thursday." and **Add to Thursday**. With no calendars connected, the agenda
says "Your week fills in when you connect your calendars." with **Connect calendars** (sun), once, in place of the
days.

**Something couldn't be saved.** This doesn't happen in ordinary use: everything is saved on the phone first. If
the phone's storage is full: "Your iPhone is out of space, so this wasn't saved." at the foot, with **OK**.

### 22. The family screen

An iPad or Android tablet can show the family screen. A shared Frame uses the same layout. The app
fills the display, hides the system bars and keeps the screen awake in the foreground. It uses the
household's clock.

**Today**, **Week** and **Month** are always available. **Chores** and **Lists** appear when allowed on
this screen. A tablet in Family Screen and a dedicated frame use the same navigation as a personal
tablet, with a 100 pt or dp rail in landscape and a dock below the content in portrait. **Apps** opens
only the allowed screen apps. A personal shortcut, badge or editing control never carries over.
Returning to personal use brings back the tablet’s own favorites.
If a grown-up hides the selected place, the screen closes its sheets, clears the filter and returns to Today.
Rest and night hide navigation. A tap wakes the screen to Today.

A person's tablet keeps that person's permissions. The screen layout on both shared and personal tablets
leaves out personal navigation, personal Ask, its microphone and the “Hey Homefellow” listener. The separate
**Say it** action in Lists still takes grocery dictation on supported devices.

**Becoming a screen.** On a tablet, **Make this a family screen** shows the night painting, short
instructions and the code for a grown-up to scan from Settings → Devices → Add a device side by side.
The code also has a text alternative. A failed connection replaces the code with a retry action. The
grown-up checks the matching digits and chooses who the device belongs to. A shared screen has no person.
A personal tablet can return to its own app layout. Joining brings in the family and Today, followed by
one-time guidance on keeping the display in Homefellow.

**Week, Month, Chores and Lists** each have a page heading, a clock and a raised reading surface.
A wide display also has room for the date. The personal tablet keeps its return control. Holding the
clock opens guidance for keeping the display on this screen.

**Today** uses the same board as a tablet (8), with larger type and a live clock. The core filters
events, to-dos and lists for this screen. A busy-only event says “Sam is busy” or “Busy” and gives
the time without the title or location. Opening an event shows the day by person. Tapping a to-do
asks **Who did it?** Chore taps and list checks use the same actions as the full chart and lists.
The grocery card opens the typing sheet and, where available, **Say it**. The Photos card only
uses pictures available to the frame. A tablet's personal photo library stays closed.

On a shared device a grown-up code is required to save layout changes and edit the local note.
Without a code those editing controls stay hidden. A personal tablet can return via **Back to the app**.

**Week**: seven days from today side by side (upright, one under another), each event's time, faces and title.
A tap on a day opens **the day by person**: a column for each grown-up and child even on a quiet day (so "who's
free at three" has an answer), an animal's only when something's for it, 7 am to 9 pm, each event a block in its
person's colour, one for several people across their columns, and the line for now.

**Month**: a full 7-column calendar grid for the month (respecting the household's week start, Sunday or Monday),
with previous/next month and Today controls, face filtering, colour-coded event pills in each day cell, and
**+ Add event** (when `events_edit` is not `off`). Tapping any day opens **the day by person**, where Homefellow-owned
events can be tapped to edit or remove. A cell gives event names a second line when it fits.
On crowded days it reserves room for the number of additional events.

On iPad and Android the editor opens the complete event. For a repeating event it shows the first date
and says that changes apply to the whole series. Changing the name keeps the times and people, including
anyone without a column on the screen. A stay that ends after midnight shows its end day. On a shared
device changes and removals still need a grown-up’s code. If another device edits the event in the
meantime, open it again to review the new details.

**Chores**: each child in their own column, eldest first, with their stars, their goal ("Movie night", "4 more")
filling with stars, and today's chores as tiles with a picture, the stars they earn and a round check. The
family's goal, if there is one, runs across the top ("A day at the zoo", "Everyone's stars: 25 of 60"). No ranking
and no streaks. A tick fills the check in the child's colour with a light success haptic, a few stars burst from it,
the count pops, and the
line at the foot says "Eli got 2 stars" with **Undo**. Undo, or a tap on the tick within five seconds, takes it
back; after that it asks for **a grown-up's code**. When a goal is reached, one moment: the child's face with the
ring of light, a few stars falling once, "Eli reached movie night", "20 stars. Jo or Sam will mark it given." and
**Back to chores**. The goal then says "Reached" with **Mark given**, which needs the code.

**A grown-up's code**: four dots and a keypad, "Taking back Eli's star needs a grown-up." or "Marking movie night
given needs a grown-up.", and "Or do it on Jo's or Sam's phone." The code is set on a phone and never shown.
Wrong: "That's not it."; after five wrong, how long to wait: "Too many tries. Try again in 45 seconds." With none
set: "No code is set yet. A grown-up sets one on their phone, in Settings, Devices." with **Close**. Someone's own
iPad asks no code: a tap acts as them, and a tick is recorded as theirs.

**Lists** shows each shared list and its count down the side in landscape and across the
top in portrait. The selected list has a keyboard button and, when supported, **Say it**.
A single scrolling row under **Often** offers up to six suggestions. Tap a suggestion to add
it or tap anywhere on an item to check it off. Items use one or two columns, depending on
the available width. The face beside each item shows who added it. A screen symbol marks
items added here. Expand **3 ticked off** and tap an item to put it back.

On iPadOS 26 and later, **Say it** listens on the iPad itself. Each pause adds one item
using the words as spoken. Older iPads have the keyboard button only. When typing, saved
items stay visible while entering the next one. Family Screen shows an “Added” check
only after saving. If typing fails to save, the field keeps the text.

**What a shared device can do**: tick chores, add and tick list things, and mark a to-do done with who did it. Adding
and changing Homefellow-owned events on the screen follows the screen's `events_edit` setting (configured on a phone
in Settings → Devices): **Off (view only)** for toddler-proof screens, **With a grown-up's code** (default), or
**Anyone** (anyone can add with 5-second Undo; changing or removing still asks for the grown-ups' code). With the
code, take a star back, mark a reward given, and add, change or remove events as configured. Everything else is a
person's. The shared interface hides private to-dos, notes, account numbers, VINs, codes,
history and Ask. The device still holds a [synced copy of the household](sync.md).
A personal device uses the selected person's access.

**Resting**: untouched for five minutes (or the screen's own time), it rests: the painting at the hour (or, when
photos are turned on for this device, a family photo frame), dimmed behind a soft scrim, with the time very large,
the date, optional current weather, and what's next today. **Photos from** says where the frame's photos come from:
**Photos on this iPad** (chosen from the tablet's own library, stored only on it, never uploaded); a household
**Frame** collection (26), whose photos the family picked from their phones, so a phones-only household has frames
too; or, when the household has a home hub this screen can reach, an album in the **Home library** ("Summer at the
lake · Home library"), fetched at screen size as each comes up. The choice is kept on the tablet
(`screen.frame.source`: `local`, `paintings`, `collection:<id>` or `hub:<album id>`). The cadence is 30 sec, 1 min,
3 min or 5 min, with shuffle. A choice that's no longer there (the collection removed, Photos turned off, the hub not
answering) falls back to the tablet's own photos, or the house paintings when it has none, so the calm clock always
has something behind it: until a frame's first photo is drawn (or when a home library photo can't be fetched), the
painting stays behind the clock, never a black screen, and a frame's photo whose proof hasn't reached the tablet yet
waits for the next rest. A choice no longer offered stays listed in **Photos from** while it's chosen, except a home
library album once the household has no home hub at all. The sheet says only the photos added there stay on the
tablet; a frame's come from the family's phones. The words move to another corner every three minutes and the places
bar goes, so nothing stays lit in one place on an OLED screen. A tap wakes it to Today.

**Night**: from 9 pm to 6:30 am (or the screen's own times), almost black (photos never show at night), a dim warm
clock, "Tomorrow is Thanksgiving" or "Tomorrow, Thursday, November 26" and what's on, moving every six minutes; the
brightness is lowered while it's dark. A tap wakes it to Today, dark and dim.

**Keep it on this screen**, once after joining and from a long press on the clock: "Homefellow keeps this iPad
awake while it's showing. To keep it from leaving Homefellow, use Guided Access, Apple's own lock for one app."
then three steps (turn on Guided Access in Accessibility with a passcode only the grown-ups know; set its Display
Auto-Lock to Never; press the top button, or the Home button, three times in Homefellow and tap Start), "To leave
it, press the same button three times and enter the passcode.", a **Photo frame** button for the resting screen's
photos (asking for the grown-ups' code on a shared screen when set): **Show photos while resting**, the cadence,
shuffle, **Photos from** (only when there's more than the tablet's own to choose from), and, in a household with a
home hub, its **Home hub address** for this screen; and **Done**. It closes when the screen rests, like the
screen's other sheets.

**The look**: the app's palette, Gloock for the day and a sheet's heading, Onest for everything read, sized for
the room (an event's title 28 pt on a 13" iPad sideways, never under 25 pt on an 11"), not following Dynamic Type.
Each person's colour is theirs: teal, violet, orange, blue, rose, brown, green, plum, red or slate, with a lighter
one in dark mode. Stars are gold. The sun is the main button, the mic, the ring of light and the just-added flash.
The screen's sheets are its own, large, over a navy scrim; a tap on the scrim closes them.

**Motion**: a tick, a star burst and the count's pop; the reward moment once; a sheet rising; the resting words
gliding over four seconds. Nothing loops while awake except the mic's ring while listening. Resting and night
redraw once a minute and do nothing between. Reduce Motion: no burst, no falling stars, the words move at once.

### 23. Lists

Lists holds things to get or pack, shared by the family, with no dates or reminders.
Open **Apps → Lists**, search for a list in Apps or go straight to Groceries from Today.

**Lists** opens with a large title and **Groceries** first, even when empty, followed by the
family's other lists by name, each with its picture, "7 to get" (or "Nothing to get"), under it the first of what's
to get, newest first, as one line in ink 2 ("Dog food, Bananas, Whipped cream": as many of the first four as fit
whole, ending at a whole thing, never a name broken or cut; the count above says how many there are),
and up to three small faces of the others who added things. Use **New list** in the toolbar to start a list.
New list is a grown-up's: a sheet with a
name ("Costco"), a picture (cart, basket, box, bag, gift, house, list), **Private** (a switch, off, "Never shown on a
family screen."), and **Add list** (sun). On iPhone the sheet opens large with the name field focused.
The action reads **Give it a name** until there is a name. The new list opens once the sheet has closed.
At accessibility text sizes the picture sits above the list name so the name can wrap. The open list also shows its full
name above the count, with a short title in the bar. If the list saves
but setting **Private** fails, the sheet warns that the list may appear on family screens. **Try again**
retries only the privacy change. **Open list** goes to the list as saved.

**A list** (pushed): its name as the large title, "7 to get", then the field "Add to Groceries" (the list's name as
written) with a mic. On iPhone **Add** takes the mic's place while typing. A short **Add** prompt fits
long names and accessibility text sizes. Below are the list's regulars as chips ("+ Bread"), the things ticked
off before that aren't on it now, the most often first. Then what's to get, newest first: a check, the words, and the
20 pt face of who added it when it wasn't you (a shared device's symbol when added on one); your own things have
no face. Tap “3 ticked off” to see completed items and put one back.
One horizontal row holds up to six suggestions on every device, skipping repeated names
and anything still visible in the list or its ticked section.

- **Drafts.** Today and Lists share the unfinished entry for the same list on a personal device.
  Entries stay in memory, separate for each list and apart from Family Screen. A failed entry
  returns to the field or appears with **Retry** if a new line has already been started.
  On an Android tablet the board scrolls above the keyboard while keeping the same columns.
- **Adding** the same thing again (“milk” for Milk) keeps it on the list or puts it back if ticked.
  On phones and tablets a haptic and the new row confirm the addition.
- On iPhone **Return** and **Add** both leave the keyboard ready for the next thing. Dragging the list or
  tapping **Hide keyboard** lowers it and keeps any unfinished words. If adding fails, the field gets the
  words back when it's still empty.
- **The mic** listens on the phone itself: "Listening. Each pause adds one thing.", then "Added peanut butter. Say
  the next thing." Each pause is one thing; the words are kept as said, never read for meaning. Stop ends it.
- **Ticking** saves immediately. Tap or click anywhere on a row to check it off.
  It stays struck briefly before moving to **Ticked off**. Tap the row there to put it back.
- **A long press** on a phone or tablet shows who added the item and when. Grown-ups can
  swipe left on either kind of row for **Edit** and **Remove**. A swipe alone never deletes.
  On Mac use the item's menu or right-click it. Adding, ticking and editing keep the
  screen clear. Removing and clearing offer **Undo**.
- **•••** (a grown-up's): **Clear ticked off** with Undo, **Edit list**
  (a sheet with the name, the picture and Private), **Keep off family screens** / **Show on family screens**
  (`list.private`, never Groceries — hides the list and its items on shared devices and whenever Family Screen mode
  is on), **Delete list** (asks first; never Groceries).
- Anyone can add and tick: a child's device and a shared device included. Making, renaming, toggling privacy, and
  removing are a grown-up's.

**On a tablet** the Lists entry opens the index and its selected list together. The chosen list is marked
in ink. On a Mac the index sits beside the selected list. **Delete list** happens at once, with **Undo**.

### 24. Chores

The children's chores with stars. They aren't to-dos: they come back on their days without a due date, earn stars,
and missing one costs nothing. They never crowd What needs you.

**The chart** opens from Apps or Today’s row of faces and shows "Chores" and the weekday. For each child, eldest first: their face
ringed in their colour, their name, "2 to do" or "All done today" and their stars; then today's chores, each with its
picture in a tile, its title, how often ("Every day", "Weekdays", "Mon, Wed, Fri", "Wednesdays") and its stars, or
once ticked "Done at 7:38 am" (", on the kitchen screen", ", ticked by Sam"), and a round check in the child's colour.
Then **Saving for**: each child's own reward and the family's ("Everyone's stars"), "16 of 20 stars. 4 more to go."
with its stars as a track (a bar past 20), "Reached. A grown-up marks it given." with **Mark given**, and **New
reward**. `+`: **New chore**, **New reward**. No ranking, no streaks.

Putting two people together keeps earned and spent stars in their original order. Other devices
may need an update to see the merge. If a tick would move and its earning cannot be verified,
the two people stay separate. Let your devices catch up, then review the chart. A tick the survivor already
has for the same chore and day stays in place.

At accessibility text sizes on iPhone the chart shows the star total below each child's name.
The chore's picture gives way to its title and the stars sit below the schedule.

- **Ticking** for a child says "Ticked for Nora" with **Undo**; on a child's own device "You got a star". A grown-up
  taps a tick to take the star back, asked first ("Take back Nora's star?" with when and where it was ticked).
- **A new chore**: a name, or one of the common chores (which fills in the name and its picture together); **For**:
  the children's faces; **How often**: **Every day**, **Some days**, **Once a week**, then the days; **Stars**: one to
  three; **Picture**; **Add chore** (sun). With no children yet, For says "Add children on Home first to assign
  chores."
- **A new reward**: a name; **Whose stars**: **One child's own** (then their face) or **Everyone's together**;
  **Stars to reach it** (10, 15, 20, 30, 40, 60); a picture; **Add reward**. It takes the place of the one they were
  saving for.
- **Stars** count towards both at once: the child's own, and the family's. Marking a reward given ("Movie night,
  given. Nora starts again.") starts that count again from zero; the other goes on.
- **A reward reached**: once, the child's face with the ring of light, a few stars falling, "Nora reached movie
  night", "20 stars. A grown-up marks it given." and **Back to chores**. The grown-ups' phones hear, from the
  background, whether Homefellow is open or not (13): "Nora reached movie night: 20 stars. Mark it given once it's
  happened."
- A child's device ticks; setting chores and rewards, giving them and taking stars back are a grown-up's.
- **Turning Chores off** (Settings, Household apps) closes an open chart and takes the chores off Today; nothing is
  deleted.

**On a large screen** Chores is a place of its own in the household apps group, with
the children side by side and Saving for under them (The layouts).

### 25. Address book

The family's addresses for holiday cards and invitations: one row per household ("The Miller Family", "Aunt
Sarah"), never needing someone in Home. A household app (Settings → Household apps, **Address book**), off for a new
household. It never shows on a family screen or a shared device: mailing addresses stay off the wall.

**Apps → Address book** opens the address book. Household also links to it after "Family who don't live
here". On a large screen, Address book (⌘8) has three columns with the sidebar, the
households and the household (The layouts). With nothing in it: "No households yet" in Onest Lead, with no full
stop (as Photos' "No collections yet"), and a bordered **Add a household**; **Import CSV…** is in the `+` menu
and the Mac's File menu.

**The list:** a search field (the name on the envelope, the greeting, who's in it, the street and apartment, city,
state or region, ZIP or postal code, phone, email and tags; not notes or the country), tag chips, **Missing an address**,
and the card year (last year, this year, next year). Each household shows its name, where they are ("Springfield,
IL") or what a card still needs ("Missing the ZIP code"), and the year's three toggles: **On the list**, **Sent**,
**Received**. Sent and Received take today's date when turned on and forget it when turned off; Sent also puts the
household on the list. Under the filters, the year in a line: "14 on the list · 2 missing an address · 9 sent · 5
received", or "Nobody on the list yet". On iPhone the search prompt reads **Search**. At accessibility text
sizes the page title fits in the navigation bar and the address filter reads **No address**. The three card toggles wrap to another line when needed,
both in the list and on a household's page. At accessibility sizes the household name wraps above its address.

**A household:** its name, greeting, who's in it, the address as it goes on an envelope, phone (a tap calls),
email (a tap starts an email), tags, "Address checked March 3, 2026", notes, the card year's three toggles (**On the
list**, **Sent**, **Received**, as on the list), each year's card ("On the list · Sent December 4 · Received
December 10"), and whom in Home it's for, when someone is. On a phone **Send address check** (**Share** on Android)
hands the share sheet the message; a Mac has **Copy address check** and **Copy address** instead. It's the
message that asks for their address: "Hi Alex & Priya, we're getting our holiday cards ready. Is this still the best
address for you? 12 Oak St, Springfield, IL 62704".

- **Adding and changing** (a grown-up's): **Add a household** opens a sheet with the name on the envelope (needed),
  greeting, who's in it, someone in Home it's for, street, apartment or suite, city, state or region, ZIP or postal
  code, country, phone, email, tags, when the address was checked (picked, never typed) and notes. **Remove** asks
  first; a removed household keeps its tags and cards, and a later import can bring it back.
- **Import CSV…** (a grown-up's): a CSV or tab-separated file from the Files picker, a Mac's open panel, or dropped on
  the Mac's list, read the same way on every app: as UTF-8 (a byte-order mark kept for the core to take off), else as
  UTF-16 when it starts with its mark, else as Windows Latin (`windows-1252`, how Excel on Windows saves a plain
  CSV), so "José" and curly quotes come through; a Mac reads it off the main thread. Before anything is saved, the preview says what it would do ("12 new · 3 to update · 40 already
  here · 1 removed before · 2 can't be added"), shows each column with the field it's read as in a menu ("Name on the
  envelope", "Street", "ZIP or postal code", or "Leave out"), and each row with what happens to it: what an update
  would change ("Changes street and tags"), or why one can't be added ("No name", "The same household as row 4"). Options: a tag for everyone, **Put everyone on the 2026 card
  list**, and, when the file has some, **Bring back removed households**. **Import** saves it, then "Added 12,
  updated 3". The same file again changes nothing.
- **Export CSV…** (anyone who can see it, a child's phone included): **Shutterfly**, **Minted**, **Avery labels
  (5160)** or **Everything** (every column, which imports back as it was), optionally only one tag, one year's card
  list, and **Only complete addresses**. The Mac saves the file where it's asked; a phone shares it
  (`address-book-shutterfly.csv`) or, on Android, saves it with the system's save screen.
- A child's device reads the address book and exports it; adding, changing, importing and the toggles are a
  grown-up's, and aren't offered there.

### 26. Photos

Photos the family picks together: "2026 holiday cards", the kitchen frame, last summer's lake trip. Sam and Jo each
add photos from their own phones and star the ones they love, and the most liked rise to the top. A household app
(Settings → Household apps, **Photos**), off for a new household.

**Apps → Photos** opens Photos. Household also links to it beside Address book.
On a large screen, Photos (⌘9) shows the collections and the open collection side by side (The layouts).

**The collections:** grouped as **Holiday cards**, **Collections** and **Frames**, each with its cover (its most liked
photo) and a line: "2026 · 12 photos · 9 likes". For a grown-up, a long press on one (a right-click on a Mac) offers
**Edit** and **Remove**. `+` (**New collection**) is a grown-up's: a title ("2026 holiday
cards"), what it's for (**Collection**, "Photos to pick from together."; **Holiday cards**, "The photos for this
year's card."; **Frame**, "Shown on the family screen."), the year (picked: none, last year, this year or next; a
holiday card starts on this year) and a note ("Pick by December 1"). Editing one, the sheet is titled with the
collection's name ("2026 holiday cards"), never "Edit". Nothing yet: "No collections yet", with
**Holiday cards** and **New collection** for a grown-up.

**A collection:** its kind, year and count as one line in ink 2 ("Holiday cards · 2026 · 12 of 60"), its note, then
its photos in a grid, **Most liked** (the core's order),
**Newest** or **Best shots**, and **Show**: **All photos**, **Group shots** (three faces or more), **With people** (one
or more) or **Scenery** (none), and **Hide similar shots** (the shots of one moment show as their best). Best shots and
Show look through the collection's proofs on that device alone, with the system's own face finder (Vision on an
iPhone, iPad or Mac; Android's own on Android; no download, nothing sent, no home hub): the faces in each, how good it looks (the system's aesthetics score, or how sharp and well
exposed it is where that can't run) and which are near copies of each other; "Looking through 18 of 64 photos…" while
it does, then "No group shots here" if none are. While Show narrows the grid, a line beside the order says how many
it shows: "4 of 12 photos". Each photo shows a star with how many like it; tapping the star likes it or stops
(shown at once, put back if it doesn't save). A photo kept in the photo library at home shows a house and "In the
photo library at home"; one still on its way from another phone shows "Catching up". Tapping a photo opens it large
with "Taken July 4, 2026", "Sam, Jo and Nora like this", "Picked by Jo", **Like** or **Liked**, and, for
a grown-up, **Take out** ("Taken out", with Undo). **Edit** and **Remove** (which asks first, then Undo) are a
grown-up's.

- **Add photos** (anyone's phone but a family screen's): the photo picker on an iPhone, iPad or Android, several at
  once; on a Mac a menu, **From Apple Photos…** (the system's photo picker, with Apple Photos' own people, places,
  favorites and years across iCloud Photos), **From files…** (an open panel, for Finder or a camera's card) and
  **Curate a folder…**, or photos dropped on the grid ("Drop to add"), "Adding 3 of 8…" while there are several. Each photo is made a small proof
  first: at most 2048 pixels on its long side, a JPEG of at most 900 KiB, turned the right way up, with none of the
  original's metadata (no place, no camera), and the day it was taken kept as the photo's own date. The original
  stays on the phone it came from. Then "Added 3 photos.", "That photo is here already", or, at 60, "This collection
  has 60 photos. Take one out to add another."
- **Curate a folder** (a Mac): a folder of photos (a trip's, or a camera card's with the folders inside it), chosen
  with **Choose a folder…** or dropped on "Drop a folder of photos here", or photos dropped one by one ("Photos dropped
  here"). The first 300 are looked through on the Mac alone, as Best shots does ("Lake trip · 64 photos", or "SD card ·
  the first 300 photos"), then shown **Best shots** or **Newest** (when each was taken, from its own record), with
  **All photos**, **Group shots**, **With people** or **Scenery** and **Hide similar shots**. A click chooses one, up to
  the room left ("Room for 4 more photos"); **Add 4 to 2026 holiday cards** makes each a proof like any photo added and
  saves them in one change. "No photos in that folder. Try another." for one with none.
- **Holiday card** (a holiday card collection): a banner with the year's card list from the address book, when
  that's on and offered ("18 on the 2026 card list · 2 missing an address", or "Nobody on the 2026 card list yet"),
  **Open address book**, and **Export card kit**.
- **Export card kit:** **Winning photos** (the most liked with a proof, up to six, chosen to begin with; tap to choose
  others), a **Greeting** ("Warm wishes from the Riveras"), and, when the address book is on, **Add the card list**:
  **Addresses for** Shutterfly, Minted, Avery labels (5160) or Everything, and **Only complete addresses**. The line
  under it says what's in it: "4 photos · 18 households". The kit is a folder, `card-kit-2026`, holding the photos in
  the order shown (`01-photo.jpg`, `02-photo.jpg`), `recipients-shutterfly-2026.csv` and
  `card-notes.txt` with the greeting. A Mac saves it in a folder it's asked for (`card-kit-2026 2` beside an earlier
  one) and shows it in Finder; an iPhone or iPad shares the files (to Files, AirDrop or a printing service's app);
  Android saves `card-kit-2026.zip` with the system's save screen, or shares the files. Once a Mac or Android has
  saved it, "Saved 4 photos and 18 households"; after a share sheet nothing more is said.
- **Home library** (only in a household with an always-on home hub, and only once this device knows its **Home hub
  address**, 20): a row under the collections, "Photos from the home hub", that opens the household's photo library
  kept on the hub (Immich), right here: **All photos** and each album ("Summer at the lake", "24 photos") as chips,
  the photos newest first in a grid, a starred one marked with a star. With a hub that knows its people, a chip for
  each named person ("Sam", "Jo", "Eli", "Nora"): tapping several shows the photos with all of them in them, tapping
  one again lets it go. **Any year** (this year and the five before) and **Favorites** narrow it too, and, when the hub
  lets its whole library be searched, a field, "Search photos (snow, beach…)", looks once typing settles or on Search;
  without that, the albums alone are searched and there's no field. A narrowed view comes 60 at a time with **Show
  more**, and **Clear filters** goes back to the album; "No photos match. Try fewer filters." when none do. A hub that
  doesn't know its people shows its photos as before, with no chips. A photo opens large with when it was taken and
  **Add to collection** (a menu of the collections that aren't full). **Select** chooses several (a tap ticks one;
  they stay chosen while the chips change), then **Add 3 photos to…** and a collection adds them all at once, "Adding 3
  of 8…" as each is made a proof, saved in one change: "Added 3 photos to 2026 holiday cards.", with "1 was here
  already." or "Can't reach the home hub right now. Try again at home." after it when that happened. Adding fetches its screen-size picture through the core (signed and sealed in
  Rust, nothing of the crypto in the app), makes it a proof like any photo (at most 900 KiB) and picks it with
  `ref_key` `immich:<asset id>`, so phones away from home still show it: "Added to 2026 holiday cards.", or "That
  photo is here already". Away from home: "Can't reach the home hub right now. Try again at home." in the quiet
  colour, never red. On an iPad and a Mac it opens beside the list. Its pictures are kept in the device's caches
  (`hub-photos`), at most 128 MiB on an iPhone, iPad or Mac: past that, the ones looked at longest ago go first.
- **Print-size photos:** exporting a card kit with winning photos from the home library, while the hub answers, takes
  each one's original (`size` `original`), named by its kind (`01-photo.heic`), with "2 at print size from the
  home library" under the count; a photo the hub doesn't give (away from home, or no hub) goes in as its proof.
- **Phones only:** without a home hub there's no home library, no address and no hub words anywhere in Photos;
  everything above it works from the family's phones alone, Best shots, Show and Curate a folder included.
- **Who may:** a grown-up's phone, all of it. A child's phone adds photos and likes them as themselves; making,
  changing and removing collections and taking a photo out aren't offered there. A family screen or the household's
  shared device shows only frames, and changes nothing.

### 27. Share handoff

Files handed to Homefellow from outside it, each going where it belongs, with nothing saved before the person says
so. Only on a device that belongs, past setup, and not a family screen (there it's set aside).

- **A CSV file** opened from Files (iPhone and iPad: **Open in Homefellow**, opened where it is), opened with
  Homefellow or dropped on its icon in a Mac's Dock, or shared to it: the address book's **Import CSV…** preview
  (25), the same as from inside; once imported, the address book opens, where what came in can be seen. With the address book off, a grown-up is asked "Turn on Address book to import this
  file?" with **Turn on Address book** and **Not now**; a child's device says "A grown-up can turn on Address book in
  Settings.", and with it on, "A grown-up's iPhone can import this file." More than 1 MB: "This file is too large to
  import." Homefellow is never the default app for a CSV.
- **Share → Homefellow** (iPhone and iPad): from Photos or Files, photos and CSV files go to a small share extension
  ("Saving to Homefellow…") that copies them as they are into the app group's inbox
  (`group.org.homefellow.app`), says "Saved for Homefellow. Open Homefellow to finish." and closes; the app takes the
  inbox each time it comes to the front (or opened with `homefellow://share-inbox`). The extension never opens the
  app itself. No keys and nothing of the household are in the extension. A phone build signed for distribution leaves the extension out
  until its own provisioning profile and the app group are set up with Apple.
- **Photos** shared in: **Save to Photos**, "3 photos", and the collections they can go in (a grown-up can make one
  there with **New collection**). A tap makes each a proof ("Adding 3 of 8…") and saves them all in one change, then
  "Added 3 photos.". With Photos off, a grown-up is asked "Turn on Photos to save these?" with **Turn on Photos** and
  **Not now**; a child's device says "A grown-up can turn on Photos in Settings."
- **Android**: Homefellow takes `ACTION_SEND` and `ACTION_SEND_MULTIPLE` of `text/csv`, `text/comma-separated-values`,
  `application/csv`, and `image/*`, routed the same way. Plain text isn't offered, so Homefellow stays out of the
  share sheet for links and words. A CSV comes to Android only by sharing: it isn't opened from Files.

## The words

Write for the person doing the task. Use a short, specific label and
echo it in the result, such as “Add to Thursday” and “Added to Thursday”.
Use more words when the consequence matters. Read the result in context,
including with a screen reader.

- Describe the effect. “Saved on this phone” tells someone working offline
  what is safe to close. Only claim delivery when the app can verify it.
- Say what happened and what someone can do next. A normal wait can stay
  quiet. A failed save needs a clear next step.
- Keep familiar terms consistent, such as “invite”, “to-do” and “Undo”.
  Use exact technical names when they help people diagnose a problem or
  understand a privacy choice.

**Where something came from.** Show the source where it helps explain a value.

- An imported event names the calendar and the phone that keeps it up to date.
- A to-do might say “Added by Jo, November 23”. A note shows its date and author.
- Ask shows the records it consulted under “Looked at”.

**Uncertainty.** Use “the week of November 23” for a repeating to-do with
a target week and no booking. Show what Ask looked up. The model can still
guess details or describe a draft it did not create. Check the proposed
change itself. Ask calendar additions always require the person's review.
See the [Ask policy](architecture.md#ask).

## Interaction design review

Try the change with a fictional family. These questions help assess the result.

- Can someone set up a household without coaching or uploading a photo?
  An initial is a complete choice. Observe where a new user hesitates.
- Can someone enter a date, continue, back out and correct a mistake with
  their preferred input? Try touch, a keyboard and assistive technology.
  A picker or a short hint can make a difficult step easier.
- Does the layout keep the right item in focus as the window changes size?
  Can someone see an appointment once, on the right day, across devices?
- Can a reversible edit offer Undo? Keep confirmation for consent, access,
  irreversible consequences and actions that require review, including
  every calendar addition proposed by Ask.

## Shared design assets (`assets/`)

`apps/ios/`, `apps/macos/` and `apps/android/` bundle the same design files from `assets/`:

| Folder | What | Licence |
|---|---|---|
| `assets/fonts/` | Gloock Regular; Onest Regular, Medium, SemiBold, Bold (TrueType) with `OFL-gloock.txt` and `OFL-onest.txt` | SIL Open Font License 1.1 |
| `assets/paintings/` | The six paintings of the house (JPEG, 1774 by 887) | [Artwork inventory](distribution.md#source-and-media) |
| `assets/faces/` | 88 painted faces (512 by 512 JPEG) and `avatars.json` | [Artwork inventory](distribution.md#source-and-media) |
| `assets/lists/` | Bundled vehicle makes/models (`vehicles.json`) and appliance brands (`brands.json`) | [List sources](../assets/lists/README.md) |
| `assets/design/` | `tokens.json`: the colours, each person's colour, the pastel fills, the seven type styles, the space scale, the waiting sun's strength and the hairline's one device pixel of [The look](#the-look) and the timings of [Motion](#motion) both phones play, written once, with the Mac's sizes for the seven type styles. Not bundled: each app types the values into its own design layer, and `scripts/check-contracts.sh` fails when one differs | Homefellow project assets (MIT OR Apache-2.0) |

The app icon and launch screen use the cream origami crane on night blue.
The browser uses `assets/brand/crane-mark.svg` at the same size as iOS or Mac,
and shows progress under the crane on slower starts.

## Android

The Android app (`apps/android/`) runs the same Rust core through UniFFI and Jetpack Compose on Android phones,
tablets, and shared Family Screens:

- **Personal devices** share the same household flows — setup, Today, Week/Month calendar, Home (including the shared
  illustrated `FaceTray` avatar picker), Lists, Chores, the address book, Photos, local and remote Ask, and Settings — using the shared design
  tokens, fonts, paintings, and faces from `assets/`. Personal devices stay in step via the live mailbox connection
  and foreground polling while open, live `CalendarContract` observation, and periodic WorkManager sync without
  Google's services (syncing household changes, device calendars, newly joined device notices, and local
  reminders). A reminder catches up for up to 4 seconds just before it rings, so it doesn't ring for a to-do someone
  else has already done or moved (docs/sync.md, section 4).
- **The family screen** (22 to 24) matches the iPad layout: the same places, columns, sheets, words, colours,
  resting view, night dimming, and Reduce Motion support, on 8"–12" Android tablets (and 7" tinkerer frames) in
  landscape or portrait. Setup starts on the normal Start screen with **Make this a family screen** on tablets and
  frames, matching iPadOS (a tablet is a screen 600 dp wide or more, the same rule as everywhere else in the app; a
  phone is never a family screen). It shows always on a shared device, and on someone's own tablet once the **Family
  screen** switch on its page in Settings, Devices, is on; nothing else turns it on. Its drawn controls (faces, days,
  ticks, the place switcher) show Material's ripple when pressed, hovered or focused; a tap anywhere on the resting
  screen still wakes it, with no ripple.
- **Joining.** Setup offers **Show a code to scan** (`hfnear2:` over iroh, direct on the local network with
  `https://relay.homefellow.org` as fallback): a grown-up's phone scans (or pastes) the code, chooses whose the device
  is (including **The household's, shared**), and sends the sealed household copy and photos across. A shared
  screen always joins this way, never from an invite link.
- **Keep it on this screen** (a long press on the clock) explains Android's **app pinning**: in Settings, Security,
  App pinning, on, asking for a PIN only the grown-ups know; then **Pin Homefellow** pins it at once (Android asks to
  confirm). "To leave it, hold Back and Recents together (or swipe up and hold) and enter the PIN." On someone's own
  device, leaving the family screen is **Back to the app**, as on an iPad.
- **Back by itself after a restart**, a row in that sheet above **Resting screen photos**, makes Homefellow the tablet's
  home app, so the family screen comes back by itself after a restart or a power cut (pinning doesn't outlast one, and
  Android doesn't let an app open itself as the tablet starts): "Make Homefellow the tablet's home app." with **Make it
  home**. That asks Android's own question (Android 10 and later); before Android 10, or once the question is answered
  without Homefellow, it opens Android's Home app settings instead. Once it is: "Homefellow is the tablet's home app.",
  with no button. Each says it in one line, so the sheet still fits a tablet turned sideways. Where Android has neither
  (a Fire tablet may not), the row isn't there. Like **Pin Homefellow** it asks no code: Android asks to confirm, and it
  only keeps the screen where it is. Homefellow is offered as a home app only while the device shows the family screen,
  so a phone or someone's own device never lists it; turning the family screen off, removing the device, forgetting or
  resetting the household, or needing a fresh invite takes the offer back, and the tablet's own home app returns rather
  than a home screen showing setup. Android only: an iPad keeps to Guided Access.
- **Photos** adds several from the Photo Picker as one batch, saying "Adding 3 of 8…" as each is made a proof and
  reading the household again once at the end; the home library's people, year, Favorites, search, Show more and
  Select are the iPhone's (26). Shared files arrive through Android's share sheet (27); a CSV comes only that way,
  never opened from Files.
- **Reminders** use exact alarms when Android allows them. Settings says when Android may delay them.
  On Android 12 and 12L this app uses inexact alarms. Delivery can be later while the phone sleeps.
  After a restart or a temporary problem opening the household, the app checks whether a late
  reminder still belongs to the same person and to-do before showing it.
- **Find a business** (16, 17) searches OpenStreetMap where the iPhone searches Apple Maps: "Your words go to OpenStreetMap.", and with no connection "OpenStreetMap can't be reached. Check the connection, or type a name instead." Only the typed words are sent, when **Search** is tapped. The results are a list with no map, so the place searched isn't sent to a map service as well.
- **Say it** is offered only where the tablet can listen on its own (Android 12 and later with an on-device
  recognizer): "What's said is heard on this tablet, and goes nowhere else." Elsewhere the keyboard button is there.
- **Settings** opens over the whole screen from the household's picture, with a back arrow, as Android's own
  settings do, where the iPhone has a sheet with **Done**. On a tablet the gear in the rail or dock opens Settings.
  The sections and page split the space in half at medium. From expanded the sections take 360 dp. Its rows are Material's
  `ListItem` inside the rounded card, 56 dp for one line and 72 for two.
- **On a tablet** ([On a large screen](#on-a-large-screen)) the rail or dock carries the places, Apps and Settings.
  The content area has list and item panes and a supporting pane (360) for an event, a to-do or Ask about
  Biscuit. Dialogs hold new things, the recovery words and Invite. A snackbar offers **Undo**. Material's
  type sizes are display 36, title 28, lead 20, heading 14, item 16, body 14 and small 12. The address
  book, Settings and Lists stand on Material's list-detail scaffold (`ListDetailPaneScaffold`), with no gap between
  the panes but the list's hairline; a household in the address book is pushed and comes back with Android's
  predictive back. Today's sheets on a tablet are a card in a plain dialog over the system's dim.
- **Groups and rows** are the iPhone's on Today, a day, the week, the month and the event and to-do sheets: a
  heading over a hairline on the sheet. Home, Settings and forms are rounded rows on paper, as Material insets them.
  Done, the just-added flash and a row arriving play with the timings in [Motion](#motion); a wait is said
  ("Catching up…"), and a download or a copy shows a thin ink track, never a spinner.
- **Setup** uses the same household, calendar and invitation steps on both mobile platforms. Android
  respects the system bars, display cutout and keyboard insets when the form scrolls.
- **Backups** run by themselves about once a day, to a folder the parent picks once with the system's folder
  picker (Google Drive, for example); Recovery code says when the last one was ("Last backup yesterday, in Google
  Drive."). Until a folder is chosen, **Choose a folder** says only what its title doesn't: "Google Drive, for
  example. Homefellow saves a backup there by itself, about once a day."
  Android keeps the previous verified copy. Choosing another folder leaves the earlier
  copies there. A manual share says **Prepared for sharing** because the receiving app decides whether to save it.
- **Without a screen lock** the recovery words can't be shown, so on Recovery code the **Write down the recovery
  words** row says why (the screen-lock line), and an **Open security settings** row follows it, which opens the
  system's own; no loose paragraph under the group.
- **The household's key** stays on the phone: Android has no keychain that follows a person to their next phone, so
  Recovery code says it's kept "On this phone only", and a new phone comes in side by side, with an invite or with
  the 24 words.
- **Material, themed with the palette:** `HomefellowTheme` maps every Material colour role and type role to the
  palette and the type table, so no Material default shows through. The controls are Material's own: buttons
  (Where actions live), with their ripple, focus and hover; the note with **Undo** as Material's `Snackbar` (night in
  light, the raised row navy with a hairline in dark, cream words, **Undo** and any **See it…** as cream text
  buttons, 28 dp corners, no wider than 420, 8 s, 20 s with TalkBack, read through its live region); alerts and
  the date picker as Material makes them; a phone's sheet as `ModalBottomSheet` with Material's drag handle in ink 3;
  a sheet's bar as `CenterAlignedTopAppBar` (64 dp, in the sheet's ground: Cancel or × leading, the verb and More
  trailing, the title centred when it fits, otherwise the Gloock title below as content); a pushed page's bar as
  `TopAppBar` (Back, the Gloock title and its second line, actions), tinting as content scrolls under it; picks of
  five or fewer as exposed dropdowns (the to-do form's **When** a read-only outlined field with its ⌄; a partial
  date's Month, Day and Year three labelled exposed-dropdown fields); Settings' rows as `ListItem`.
- **Its own look, within the palette:** a chosen thing is ink on the warm wash (Selection); a row's symbol sits on
  one round disc, cream on a white row and `#26355A` in dark, a step lighter than the row; every outlined field,
  menu and small container has 12 dp corners; a Settings row's value moves under its name when both don't fit. In
  dark a sheet's rounded top edge is a cream hairline (cream at 14%), so the navy sheet doesn't melt into the
  painting's navy; behind a sheet the scrim is Material's `scrimColor`, set to ink at 40% in light and black at 50%
  in dark, so the page steps back (night, being lighter than the dark paper, would tint it rather than dim it); an
  alert or a date picker keeps the system's own dim.
- **Edge to edge, with no fades:** content runs under the transparent status and gesture bars and ends at bars
  (Surfaces); a page or Settings has no soft edge under the status bar and no fade above the gesture handle, and
  Settings' rows (Recovery code's too) scroll up under the transparent status bar.
  Today's phone sheet carries the status bar's height in its own ground, solid.
- **The painting in the tablet layout** runs up under the status bar. Android gives the status bar one colour of icons
  across the whole width, and beside the rail they are ink in light, so in light the painting's top carries a paper
  veil (the sheet's cream, from 90% under the bar to nothing 10 dp below it) for the clock and icons to stand on; in
  dark the icons are cream and there is no veil. On a phone the status bar over a painting is cream, a sheet's own
  window included.
- **Planner** sits between Today and Ask. The week and month use the available width, with the chosen day
  in a supporting pane where there is room. On a phone, when the full Household label would be cut off,
  the bar displays **Home**. TalkBack keeps the full name.
- Its symbols are Material's, its pictures for chores the nearest Material has.

## Not designed yet

These are ideas for exploration. See [product direction](product.md#what-comes-next).

- To-dos Homefellow works out itself ("a party means a gift").
- **For Biscuit?** on an event whose title names exactly one person or pet ("Biscuit's grooming") and is for nobody
  yet: one quiet tap to say so.
- Home asking which appliances the family has ("Which of these do you have at home?").
- Writing a caption on a photo.
- Undo after an address book import; bringing addresses in from the phone's own contacts.
- Saving a photo back to the phone's library; taking a photo with the camera straight into a collection.
- Printing from the app.
- Dropping files on an iPad's address book and Photos, as on a Mac.
- Changing an event from a phone that doesn't have its calendar.
- Linux, Windows, and a screen of the always-on home hub's own (the apps show it in Devices and Photos).
- Reading email, photos of documents, looking things up on the web.
- Add-on apps: meals, budget.
- Shared chats.
- Also deferred: widgets, Live Activities, Siri and Shortcuts, sending photos from phones directly to a resting frame
  over the local network.
