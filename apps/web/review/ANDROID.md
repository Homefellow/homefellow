# Android V1 reference set

This historical comparison used 153 screenshots from an Android 16 API 36 x86_64 emulator
running the Android UI and Rust core of `release/1.0` at `a78ecefa`.
The command bridge requires a debug build. The browser uses the same
logical dimensions in CSS pixels, an Android user agent and touch input.

| Device | Width × height in dp | Native dpi | Captures |
| --- | ---: | ---: | ---: |
| Small phone | 360 × 640 | 320 | 6 |
| Phone | 390 × 844 | 480 | 34 |
| Tablet | 834 × 1194 | 320 | 16 |
| Wide tablet | 1194 × 834 | 320 | 31 |
| Wall | 800 × 1280 | 240 | 33 |
| Kitchen | 1280 × 800 | 240 | 33 |

The source checkout does not include the native captures or their Git history.

## Repeating the review

Use a checkout containing the [reviewed native commit](../PARITY.md) and
set `HF_NATIVE_BASELINE` to its full ID. The historical source and reference images are separate from a fresh checkout. Build with `npm run build`. Point `HF_ANDROID_REFERENCES` at the directory
of reviewed originals, or put them under `.build/android/references`.
Run `npm run review:android` and open `.build/review-android/index.html`
locally. Each comparison shows the original on the left, with the browser
on the right. The [cases](android-cases.mjs) open several states from the
preceding page, including Add in the following week, an open sidebar,
two expanded Household areas and a busy calendar day. This command requires
the full approved set, including [personal screenshots](android-personal.json).
It checks the native revision, names, dimensions and file hashes. Then it opens
the local index in Chromium and WebKit, decodes each pair and checks all
six links. Run `npm run review:android -- --check` to repeat verification
without recapturing. A change to the build, review tools or approved inputs
invalidates the record. A successful render still needs a visual review.

`npm run gallery` reads the Family Screen subset in `.build/android/references` or
`HF_ANDROID_REFERENCES`. The renderer reads only those PNGs named and hashed
in [android.json](android.json). Store the reviewed originals outside the web
root. Each gallery image is a new PNG without metadata. The lists and groceries
comparisons share a single Android capture in each orientation. Both open the
selected grocery list. The source picker also includes the older shared iPad
where an approved iPad reference exists.

On a machine without the emulator archive the same command still captures the
browser. Older, approved sources can appear with their own labels. Missing
states remain unpaired. Do not substitute screenshots of the browser.

## How the originals were captured

- Built the debug APK with `apps/android/scripts/build-core.sh` for x86_64
  and `:app:assembleDebug -PskipCore`, with no default mailbox address.
  Used a fresh, disposable AVD, private adb server and local loopback test
  mailbox via adb reverse. Camera, microphone and external services were off.
- Replayed [the Riveras](../ui/riveras.ts) as dated native commands with
  `homefellow-cli` and `apps/android/scripts/cmd.sh`. Sam, Jo and Eli were
  separate local stores. One emulator joined as another personal device.
  A fresh emulator joined as shared Kitchen. Both used one-use invitations.
  Sync went through the native encrypted protocol.
- Captured the personal board, Planner, Ask, Household and Apps, including
  menus, search, selected dates, new items, the eight Household areas, a
  pet, furnace, vehicle, lists, chores, contacts, photos and settings.
  Secure windows, duplicate states, splash and transitional frames are
  excluded. Passing an image check covers only the named state.
- Used December 14, 2026 in America/Chicago. Set only the guest's clock.
  [ScreenModel.debugOpen](../../android/app/src/main/java/org/homefellow/app/screen/ScreenModel.kt)
  takes `place`, `filter`, `sheet`, `rest` and `at` intent extras. Used 12:58
  awake and resting, 22:13 dimmed and at night. Captured Today, Week, Month,
  Chores and Lists and the day, attribution, keyboard, help and code sheets.
- Opened the apps menu, expanded checked items, declined microphone access,
  opened photo settings with the fictional adult code and tapped Dentist
  and the grooming appointment. Ticked Feed Biscuit, then Make the bed,
  then tried Mark given. Captured the reward and code states separately.
- After restoring the stars, changed the screen's board from Sam's device
  using the nori, skylight and minimal presets with sync between changes.
  Then restored the default and switched the sample family calendar to
  busy-only. Ran each comparison in both orientations.
- Opened Thursday from Week and used Photo frame from the screen guide.
  Transferred only eleven bundled sample pictures. Captured the Android
  photo picker, selected Skipping stones and rested the tablet.
  Joined a fifth local copy and
  used Sam's device to mark that copy as a hub with all writes off. Removed
  the picture, turned off photo display and opened the hub address field.
  The visible placeholder is from the Android app. No address was set.
- Checked each PNG before allowing its SHA-256. The joining QR was excluded.
  The offline emulator did not fetch a weather forecast. The temporary
  membership, mailbox, emulator and keys were discarded.

## Reading the pairs

The personal emulator joined an existing household. Sam’s web device
owns the example calendar and shows Edit where another device must use
the calendar sender. Original date stamps can differ from the simulated
household clock. The emulator lacks some full pictures. The visitor
path keeps its photos, setup offer and recorded Ask suggestions.
Its offline emulator counterpart can show a model setup notice instead.
Native system bars, software keyboard and photo picker contribute to
the native viewport. The browser rendering uses a hardware keyboard.
The shared calendar also offers linked tasks, direct date controls and
repeat options. See [the gallery notes](android.mjs) for other differences.

To update a reference, inspect the new fictional PNG, place it under the
matching filename outside the served directories, and replace that entry's
digest after review. Check its pairing note in [android.mjs](android.mjs).
