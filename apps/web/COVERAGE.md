# Release comparison and test record

This historical comparison records the scope of the earlier review. It does
not establish coverage of a new revision. The behavioral review targeted `release/1.0` at `a78ecefa`. At that revision
the [Android set](review/ANDROID.md) pairs 87 personal and 66 shared emulator
captures with Chromium. It includes the eight Household areas, expanded
sections, search, a furnace, a car and a pet. Each comparison applies only
to its [listed state](review/android-cases.mjs). The older Apple archives
predate the 24 added Household states. Current Apple visual comparisons
remain unverified without matching captures. Run `npm run check:coverage`
in `apps/web` to check names against the ten Swift inventories. This runs
without installing packages or compiling the browser. Each name is
listed once. The three duplicate Home/Add names are under Home. See the
[run guide](README.md) for browser setup, tests and measurements. The
[journey review](PARITY.md) records actions and exceptions separately.
Use the [strict check](README.md#verify-v1-journeys) to require browser
results for those actions, including behavior that has no Swift name.

**Verified** covers the described interaction, including a gallery capture only
where the entry is explicitly a display state. **Partial** identifies the
remaining step or an approximation. **Missing** means the state has no
equivalent yet. **Device-only** requires a system API or personal data.
**Test fixture** describes an artificial harness state. These checks use
invented data and desktop Chromium and WebKit with emulated viewports.
No physical device or real account was used.

P means phone, T tablet portrait or landscape, M Mac and F Family Screen
portrait or landscape. A test name like `home` means [tests/home.spec.ts](tests/home.spec.ts).
Layout letters denote the evidence in that row, not a claim that every variant
has passed on every layout. The gallery uses Chromium and the real WASM build.

### Checks on the December 19 preview

| Check | Result |
| --- | --- |
| Rust and SQLite in the browser | 23 WASM checks passed, including 8 Ask lookups and 5 confirmed writes. Both browsers retained pending edits, photo synchronization and the return tick across a preview upgrade. |
| Browser suite | 324 Chromium and 324 WebKit cases passed. On private HTTPS, 90 additional runs covered setup, Home, calendar, sharing, storage and settings. Another 18 checked page chats and phone keyboards. |
| Optional downloads | Both browsers passed speech with synthetic microphone input. Real model runs included spoken turns, the Mac inspector and browser compatibility checks. A build without the optional assets passed 38 checks. |
| Reflow and accessibility | No layout flags in 2,240 views. The Chromium accessibility check had 0 failures across 1,022 views, including 16 targets retested after scrolling. Reviewed decorative initials separately. Sampled 7,208 visible text runs across 261 views that needed a contrast check. |

The [run guide](README.md#verify-and-regenerate-the-gallery) gives the
commands and the limits of the accessibility and comparison checks.

### Historical cold start measurements

Each row is the median of three fresh contexts on the development host.
The clock starts at navigation. The test waits for painted Welcome controls,
chooses Explore the Riveras and types Apples on Today. No request went to
Ask or speech. These times include the initial seed and local sync. Network
latency and device memory will vary on other machines.

| Desktop engine and emulated viewport | Welcome | First verified grocery input | Encoded resources |
| --- | ---: | ---: | ---: |
| Chromium 159, 390 × 844 | 169 ms | 1,487 ms | 3,047,222 bytes |
| Chromium 159, 1440 × 900 | 170 ms | 1,487 ms | 3,047,222 bytes |
| WebKit 27.2, 390 × 844 | 302 ms | 1,643 ms | 3,049,184 bytes |
| WebKit 27.2, 1440 × 900 | 300 ms | 1,713 ms | 3,081,740 bytes |

The separate 2,060-event fixture reached Today in 15.42 s on Chromium
and 14.00 s on WebKit in one run each. These times include generating
the example. Opening Week from that board took 134 ms and 230 ms
respectively. See `perf-seed` below for the interactions checked.

## Setup

| Release places | Status | Layouts | Evidence and differences |
| --- | --- | --- | --- |
| `setup` `meet-household` `meet-who` | verified | P T M | early, adaptive and setup exercise incomplete names, starting alone, Back, resume and new household isolation. identity checks Monday and Sunday starts, tablet-only setup, computer enrollment and resizing. |
| `meet-self-picture` `meet-child-picture` `meet-pet-picture` `meet-role` `meet-picture` `meet-pets` | verified | P T | setup changes each portrait, colour, pet kind, role, removal and no-pets choice. setup-pictures rejects a text file, crops a selected Rivera JPEG through rotation and reload, checks the draft clears and compares the saved picture on another device. It also adds a sample crop to the joining adult’s face. |
| `meet-carkind` | test fixture | P | Old draft beat. Current Meet family collects people and pets. Add a vehicle from Home, exercised by home. |
| `week` `calendars` `calendars-list` | verified | P T M F | early skips the connector. setup assigns Family to Eli and Work to Jo, reloads the selection, switches to busy only and back, verifies the destination in Add Event and checks visibility on Jo’s device. calendar-setup checks a Mac week preview, sample weather, a direct invitation and busy-only privacy on Jo’s device and Kitchen. |
| `invite` `join` `join-which` `recover` `removed` | verified | P T M | setup, join, disconnected and settings admit separate simulated devices, check identity restrictions, choose by roster or new name, correct a match, change a picture, link calendars, recover and move out. Only the last Home pages survive on a removed phone. Shared screens cannot browse. Physical pairing is outside this preview. |
| `waiting` | verified | P T M | join opens an actual waiting device after mailbox expiry. Resume sync delivers an encrypted copy, then the same member picks Sam. An offline grocery edit arrives and the new phone sends one back. check-core keeps the device keys through a reload and refuses premature identity claims. refill compares two numbers, declines a mismatch, changes senders and verifies direct transfer for an overdue member and a queued mailbox answer for a newly admitted one. check-core reopens the same keys and photo, retains local edits and refuses crossed or expired confirmations. delayed-roster starts before anyone's name has arrived, enables an app, handles a missing time zone, edits locally and checks separate people, a merge and Undo. check-core also denies recovery and merging on a child's device. Physical proximity transfer is outside this preview. |
| `restored` | verified | P T M | disconnected opens a disposable Rivera database without its device keys. The real core returns needs_invite. A fresh invite, demo-key recovery and confirmed erasure each work. Keychain restore itself is outside this preview. |

## Today and Calendar

| Release places | Status | Layouts | Evidence and differences |
| --- | --- | --- | --- |
| `today` `today-child` | verified | P T M F | early, today and settings open empty and seeded boards. grocery-read passes a missing list id to the core on the initial read, opens the real list by id, ticks a row and checks sync and shared-screen filtering. Gallery todayChild shows Eli. today changes all four presets, checks filters, sizes, order and remote edits, compares Sam’s and Jo’s assignments with Kitchen, and verifies crossed-out rows, the next repeat week and taking back a tick remotely. |
| Today’s schedule | verified | P T M F | timeline advances household time through the countdown and Mac Now label, opens tomorrow’s appointment on a portrait tablet without scrolling, and adds four more appointments on Mac to open the whole day. It checks overlapping and all-day events, the first appointment tomorrow including its portrait and time in both Kitchen orientations and the day it opens. |
| Customize Today handles | verified | P T M F | card-order drags To-dos to the top with Chromium touch and a WebKit pointer, scrolls to the last card, cancels a drag and checks focus and saved order after keyboard moves. Kitchen checks focus after moving a card to the top with the arrows, a wrong code and saving. today tests live Mac presets, style on the card, order, size, reset, resizing and the personal and shared boundaries. |
| Personal photo on Today | verified | P T M F | featured opens Photos from the frame and from a first collection, checks the Mac date and the five time-of-day paintings on smaller devices, then changes to Kitchen to check that private cards and captions stay on the personal copy. |
| Light and dark palettes | verified | P T M | appearance changes system appearance with Household open, checks Onest and Gloock, colors, heading sizes, button height and reduced motion, then applies a local override inside the Add sheet. |
| `today-agenda` `today-week` `today-month` `calendar-place` | verified | P T M | agenda checks held task reversal on Jo, overnight dates, independent segments, swipe, creation from the selected day and a year boundary with the six-day Coming up column. It switches from week rows to hours through rotation. agenda-week covers date jumps, selection, first weekday, keyboard and New Year. planner checks a landscape tablet inspector, linked task and restored Day. navigation and gallery cover Mac. |
| `today-scrolled` `today-later` | verified | P T | agenda scrolls the phone from the first 56 days through September, checks the single Later heading and exact scroll restoration across Week and Day, with month groupings. Gallery agendaLater includes both tablet orientations. |
| `todos` `day` `day-today` | verified | P T M F | planner and agenda open Today and other days from Week and Month, switch between list and hours, add from an empty day, keep pins and page in both directions. calendar checks Done lately, completion and reopening. family checks the shared day. |
| `event` `event-own` `event-busy` | verified | P T M F | navigation opens Dentist. calendar edits Eli’s trip. event-detail changes people, preserves the calendar note, edits the family note on both phones, checks authorship and Undo, then removes an event during editing. calendar-source moves and removes example events, checks a sender change, a later occurrence, long calendar notes and stale saves. day-access covers accessible Day and inspector actions. settings checks busy and hidden projections while Kitchen is open. sheets covers phone detents, keyboard, touch and dirty dismissal. |
| `newevent` `newevent-day` `flow-added` | verified | P T M | mac-forms checks the Mac popover, end limits, recurrence, duration, removal and Undo. planner opens from a selected Saturday, checks the prefilled date, adds a late event and finds the saved row in view. adaptive rotates an open editor and preferences checks a sample calendar destination. planner also picks Another day, crosses the year boundary and tests keyboard selection and rotation. |
| `newevent-birthday` | verified | P | planner adds a timed party and a matching all-day event to the local Family calendar on Nora’s birthday. Only the matching generated birthday disappears in agenda and day. |
| `newtodo` `newtodo-repeat` `newtodo-before` `todo` `todo-repeat` | verified | P T M F | calendar creates linked tasks, edits a repeat without changing its first due date and checks rescheduling and Undo on both phones and Kitchen. task-detail checks direct assignment and privacy, links Biscuit, follows the linked task, removes, undoes, stops and reopens. |
| `booking` `flow-done` `flow-skip` | verified | P T M | calendar completes for Jo, opens appointment selection, links from completion, skips and takes a skip back. task-detail corrects attribution without changing the day, merges two offline completions and restores both with Undo. |
| `flow-arrive` `flow-rounds` | verified | P | continuity sends a due task and fifteen changes from Jo spaced by the browser test clock. Sam checks each arrival in the open to-do editor. The new row scrolls into view on Jo and flashes without scrolling Sam. Both draft fields, save and readback on both phones are checked. |
| `perf-seed` | test fixture | M F | The optional ?scene=perfSeed&preview=1 household adds four calendars, 2,060 events including 60 weekly series, two adults and 40 to-dos in the worker. large-home opens all eight area headings on the board, compares the busy week on all three devices and checks a purchase from Jo to Kitchen and back to both personal devices. npm run measure:large also verified 103 timed events on Sam and Jo, 105 events including all-day entries on Kitchen and 40 tasks in Chromium and WebKit. |

## Home

| Release places | Status | Layouts | Evidence and differences |
| --- | --- | --- | --- |
| Largest text | verified | P T | household-board opens a saved furnace and tests separate Later and menu taps on a 320-pixel phone. page-upcoming opens the task using the Today date and then the name, and checks the separate checkbox and Undo. chore-chart tests the tablet Back label and heading alignment through rotation. |
| `page-policy` | verified | P T M | providers checks Apple and Android review fields, Mac column alignment, device-specific disclosure and the saved mask during an interrupted correction. policy checks the Policy and Contact layout, progressive coverage, account and support corrections, blur, history, removal, a remote change during reveal and editing, and separate example data. links tests the coverage filter, expanded directory, changing role and Undo, selecting distinct units by room and syncing, and multi-record changes. check-core verifies Ask reads, a masked replacement card, confirm, sync and Undo. |
| `home-insurance` `home-care` | verified | P T M | providers saves a company, undoes it and saves health insurance with no number. Jo sees the coverage. Family care selects one person and shares a practice with a second child. Guided previews open both areas on each layout. |
| `catalog-health` `catalog-company` `catalog-doctor` `catalog-vet` | verified | P T M | providers checks catalog and typed companies, changes of coverage and number, two policies with one company, pediatric and dental specialties, multiple roles for a clinic, linking only the selected pet and a link arriving from Jo. entry checks contact changes. Guided previews cover all four choices. |
| `catalog-fridge` `catalog-car` `catalog-pilot` | verified | P T M | catalog tests search aliases, direct brand, make and year steps, early save, return to a saved query and custom equipment without implied details. entry covers model search and duplicate prompts. Guided previews also exercise all three shortcuts on each layout. |
| `home-kitchen` `home-systems` `home-pets` `home-vehicles` | verified | P T M | household-board opens all eight areas from Explore on a phone, checks an empty household before and after a pet, completes a partial fridge, undoes and reads it back after reload and on Jo. The Later test covers personal bookmarks, hiding and restoring suggestions across all three layouts. household-save tests general and area saves, a location shared by two areas, Undo, discard and the original search results. |
| `home-filter` | verified | P T M | catalog checks an empty home, editing from Add with one unit and choosing a second unit. It checks the second size on Jo and the original on Sam. household-board finds, edits and undoes a size. |
| `home-search-furnace` | verified | P T M | catalog checks saved results, room and filter searches and Back. household-board searches by filter value, opens the correct furnace and returns to the results. It also starts a duplicate from Add new. household-save distinguishes a second fridge from the one in the garage. home, entry and providers check the saved vehicle, room, care and insurance summaries without exposing a policy number. |
| `page-biscuit-service` `page-honda-service` | verified | P T M | service records multiple jobs with partial dates and readings, explicitly completes a linked repeating task, expands and collapses the history, corrects one record and undoes a visit. It also tests cross-device conflicts, child restrictions, a changed filter, independent shopping, cancellation, deduplication and Undo. check-core verifies Ask lookups, a reviewed oil interval proposal and Family Screen refusals. |
| `page-honda-year` `page-honda-model` | verified | P T M | vehicle checks selected and manually entered years, model search and independent edits, Undo, registration date previews and Jo’s copy. It tests returning from Review with a year selected and preserves earlier service and intervals for electric cars. Both vehicle editors support 1 to 9,999 with explicit units. Tests cover unfinished input, presets, removal, Undo, Jo’s copy and Android’s one-month default. |
| `home` `home-search` `home-gone` `home-more` | verified | P T M | home searches, opens, marks sold, restores, deletes and undoes. More questions presents all open cards in one sheet. questions checks that the filing confirmation holds on a fast second tap, opens the correct provider and keeps Undo at largest text and after closing. home and questions check a local Not sure, explicit No cars, Undo, one child’s dentist, a conflicting address, an incoming answer and a child device. A confirmed split saves the provider and address together. |
| `add` `add-person` `add-dog` `add-car` `add-home` `add-furnace` `add-helper` | verified | P T M | home opens a new household on phone, tablet and Mac. It enters and edits all five types with links, notes, custom details, registration and maintenance. It checks reload, readback and reset on all three. |
| `add-dup` | verified | P T M | entry types “paws and claws” and opens Paws & Claws. home also checks vehicle and furnace matches. member-entry opens Sam by nickname, chooses Add another, changes names, saves separately and undoes. It checks a dated cat record on two devices, a fitted portrait on a new pet, Undo and a temporary sale. |
| `page-biscuit` `page-biscuit-edit` `page-biscuit-note` `page-biscuit-looks` `page-paws` `page-paws-looks` | verified | P | home checks private notes, a custom fact, breed change, both directions of the vet relationship, search and reload. |
| `page-sam` `page-eli` `page-sam-edit` | verified | P T M | pages edits Sam’s alias, opens Eli’s birthday and notes, edits and restores a note, and merges and unmerges a duplicate person. merge changes a candidate’s name from Jo’s device, reviews both names again and confirms the move of the note and alias after syncing and reopening. Android checks selection, rotation and cancellation. home verifies the one-person case. |
| `page-honda` `page-furnace` `page-honda-edit` `page-furnace-edit` `page-paws-edit` `page-honda-gone` | verified | P T | home changes details and aliases, reads back registration and maintenance, then tests sold and return. |
| `page-biscuit-born` `page-biscuit-kind` `page-biscuit-picture` `page-biscuit-more` | verified | T | pages changes a partial birth date, portrait and color, opens Kind and More, removes and undoes a detail, then checks Sam and Jo in fact history. |
| Choose a picture | verified | P T M A | face-tray checks role and kind suggestions, all 87 catalog paintings with descriptive names, the reserved house, selection, Undo, keyboard Cancel, a saved minivan, another device and a large type phone. setup and join pick across groups. family-setup checks Mac tint and stable phone initials. child-entry lets Eli update Biscuit. |
| Fit a picture | verified | P T M F | picture moves, clamps, cancels, saves and undoes a crop, checks the original on Jo while offline, the JPEG on Kitchen after resume and readback after reload. Chromium tested pinch. WebKit used the slider. portrait-camera uses canvas video for setup, joining and Household. It checks permission, switching and releasing cameras, a 320px phone, cancellation, fitting, cross-device readback and file selection after denial. Physical camera hardware remains unverified. Gallery pictureBiscuit and fitBiscuit. |
| `page-paws-account` `page-paws-done` | verified | P | pages reveals, re-masks and edits a demo account, checks relocking across devices, removes and restores a link, and completes and undoes the grooming task from the provider page. |
| `home-longname` `child-page-sam` `child-edit-sam` | verified | P T | adaptive checks a long name in the compact layout. home confirms Eli can’t change the role or residency or delete Sam. |
| `home-empty` | test fixture | P | The release preview can return zero people. A real household starts with at least one grown-up. |
| `home-people` `home-one` | verified | P | home starts with Sam alone, adds Eli and reads the person-only household before adding Biscuit. |
| `home-long` | verified | P | continuity adds fifteen helpers, returns from the last one to its original position and keeps search text after opening a result. |
| `page-biscuit-ask` | verified | P T M | ask and ask-pages open the page chat and check the three starters, topic removal, separate drafts, closing and reopening. Two same-named furnaces and two policies use public facts to identify the page. check-core exercises a qualified lookup and confirms, syncs and undoes the change on one unit. keyboard checks a multiline question, chip and send action at 320, 375, 667 and 844 pixels. |

## Home/Add

| Release places | Status | Layouts | Evidence and differences |
| --- | --- | --- | --- |
| `add-solar-brand` `add-solar-review` `add-battery-review` `add-inverter-review` | verified | P T M | equipment adds a partial solar installation, changes brand without losing the count, rejects incomplete numeric edits, undoes, syncs and checks decimal text. It clears and reselects inverter and battery answers, changes equipment kind, saves venting and reloads. check-core covers typed Ask reads, confirmation, Undo and stale proposals. |
| `add-search` `add-search-carrier` | verified | P | home searches HVAC, then chooses Carrier and opens the existing furnace. |
| `add-search-vet` `add-search-none` `add-search-honda` `add-search-pilot` | verified | P T | entry follows vet, Honda and Pilot results, adds an unlisted helper from no results and checks the link on Jo. |
| `add-helper-who` `add-helper-who-vet` `add-helper-typing` `add-helper-for` `add-helper-review` | verified | P | home types Paws & Claws, selects Biscuit, adds phone and account, then verifies the link. The same form serves trades. |
| `add-helper-for-house` `add-maps` `add-contacts` | verified | P T | entry searches a fictional business and checks phone, address, local contacts and whole-household readback. The tablet test selects an insurer for the Honda, checks that changing the company clears contact details, reveals a masked policy number and checks trade defaults. |
| `add-car-make` `add-car-model` `add-car-year` `add-car-added` `add-car-added-filled` `add-car-vin` `add-car-from-vin` | verified | PTMA | home selects make, model and year, validates a VIN, rotates, switches devices, goes Back, adds plate and registration, edits and undoes. vin-start checks one-tap capture from the first step and Review, camera refusal, typed fallback, masked confirmation, saved details, an unlisted vehicle and nickname and reminder retention. Apple offers an optional bicycle plate. Android omits it. entry covers saving a bicycle plate on iPad. scan-entry reads printed text and four barcode formats. scan-rules checks Review, Back and offline recognition. more-models tests local example VIN lookup, missing matches, cancel, additional vPIC models, manual entry and reload without sending a VIN. |
| `add-car-allmakes` `add-car-model-more` `add-bike-make` `add-moto-model` | verified | T | entry searches all makes, types a model, adds a bicycle and motorcycle, then checks readback after immediate reload. |
| `add-home-brand` `add-home-age` `add-furnace-remind` `add-furnace-review` | verified | P | home selects Carrier, age, filter size and service, then checks filter and maintenance task on the saved page. |
| `add-smoke-remind` `add-water-remind` `add-fridge-remind` | verified | P M | entry and equipment verify independent opt-in switches, sealed and tankless changes, adjustable filter intervals, exact due dates, filter location separate from room, Undo and unknown versus no water filter. |
| `add-furnace-label` | verified | P | entry selects model and serial lines from a fictional label and checks both on the saved item. home types both by hand. scan-entry checks photo and shutter input, English OCR, line selection, skipped answers, sync and reload. scan-rules checks the 320 px phone at largest text. |

## Lists, chores and collections

| Release places | Status | Layouts | Evidence and differences |
| --- | --- | --- | --- |
| `lists` `groceries` `sidebar-groceries` | verified | P T M F | family, early and lists merge additions, check off, clear, swipe, edit, share, use regulars and check both phones and the frame for privacy. lists tabs through every grocery above an open drawer at 375, 900 and 1210 pixels. |
| `chores` `todaychores` `newchore` `newreward` | verified | P T M F | family and chore-menu cover offline competing ticks, PIN gates, editing by hold or keyboard, custom days, removal and Undo, and crossing personal and family reward thresholds with one tick. |
| `contacts` `contacts-household` `contacts-add` `contacts-export` | verified | P T M | book follows the Home link, filters, edits, removes and undoes, imports a mapped example twice, exports CSV, and checks child restrictions. It also rotates the tablet, checks separate card years on Jo’s phone and edits fields and tags from two panes. |
| `photos` `photos-collection` `photos-new` `photos-card-kit` | verified | P T M | photos creates, votes, removes and undoes from separate phones. It rotates a tablet, checks collection-specific order, filters, context menus and Back, then opens a generated ZIP on Mac and checks pictures, note and addresses. Gallery comparisons wait until the selected photos and export are ready. Only bundled media. |
| Photo files | verified | P M F | photos retries a failed sample import and compares Jo’s card-kit JPEGs byte for byte with the originals without fetching them again. photo-frame checks Today and Rest lose an image when its album becomes personal. check-core retrieves images from the encrypted mailbox after all devices lose their local files and checks removal and Undo across offline edits. |

## Ask and settings

| Release places | Status | Layouts | Evidence and differences |
| --- | --- | --- | --- |
| `ask` `ask-new` `ask-chats` `ask-model` `ask-download` | verified | P T M | ask exercises drafts, storage, network limits, cancellation, unsupported browsers and missing local engines before download. local-model runs a real lookup after editing Biscuit’s breed, confirms pears on Kitchen, discards lemons, stops generation, checks Jo’s empty chat list and undoes after reload. See the engine and storage checks below. |
| Mac testing reset | verified | M | local-reset cancels, clears one device, preserves the second phone after reload, handles the last device, protects the sample and rejects a stale reset. ask-workings intercepts file sharing locally and checks both logs for household details. |
| Mobile data | verified | P T M F | ask and voice-settings check consent, cancellation, offline, resumption, a network type change and absence on Mac and Kitchen. ask-first completes a Compact transfer on simulated cellular in both engines, keeps the question unsent and checks the live source after Send. |
| Ask from Today | verified | M | ask-tour follows the direct trip recording into Today, starts a household question, reopens it with ⌘K, removes the topic and recovers the original answer and follow-up without a download. local-model exercises a new live household question and Open in Ask in the Mac page runs. |
| `ask-demo` `ask-seed-untagged` | test fixture | P | ask-examples checks the editable first suggestion, Mango’s vet on Sam and the extra cat on Jo. check-core verifies untagged calendar and task searches, a household alias and a note through Jo’s Ask tools. A real local Chromium run returned Dr Okafor, Nora’s Dec 23 dentist cleaning with the note and, separately, the Riveras’ weekend. The web example waits for Send. The native debug action sends immediately. |
| `settings` `settings-calendars` `settings-phones` `settings-invite` | verified | P T M | settings and preferences exercise navigation, app switches, local calendars, device settings, invitation, permissions and removal. preferences links a second sample source, takes over sharing, checks the event on the old owner and changes calendar privacy. |
| `settings-recovery` `settings-movingout` | verified | P T M | settings, recovery and moving check practice unlock and relock, role gates, backup prompts and restore, the replacement phone offer, roster changes during a move, chosen removals and keeping a device. |

## Family Screen

| Release places | Status | Layouts | Evidence and differences |
| --- | --- | --- | --- |
| `screen` `screen-today` `screen-filter` `screen-week` `screen-day` | verified | F | adaptive, today and family check both orientations, preset and filter changes, the week, day-by-person and wake. wall checks that the last appointment stays on screen beside the inspector through rotation. |
| `screen-month` `screen-add-event` | verified | F P | wall checks timed and all-day labels, colors and overflow during rotation, opens Day beyond 7 am to 9 pm, spans two siblings, adjusts repeats, adds a gated event and checks Sam’s copy. Tests Off and Anyone live and revokes access during editing. planner checks stable labels for overlapping people. |
| `screen-chores` `screen-ticked` `screen-reward` `screen-code` `screen-give` | verified | F | family, wall and settings check simultaneous ticks, five-second undo on the same screen, child and tablet permissions, attribution, refused and accepted code, giving the reward and restarting. |
| `screen-lists` `screen-type` `screen-who` | verified | F | family adds several items in one sheet, checks private list absence, names who finished a task and checks both phones. wall holds for details, taps the picture to tick, rotates, then restores the item with Space. |
| `screen-listen` | verified | F P | wall edits a transcript and checks both phones. voice-items verifies pause boundaries, Done, Undo, inactivity and late permission. local-speech sends two generated phrases through Moonshine Tiny on Chromium and WebKit, checks the saved list on a phone, reloads and checks again. Physical microphone quality remains untested. |
| `screen-rest` `screen-night` `screen-dimmed` | verified | F | wall checks the six paintings without repeats, five-position clock movement and advances the browser clock through five idle minutes, a reset by touch, 9 pm, dimmed wake and the next morning. adaptive and family check wake, night content and appearance. |
| `screen-first` `screen-joining` `screen-help` | verified | T F | nearby scans the first code, checks text fallback, a stale code, expiry, retry, touch rotation, draft return and screen-only access. settings uses a local invitation and verifies the guide appears once. family opens help. screen-guide simulates wake lock denial, loss, absence and switching to a phone mid-request. No physical pairing or kiosk mode. |

## Additional release controls and evidence

- **Page conversations.** In both browsers, `npm run test:ask:page` edited
  Biscuit’s breed, asked “What breed is this dog?” and checked the answer and
  source. On Mac, **Open in Ask** moved the conversation and its follow-up
  draft into the main tab. **New chat** brought back the earlier draft.
  After reload, the saved question included the subject once. Undo left
  the full question field visible above its confirmation.
- **Local Ask engines.** [local-model](tests/local-model.spec.ts) ran the 2B
  model with JSPI disabled in WebKit, including a touch session at 390 × 844
  and rotation with a pending proposal. In Chromium a separate run kept JSPI
  and made just the relaxed SIMD probe fail. Both checked the local
  `compat.wasm` before download and fetched that engine from the same origin.
  All observed HTTP requests stayed on the preview. The WebKit profile lacked
  space to save the file, so this run explicitly used tab memory. These
  desktop runs cannot establish the memory available on a physical iPhone.
- **Ask memory and storage.** [ask-measure](tests/ask-measure.spec.ts)
  checks missing and rounded memory estimates, the recommendation,
  switching and removing cached models offline and a selection change
  in a second pane during confirmation. [offline-ask](tests/offline-ask.spec.ts)
  edits Biscuit’s breed, reopens the saved app offline through the trip link
  and verifies two real answers with one download. Between turns it closes
  the worker, verifies the first answer remains and selects automatic release.
  The second turn reopens the worker, then releases it.
- **Resuming a transfer.** Chromium reused a single verified download after
  switching engines, including Stop during startup and a retry. With
  `ASK_RESUME=1` the test instead paused a live transfer, read the saved
  length from the origin private file system and reloaded. The preview
  returned HTTP 206 with the original ETag. The completed file passed SHA-256
  verification and the same real lookup. Two isolated upgrade tests started
  on a build without the compatibility engine. A full download opened after
  the update without fetching the model again. A paused download resumed
  at byte 14,680,064 after the update. Both answered with JSPI disabled.
  The byte offset varies with the connection.
- **Reminder previews.** [reminders](tests/reminders.spec.ts) checks the
  first dated task, a seven-day deferral on Sam’s phone through reload,
  the independent 8 am default and changed time on Jo’s phone, and the
  plan returned by Rust. It opens details, completes or skips an occurrence,
  undoes both and checks that another device completing a task makes the
  old reminder inactive. [tab-reminders](tests/tab-reminders.spec.ts) advances
  the household clock through the showing and due mornings, exercises a
  child's assignment and adult reward, and checks opt-in, refusal, stale
  clicks, the Family Screen boundary and a draft open during delivery.
  Browser permission and the final display call are simulated. Chromium
  runs the local worker's click handler. WebKit uses the active registration
  and tests the receiving tab's message boundary. These checks do not verify
  lock screens, OS alert settings or wake a suspended or closed tab.
- **Android touch controls.** [android-planner](tests/android-planner.spec.ts)
  opens a birthday, closes it, selects the same Saturday and creates
  another event on that date. [android-board](tests/android-board.spec.ts)
  checks the portraits and composer on a short phone coming from the Ask
  link and opens Today from Planner. On the shared screen,
  [adaptive](tests/adaptive.spec.ts) keeps Eli’s filter through rotation,
  then switches to Week and back to see everyone.
- **Android tablet details.** [android-pane](tests/android-pane.spec.ts)
  follows the same event between an upright reading card, a supporting
  pane and a phone dialog, returns through Ask and verifies the date
  used for Add. It also opens a task on Today, switches to Household
  and checks the two and three column layouts with the sidebar.
  [android-back](tests/android-back.spec.ts) checks keyboard travel to
  the rail and platform Back from a nested note to the event and Today.
- **Android editors.** [android-forms](tests/android-forms.spec.ts)
  links a to-do to Eli's trip, checks the saved timing on a phone,
  then switches the timing and cancels. It resizes an event draft across
  phone and tablet layouts, verifies the title hint and pinned save action,
  tests the repeat picker at the largest type size and credits Jo for
  a completed task with Undo. It opens Done by with a hold and Shift+F10.
- **Household page layout.** [entity-layout](tests/entity-layout.spec.ts)
  checks the portrait with standard and large text, the name after scrolling,
  an event linked to Biscuit with Undo and the Add menu. Android tests
  cross the 480-pixel window height, the 760-pixel page width after the rail,
  a saved position in each column and a note draft across rotation.
  [catalog](tests/catalog.spec.ts) checks wrapping on a new furnace.
- **Household details.** [entity-facts](tests/entity-facts.spec.ts) checks
  Mac field history and Copy, clipboard refusal, an edit from another
  device while the menu is open, protected numbers, car prompts and
  Android cards during rotation. [vehicle-page](tests/vehicle-page.spec.ts)
  saves a trailer by name, follows its picture and plate shortcuts,
  undoes, checks a second device and opens the Android provider and
  linked task controls.
- **Household notes.** [page-notes](tests/page-notes.spec.ts) covers date and
  author, press and hold, keyboard and pointer menus, child access, privacy
  without changing the note, an edit arriving while the menu is open,
  removal, Undo and reloading. [check-core](scripts/check-core.mjs) submits
  the same revision from a shared device and a tablet in Family Screen,
  checks refusals and compares the untouched original.
- **Coming up.** [page-upcoming](tests/page-upcoming.spec.ts) opens a provider,
  checks the eight-week progress bar, completes the linked task, verifies the
  next week on Jo’s phone, undoes and reloads. It checks large text on a short
  touch screen, Android week order, Apple due days and the full list of events,
  birthdays and tasks on Eli’s page.
- **Partial dates.** [home-dates](tests/home-dates.spec.ts) checks February 29
  with no birth year, changing to a non-leap year, keeping just Biscuit’s
  birth year and adding the month. The browser uses select menus. Choosing
  the registration month and year when adding a Pilot creates one rule-linked
  renewal. Jo moves, clears and undoes the date from the other phone.

- **Overlapping edits.** [overlap](tests/overlap.spec.ts) leaves the same
  editor open on two phones. One adult moves a field trip and changes who
  attends while the other changes its title and note. Undo leaves the move
  intact. Changing the same date, family note or to-do title to two different
  values keeps the later draft open. The second phone cannot remove a changed
  to-do or retime it over a new completion. Reopening tests both decisions
  about keeping that completion, its author and Undo. personal-forms restores
  a repeat and reorders its existing links without triggering discard.
  The tests also cover a to-do title and note, household details,
  photo collections, chore and reward names and star values. For Household
  pages, a changed record requires reopening before retry. Sam keeps Jo’s
  nickname, partial date and private note. Undo takes back a note and its
  privacy choice together. Deleting a vehicle returns both phones to the search.
  When both
  phones complete Buy stamps while disconnected, undoing one completion
  after sync leaves the other one attributed to Jo.
- **Household time.** In overlap, Sam edits the name and address while Jo
  changes the time zone and start of the week. Both of Jo’s choices survive
  Sam’s Save and Undo. [calendar](tests/calendar.spec.ts) changes from Chicago
  to Phoenix across the spring clock change. The weekly pool visit displays
  at 8:30 and 7:30, the all-day picnic stays on its date, and renaming leaves
  both times alone. A move to 10:15 in the new zone changes both visits.

- **Chores and rewards.** family tests a reward reached on Kitchen during
  an open phone draft. The preview waits for dismissal, follows the local
  Reminders switch and stays dismissed on reload. A correction lets the
  reward be earned again. The default preview sends no system alert. chore-menu
  tests back-to-back child and family goals, Mac Return and Close,
  reduced motion and the whole phone display after rotation.
- **Adding from Today.** keyboard adds four groceries in a row with an
  emulated phone keyboard, checks the filters and text field are reachable
  and returns to the top with another unsaved item. With a 157px visual viewport
  in landscape the test checks that a tap reaches each field in events,
  to-dos, chores, rewards, a pet profile, grocery entry and inline editing.
  The short form moves Save next to Cancel above the keyboard. The phone gallery
  includes the lower cards, typing, ticking and undoing a check.

- **Detail editors.** pages changes vehicle makes in the full editor on
  phone, tablet and Mac. It checks a typed model, Don’t know, clearing
  the previous model and year, cancellation, Undo, the retained picture
  and Jo’s copy. It also changes a vehicle year and oil interval, creates
  a linked task from an inspection date, checks another phone and undoes
  a custom-detail rename without changing a second value. lists tests
  consecutive typed additions, button focus, chips, ticks, putting items
  back and a child’s permission to undo. sheets checks scrolling, keyboard
  focus and retaining a draft while deciding whether to discard it.

- **A device that fell behind.** In join, phone, tablet and Mac layouts
  open Jo’s older copy, try the peer and backup paths, and carry on with
  a gap. A new local grocery and the missing one each reach both devices
  once. check-core repeats the gap across restart and checks child, shared
  and unrelated copies cannot choose to carry on for Jo.

- **Welcome and family.** family-setup starts from an empty Mac, adds two
  adults and two children with Return, finishes while typing a pet, then
  resizes, reloads and skips calendars. It checks that the names appear in
  the example and the sample appointments stay out of the real calendar.
  On a phone it checks single-row editing and the two example appointments
  for a child and pet. setup covers saved portraits, removal and sharing.
  calendar-setup checks updating the seven-day preview, a sample town,
  calendar ownership and invitations to additional simulated devices.
  Invitations open locally. The browser never sends a message or QR link.
- **Camera and pictures.** scan-code exercises a rotated JPEG invitation,
  a live scan, refusal of unrelated QR links, child consent, one-use
  admission, and the separate pairing number check with fresh and stale
  codes. invitations and nearby also exercise saved PNGs and pasted codes.
  nearby checks full text at the largest size through rotation, copy and
  selection after clipboard refusal, visibility changes, and a switch
  from pairing to a one-use link that still admits only a child.
  scan-entry checks denied and delayed permission, stopping the stream
  on a device change and at capture. These use synthetic video tracks in
  both engines. Image recognition runs locally. Physical camera focus,
  illumination and the browser’s permission sheet remain untested.
- **Preview controls.** preview checks keyboard collapse, device switching,
  restoring a draft through rotation, the full bounds of both devices
  through five layouts, phone portrait and landscape Kitchen and
  a separate new household with one person. identity opens the first
  invited device beside a new Mac. Presets refer to
  active pages in the current projection. Private lists are only hidden
  from a Family Screen.
- **iPad panes**. personal-split and text-size cover Lists, Address book and
  Photos while resizing, turning and changing text size. They check both sides
  of the 640 and 900 point thresholds, full-width browsing, a search at 600
  points, selected addresses, a marked card, album order and a grocery draft.
  When the index covers a detail, its fields and actions stay out of the tab order.
- **Phone and tablet search.** tablet-shell checks the search field on
  Today, Home and All to-dos, direct links, the vet's example number,
  filtering out completed tasks and opening one occurrence of Soccer.
  The query survives a push and rotation. At wide tablet sizes the first
  to-do opens beside the list. Keyboard movement between two to-dos and
  an event changes the same inspector. The same suite checks an anchored
  Shortcuts menu, shortcut order, a selected album and a shopping draft,
  searching for Contacts in a short window and expanding the sidebar.
- **Personal navigation.** app-library and navigation check the five permanent
  destinations, keyboard order, the folded and expanded sidebar, app and
  list search, active counts, the return path from a shopping list and
  restoration of a draft across rotation. They exercise a child and a
  grown-up, simultaneous app changes, setup confirmation, turning off an
  open app and finding the same list again. demo-entry and ask-tour carry
  the recorded suggestions, their steps and a confirmed grocery change
  between direct links and the regular welcome flow. The same checks keep
  personal data separate from Rivera visits on a touch phone and desktop.
- **Touch Lists.** lists checks inline edits, remote removal and a draft
  that follows a checkmark into the drawer, including collapsing and
  reopening it, keyboard cancellation, undo and enlarged text. It also
  checks a hold followed by a synthetic click, swiping both sections for
  Edit and Remove, checking and restoring by name and face, and the same
  six ranked suggestions on both phones, a Mac and Kitchen. The small
  Today card and Mac use a separate editor.
- **Mac Lists.** mac-lists checks creation, a private list, keyboard and
  contextual actions, resizing, checked rows, management of a different
  list, and removal with confirmation. early covers a check from Kitchen
  that survives reload on the Mac.
- **All To-dos.** mac-tasks checks the Mac list and detail side by side,
  search, keyboard actions, linked changes and switching to a narrow
  window. It checks held completions and a remote undo across phone,
  tablet and Mac. todo-options checks swipe actions on Today, Day and
  All to-dos, held rows, right-click, keyboard, Done by, Undo on another
  phone, stale repeat actions and Kitchen. task-detail covers editing
  the selected to-do. appointments follows a completed call into a prefilled
  calendar visit, checks the new date and Undo on both devices, and refuses
  duplicate bookings after a concurrent change. It checks the complete date
  and Undo at 320 pixels with the largest text. calendar follows the linked
  task description as a trip moves.
- **Mac calendar.** mac-calendar checks the counts and shared date across
  segments, keyboard paging across New Year, opening the date menu with a
  mouse or keyboard, focus after cancellation, both prefilled forms, and
  the empty day action. Window resizing changes titles to dots and keeps
  the selected date and following six days. The narrow window keeps
  Day, Week and Month visible. The browser has a separate filter.
- **Touch forms.** personal-forms checks a custom interval, first date,
  reminders, inline month, multi-select and a task linked to another
  to-do. The other phone moves the parent and undoes the move. The test
  reopens the linked task on Sam after each change. A draft linked to a
  calendar event keeps its title, assignee and timing across layouts.
- **Mac forms.** mac-forms checks the calendar in two sizes, date bounds,
  Shift+PageDown, focus restoration, a cancelled discard, the optional
  repeat limit, independent first and last dates and ⌘Return. It saves
  and reopens an overnight event, undoes removals and checks the links
  to Biscuit and The Honda on Jo’s device. Browser forms include explicit
  end dates and extra repeat options. The exact system menus differ.
- **Touch contacts.** book uses tag chips, a new tag, the checked date
  and an In Home link. It checks that a second phone’s changed street and
  tags survive saving a greeting from a previously opened editor. The
  tablet’s plus menu offers add and import. address-import tests Windows
  and Unicode files, restoring cards, review after concurrent changes and
  the accessible layout. contacts-handoff intercepts phone and mail links
  locally and simulates the browser share sheet for a single address check
  and a filtered CSV. It checks cancellation, refusal and stale previews.
  Actual calls, mail apps and the OS chooser are unverified.
- **Mac contacts and photos.** mac-book checks the card year, search
  and keyboard selection, address filters, size changes and a mapped
  import. mac-photos tests the picker and curation, hidden selections,
  duplicates, collection menus and child access. The local examples use
  the bundled pictures. The browser does not read a real library.
- **Child entry.** child-entry changes Biscuit’s portrait, adds a private
  note and a detail, removes and restores a provider link, checks Sam’s
  readback and verifies Eli cannot change roles or remove a person.
- **Shared Day.** wall checks one all-day entry for the whole family,
  editing with a grown-up code and reading the result from a phone.
  The sheet keeps the original board, Week or Month underneath. The browser
  adds linked tasks, date controls and a detail inspector where space permits.
  Tests check rotation, the last hour, the selected week and focus on return.
  [frame-actions](tests/frame-actions.spec.ts) follows a filtered day,
  switches from Today to Week, and checks a move out and Undo in the roster
  and the **Who did it?** choices. It checks tapping a quiet day, colours
  for several people and the boundary of the seven-day sample forecast.
- **Shared controls.** wall taps Apps, rotates through the dock and rail,
  checks the popover stays at the button and opens Chores. The layout follows
  the iPad grid and adds help and rest. Android uses a short list. The tests
  put Kitchen to rest from the clock, Apps and the photo, cross 9 pm and
  6:30 am while resting and change or disable night hours from Sam's phone.
  screen-boundary checks the wait after five wrong codes, elapsed time and
  reload, switching a tablet with private drafts to Family Screen, hiding
  Lists remotely with an editor open and recovering personal shortcuts.
  check-core checks the limited family roster, refused private reads and
  list and to-do writes even on a grown-up’s tablet and recovery of access
  on exit. A screen can only undo a recent action from the same screen.
  The browser command layer rechecks visibility before saving or undoing.
  [android-back](tests/android-back.spec.ts) and **frame-actions** cover
  Back through the day and its filter, the Android menu on both axes, a
  keyboard at the clock, names on the code and reward prompts and typing
  in the grocery sheet through a resize.
- **Family calendar.** [frame-calendar](tests/frame-calendar.spec.ts)
  checks the keypad after an event draft, cancellation, refusal, retry
  and Undo, including a 960 × 540 tablet. It checks removal from
  the all-day editor when anyone can add, a phone revoking access
  partway through a code and a conflicting edit during approval.
  [wall](tests/wall.spec.ts) and [family](tests/family.spec.ts) also cover
  timed changes, repeating events, day readback and a second device.
- **Frame photos.** photo-frame checks the code before showing pictures,
  tablet-local selections, the home library example, disabling an album,
  removal, fallback on the resting display and the dark night clock.
- **Weather.** preferences checks setting a place and unit, eight hours and
  seven days of sample readings, Mac popover position, read-only forecasts
  on all four wide Family Screen page headers, turning weather off
  from a second phone and keyboard scrolling at 320 pixels. weather checks
  the painted Mac popover, Chicago temperatures and rain chances against
  WeatherClient.swift, the iPad range at 620 points, Android rotation, the
  saved town after midnight and the Family Screen after a unit change.
  The current iOS, Android and Mac sources include a painted header. The
  five examples use no weather or location service.

- **Optional home hub**. hub opens the sample from Preview and verifies the
  saved household is unchanged. Tests cover phone permissions on three
  devices, local and offline address choices, tablet multi-selection,
  matching several people, filtering, year, deduplication, cross-device
  readback, a 320 px phone and invalidating an open Mac picker on removal.
  Back cancels a delayed photo import and leaves the other phone's album unchanged.
  test:core checks the node's write permissions. Library queries use ten
  local images. No external photo server, face recognition or live address.
- **Device roles**. devices uses the UI to move Kitchen to Nora, then
  switches back with a private list on screen. A second test shares a
  previously personal child tablet offline, then syncs and restores its
  owner. Tests cover a new phone of mine, current device removal by swipe,
  Mac context menu, Shift+F10 and cancellation.
- **Incoming files**. handoff drops fictional CSVs and uses local sample
  portraits on phone and tablet. It tests size limits, app enablement,
  shared-screen exclusion, role gates, cancellation, new collection, updates
  and duplicates. There is no native Share extension.
- **Voice**. speech checks opt-in, download policy and previews. local-speech
  uses the two verified model packs, an emulated microphone and generated
  audio. It checks real English recognition, synthesis, denial and cleanup.
  voice-items checks Talk to Ask on a small phone with large text.
  local-model runs the reviewed and automatic paths with 2B, including
  reading the real answer, interruption by button and generated speech,
  and a quiet follow-up. It also checks the opt-in wake phrase, a separate
  question and a return to listening. local-speech verifies a near miss,
  the transcription and a change of device. The optional worker compares
  short audio features against synthetic examples. Human recognition
  rates, a room microphone and physical echo cancellation remain untested.
  In Lists, choose automatic saving at each pause or review recordings before
  adding them. The browser recognizes whole recordings locally, so a meter
  and progress message stand in for native partial-word guesses. Recognition
  quality varies with pronunciation, background noise and timing.
- **Mac shell and adaptive navigation**. navigation checks sidebar, pinning,
  shortcuts, search, inspector, multiple draft levels, rotation and compact
  return behavior. It crosses the 1200 px Mac popover threshold with a
  detail open, keeps a draft when changing list and width, switches photo
  collections and checks Month and Day with the small window. adaptive resizes an active tablet editor to split width.
  mac-commands checks search and history in Settings, Home, editing, All
  To-Dos, setup and preserving a modal draft through global shortcuts.
  navigation checks which phone receives a keyboard command after opening
  a page from the second pane. catch-up uses ⌘R from a child’s personal
  phone, tablet and Mac. It confirms a paused grocery delivery reaches
  the child once the editor closes. Family Screen ignores these personal
  commands. The optional local-model test with `ASK_MAC_STOP=1`
  stops real generation from the keyboard.
- **Phone and tablet gestures**. swipe-navigation exercises a swipe back
  from Biscuit, moving from a contact or photo collection to its index,
  preserving a grocery draft and returning from a day to the selected month.
  It also checks opening and closing Chats, reaching Today while the drawer
  is open, and rotating into a chat column while preserving a draft.
  Chromium uses injected touch input. WebKit replays the drag events in
  the DOM and uses Playwright taps for the buttons. sheets checks the
  Settings grip. Physical edge gestures may be intercepted by the browser.
- **Family setup**. family-setup adds a child before the first grown-up,
  changes the child’s role, verifies a rename keeps the initial’s fill, then
  reloads and checks that Sam still owns the first device when Jo joins.
- **Mac offline updates**. offline-update saves the app from a private local
  server. With two tabs open it checks for an update, handles an incomplete
  download and verifies the replacement before closing either tab. Reopening
  offline shows the next build and the previously saved list. The caches
  contain static files only. Native installation via Sparkle is outside the
  browser.
- **Permissions and persistence**. today checks the tablet’s private sticky
  note and list draft. settings changes the kitchen’s permissions while it
  runs. family checks the 30-second notice with pending edits, disabled
  membership changes and resuming sync from both saved phones on reload.
  home switches slots and resets. storage checks an immediate reload, migration,
  competing-tab writes, reset conflicts, isolated gallery edits, denied
  preferences and unavailable IndexedDB. It removes the local mailbox,
  saves two edits, retries, then reconnects and checks both edits on Jo.
  During a delayed launch, three Enter presses now start a single worker.
  A separate test interrupts the shared engine request, chooses Try again,
  then opens the real board without a request to Ask or Voice.
  launch-recovery damages one or two isolated SQLite files and exercises
  Cancel, retry, guarded reset, a competing tab and rejoining on a healthy
  device. Kitchen loses only its local picture. A newer schema, a damaged
  mailbox and an interrupted engine load offer no device reset. A reset of
  the only device returns to setup and preserves the separate Rivera copy.
  The first render of a saved copy and a gallery link both keep Welcome
  inactive while opening. The loading screen uses the shared crane mark.
  `npm run test:core` checks independent
  keys, encrypted mailbox content, convergence, private chats, blocked
  proposals and removal on the same WASM as the app. It checks that shared
  screens and personal tablets in Family Screen only see frame collections,
  then sees all albums again when the tablet returns to personal use.
  Each of the eight lookup tools returns known data, and each of the five
  write tools passes confirmation, sync and undo.
- **Accessibility and first use**. adaptive covers compact dark appearance,
  reduced motion, keyboard navigation, touch and resize. text-size checks
  changing scale in an open draft, large iPad Today filters and card
  settings, grocery entry through rotation, touch date controls and
  folding a contact, album and shopping list into their own pages.
  check:reflow opens the setup links and walks the personal Screen menu.
  At standard size, preview checks contact fields and partial dates on a
  phone and tablet. It measures the selected text in the developer controls,
  including Family Screen and Kitchen, with sync paused at phone widths
  from 320 to 844 pixels.
  Accessibility sizes approximate Dynamic Type. Fixed toolbar, time grid
  and date controls use compact metrics. The largest iPhone and SE pairs
  exposed wrapped two-digit dates on profile pages and Month and a small
  heading in appliance and vehicle entry. text-size checks the single-line
  dates, stacked heading and two-column family portraits, including the
  tap through to Biscuit at 320, 375, 402 and 834 pixels. check:reflow
  also checks the digit bounds. The shared browser
  helper checks exceptions and cross-origin requests. `npm run measure`
  verifies a cold session reaches an editable seeded board without a model
  request. check:contrast samples backgrounds that need visual review,
  including dimmed frame labels. photo-contrast tests the ground beneath
  each line of Today’s captions on a white photograph, including both
  orientations on the tablet and Family Screen. accessible-controls checks keyboard use,
  agenda dates, the model’s last year, appliance headings, due dates,
  Apps descriptions and scrolling through How Ask works. featured,
  page-notes, address-import and service verify photo captions, authors,
  the short address filter and supply actions by accessible name or description.
  Manual review of accessible names includes
  decorative initials hidden from assistive technology and buttons whose
  action labels contain the visible text. Physical touch, VoiceOver and TalkBack
  remain unverified.
- **System services**. pick-contact simulates the browser’s single-contact
  picker. It tests an explicit choice, field restrictions, a missing name,
  late results, denial, cancellation, review, discard, corrected details on
  Jo’s device and the local alternatives. The hardware picker remains
  unverified. Reminders can request browser alerts while the tab is running.
  Calendars and weather use local examples. Pairing, backup and recovery
  use simulated devices in this browser. Real accounts, cross-installation
  delivery, push, OS credential storage and production migration are outside
  the preview.

## Comparison gallery

Run `npm run gallery` after `npm run build`. Open [/gallery/](http://127.0.0.1:8927/gallery/)
on the local server or the same path on an isolated test server. Each pair lists
its viewport, source and known differences. The gallery’s paired filter
includes older archives explicitly marked as such. Missing permits inspecting
the web screen by itself. The count measures available references, not parity.

| Layout | Web captures | Native images | Missing |
| --- | ---: | ---: | ---: |
| Phone | 225 | 0 | 225 |
| Phone landscape | 34 | 0 | 34 |
| Phone, largest text | 9 | 0 | 9 |
| Compact phone | 38 | 0 | 38 |
| Compact phone, largest text | 25 | 0 | 25 |
| Tablet portrait | 215 | 0 | 215 |
| Tablet landscape | 214 | 0 | 214 |
| Mac wide | 213 | 0 | 213 |
| Mac regular | 39 | 0 | 39 |
| Mac compact | 39 | 0 | 39 |
| Kitchen landscape | 36 | 34 | 2 |
| Wall portrait | 36 | 34 | 2 |
| **Total** | **1,123** | **68** | **1,055** |

With the current V1 Android captures and no Apple archive, the gallery
check decodes 1,123 full browser views and their WebP thumbnails, a Mac
weather popover and 68 native pairs. Those pairs include 66 distinct
[Android emulator](review/ANDROID.md) captures. Of the 68, 58 use the
release source in the target state and ten show a different state.
The other 1,055 browser views have no matching native image in this set.
Apple visual parity is unverified. Adding a reference archive changes
these counts. It does not change which actions the client supports.

The two browser engines exercise the gallery controls, zoom, search,
comparison slider, scenario navigation and return to the original pair.
Of the 1,123 views, 1,078 have guided paths from an earlier screen and
45 start at the named state. The [link check](README.md#verify-and-regenerate-the-gallery)
measures whether a fresh visit reaches the same browser state. It cannot
verify a native match.

The linked editors are also exercised outside the gallery. `editor-links`
checks all eight search shortcuts, the Add to page menu, a missing oil
interval and an existing car model. `linked-detail` checks returning to
More questions, New chore and New reward by keyboard, and creating a task
from the trip after cancelling a linked task draft. On a landscape tablet
the trip stays centered after the toolbar measures its width. Navigation
also checks the path back through guided Add and label choices.

The visual review covers Welcome, Meet family, Today, detail panes,
manual entry, calendar, settings, collections and shared screens. On
shorter portrait tablets, scroll Today’s schedule to see the first event
under Tomorrow. At 768 × 1024, 820 × 1180 and 834 × 1112 a Chromium touch
swipe brought Biscuit’s grooming into view. WebKit used programmatic
scrolling. A tap opened the provider details in both browsers. Browser
form controls, iconography, scrollbars, the on-screen keyboard and
transitions can differ from SwiftUI and Compose.
