# Homefellow browser preview

This is a development client for trying Homefellow with **fictional data only**.
The browser runs the Rust core, bundled SQLite, and a local encrypted mailbox.
There is no server-side household. The welcome page can open the Riveras or start
a household from an empty database. [Coverage and limitations](COVERAGE.md)
tracks the release scenarios and the checks behind them.

## Run it

Start at the repository root with Git, Bash, Python 3.11+, Node 24,
npm, Rust via rustup and a WASI C toolchain. Set `WASI_SDK_PATH` for
a WASI SDK, or see the Ubuntu option below. The first build needs access
to the locked dependencies. Skip the Cargo install step if you already have
`wasm-bindgen` 0.2.130.

```sh
cd apps/web
rustup target add wasm32-wasip1 wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
npm ci
npm run build
npm start
```

Open [the local app](http://127.0.0.1:8927/) and
[try the groceries walkthrough](../../README.md#try-it-with-the-riveras).
Leave the server running while you explore. Stop it with Ctrl+C.
No model, native app or website build is required. For your own
questions, see [Local Ask](#local-ask).

`PORT` selects a different
loopback port. The compiled client in `dist` works independently of other
worktrees. `npm run ui` bundles the UI using the last compiled `.build/core.wasm`
and `.build/agent/`. Run `npm run build` again after Rust changes. To rebuild
only the agent and rebundle, use `npm run build:agent && npm run ui`.
If the matching CLI is already installed, skip the install and set
`WASM_BINDGEN` to its executable if it is outside PATH.

- With a WASI SDK, export `WASI_SDK_PATH` pointing at its top-level directory.
- On Ubuntu the build can also use Clang and the LLVM archiver. It extracts
  `wasi-libc` with `apt-get download` and `dpkg-deb` into `.build/wasi` on
  first use. The default tools are `clang` and `llvm-ar-18`. Set `WASI_SYSROOT` to an existing WASI sysroot to skip this step.
  `CC_wasm32_wasip1` and `AR_wasm32_wasip1` override the tools.
- `CARGO_TARGET_DIR` overrides the shared build cache. No native app build or
  local model file is required. Use the provided static server on loopback or a
  private HTTPS origin. A secure context is required for browser storage,
  randomness and the optional model worker.

### Check the browser client

After setup, run `scripts/test.sh browser` from the repository root for
source, build, WASI and oi-kit checks without model weights. In `apps/web`,
install Chromium and WebKit with `npx playwright install chromium webkit`.
Run `npm test` for the UI suite.

After `npm run build`, run `npm run test:smoke`. The build records the
revision, locked source inputs, Node version, both WebAssembly digests and the entire output
tree in `.build/client.json` outside the served client. The test checks this
record before and after execution. Rebuild after changing sources or using
a separate UI build. For a single journey run `npm run test:smoke -- entry`
or `npm run test:smoke -- visit`.

The [smoke suite](tests/client-smoke.txt) exercises the client in both engines. It starts a
private loopback server with model access disabled, ignores preview
overrides and verifies every title in [the selection](tests/client-smoke.txt)
in both browsers. It covers a fresh home, the Riveras, Household sync,
stale edits, app visibility, Family Screen and the saved trip link, including
a misspelled link on a fresh page. A missing title, skip or retry fails the
check. The Swift name inventory is a separate coverage check. The ordinary Playwright cases can also run across six shards.
The live model checks below still need the local inputs and a separate run.

To reproduce the full CI selection after a build, run the following here.
Each command uses a private loopback server except `plan`, which lists
cases without executing them. Review `.build/receipts` alongside the JSON
reports printed by each run. Smoke is a separate sample and can overlap a
shard. CI checks the six ordinary results against the independently listed
inventory and requires both engines.

```sh
node scripts/client-smoke.mjs plan
npm run test:smoke
for shard in 1 2 3 4 5 6; do
  node scripts/client-smoke.mjs "$shard" || exit 1
done
```

## Try the household

Welcome starts compiling the local Rust engine in the background. It
doesn't create any household or download Ask. If the engine download is
interrupted, reconnect and choose **Try again**. Opening a saved household
doesn't require a new example seed.

1. **Explore the Riveras** opens a five-page introduction to Sam, Jo, the kids,
   Biscuit and the family’s week. Swipe, use the arrow keys or select **Next**.
   **Back** on the first page or Escape returns to Welcome with the draft intact.
   **Skip intro** and **Open Homefellow** open Sam’s view, or Kitchen in the
   frame layout. The illustrations and example cards describe the starting
   household. They never write to it. Returning directly to a saved household
   skips the introduction. Open `/?scene=welcome` to see the choices again.
   **Explore the Riveras**, Ask and Photos all open the same local household.
   A new sample starts on Monday, December 14, 2026 in Chicago. Time advances
   normally from there. A household you create uses your actual dates.
   The first launch builds four
   separate copies in a worker using the seed in [riveras.ts](ui/riveras.ts).
   Personal Today boards show that person’s tasks and open assignments.
   Kitchen and All to-dos cover the household, subject to visibility rules.
   Open the photo on a personal board to see the Photos index. The card
   prefers the frame collection, then the first collection if no frame exists.
   A phone or tablet without a picture shows the house at the household’s
   time of day. The Mac card includes the date taken when known. Kitchen
   uses only its own approved pictures.
   In Today’s schedule the first appointment in the next hour has a countdown.
   The stripe follows the source calendar, except for busy-only blocks,
   which use the owner. The board lets go of completed rows when the
   household day changes. Hiding Calendar on a phone or To-dos on a
   phone or tablet leaves its shortcut beside the family filters.
   All to-dos opens under Planner on iPhone and iPad. Back returns to the
   selected calendar view. The Mac keeps All to-dos with Today. In
   Android browsers you return to the board or the Planner date you came
   from. At 840 pixels and wider, the selected to-do opens beside the
   list. The first task starts selected, and closing it keeps the index
   in place. Reminders are available after the task groups and in Settings.
   On Android, search Today for Biscuit to find the dog’s page, the next
   grooming to-do and the appointment. Open a result and return to the
   same query. Cancel brings back your family filter. Today’s **Add**
   menu opens a new event, a new to-do or **Add to Home**. The last
   choice starts with all five categories visible on a typical phone.
   In Ask, family portraits stay above the composer on short phones
   and the suggested questions follow it. An Android
   tablet at least 840 pixels wide shows chats beside the conversation
   at standard type size. Narrowing the window keeps the same draft.
   Android opens Planner on Week. Day opens the selected date and
   Back returns to the previous view. Move a week, choose Month or
   Agenda, then Add to use the same date. A portrait tablet has a
   seven-day grid. In Month, tap the day number to pick a date even
   if a birthday or appointment fills the space below it. Tap the
   appointment itself to open it. When there's room beside the grid,
   tap a date to see that day and plans in the following six days.
   Opening an event or to-do here replaces those details until you close it.
   On Android tablets without a second pane, opening an event or
   to-do from Today or Planner puts a card above the board. You can
   still switch tabs, or use Back to return to the board. In Day
   and when editing an item, finish or cancel before leaving.
   On Android, choose **When?** to set a to-do's timing. A tablet
   keeps the save button above the form as you scroll. On a phone look
   for it at the bottom. Hold **Done**, press Shift+F10 or use **Done by**
   to credit someone else for finishing a task.
   In a narrow Planner, tap a date above Agenda to jump to it or the
   next day with entries. Add still uses the day you chose. Swipe the
   dates to move a week, or use the arrow and Page Up or Page Down keys.
   Hold a date or press Shift+F10 to open that day.
   A day opens as a list at larger text sizes. Day options still moves
   to the adjacent dates. In the tablet or Mac event inspector, More
   also opens the family note and the linked to-do form.
   Under Weather in Settings choose a sample town. Open the temperature
   on Today for current conditions, the next eight hours, precipitation
   and seven low-to-high ranges on one scale. Each daily range includes
   the words Low and High in screen reader order. Chicago follows the native
   preview. Try Denver for snow or Portland for fog and drizzle. All readings
   are fictional. The first unit follows the browser’s region. To change
   it, open Weather again and choose Fahrenheit or Celsius. The same setting
   applies to every device, including the Family Screen.
   On Mac, look for **Now** beside an appointment in progress. If there are
   more than four appointments tomorrow, open the rest from the link at the
   end of the schedule.
2. Use **Preview** to choose a layout, rotate, change appearance, select a
   screen or change the active device. Use the controls tab at the right edge or
   Ctrl/Command + Shift + L to hide or reveal it. Click **Preview** to
   collapse the extra controls. The Screen menu groups presets by app and
   only offers named profiles that exist on this device. On a narrow screen
   use Device to switch copies. On a phone, Kitchen starts in portrait
   or landscape to match the window. Rotate turns the simulated screen.
   A layout change preserves the device. Choosing Family
   Screen switches to the kitchen copy. A new household can add one when asked.
   **Text size** previews standard, large and largest type on the phone
   and personal tablet. Increase it during an edit. Today becomes a single
   scrolling board and the tablet list, address book and photo index move
   behind Back. At the largest size, Household gives names and suggestions
   more room by hiding decorative pictures. On a narrow page tap the date
   above a to-do to open it, or use its checkbox to mark it done.
   The Mac and Family Screen keep their own typography.
   These sizes approximate iOS, including fixed-size navigation labels.
   The selector is local to the open tab. **Appearance** follows the browser
   by default. Choose Light or Dark to keep that palette while moving between
   pages and sheets. In **Customize Today** on a phone
   or tablet, drag a card’s handle, tap it for arrows, or focus the handle
   and use the arrow keys, Home or End. Escape cancels a drag. Choose Save
   to apply the layout to this device.
   On Mac, choose **Customize** above Today. Starter layouts and individual
   changes apply immediately to that device. Use the yellow button on a
   card to switch its style. The panel also changes size, order and visibility.
   **Reset to default** follows the household’s apps again. **Done** or
   Escape closes the panel and leaves your changes in place.
3. On desktop, pick **Side by side** and choose the second device. Each pane
   has its own navigation. In a wide window, phone and Kitchen give the
   larger pane to Kitchen. A Mac or tablet beside Kitchen divides the space equally.
   Pause sync, add different items to Groceries on Sam
   and Jo, then resume. In Kitchen → Lists, tap anywhere on an item to
   tick it off or hold it to see who added it. Look for the private birthday
   list on a phone. The fictional kitchen’s grown-up code is **2468**.
   While paused, a phone with unsent edits shows a notice on Today and Household
   after 30 seconds. Resume or reopen to sync the saved edits. Invite,
   removal and recovery key changes require sync to be on. If the mailbox
   is interrupted, keep editing locally and choose **Retry sync** when ready.
   Pull down from the top of Lists, Chores, To-dos, Address book or Photos
   on a personal touch device to run one sync. With a keyboard you can also
   press ⌘R from a personal tab if the browser passes it through. Close any
   modal editor first. Like **Sync now** in About, these actions leave the
   preview’s pause switch alone. Reopening after offline
   groceries shows the saved copy first. Today says **Catching up…** if
   the delivery takes more than two seconds.
   The last sync time only advances after all active devices finish.
   Settings → About remembers when that last happened across reloads.
   **Copy diagnostics** includes the sync status, role and device count
   and leaves out household records and recovery words. About also has
   licences for the browser models, fonts and libraries. On Mac, open
   a font’s licence to read it in place.
   Try leaving both phones on **Edit chore** for Feed Biscuit. Change its
   name on Sam and its stars on Jo. Save Jo first, then Sam. Both edits
   should be visible when you reopen the chore. With sync paused, try
   completing **Buy stamps** on both phones, resume and tap **Undo** on
   Sam. Jo's completion remains under **Done lately** in All to-dos.
   With sync on, try moving the same event to two different days or editing
   a to-do title on both phones. The second save keeps the draft open so
   you can review the change. Edits to separate fields still combine.
4. In Planner, open Eli’s field trip. Move its date, then look at the packing
   task on Jo and in Kitchen → Week. Undo on Sam. On a phone, drag the
   event grip or tap it to expand the sheet at standard text size. Try
   **Again and again** in a new to-do.
   Swipe right on a personal to-do to mark it done, or left for **Not
   needed** and, on repeats, **Skip this time**. Hold, right-click or press
   Shift+F10 to credit someone else or edit the task. On Today a local
   completion stays struck until you leave or the day changes. In All
   to-dos the row closes after a brief pause. Open **Done lately** to take
   back a tick, including one from another device.
   Give a completed one-off a different due date in Edit. Choose **Keep it
   done** to keep the date and person who did it, or **Mark it not done**
   to bring it back. Undo reverses the timing and completion changes together.
   Open **Book Biscuit’s grooming** and mark it done. Choose the appointment
   from that week’s events, or add one with Biscuit and Paws & Claws already
   selected. The repeating task now follows the appointment. Its detail
   shows the previous completion and the date of the next visit.
   With no prior completion, choose **Not sure** and set the first due date.
   On the first dated to-do, preview reminders for this device. **Not now**
   defers the offer for a week. The morning plan starts at 8 am. In
   Settings → Reminders, tap a preview to open a task. Hold, right-click
   or press Shift+F10 for **Done** or **Skip this time** on a repeat.
   These actions change the actual task. **Show in this tab** delivers
   reminders while the device stays open, even offline. **Turn on reminders**
   in the first offer or **Allow browser alerts** in the plan asks permission
   to show the title outside the tab. Titles can appear on the lock screen.
   If access is denied or unavailable, the actions stay in the tab.
   Each personal device opts in separately. Switching to Kitchen removes its
   personal alerts. A suspended tab can be late and a closed tab cannot wake
   itself. No push subscription or advance system schedule is created.
   Use **What’s it about?** to link people, animals, providers or things.
   On larger screens use the arrow keys to change the selected row. Try adding a family note to Dentist.
   The original calendar note stays separate. Riveras events start with
   **Homefellow only** as the destination so you can edit and undo a new
   appointment. The iOS seed selects Family. To test that path, set **New
   events go to** to Family in Settings. After the local example calendar
   accepts an event it owns that event’s time. Open Dentist and choose **Edit**
   on the device sending Family. Change the time, place or calendar notes,
   or remove the event from the example calendar. Changes return through
   the core calendar reader. The family note and participants stay separate.
   Other devices identify the sender. Phone numbers, links and addresses
   in calendar notes offer a local preview and Copy. Only a second explicit
   action opens another app or website. The browser may have no app for
   that action. Use Copy to keep the example local. If a sender takes over with only
   a shortened note, it can still edit the other fields.
   Kitchen’s calendar visibility, code, rest times and app switches
   are in Settings → Devices → Kitchen. On Kitchen open **Week**,
   tap **Add event** and enter a title. Choose the day and people,
   then tap the yellow button. When a code is required the keypad
   shows what you’re approving. Cancel returns to the draft. With
   **Anyone**, anyone can add, but changing or removing a saved event
   still requires the code. Open an all-day event to find **Remove event**.
   Switching to **Off** on Sam’s phone closes an open approval.
   Personal tablets in Family Screen also show only frame collections, until
   you choose **Back to the app**. In a new event, choose **Another day**.
   On Mac, click the day in words to open its calendar. On a phone or tablet
   the calendar opens in place. Arrow keys move one day or week, Page Up and Page Down
   move by month and Shift with those keys moves by year. Press Enter to pick.
5. **Welcome** in the household menu leaves the current store. Enter a made-up
   household name and add the first grown-up under **You**. The initial layout sets the new
   device’s type. Resizing it or switching layouts keeps that identity. The
   calendar week starts on Sunday or Monday according to the browser locale.
   Skip the calendar or choose local examples. Pick who each calendar belongs
   to and where new events go. Only calendars sharing full details can receive
   events. On Mac the week updates as you select calendars. Choose a sample
   weather location or leave it off. Invite a grown-up by name, add a second
   device or set up the Kitchen copy. **Enter your home** on Mac and **Go to
   Today** on mobile finish setup. Invitations open simulated devices in the
   same tab. No messages leave the browser. Household → Add has guided
   entry, catalogs and relationships. Try entering a birthday without
   a year or recording only the year a pet was born. When adding a car,
   choose the month it needs registration. Open its page to see the linked
   renewal, then change the date. On the Honda’s page, add an inspection
   date and use **Add a to-do for this** to open a task with the vehicle and
   date already selected. Oil changes have a separate interval. Choose
   **Something else** to enter a custom detail. Reopen it to rename it.
   The new household and the Riveras use different local storage slots. The first
   device’s welcome card follows setup for a week. Adding an event or to-do
   reveals the remaining steps. Not now hides suggestions locally for a week.
   On Biscuit’s page, tap the portrait. Swipe through the dogs or open
   **All faces** for all eight groups. Try a painting, a letter (a paw on
   Mac for pets) or **Choose a sample photo**. Save the picture to share
   it with the other household copies.

   On a phone or tablet, tap **Add a photo** to choose a file or take a photo.
   On Mac, **Choose a photo** opens the file picker directly. Use a fictional
   example. Only **Take a photo** requests camera access. **Capture picture** ends the preview and opens the same crop
   as file selection. **Stop camera** discards it. Setup, joining and
   Household all offer this choice. A pending setup draft
   can keep the cropped JPEG locally until setup finishes or you reset it.
   Fit it with a drag and pinch or the size slider and arrow keys. **Use photo**
   previews the crop. **Save** stores a JPEG on the current device. Pause
   sync before saving to compare Sam’s and Jo’s pictures, then resume.
   For an independent example open the following path on the local server.

   ```text
   /?scene=fitBiscuit&layout=phone&preview=1
   ```

6. **Share into Homefellow** in Preview opens examples or a file picker.
   You can also drop or paste fictional pictures or one fictional CSV or
   TSV (up to 1 MiB) on a personal preview. Review photos, then save to a
   collection or make one. A child can add to existing collections.
   The tab accepts these handoffs while open. There is no OS share inbox.
7. To try removal and restoration without affecting saved data, open
   either path on the preview server.

   ```text
   /?scene=removed&layout=phone&preview=1
   /?scene=restored&layout=phone&preview=1
   ```

   A removed phone has a read-only snapshot of its Home pages. An example
   restored without keys requires another local invitation or the demo
   recovery key. Both can be cleared after confirmation. Removed displays
   cannot open Home. No system backup or keychain access is involved.
   If opening a saved household fails, use **Try again** first. A newer
   database requires an update. If the browser can identify one damaged
   device, **Start fresh** asks before clearing that copy. **Cancel** leaves
   it intact. After a reset, **Join again with an invite** opens the invitation
   on a working grown-up’s device. Resetting the only device erases that
   household and its backup keys. The other household on Welcome stays separate.

   On Mac, **Settings → About** also has a per-device reset in **For testing**.
   Click **Version** seven times to reveal it. **Reset local household**
   asks before clearing this device’s keys, unsent changes, photos and chats.
   If another copy remains, rejoin from the cleared device or switch to
   a working one. Clearing the last copy returns to setup. This action is
   available for a household you started. The Riveras and temporary examples
   have it disabled. **Reset demo household** is a separate action that
   clears all the simulated devices in the selected household.

   On a grown-up’s device, open **Settings → Recovery code**. A practice
   unlock shows the layout for writing down 24 words. Only the clearly marked,
   inert example can be printed or saved as text. The working demo key stays
   inside the local household. Replacing it through the core invalidates older
   backups and alerts other grown-ups. An interrupted replacement prompts again
   in Settings. Changing devices or leaving the page hides the practice words.
   The browser saves an encrypted backup locally on return after 20 hours
   and after a change to the recovery key. It also refreshes a backup dated
   in the future after a clock correction. Copies saved by hand remain separate.
   **Save a backup** downloads a signed, encrypted `.hfbackup` file without
   photos. **Bring in a backup** accepts only an unchanged file this demo
   exported for the same saved household in this browser. Check it before
   resetting or clearing browser data, which removes access to every copy.
   On Welcome, **Use a recovery code** offers a saved local key or a
   24-word exercise with an optional file. Enter only the example using the
   choices or paste its practice sheet. Confirm the device belongs to a
   grown-up, then choose the right person. A child needs an invitation.
   After recovery or **Set up a new phone of mine**, open **Devices** on
   the new phone to keep or remove the old copy. Bring in a backup before
   removing the phone that saved it. In **Someone moving out**, check
   which devices to remove and unlock the exercise to confirm. Unchecked
   devices retain access. Setting **Lives here** to **No** in another
   person’s editor opens the same decision if they have a current device.
8. From Welcome choose **I have an invite** for an existing local household.
   To prepare an invitation first, choose **Invite someone** in Settings
   on a grown-up’s device. Choose the role. **Send a link** lets you copy
   a one-use local link. Open it in the same browser or paste it on the
   invitation page. **Show a code to scan** saves a QR image. Choose the
   saved PNG or a photo under **Scan the code**, or choose **Scan with
   camera**. Only local demo invitations work. These paths use the same
   invitation for a day. There is no outside message, and no
   automatic enrollment. Only a random example identifier leaves the
   local store, never a signed invitation or keys. The new device’s
   arrival appears on the original phone after someone picks a name.
   **View devices** opens the roster.

   For a transfer between two local devices, open Settings → Devices →
   **Add a device side by side**. Display the receiving device’s code,
   read it from the other simulated device, a photo or the camera, or
   choose **Paste a code**. **Copy the code** copies a local demo reference.
   If clipboard access is blocked, copy the selected text by hand. Your
   system clipboard may keep or sync that text. The pairing ends after ten
   minutes. Compare the two numbers and choose the person or shared screen.
   In **Invite someone → They’re here with me**, **Send a link instead**
   ends pairing and makes a one-use invitation for the selected role.
   **Set up a new phone of mine** offers the same transfer with your name
   already chosen. **I have an invite** on Welcome also offers this exchange.
   On a tablet **Make this a family screen** displays a local pairing code
   right away. Scan or show it as text, compare the numbers and name the
   screen. **They don’t match** cancels the attempt. **Try again** makes
   a new code. **Use a local invitation** opens the one-use alternative.
   **Set up for myself instead** goes back to the personal setup draft.

   You can also try both ends of the exchange directly on the Welcome page.
   Pick a role and device type, accept the demo invitation and identify the
   person on that copy. Use **Someone else** to enter a fictional new name.
   A grown-up can choose a portrait, match the Family example to the existing
   shared calendar or add a separate one. Settings → Connected calendars
   lets a linked device take over sharing. It only has its own local examples
   and what has been shared with it.
   To try an invitation where the first copy is missing, open this path.

   ```text
   /?scene=waiting&layout=phone&preview=1
   ```

   This starts a separate temporary Riveras
   household with sync paused. Edit groceries on Jo's phone, return to the
   joining device and choose **Resume local sync**. Continue once its copy
   arrives. The roster comes from that copy. Pick Sam and open Groceries to
   see Jo's edit.

   To try catching up from an older copy, open this path.

   ```text
   /?scene=overdue&layout=phone&preview=1
   ```

   Jo has waited a minute. Sam added Ripe pears over a month ago. Receive the
   change from Sam’s copy, bring in the encrypted demo backup, or choose
   **Carry on without it**. In the last case, add something on Jo’s copy
   and tap **Resume local sync** on Today. Both groceries should be there.
   The backup path leaves sync paused until you resume it in Preview.

   In either waiting example, choose **Hold another device next to this one**.
   Pick a grown-up’s personal device with a complete copy. Display and scan
   the local code, compare both numbers, then choose **Bring it up to date**.
   Jo’s overdue device receives a sealed copy directly. On the newly joined
   phone, the original request can finish through local sync while the two
   devices refresh membership. The result tells you which happened. The
   device keeps its keys, local edits and place on the roster. Automatic
   delivery stays paused in the preview.

   On a new device still waiting after one minute, **Carry on without it**
   opens **Which one are you?**. Use **Someone else** if no names have
   arrived. Try Sam and add a to-do. This device starts with local time
   and no optional apps unless you enable them. Use **Resume local sync**
   to receive the original roster. When a second Sam arrives, choose
   **They’re different people** to keep both pages or **They’re the same
   person** on a grown-up’s device to combine the two. Undo separates them
   again. The to-do survives either choice.

   To combine two existing pages, open **Household** and select the person
   to keep. On a grown-up’s device choose **More → Put two people together**.
   Select the duplicate under **The same person as**. Check both names before
   choosing **Put together**. Linked items, notes and other names move onto
   the selected page. **Undo** separates the two pages again.
9. In Settings → Devices, **Set up a new phone of mine** carries the current
   person into a separate copy. **Add a device side by side** also lets you
   choose a child’s tablet or a shared screen. A grown-up can make a child’s
   tablet shared. The previous owner returns when sharing is off. A device
   with no previous owner asks a child to identify themselves. Swipe a
   device row or open the Mac context menu to try removal.
10. **Home hub example** in Preview opens a separate temporary household.
    Open Home hub in Devices. The four write switches start off. Choose
    **Example hub** under Address and open Photos → Home library on that
    device. Try selecting the same album, year, favorite and people together.
    **Albums only** offers year and favorite filters without word or people
    search. Clearing filters keeps the current album. **Offline example**
    simulates an unavailable library. Picks save to household collections.
    Another device sees those copies but has its own address choice. In a
    holiday card kit the device tries to get print originals for its home
    library picks and uses the saved images if the library is unreachable.
    The fifth device has its own store and keys. It checks requests and seals the
    replies locally using bundled photos and example tags.
    No network hub, address, or always-on process is needed.
    With an address selected, open **Ask uses → Ask through Home hub**.
    A new chat can look up records on the hub’s own copy. The hub cannot
    propose changes. Tap **Stop** to stop waiting or **Try again** after
    a failure. Try the offline example before choosing a working address.
    Opening a saved personal chat continues it on this device.
    This temporary example uses the browser’s optional model. Leave Ask
    and come back while it works. Reloading clears the example.
11. Newly joined Family Screens open **Keep it on this screen** once. Hold
    or right-click the clock, or focus it and press Shift+F10, to see it again.
    Android has a short **Apps** menu of allowed destinations. The iPad
    layout also offers **Family Screen help** and **Rest now** there. The optional
    **Keep the display awake** switch requests a browser wake lock while
    this tab and display stay visible. Battery settings may override it.
    **Full screen** fills the display with just that frame where supported.
    Hold the clock and choose **Exit full screen** to leave. This hides
    the preview controls while you’re showing the frame. Anyone can exit.
    **Keep the tablet in one app** explains device pinning and Guided Access.
    Those controls and physical brightness remain with the operating system.
    **Photo frame** asks for the grown-up code when set. Choose
    a shared frame collection, photos from this device, sample pictures or
    an example hub album. **Add photos** lets you review up to 50 files at a
    time. Keep up to 200 on this tablet. Copies in the saved demo stay in
    this browser and out of household sync and backups. They disappear
    when you remove them or reset this household. Use fictional images
    in a demo. Changing a screen’s code closes its open picker.
    In the temporary Home hub example, choose an address on Kitchen
    to see the hub’s albums. The frame can fetch the current picture
    at display size. It can’t search people or request print originals.
    An unavailable album falls back to local photos or the house painting.
    Tap the clock, the photo on Today or **Rest now** in screen help. When night
    begins, the dark clock replaces pictures, even on a display already at
    rest. Changing night hours from a phone updates the resting display.
    Under **Chores**, tap Feed Biscuit twice within five seconds to undo
    an accidental tick. Later corrections and ticks from another device
    require the grown-up code on Kitchen. A grown-up’s personal tablet
    retains its own permissions while displaying Family Screen.
    **Back to the app** restores its personal shortcuts. The frame hides
    private lists, personal Ask and the rest of Household. After five
    wrong codes the screen asks you to wait. The wait survives reload.
    With sample weather on, a wide screen also shows the temperature
    beside the clock in Week, Month, Chores and Lists. Week shows each
    sample high and low next to its date for the next seven days.
    Tap an event on Today or any day in Week to see the day by person.
    The day shows everyone living here and any pet with an appointment.
    Tap an event again for its details. Back or Escape closes the day sheet
    and restores the selected face on the board. Changing places shows
    everyone again. On Android, Back also clears a face filter before
    returning to Today.
    On a fresh Riveras screen, tick **Feed Biscuit** and **Make the bed**
    for Eli. This earns Movie night. A grown-up’s other device shows a
    one-time in-app preview when Reminders is on. Choose **See chores**
    to mark the reward given after movie night. The grown-up can also opt
    in to browser alerts while the tab is open. To edit or remove a
    reward, hold its row in **Saving for**, right-click or use Shift+F10.
    Swipe left under **All chores** to remove a chore. Stars it earned
    stay, and **Undo** brings it back. If two people edit the same field
    or the star count changes before a reward is given, check the chart
    and try again.
    On Eli’s phone or tablet, Today shows **Your chores** with his own
    stars and the family’s progress. Tick a chore there or open the full
    chart. A grown-up can correct a tick on that chart.
12. On Mac, use ⌘F to search Household, Settings or chats. Open a Household page and
    press ⌘E to edit. Use ⌘[ to go back and ⌘] to move forward in Settings.
    In Calendar, press ⌘← or ⌘→ to page, and ⌘T to return to today. Choose
    Month and select a date twice to open it. Right-click or press Shift+F10
    on a date in Week or Month to open Day, start an event or add a to-do.
    From Today, **Ask** or ⌘K opens a separate chat with the household name
    as a removable topic. Close it to return to Today. Use **Ask** in the
    sidebar for your earlier conversation and the three recorded suggestions.
    In an active Ask conversation, ⌘. stops generation. Some browsers reserve
    these shortcuts. The same controls are available on screen.
    With two devices open, shortcuts follow the active pane. While a modal
    editor is open, navigation shortcuts leave the draft in place.
13. Try **Address book** on Mac. Search with ⌘F, use the arrow keys to move
    between households, choose the card year, then filter to **Missing an
    address**. Use ⌘E to edit a household. In **Photos**, open a collection,
    choose **Add photos** and try **From files** or **Curate a folder**.
    Use the bundled photos, choose fictional pictures from this device or
    drop files onto a collection. A phone or tablet also offers **Choose photos**.
    Review your selection and add optional captions before saving. Cancel
    leaves the collection alone. Only a small JPEG and the day taken, when
    available, travel with the pick. Choose or drop a folder to compare up
    to 300 pictures from its subfolders. Changing a filter keeps earlier
    picks, including those hidden by the new filter. Example folders
    have sample rankings and face counts. For your own files the browser
    compares sharpness, exposure and similar shots locally. Where system
    face counting is unavailable use **Mark people** in a folder, or open
    a photo and set **People in this photo**. A group has at least three
    people. Counts belong to the open view and stay off other devices.
    The Riveras have eleven [AI-generated photos](RIVERA-PHOTOS.md).
    Open **Apps → Photos** on a phone or **Photos** on desktop to see
    the holiday card shortlist, lake trip and family portraits. The demo
    keeps the original keys for saved picks and the separate house artwork
    for idle screens. The prefilled collections reference the bundled samples. New picks
    transfer the JPEGs through the core’s encrypted file protocol. Turn a
    collection into a Frame album to make it available on Kitchen. Changing
    it back immediately takes its pictures off that display.
    On a holiday collection, **Export card kit** starts with the top six
    liked photos, or one if nobody has voted. Review the photos, optional
    greeting and recipient list. Download the ZIP, share the files where
    supported or choose a folder in a compatible desktop browser. The
    browser adds a number to keep earlier folders intact.
    On tablet, open **Photos** in Apps. Choose **Best shots**, open **Show**
    and turn on **Hide similar shots**. Change collections, rotate the
    tablet and go back to the first collection to see its own view again.
    Hold an album or address book entry to act on that row. A secondary
    click or Shift+F10 opens the same menu.
14. Use the names and portraits in a Mac event or to-do to assign it. In
    **What’s it about?**, choose Biscuit and The Honda. **Done** applies
    the links to the draft. Escape leaves them unchanged. ⌘Return saves
    the editor. On personal devices, moving the start time keeps the
    appointment length through midnight. Repeat edits apply to the series.
15. Search for **Biscuit** from Today, Household or All to-dos on a phone or
    tablet. iPad keeps the search field in its toolbar. Android opens it
    with Search and keeps the query when you return. Use ⌘F or
    Ctrl+F to select a query. Escape restores that page. Search for **the
    vet** to find the provider's local call example. Rotate the tablet,
    open All to-dos and use the arrow keys to move the inspector between
    tasks. **Apps** opens the library. Search for **holiday cards** or the
    name of a list. Open a list, start typing an item, visit Household and
    choose Apps to pick up the draft. Choose Apps again for the library.
    On a tablet choose **Shortcuts**, then **Edit shortcuts** to pin another
    app or swap the two numbered ones. The Mac sidebar also has an editor.

    In Lists, Address book or Photos on an iPad, narrow the window or choose
    larger text in Preview. When the index no longer fits beside your selection,
    the sidebar button shows the index. Choose an entry, or use **Show
    selection** to return to the same page. A list draft, address filter or
    album order stays in place.
16. Scroll down Today on a phone and add an item to Groceries. Press
    Return to add another. The field stays in view as the list grows.
    Tap Today again to return to the top. If Today couldn’t load the
    grocery card, choose **Open Groceries**. The rest of Today stays in place
    and Lists can read the items again when you select Groceries.
17. From a phone’s Household tab open Biscuit, then swipe in from the left to
    return. In Ask the same gesture opens Chats. Swipe the drawer left,
    tap the shaded chat, or use another tab. A wide tablet keeps chat
    history beside the conversation. In Settings on a phone pull the
    handle down to close it on iPhone, or use Back on Android. Android
    browsers with `CloseWatcher` can deliver a system Back request.
    It goes back one step, including in setup, a search or an editor.
    Going back from an app returns to Apps, then Today. Today and the
    first screen of a direct Ask visit leave Back to the browser.
    Use the on-screen button or Escape when the system reserves the gesture.
    Choose **Time zone** in Settings to find a zone by city, identifier or
    name. Try “Pacific Time” or “Los Angeles”. A tap updates the household.
    Children can see the setting. A grown-up can also save a different zone
    and first day of the week alongside a name and address under **Name**.
    Everyone on a personal device can choose a connected calendar for
    **New events go to**, including a calendar that shares busy times.
18. In Lists, tap a grocery anywhere to check it off. Open **Ticked off**
    and tap it again to put it back. Clear that section to offer up to
    six past items in a single row. Every device skips items still on
    either part of the list. Hold a row, right-click or press Shift+F10
    to see who added it. A grown-up can swipe left to reveal **Edit**
    and **Remove** on a phone or tablet. Edit right in the row. Return
    saves and Escape cancels. If another phone checks it off during an
    edit, look in the checked items drawer for the draft. The arrow
    above the list undoes the latest check or edit. Use **Hide keyboard**
    while typing to keep unfinished words until you return.
    In Android browsers the Chores heading has separate actions to
    create a chore or a reward. **List options** includes Share for a public
    list you manage in a narrow pane. A grown-up can clear the ticked
    items without expanding the drawer and use Undo to bring them back.
    Lists and Settings split evenly on tablets from 600 to 839 pixels
    wide if each side has at least 300 pixels left after navigation.
    The Android Settings page keeps the tablet navigation visible.
    The selected list and its unfinished text survive a trip to another
    tab and a return to a phone-sized window.
19. In Address book on a tablet, pick a year in the left column. The
    three buttons below each household apply to that year. The detail
    shows the current year and card history. On iPad, open **+** to add
    a household or import example addresses. In Android browsers, use
    **+** to add a household and **Address book options** to import.
    Address book and Photos open one page at a time below 840 pixels on
    Android. On wider tablets their index and the selected detail sit
    side by side. Try the **Address checked** switch,
    choose a date, then select tags or create a new one with Return.
    **Send address check** previews the greeting and address. Use **Copy**
    or, on supported devices, **Share address check** to open the system’s
    chooser. Only the text shown goes to the chooser. **Share CSV** offers
    the selected export when the browser supports sharing files.
    Opening a phone or mail link passes the reviewed number or address
    to the app that handles it. Use only invented examples and avoid
    placing calls or sending real messages.
    In **Import CSV**, choose a fictional CSV or tab-separated file. Review
    the column mapping, duplicates, missing fields and updates before importing.
    A file previously imported and then removed can restore its households
    and their card history with **Bring back removed households**. If a
    second phone edits a field the import would replace, compare the new
    value with the one in the file and choose **Use this preview** or Cancel.
    On a phone at large text sizes, look for **No address** under Search.

The demo stores SQLite files, simulated device keys, local calendars, sample
image copies and any demo backup together in IndexedDB. Setup drafts, including
names and fitted portraits, and device preferences
can also be in local storage. Reload keeps saved data. Concurrent tabs have a
version check and must reload on conflict. Use two panes of one tab for sync.
If the browser runs out of space while saving, keep the tab open. Your
latest changes stay in memory. Free space without clearing Homefellow’s
site data, then choose **Try saving again**. The browser retries the save
with the pending changes and checks again for writes from another tab.
**Reset** asks before erasing the selected household, including its devices and
local backup. During setup it clears just the draft and any household started
in that draft. Resetting the Riveras makes a fresh seed. Clearing site data loses
both households and the optional model cache. Use only invented examples. No
real invitation, account, recovery phrase or backup belongs in this client.

### Opening offline

On a personal device choose **Settings → About → Save app for offline use**.
Wait for **Ready to open offline** before disconnecting. Open the same address
in the same browser profile. The app, bundled photos and local engines,
including the barcode and English text reader, use about 57 MB. The three
suggested questions can play without a model. Download
a model or voice pack separately while connected to use those features offline.
The local devices still exchange edits through the in-browser mailbox.
Keep a tab open if the browser won’t allow offline installation.

To repair missing files, save the app again while connected. On Mac, a saved
copy also offers **Check for Updates** in About. The browser checks this
site for a new offline app and verifies its files. Keep using this tab while
an update waits. Finish your edits, then close all Homefellow tabs and reopen
to use the new version. A failed update keeps the earlier copy. **Remove
offline app files** leaves households, device preferences and separate
downloads intact. Only the demo’s own secure origin should serve its worker.
On a shared development origin the app refuses installation if another
worker already has the root scope.

## Household

The browser bridge accepts an optional command ID for the shared operations
marked `retry` in the Rust catalog. These include maintenance, list forms,
personal event creation and adding, editing or removing a to-do. The fourth argument to `core.call`
becomes `id` alongside `op`, `args` and `index`. A retry on that device uses
the same ID and request, even after reload. The journal checks the request
and the core records the token with the save. Old demo snapshots still open.
The shared [maintenance examples](../../crates/ffi/tests/fixtures/maintenance.json)
are test inputs only.

An appointment for a repeating to-do sends the reviewed round in `add_event`.
One entry records the event and its link. Editing an owned event can change its
title, time, assignments and family note in one entry. After reconciling a draft
with the latest fields, the editor supplies the latest event revision to the
core. Family Screen additions use the screen's own authorization and undo window.

For a dependent form, `Household.write` sends one group to the browser engine.
Each step names an allowed operation and its fields. Only the new entity, list,
to-do, event or photo collection can supply an ID to a following step. The
browser-only `apply_edits` envelope contains these steps and a delivery ID.
Each edit goes through the original command, permission check and save.
The local store commits all the entries together. A refusal rolls them back
before sync and discards staged photos. An example calendar receives a booked
event only after commit. Undo of the form follows the same rule in reverse.
Existing copies still sync ordinary individual V1 entries.

Personal devices keep **Today**, **Planner**, **Ask**, **Household** and **Apps** in
that order. Use ⌘1 through ⌘5 or Ctrl+1 through Ctrl+5 where the browser
allows. The next four numbers open Lists, Chores, Address book and Photos
when available. On a wide tablet or Mac, expand the sidebar to show the
enabled apps in shortcut order. Family Screen has its own limited menu.

**Apps** shows up to three active lists. Searching also finds completed
lists. From a grown-up’s device, **Manage apps** lets you turn an app off.
Look for the app under **Add to your household**, choose **Turn On** and
open it to see the original data. A child sees only the enabled apps.

Open **Household** to see family portraits and the eight areas. **Pets** appears
with a pet or a pet provider. **Vehicles** stays available until the family explicitly
says there are none and there are no records in the area. iPhone and iPad open
each area as a page. In a browser reporting Android, tap an area to expand it
on the board. Several can stay open together. Try **Options for Fridge → Later**,
close Kitchen and save the fridge from **Later**. The board reopens Kitchen
and brings the saved row into view. The search button opens a separate
search view. **Back** from a result keeps the query. Mac keeps the saved
rows visible in each panel. On Android tablets and Mac, expanding a panel
leaves the other columns in place. The Android board fits up to three
columns in the space left by the sidebar. Expand or collapse it to see
the areas rearrange with the same panels open.

Choose **Add → A pet → Dog**. Keep the suggested name or type Pepper.
**More about Pepper** offers a partial birth date, grooming preferences, usual food,
microchip and renewal dates. Switching kinds keeps your name and only saves
details that apply to that kind. An existing nickname can open the original
page or let you add another family member. **Choose a sample photo** fits
a local picture before saving. Undo takes back the new page and its picture.
The temporary `homeGone` preview shows how to bring back a sold vehicle.

Try **Kitchen → Fridge → LG → Save now**. Open **The fridge** and choose
**Add model number**. Save `001-A`, then choose **Add location** and enter Garage.
Search for “Garage fridge” on Jo’s device. Choose **Home systems → Air filter**
to edit the existing unit. If more than one unit takes a filter, choose the unit first.
The area’s add menu also lets you start a second item of the same kind.
If two items have the same name, the warning shows the saved item’s brand and
location, or the year and model for a vehicle. **Open** takes you to the
original. **Add another** lets you keep separate details on a second page.

Search for “air filter” on the board or under **Add**. Saved units appear first.
**Air filter** opens the size for one unit, offers a choice if you have several,
or helps you add a furnace or air conditioner to an empty home. It doesn’t set
a reminder. Try “Pilot” to start with the year, “Fridge” for the brand or
“Boiler” for a custom appliance. If a name is missing from the catalog, Add
offers to save it as an item at home or as someone who helps.

In **Insurance**, choose **Health insurance** and a company to save just those
two facts. **Add by company name** lets you save the insurer without a coverage
type. There’s no need to add a policy number or link anyone. Changing the
coverage before you save clears the previous number and selections. You can
keep different policies with one company separate.

In **Family care**, try **Choose Eli’s doctor**. Type a practice name or use
a local example. Specialty and contact details are optional. Choose another
child’s doctor to link the same practice again. Starting in **Add** leaves the
people and pets unselected. A suggestion about one person or pet carries just
that selection into the form. Links already saved for that role appear above
the other choices. A vet can also be a groomer for the same pet.

For a provider in **Add**, try **Choose from Contacts**. On a supported
secure page, **Choose a contact on this device** opens the browser’s
single-contact picker. Use a fictional contact only. Review the name and
first available phone, email and postal address. Discard the result or
use it in the draft. You can edit the details and type a website before
saving. The local example and **Type a name** work without device access.

**More questions** opens all applicable questions together. Answer them in
any order or choose **Done**. **Not sure** puts that question away until
the next visit. An explicit **No cars or bikes** is shared and can be undone.
For a dentist you can select just one child. Enter “Dr Rivera at Mint Street”
and choose the split suggestion to save the name, address and links in one
change. **Add** keeps the words together as the provider’s name.
The card shows the saved provider and whose it is. Tap the confirmation
sentence to open the page. **Undo** takes back the answer even if you
close the question sheet while the card is still visible.

On an open Household page, scroll until the name appears in the toolbar.
**Back** and **Edit** stay in reach. **Add to page** offers a linked to-do,
note or detail. Use **More → Event** for a browser shortcut to a calendar
event with this record selected. On Android, try a tablet with at least
760 pixels remaining beside the rail. Scroll the notes and the facts
independently, visit a provider and go back. In a narrower window those
sections return to one page with actions at the foot.

On Mac, right-click a detail or press Shift+F10 and choose **Who set this?**.
The name and date follow the saved value, including a change from another
device. **Copy** uses the displayed words. Policy and account numbers have
no Copy shortcut. **Change** still asks before showing the number.

Choose **Add → A car or bike → Trailer** and save just its name. Try **Plate**
or **Picture** at the top of the page. Android and Mac also offer a provider
shortcut. Save a plate and choose **Undo** to see those prompts again.
On iPhone and iPad, a car with make, model and year offers **Registration
month** followed by **Powertrain** when those details are unknown.

From **Biscuit**, open **Paws & Claws**. Tick **Take Biscuit to the groomer**.
Check the last visit and the new target week. This device keeps the tick in
view with **Undo**. The other devices show the next visit. Android places the
task at the start of its target week. Apple layouts use the due day for its
calendar date. On **Eli**, open **See all 6** under **Coming up** to see the
rest of his schedule, including his field trip and birthday.

On a page under **Notes**, tap a note to edit its date, words or **Private**
setting. Hold the note, right-click or press Shift+F10 to change its privacy
or remove it directly. **Undo** puts it back. A private note stays visible
on the household’s personal devices, including a child’s. **Show on family
screens** clears that restriction. The screen itself still has no Household
pages. Switching a personal tablet into Family Screen hides them too.

On **Biscuit** choose **Choose a provider**. Search for a saved practice or use
**Add a new provider**. The practice gets its own page first. Confirm the role
to link it to Biscuit. Use the menu beside the practice to remove just one
role. On the practice page, **Link people or items** supports several selections
and one Undo. You can search by room or make to tell two furnaces apart.
**Link to policy** starts with records that match the coverage. **Show all
records** opens the full directory and lets you change the role.

Saving from the board’s **Add** button opens the new page. **Back** returns
to the board or the search underneath it. Saving inside an area leaves that area
open and offers **Open** and **Undo**. Try **Kitchen → Add a kitchen appliance
→ Something else** with a name only. It goes in Home systems. Choose Kitchen
as its room to show it in both places with one bookmark. For a fridge you can
start with just **Room**. Back through the choices to revise an answer. If you
go back to the Add search with unsaved answers, **Keep editing** restores
the draft, and **Discard** restores your original results.

Bookmark a saved item or open the options beside a suggestion to move it to **Later**.
The board groups those choices by area. Hidden suggestions can be restored in their
area. These choices are local to this person on this device. Saving an item and
editing its details use the same core and local encrypted sync as the rest of the app.

A page edit saves its fields, aliases and color in one change. Notes include the
Family Screen privacy choice in the same save. If someone else changed the record
while you were editing, reopen it to see their changes before trying again.
On a removed device **See what’s here** opens a read-only index of saved areas.
Account and legacy identifier values stay masked in that index. In a personal
demo the reveal prompt explains that biometric authentication is unavailable.
Use fictional numbers only.

Try the temporary car policy at `/?preview=1&scene=policy&layout=phone`.
The policy and claims information appear side by side on a wider screen.
When adding a provider, the review distinguishes a policy or member number
from other account numbers. Leave it blank or use a fictional value. Edit
shows the saved mask until you ask to see the number. A window blur hides a
draft and shows the original mask again. Continuing requires a new
confirmation. If another device changes the number while you’re editing,
reopen the record before making a correction. The sample uses a local
confirmation in place of system authentication. It offers no copy action
for that field. Other contact rows offer a local preview, Copy and Change.
The policy preview uses its own temporary copy of the Riveras.

In **Vehicles → The Honda**, open the model or year to see the saved choice.
Search for a model or enter one yourself. Use **Earlier years** or **Type a year**
for a year outside the first set. Updating one answer keeps the others. Use
**Edit** to change make, model and year together. If you record an electric
powertrain, previous engine service and saved oil intervals stay available.
When adding a car, **Save now** keeps what you know. **Review** lets you change
answers and check an optional registration date before saving.

In **Household → Add → A car or bike**, tap **Scan the VIN** on a phone or tablet
to read printed text or a barcode. **Enter a VIN** (**Type the VIN** on Android
and Mac) also lets you type a fictional number, try an example or choose a picture.
Check the number, make and year before choosing **Use this**.

For cars, trailers and motorcycles, adding the VIN from **Review** keeps the details
you already picked, including the registration reminder. Review shows the last four
digits. Open the saved vehicle to see the whole number.

**Find the model** recognizes two local examples, the 2003 Accord
(`1HGCM82633A004352`) and the 2019 Pilot (`5FNYF6H59KB047312`).
For another VIN, choose or type the model. **Search more** looks through
additional trims and commercial vehicles from the repository’s vPIC list.
The demo sends no vehicle information to NHTSA.

From **The Honda → Add a detail → Oil change every**, enter a whole number
from 1 to 9,999 or step it up or down. Choose days, weeks, months or years.
**Edit** also offers presets of three months, six months and one year. Choose **Not said**
to remove the interval. An incomplete number keeps Save disabled.

When adding equipment, take or choose a label photo. Check the recognized
lines and pick the model and serial number separately. Skip any missing
answer. Edit the numbers by hand before saving. This reader keeps the photo
in the open draft, outside the household and the photo library.

Only use fictional details. The browser loads the scanner when you ask to
scan or install the offline app. It reads pictures locally and asks for
camera access only if you choose a camera action. Use **Stop scanning**
to turn it off. **Switch camera** appears in a scan or portrait preview
when the browser reports another lens after permission. The previous
camera stops before the next one starts. Hiding the page or switching
devices stops the preview. You can still choose files and type when the
camera is unavailable.

From **Home systems → Add equipment**, try **Solar panels → Canadian Solar**.
Choose 24 panels and enter the exact size, including the decimal separator on the
label. Change the brand from the answer above the form. The count and size stay
in place. You can leave any answer blank or tap an inverter type or battery
capacity twice to clear it.

A size, filter code or installation age alone adds no reminders. Turn on **Remind
me to change the filter**, choose a 1–12 month interval and check the first due
date. The room and filter location are separate answers. For alarms, choose
battery replacement and monthly testing independently. Sealed batteries remove
the replacement choice. A yearly flush is available for a tank water heater.
Changing to tankless drops the pending flush. These choices apply to new
equipment. Logging work on an existing page is separate.

On **Biscuit → Log care** or **The Honda → Log maintenance**, select one or
more jobs. A note, year, month, day or vehicle reading is enough. A grown-up can
also choose linked repeating to-dos for an exact day. **Undo** takes back the
whole visit, including those completions. Changing or removing an individual job
later leaves the to-dos alone. **All records** expands the history, and
**Show recent** returns to the highlights and the latest vehicle reading.
On a child’s device the visit history is read-only.

Open **Home systems → The furnace** to change the filter size or location.
**Save and set a reminder** saves the size, then opens a separate to-do. **Add
to list** asks where to put the supply, even after you create a list. It leaves
service history and reminders alone. Use **Log change** to record actual work.

## Local Ask

Ask uses the current device’s personal chat tables and permissions. It is absent
on Family Screens.

**Sharing the demo.** The root opens Welcome on a first visit and resumes
the active household on return. Use `/?scene=ask` or the original
`/?scene=tryAsk` to start in Sam’s Ask tab, `/?scene=photos` for Photos,
or `/?scene=groceries` for the list. Each link opens the same Riveras
in this browser. Chat history, edits and device preferences survive reload.
A link to the sample family leaves an active personal household available
at the root. The **Reset** control asks before erasing the selected household.

Sam’s suggestions start with Eli’s field trip, Biscuit’s vet and a grocery
change. If a recording no longer matches the records, the packing list can
take its place. Earlier saved families keep their original dates and edits.

**The browser agent.** The first Ask turn imports [oi-kit](agent/src/lib.rs)
from the same origin. Saving the app offline includes this module. The
[adapter](ui/ask/agent.ts) supplies a fresh provider and the current
device’s tools to each turn. Both types of question use oi-kit’s Rust
state machine. Wllama handles live token generation. A suggestion supplies
recorded model responses instead. The same WASI household enforces access,
prepares changes and records decisions for both.

`node scripts/check-agent.mjs` tests the compiled agent with a deterministic
provider, including rejected batches and repeated call IDs. To verify live
inference, start the server with the pinned model paths described below,
then run `PREVIEW=http://127.0.0.1:8927 npm run test:ask`. For a compact
model test with the network disabled after setup, run
`PREVIEW=http://127.0.0.1:8927 ASK_REAL=1 ASK_OFFLINE=1 npx playwright test offline-ask --project webkit --trace off`.

Tap a suggestion to replay a turn. The [four recordings](ui/ask/native-examples.json)
come from native oi-kit runs with Ask 2B on a December 14, 2026 sample of
the Riveras’ records. Each recording keeps the question, ordered calls and
arguments, and final answer from one run. The browser runs the tools again
against the current Rust store. A live model can give a different answer.

The trace gives the duration of each model call in milliseconds (`calls`).
Playback shortens long waits and leaves time to read each step. The log
doesn’t time individual tokens. The player spaces them evenly using the
answer’s token boundaries (`ends`, UTF-16 offsets from the Ask 2B tokenizer).
Run `node scripts/check-ask-playback.mjs <ask-tour.jsonl>` with the original
native log to check the tool sequence, arguments, results, answer, number
of tokens and call durations. Keep raw logs outside the public bundle.

Homefellow checks the relevant records before offering each suggestion
and again during playback. The grocery turn requires confirmation mode.
The store issues a fresh proposal that supports review, approval and Undo.
Use **More questions** or **New chat** to try another. A suggestion never
uses text in the composer. When the previous page supplies a question,
a separate **Draft** button below the empty composer fills it for editing.
Submitting that draft uses live Ask.

**Custom questions.** Type and submit a question to use the browser model.
On first use, review the download size and select **Download & ask**.
Opening the demo or playing a suggestion requires no model download.
Typed questions always use live inference, even when the text matches a
suggestion. The browser runs Wllama and the Rust tools compiled to WebAssembly.

On a phone, each completed lookup appears in the conversation with a
short result when available. **Sources** opens the underlying records.
Larger screens show the lookup chips and cards directly. The browser
keeps the last 20 turns’ activity and source cards in memory per personal
device. Deleting a chat clears its activity. Approval and Undo stay beside
the proposed change.

In Chats search titles and earlier questions. Cancel clears a touch search.
Swipe a chat row left to reveal Remove, hold the row or use its trash button.
The confirmation deletes the chat on this device and leaves saved changes in
place. On a Mac you can also press Delete on the row. Hold an answer or
right-click for Copy answer and Ask again. Ask again fills a draft. Return
on a phone starts a new line and the down arrow hides the keyboard.

In **Ask uses → A computer at home**, select **Use example** to try the
computer setup with the current browser model. Get the model under
**On this browser** first. **Test** asks for a single word without giving the
model any household records or tools. A successful reply shows the elapsed
time and selects the example for that device. Subsequent live questions use
the core’s full guidance for a computer and the same permissions and approval
cards. Choose **On this browser** to switch back. The preview never contacts a
typed address. Its same-origin network policy excludes a separate server
on your network. The home hub switch independently selects the temporary
hub for new chats.

To exercise this flow with the actual local weights, start the preview with both
models available and run the optional test against its local URL.

```sh
PREVIEW=http://127.0.0.1:8927 ASK_TOUR_REAL=1 npx playwright test ask-tour --grep 'A custom follow-up' --project chromium --workers 1 --trace off
PREVIEW=http://127.0.0.1:8927 ASK_HUB=1 npx playwright test hub-ask --grep 'Real hub' --workers 1 --trace off
PREVIEW=http://127.0.0.1:8927 ASK_COMPUTER=1 npx playwright test ask-computer --grep 'Real computer' --workers 1 --trace off
```

In a new household, **Ask** uses the current personal device and its records.
The list, Household page or calendar that brought you here can supply a suggestion.
On phones, **Download options** opens the model picker.
**Download & ask** queues the question in memory until the transfer finishes.
Cancel the question to keep downloading, or stop both and keep the draft.
Changing chats, leaving the household, losing access and closing the tab
cancel the queued send. A paused transfer requires a new send.

While Ask works, you can navigate within this tab. The Ask tab shows a yellow
dot while busy and a dark dot when a reply is waiting. On touchscreens
these stay still so the browser can stop redrawing between updates. Tapping it returns
to the conversation. On a phone, **Sources** appears as soon as a lookup
returns. Larger layouts show the cards directly. A card opens its record
or the relevant collection when a unique match is unavailable. The last 20 sets of cards stay in memory per device.
Reopening a saved chat after reload shows the stored lookup chips.
Each keeps its original date or record ID. Repeated targets share a chip.
A dashed chip found nothing.

Tap **Version** in Settings → About seven times to reveal **For testing**
on this device. Hide lookups that found nothing or turn on **Show Ask’s
working** for the tool arguments, counts and durations. **Copy the workings**
includes the question, answer and household details. The separate Ask log
contains only model labels, counts and timings from this tab. A recorded
turn distinguishes its original model calls from the time to replay them.
After reload the chat still has its stored lookup information.

**For testing → Ask’s model** also offers **Thinking** for the 2B model.
The personal setting starts on **Short** with a 128-token budget.
**Off** skips reasoning and **Full** allows a longer run. Changing the
budget reopens the engine on the next live turn without fetching the
weights again. Reasoning text stays out of the chat, clipboard and logs.
Compact and recorded suggestions keep their own settings.

The optional frame meter reports browser frame intervals while this device
is visible. It estimates missed frames against the median interval each
second. Its last 300 samples in this tab include the screen type, frame
count, estimates and timings. A browser cannot measure the native run loop’s
main-thread time. The meter and personal testing controls stay off the
shared display.

The preview server accepts either or both local GGUFs, each with its own
digest, resumable file and optional startup cache. Use the exact files described by the
[standard](ui/ask/release.json) or [compact](ui/ask/compact.json) manifest.
The source checkout contains neither model. Set only the variable for
a file you have. The server makes it available on loopback.
On first use with both models available, a touch device or one reporting
at most 4 GB of memory suggests Compact. Switch models in **Ask uses**.
A switch releases the open engine and any temporary in-memory model.
Both saved sizes remain selectable offline. Removing a download names the
model and applies to the whole browser. If another pane changes models
during confirmation, check the new selection first.

**Download on Wi-Fi** opts into a transfer while the tab is open.
**Stop download** keeps partial progress where storage permits. After a
download, **Keep Ask ready on this browser** controls whether the worker
stays open between questions. Turn it off to release memory after each turn.
Neither setting starts an unrequested transfer when playing a suggestion.

On iPhone and iPad, a Standard file saved by the older single-model preview
remains available. Ask recommends Compact even with that file on disk.
Choosing Standard explicitly overrides that default. If the tab disappears
during a turn and its session storage survives, Ask shows an interruption
notice, selects Compact when available and pauses automatic downloads.
The tab marker contains just the model size. A normal exit or a completed,
stopped or failed turn clears it. The browser never replays the question.
On other devices, a saved download or existing selection still takes precedence.

```sh
export HF_ASK_GGUF="$PWD/.build/ask-2b-v1.gguf"
export HF_ASK_COMPACT="$PWD/.build/ask-08b-v1.gguf"
npm start
```

The model transfers are 1,285,207,936 bytes for Standard and 534,702,080
bytes for Compact. The download control includes any startup file in the total.
The server verifies the file before making it available. The browser verifies
its SHA-256 before loading weights. Wi-Fi downloads need explicit opt-in and
detected Wi-Fi, writable storage and a visible page. Offline blocks all downloads.
When the browser reports cellular, metering or Data Saver, ordinary transfers wait.
A personal phone or tablet offers **Use mobile data** during setup and
**Download now on mobile data** in Ask and Voice settings. On a restricted
connection of another type, choose **Download once on this connection**.
Each choice covers one transfer of the named files, including any listed
startup file. Voice downloads only the missing speech files. Sending a draft
takes a separate action. Stopping, going offline or switching to a different
restricted connection type requires a new choice. Browsers without network
information allow manual downloads and cannot start a Wi-Fi transfer automatically.

An interrupted
transfer can resume with a matching strong ETag in browsers with writable OPFS.
A browser without file storage can hold the model in memory. With no OPFS
API, Wllama uses an empty read-only cache and opens the verified blob directly.
When a browser
supports saving but reports too little space, choose **Download for this tab**
to use memory instead. The same network checks and SHA-256 verification apply.
This needs enough RAM for the full download and inference. Closing or reloading
the tab discards the model and interrupted in-memory downloads cannot resume.
A desktop browser with ample memory is the most reliable option. Saved files are shared across this browser
origin. Chats stay local to a single simulated device.

The build ships both Wllama 4.0.0 engines on this origin. On explicit model
download or an opted-in Wi-Fi transfer, a small preflight tests baseline
SIMD and exception handling and checks the selected engine with a local HEAD
request. Wllama selects its compatibility binary on WebKit without JSPI or
relaxed SIMD. Both engines open the same digest-checked model. A saved file
can be reused after a refresh. The check cannot predict whether a phone
has enough free memory to finish a turn. The first answer can take several
minutes. **Stop** interrupts engine startup as well as generation. A turn
ends after six minutes without progress or fifteen minutes overall.

If an older preview failed on Safari after the download, finish any edits
and reload the same preview address in the same browser profile. Keep the
site data. Check each model separately in **Ask uses**. Compact needs its own
535 MB download. An interrupted download can offer **Resume download**. If you chose
**Download for this tab**, reloading will require a new download. A tab
that closes or reloads on its own while starting Ask may have run out of
memory. Close other tabs and apps before trying again.

The browser runs the model with Wllama and sends structured tool requests back
to the local Rust store. Inference context reuse requires matching model,
runtime, prompt and tool definitions. No cloud fallback is available. The
default policy asks before committing proposals. Change the breed on Biscuit’s
page, ask about it, then ask to add pears to Groceries and inspect the proposed
change. Confirmation, dismissal and Undo use the core. Generated answers can be
wrong. The app exposes the records consulted. Model and runtime licence links
are in Ask uses.

From **Household → Biscuit → Ask about Biscuit**, try “What breed is this dog?”
The chip names the topic. Its × removes the topic and leaves your draft in
place. With the chip present, the question in history begins “About Biscuit”.
Closing the page chat restores the main Ask tab’s previous selection and
draft. On Mac, **Open in Ask** takes the same conversation and follow-up
draft into the sidebar’s Ask section. A page chat opens beside the page
when there is room, or in a sheet in a smaller window. Today’s household
chat always opens in a sheet. Return sends on Mac. Shift + Return
adds a line. On phones and tablets Return adds a line.

If two pages share a name or kind, the chip can include a room, make, model,
year or specialty. Two policies with the same company and coverage can include
the single person or item covered. The subject uses public directory fields
and stays out of the draft itself. Try **What’s linked to this page?** or
**Any upcoming events or to-dos?**. These are live questions. Without a
model, you can edit the draft and choose whether to set up Ask.

### Ask startup and speed tests

In **About → For testing → Ask’s model**, check the browser’s memory
estimate and recommended size. The browser can round or cap the estimate,
or omit it. **Show models above the recommended tier** reveals Standard
on devices that favor Compact. A currently selected model stays visible.
**Put the model away** closes the idle worker in this tab, keeping the
saved file and chat history. The next live question can reopen it.

With a model installed, **For testing → Run Ask’s speed check** tries a
calendar, page and search question twice for each available download,
once with the default settings and once with Thinking off. Both passes
use a fresh, small Rivera sample in its own WASI filesystem. The check
doesn't load an existing household. **Stop speed check** releases the
worker. Download the Ask log to compare durations, token counts and
whether each call answered. Run the browser check against a local
preview offering the standard model.

```sh
PREVIEW=http://127.0.0.1:8927 ASK_MEASURE=1 npx playwright test ask-measure --grep 'Real speed' --project chromium --workers 1 --trace off
```

The browser uses up to four CPU threads on a desktop and up to two on a
touch device or when the reported memory is below 8 GB. It uses at most half
the logical processors, with a minimum of one. These are conservative starting
settings. A visible, online Ask view on a desktop with at least 8 GB reported
memory can open saved weights while you type. This skips metered connections,
Data Saver and the compatibility engine. Starting a question shares that load.
Stop and removal cancel it. The app does not do a background chat turn.

On iPhone and iPad, Ask skips preloading and the optional tool snapshot.
It runs the full 6,144-token context with batches of 128 and microbatches
of 64. Temporary transfers assemble the file from roughly 4 MiB blobs to
limit intermediate copies. The complete temporary file still needs memory.
To verify a real Compact lookup in desktop WebKit with the compatibility
engine forced, run the following against a preview offering both weights.

```sh
ASK_FIRST=1 ASK_IPHONE=1 npx playwright test ask-first --grep 'First question runs' --project webkit --workers 1 --trace off
```

This checks the browser code path. A physical device is needed to test iOS
memory limits.

The normal build has no extra download. To build the optional startup file
and the developer speed test, run these commands from `apps/web` after the
usual build. The generator needs local Chromium from Playwright and the pinned
GGUF. It can take several minutes on a busy computer.

```sh
export HF_ASK_GGUF="$PWD/.build/ask-2b-v1.gguf"
export HF_ASK_COMPACT="$PWD/.build/ask-08b-v1.gguf"
node scripts/prepare-ask.mjs
node scripts/prepare-ask.mjs --compact
HF_WEB_ASK_PREFIX=1 HF_WEB_ASK_COMPACT_PREFIX=1 HF_WEB_ASK_LAB=1 npm run ui
PORT=16840 npm start
```

Each build flag works independently. Repeat the UI build with the same flags
when editing. The optional startup file adds about 94 MB to the selected model
transfer. The download control shows the combined size. The same explicit
download and Wi-Fi consent rules apply. Someone who already has the model
can add the file from **Ask uses**. Submitting a question never downloads it.
Removing the download removes the startup file for this build too.

The generator gets the tool schemas from the Rust core and sends only those
schemas and fixed markers to a clean profile. A second worker encodes only the fixed
tokens before the household prompt. It receives no system message, family
details or question. The client checks the model digest, Wllama version, exact
serialized tools and snapshot integrity. Rebuild after a model, engine or tool
change. The normal inference path handles an absent or invalid file. When
the household prompt changes, Ask replaces the active slot with the verified
tool state or opens a clean worker. It never serializes a user's conversation.
Keep the generated binary and manifest in the ignored build directory.

With the lab enabled, open `/ask/lab.html`. Use the same thread count with
and without the cache, then compare other counts. Each run uses a fresh
model worker and a disposable copy of the Riveras at a fixed date. The
browser may have to verify saved weights on the first run after a reload.
Timing excludes download and household creation. The final round supplies the
generation rate. **Save results** exports local JSON with timing counters,
runtime, requested settings and tool names. The lab disables GPU options
when no hardware adapter is detected. Partial and full GPU offload are
experimental requests. An engine may fall back to CPU. The client stays on CPU.

To check behavior, leave the server running and use a second terminal in
`apps/web`. The last three commands transfer the real model into disposable
profiles. They require the optimized build above. For cache tests, keep its matching
`.build/ask-tools/manifest.json` in this checkout so the tests can compare the
number of tokens reused on the first lookup with the generated prefix length.

```sh
export PREVIEW=http://127.0.0.1:16840
node --test scripts/check-inference.mjs
ASK_LAB=1 npm test -- tests/ask-speed.spec.ts
ASK_LAB_REAL=1 npm test -- tests/ask-speed.spec.ts --project=chromium --workers=1 --trace=off
ASK_CHECK_PREFIX=1 npm run test:ask:mobile
ASK_FIRST=1 npm test -- tests/ask-first.spec.ts --project=webkit --workers=1 --trace=off
```

### Two isolated Ask examples

- [The weekend](http://127.0.0.1:8927/?scene=askDemo&layout=phone&preview=1)
  opens the first suggested question for editing. Send it when ready.
- [Names in the calendar](http://127.0.0.1:8927/?scene=askUntagged&layout=phone&preview=1)
  opens the Riveras with the extra records from the iOS
  [untagged calendar example](../ios/Screens/Ask/AskUntaggedSeed.swift).
  Try “Who is Mango’s vet?” and “When is Nora’s dentist cleaning?”
  Check Jo’s copy for the alias Greenline and both tasks leading up to the party.

These links create disposable households. The dates follow the household clock.
A downloaded model is available to both. The examples share no chats or changes
with each other or the stored Riveras. No answers are supplied by the fixture.

## Optional speech

The standard build supports typing and editable example transcripts. To
add local English speech, run these commands after the first build. You
need curl, Python 3 and FFmpeg with its Flite filter and slt, rms, awb
and kal16 voices. Keep FFmpeg available when building the optional voice client. Keep the optional Ask model setting above to try a spoken question.

```sh
npm run prepare:voice
npm run ui:voice
npm start
```

Preparation downloads the two pinned [native releases](../../assets/lists/voice_models.json)
and verifies lengths and hashes. It uses [ONNX Runtime Web](https://onnxruntime.ai/docs/tutorials/web/deploy.html)
to prepare two voice prompts from synthetic speech. The packs include selected
models, the local runtime and attribution. No source recordings or voice
encoder are served. Use `HF_WEB_VOICE=1 npm run build` to keep the packs
when rebuilding Rust. The default build omits both packs.

- In Ask tap the mic, then **Get Voice**. The [Moonshine](https://k2-fsa.github.io/sherpa/onnx/moonshine/index.html)
  download for Listen is about 59 MB. It also works in Lists on a phone or
  the shared display without the Ask model. **Start recording** requests mic
  permission for up to 20 seconds. Finish and review the recognized words.
  Edit them before sending. **Dictate a question** in the composer adds
  recognized words to the draft, including anything typed while listening.
  Escape cancels dictation.
- Choose **Talk to Ask** for up to 30 seconds. After a pause, review your
  words if Ask needs setup or you have a draft. With Ask ready and a clear
  composer, a pause sends the question. **Send** finishes it early.
  **Cancel recording** or ⌘. discards the audio. A quiet mic stops after
  six seconds. With spoken replies on, **Interrupt and ask** starts a
  follow-up. You can speak to interrupt on inputs that report echo
  cancellation. After playback Ask listens for five seconds for a follow-up.
  The browser estimates pauses from sound levels. Background noise can
  interfere, so use the editable recorder if you need to check the words.
- In Lists open **Voice entry** or tap **Say it** on Family Screen. With
  Listen ready, choose **Listen for items** to save one item at each pause.
  Say “milk and eggs” without a pause for one item. Each check means the
  store accepted the item. Where allowed, tap its Undo arrow within five
  seconds. **Done** finishes the last phrase. Closing instead drops any
  unfinished audio. Listening stops after 30 quiet seconds. On a slow
  device it can stop earlier to finish the items already heard.
  Recognition can mishear words. To check a recording before saving it,
  choose **Start recording** and edit the transcript. If the browser
  refuses mic access, type in the same list. Listen works without Ask.
- [Pocket TTS](https://github.com/kyutai-labs/pocket-tts) adds about 141 MB.
  Choose a speaking voice, try the sample and choose **Off**, **When I ask
  out loud** or **Always** for automatic playback on this personal device.
  **Read aloud** also works on an existing answer. **Back to chat** keeps
  the active spoken turn visible above the composer. **Back to voice** puts
  the question, lookups and answer on the full stage again.
- On a personal device with Listen, choose **Listen for “Hey Homefellow”**
  in Voice settings. This starts the microphone for this visit to Ask only.
  Say the phrase and wait for **Listening** before asking, or tap the light.
  Use **Stop listening** in chat to disarm it. The optional speech build
  uses the Listen encoder to match isolated sounds to short patterns made
  from Flite speech. It runs no text decoder while waiting for the phrase.
  This differs from the native Zipformer detector. It can miss accents or
  mistake similar sounds. Only enable it when you want to speak. The light
  returns after an answer. A typed draft or missing Ask model means you
  can review the recognized question first. The shared screen has no
  personal listener.
- Personal Voice settings can get both parts as a pack, optionally together
  with the selected Ask model. Check the download size before starting.
  Remove either file or both for this browser. An earlier installation is
  still removable when this build has no speech files.
- Files download only on request. Network restrictions match those for
  Ask. Each file is verified before use. The browser checks the speech
  pack's component ranges and verifies a replacement before overwriting
  a saved installation. If verification is interrupted, the browser keeps
  the existing file. A stopped speech transfer restarts
  from the beginning. A profile without writable private file storage keeps
  files in memory for this tab. Leaving the conversation, changing devices
  or hiding the tab stops the mic and sound. Dictation uses the local Listen pack.

Run `npm run test:voice` against a speech build to exercise both browser
engines with generated speech. `VOICE_REAL=1 HF_ASK_GGUF="$PWD/.build/ask-2b-v1.gguf" npm run test:ask`
also checks the reviewed and automatic paths with the 2B model, including
playback and interruption. Substitute `npm run test:ask:webkit` to exercise WebKit,
including its lower storage quota in some profiles. The speech tests use
a synthetic MediaStream in place of the physical microphone.

## Verify V1 journeys

**For a new checkout** run `npm run build` and `npm run test:smoke` in
`apps/web` after [setup](#run-it). Use `npm test` for the full set of
standard browser tests. These checks work from the source snapshot alone.

The historical comparison below needs the exact native reference that was
reviewed before this repository began. The snapshot omits that Git history.
Do not create a replacement branch pointing to the current code. A new
parity verdict requires a fresh review of the native reference.

[PARITY.md](PARITY.md) follows each part of the app guide from native code
through a browser action to a visible result. Each row includes the role,
layout, original gap and Playwright checks. [COVERAGE.md](COVERAGE.md)
also maps the Swift names.

Historical native comparison requires a separate checkout containing the
reviewed commit. Set `HF_NATIVE_BASELINE` to the full commit ID recorded
in PARITY.md. A standalone clone can run `npm run test:smoke` and
`npm run test:regression` without the old reference. The comparison
requires an explicit pin. It stops on a
changed revision, native or core differences, an unreviewed
journey, an unexplained system or demo limit, a missing guide section or
a test that cannot run in both projects.

```sh
npm run test:parity
npm run check:parity -- --lint
npm run check:parity -- --browser
```

The first two commands exercise the checker and inspect the test plan.
The third runs `scripts/test.sh browser` at the root, including the WASI
build, and exercises the standard browser suite in a clean local preview.
It runs 16 groups per browser with four workers by default. Set
`HF_PARITY_WORKERS` to change that number. Each group gets a loopback
server. Only the optional lab tests wait for a live build.

To include the live checks, first prepare both tool caches and the speech
packs as described in [Ask startup](#ask-startup-and-speed-tests) and
[Optional speech](#optional-speech). Use the local files for the two
pinned model releases. The example paths refer to the ignored build folder.

```sh
export HF_ASK_GGUF="$PWD/.build/ask-2b-v1.gguf"
export HF_ASK_COMPACT="$PWD/.build/ask-08b-v1.gguf"
npm run check:parity -- --live
npm run check:parity
```

The live checks build an isolated `.build/local-acceptance` with the
optional assets. They use one worker and serve the weights from disk.
The iPhone check uses the standard build. The live tests create fresh
browser profiles and request model bytes from loopback after consent.
Keep these files outside Git and the standard web bundle.

With all prerequisites present, `npm run check:parity -- --run` runs both
parts. To resume an interrupted run, add `--resume` to the same command.
A group is reusable only if the release, sources, ledger, build, settings
and saved result still match. Run `npm run check:parity` without flags
to verify both sets of results from `.build/acceptance` without running
the tests or opening the weight files. Missing, skipped, retried, flaky
and failed required tests all fail verification. Visual and upgrade checks
remain separate.

### Check an unlanded cross-client change

A branch that changes native or shared code still fails the release
comparison. To measure browser regressions on such a branch, use the
same local prerequisites and the full SHA of its clean checkout.

```sh
candidate=$(git rev-parse HEAD)
npm run test:regression
npm run check:regression -- "$candidate" --lint
npm run check:regression -- "$candidate" --browser
npm run check:regression -- "$candidate" --live
npm run check:regression -- "$candidate"
```

The reviewed release must still be current and an ancestor. Each group
checks the checkout and records the candidate in a separate
`.build/regression/<commit>` directory. Both modes use the same ledger,
test selection, build checks and result validation. Only
`check:parity` can report agreement with the native release. A regression
run still needs a separate review of changed native behavior.

## Verify and regenerate the gallery

```sh
npx playwright install chromium webkit
npm run check
npm run check:rust
npm run test:core
npm run check:coverage
npm test -- --fully-parallel
npm run measure
npm run gallery
npm run check:gallery
npm run check:scenes
npm run check:reflow
npm run check:accessibility
```

On Linux, Playwright also needs its system libraries. `npm run test:core`
drives structured calls against the WASM build. `npm test` drives Chromium
and WebKit through the UI. Playwright uses two workers by default. Run
`npm test -- --workers 1` when sharing the machine with a simulator.
The interrupted download test uses small controlled
byte streams with a simulated network and quota, and real temporary files.
`npm run measure` reports cold-context medians for painted welcome controls,
first input on the seeded board, the longest frame gap, request count and
encoded resource sizes. `SAMPLES` overrides the three samples. `PREVIEW` can
point the browser tests and measurements at a running test server.

Gallery generation and Chromium link checks use four parallel pages by
default. WebKit link checks use two and accessibility checks use three.
Each opens a fresh household. Set `HF_GALLERY_WORKERS=1` for these commands
on a machine with limited memory or when sharing it with a simulator.
To review a saved app snapshot, set `BUILD_DIR` to its compiled app
directory for both `npm run gallery` and the checks. This still regenerates
the local `gallery/` directory. The running snapshot stays untouched.

For a text-size check, `npm run check:reflow` opens the setup links and
cycles the personal Screen presets at the largest preview size in both
Chromium and WebKit. It checks a compact phone and portrait tablet.
Add `-- --all` for a landscape phone, wide tablet, intermediate size and
both devices at standard size. Use `-- phone tablet` for just those two.
The check uses the preview keyboard shortcut when a phone conversation
hides the floating handle.
Read `.build/reflow/report.json` and the corresponding screenshots for
overflows, narrow text columns, editable fields below 16 pixels or overlapping
rows. This checks selected layout problems. It cannot assess
the meaning, readability or complete behavior of a screen.

After regenerating the gallery, `npm run check:accessibility` checks a
representative set of Chromium views, including the welcome page and gallery,
against axe-core’s A and AA rules through WCAG 2.2 and best practices. Use
`npm run check:accessibility -- --all` for every capture, or pass one or more
specific gallery IDs such as `phone-calendarMonth kitchen-chores`. Review
`.build/accessibility/report.json` for automated violations, targets retested
after scrolling and incomplete checks that require manual inspection. These
checks cannot establish screen reader support or WCAG compliance.

Run `npx playwright test accessible-controls` to try keyboard navigation,
spoken button names and descriptions. A to-do’s due date, a list’s count
and a model’s last year remain available as descriptions. The task, list or
model name stays the same when those details change. In **How Ask works**,
Tab reaches the help text and End moves to the last explanation.

Use `npm run check:contrast` for a rendered text sample, or append
`-- --incomplete` after the accessibility check for views with unresolved
contrast. It also accepts `-- --all`, individual gallery IDs or the extra
views `landing`, `review` and `review-gap`. The script
uses fictional scenarios on a local server. It estimates contrast behind
visible glyphs in Chromium by comparing transparent, white and black text
over the same artwork. It samples visible captions, dates and counts even
when the spoken description is separate. The sample stops at each clipped
or scrolling edge. To inspect the last visible rows instead, try
`npm run check:contrast -- --sheet-end tablet-newTodo tablet-service tablet-addDog`.
See `.build/contrast.json` for areas to inspect visually. The estimate can
miss overlapping text, offscreen elements, controls with no text nodes
and effects such as text shadows.

For a deliberately larger household use `npm run measure:large`. Its
temporary route `/?scene=perfSeed&layout=mac&preview=1` adds 2,060 events and 40
to-dos before the other three devices join. The timer includes the initial
encrypted copy. It reports each stage of setup and time to open the week,
month, tasks and Home. It then compares both phones’ weeks, checks events
and tasks on Kitchen, adds groceries on Jo, and checks the Kitchen tick
on both phones. Allow a minute or two. This fixture never changes saved data.

If preferences are unavailable, a warning explains that the draft may not
survive a reload. The household can still reopen from IndexedDB. If that
database is blocked, choose **Open temporary demo**. Closing or reloading
a temporary session discards changes to its sample household.

For the separate, real inference test, run the following with the verified
model available on the local server. The command needs enough memory and disk
for the actual 2B model. It has no simulated question-answer path.

```sh
HF_ASK_GGUF="$PWD/.build/ask-2b-v1.gguf" npm run test:ask
HF_ASK_GGUF="$PWD/.build/ask-2b-v1.gguf" npm run test:ask:webkit
HF_ASK_GGUF="$PWD/.build/ask-2b-v1.gguf" npm run test:ask:compat
HF_ASK_GGUF="$PWD/.build/ask-2b-v1.gguf" npm run test:ask:simd
HF_ASK_GGUF="$PWD/.build/ask-2b-v1.gguf" npm run test:ask:mobile
HF_ASK_GGUF="$PWD/.build/ask-2b-v1.gguf" npm run test:ask:page
HF_ASK_GGUF="$PWD/.build/ask-2b-v1.gguf" npm run test:ask:examples
HF_ASK_GGUF="$PWD/.build/ask-2b-v1.gguf" npm run test:ask:cached
ASK_RESUME=1 HF_ASK_GGUF="$PWD/.build/ask-2b-v1.gguf" npm run test:ask:cached
ASK_REAL=1 ASK_OFFLINE=1 HF_ASK_GGUF="$PWD/.build/ask-2b-v1.gguf" \
  HF_ASK_COMPACT="$PWD/.build/ask-08b-v1.gguf" npx playwright test offline-ask --workers=1
```

The offline test saves the app, edits Biscuit’s breed and downloads Ask once.
It disconnects before reopening the visitor link and checks the new answer
and source using Standard in Chromium and Compact in WebKit.

`test:ask:compat` disables JSPI before loading WebKit. `test:ask:mobile`
also starts with a 390 × 844 touch viewport, sends a question with a tap,
and rotates the display with a proposal pending. It then widens the window
to check the second device. `test:ask:cached` uses Chromium, saves the model,
reloads with JSPI disabled, stops a pending engine request and retries the
same real interaction. `test:ask:simd` keeps JSPI available in Chromium
and makes just the relaxed SIMD feature probe fail. It checks that the
compatibility engine handles the entire turn. The checks include the engine path, same-origin
traffic and the number of model downloads. Desktop emulation does not
reproduce an iPhone’s memory limit.

`test:ask:page` uses a Mac layout in both engines, one at a time. It edits
Biscuit’s breed, opens a page chat, downloads Ask from that inspector,
asks a question using the topic and moves the chat into Ask. It checks
the original draft, the follow-up draft and the saved question after reload.
Set `ASK_COMPAT=1` on this command to repeat the flow with JSPI disabled.
For a running test server that already serves the model, use
`PREVIEW="$PRIVATE_ORIGIN" ASK_COMPAT=1 npm run test:ask:page` with
`PRIVATE_ORIGIN` set to the HTTPS origin without a trailing slash.

With `ASK_RESUME=1` the cached test stops the real download, measures the
file in browser storage and reloads the page. It checks the request offset,
release ETag and server’s partial response before running the model with the
compatibility engine. This requires room to store the model in Chromium.

`npm run check:scenes` opens every saved **Try this screen** URL in a fresh
Chromium context at its recorded size. It compares this new rendering with
the capture produced by the gallery journey. It flags a scene for review
when at least 1% of pixels differ by more than 24 in any RGB channel, and
saves those renders and a report under `.build/scene-check`. For Family
Screen setup, both images must decode to distinct local pairing codes in
exactly the same position. The comparison excludes only black-to-white
or white-to-black changes within that verified code. Build with
the same optional packs for both runs. This checks reproducibility between
two browser visits. Native comparisons require visual inspection.

To compare fresh user interactions with fresh links on selected screens while
iterating, run `npm run check:scenes -- --journeys phone-home kitchen-event`.
Use any IDs from `gallery/pairs.json`. The separate report and any flagged
images go in `.build/journey-check`. The **from an earlier screen** count
excludes named fixtures that open directly.

`npm run check:scenes -- --webkit` opens the links and repeats the journeys
in separate WebKit sessions. It writes to `.build/webkit-check`. Pass the
same optional IDs to check specific links. The comparison uses WebKit on
both sides so differences in font rendering between browser engines
won’t hide a navigation error. Each run replaces its own report. Keep a
copy of `report.json` and any flagged images before rerunning selected
links. On a busy machine WebKit can time out before the first HTML
response. Rerun those visits separately with `HF_GALLERY_WORKERS=1`.

**Regenerate with `npm run gallery`** after building. Use `npm run check:gallery`
to exercise both browser engines on the generated gallery. Then open
[the comparison gallery](http://127.0.0.1:8927/gallery/). Before the first
capture, the local server shows the generation command on that page. Select a layout,
screen or comparison filter. The layout menu groups choices by availability
of the same screen and its native reference. If the current filter would
hide that screen, a link restores it. The arrows wrap within one layout.
The grid loads small WebP thumbnails. Open either image at full size
or choose **Inspect** to fit both original PNGs to a common
width without changing their aspect ratios. Zoom and scroll together or
switch between Native and Browser. On a phone in portrait, wide comparisons
stack vertically. **Find a screen** filters the thumbnails by name, section or
status. **Try this screen** adds `preview=1` to start an isolated, fixed-clock
session. Use this flag explicitly for developer fixtures and temporary visits. Open
Preview and use **Gallery** to return to the original pair, even after
editing or rotating. The Household catalog links restore the search
that opened the editor. Close one to choose another result. The linked
to-do for Eli’s field trip opens over the event, so Cancel returns to
the trip. Close the event to get back to Planner. Linked chores, rewards
and page details also restore the corresponding action for keyboard use.
The query chooses a named scenario, layout and display preferences.
The optional URL fragment identifies the gallery pair for the return trip.
These local paths open the sample appointment, the kitchen and a compact
Today screen with the largest text, respectively.

```text
/?scene=eventOwn&layout=phone&theme=light&preview=1
/?scene=threeDays&layout=frame&preview=1
/?scene=today&layout=phone&text=largest&size=compact&preview=1
```

Choose **iPhone · largest text** for the car and appliance flows and
profile pages, or **iPhone SE · largest text** for compact accessibility references.
Choose Mac compact, regular or wide to compare the same screen in 900 × 640,
1240 × 800 or 1520 × 920 windows. Select Android or iPad above the native
image where both Family Screen references are available. A Mac event or to-do
uses a popover below 1200 px and an inspector at 1200 px and up. These links
carry only scenario choices. They leave saved household data alone.
The Mac All To-dos view uses a list and detail pane at 760 px of content
width. Use the arrow keys to move between tasks, ⌘F to search, ⌘N to add
and ⌘E to edit. In Mac Lists, use ⌘N to add a list. Click the item name to
check or restore it, or right-click or press Shift+F10 for options. Checked
items stay below the shopping list. In a compact window the list names move
above the items. Enter names in succession with Return during Mac setup.
The family week example adapts to available space and uses local names.
Choosing **Not now** skips calendar import entirely.
The Mac forecast reference shows the popover alone. Use **Browser view**
to switch between the matching popover capture and the full window.
In **Inspect**, use **Both** for synchronized panning and **Slide** to
compare one part of the screen at a time. Drag the vertical divider or
use the arrow keys on the slider. Home reveals the entire browser image
and End reveals the native one. Slide uses the same width for both images
and preserves their aspect ratios, so their lower edges can differ.
Use the arrows next to **Done** to step through this layout without closing
the viewer. The **With native** filter carries over into Inspect.

The capture command opens a fresh Chromium context per view and sets the
example date to December 14, 2026. It uses the actual WASM seed, UI and typed
actions. Keep `HF_ASK_GGUF` the same for `npm run gallery` and
`npm run check:scenes`. An available file changes the Ask settings page.
Neither command downloads a model. The [interaction script](review/walk.mjs) fills setup forms, uses
Today’s Add menu, follows links into settings and details, and drives search,
catalog choices, chores, board presets, photos, calendars and lists.
Some states such as a removed device start directly in named scenarios. It checks errors, image loading, overflow, gallery navigation and
reopen links. The optional native archives are resolved relative to
`HF_REFERENCE_ROOT`, defaulting to the parent of this worktree. Only the
explicit paths in [references.mjs](review/references.mjs) with a reviewed
SHA-256 in [reviewed.json](review/reviewed.json) can be copied. Missing or
changed sources stay marked missing. Native PNGs are re-encoded without their
metadata and landscape simulator captures are rotated upright where needed.
For an Android comparison at each device's logical size, point
`HF_ANDROID_REFERENCES` at the [reviewed API 36 originals](review/ANDROID.md)
(default `.build/android/references`) and run `npm run review:android`.
Open `.build/review-android/index.html` locally. This view includes phones,
tablets and both shared orientations. It requires all 153 originals and
the matching native release. Run `npm run review:android -- --check` to
recheck the comparisons, including the browser build and inputs.
The main gallery uses the same 66 shared references when available.
Inspect new fictional references before updating either allowlist. Never point
a static server at the archive or repository.

### Checking a browser upgrade

Keep the earlier build’s `app/` directory and its sibling `client.json`
from the same checkpoint. Record the previous Git commit independently.
Build the current checkout with `npm run build`. Then run

```sh
HF_PREVIOUS_WEB_REVISION="$previous_commit" npm run check:upgrade -- preview/current/app dist
```

Use the full 40-character commit ID from the reviewed release record.
The command verifies each bundle against its build record and checks the
current source. It rejects identical app bundles, identical browser inputs
and identical revisions. Each engine opens the earlier copy, adds a grocery
offline and reloads at the same origin. It checks the JavaScript and WASM
responses, both directions of sync, the album and a new portrait after
another reload. For a same-build rehearsal run `npm run check:reinstall`.
It cannot count as a historical upgrade. A copy without a retained build
record cannot qualify. Keep signing and distribution evidence separately.

The gallery and preview snapshots are ignored and separate from `dist`.
`bash scripts/checkpoint.sh` takes a local snapshot after verification and
keeps the previous one. Pass `BUILD_DIR` and the matching `CLIENT_RECORD` path to snapshot a tested candidate outside `dist`. A review server can use `BUILD_DIR=preview/current/app`
and `GALLERY_DIR=preview/current/gallery`. The server limits reads to built
assets, the reviewed gallery and the optional verified model path.
