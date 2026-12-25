# Household journeys and access

Each check starts with an invented Rivera household, disposable storage and
a separate copy for Jo. Sam and Jo are grown-ups. Eli is a child. Kitchen
is shared. Do not infer any permissions from the display name, picture or
contact description. The [operation contract](../crates/commands/contract.json)
describes the calls. [Client ownership](clients.md) maps them to controls.

## Expected results

| Journey | What Sam or Jo can do | What still holds on interruption or a change of access | Executable example |
| --- | --- | --- | --- |
| Start and join | Sam names the household, chooses its people and first apps, then reaches the week. A joining device confirms the intended household and person. | Resume the outstanding question once. A joiner cannot replace the household’s calendar choice. Only a confirmed picture enters the household. | [Apple setup](../apps/ios/Tests/SetupMotionTests.swift), [Android pages](../apps/android/app/src/androidTest/java/org/homefellow/app/MotionChecks.kt), [browser setup](../apps/web/tests/family-setup.spec.ts) |
| Today and Family Screen | Choose the schedule, filter a day and use allowed apps. Change width with a grocery draft open. | A width change keeps the saved order. Shared Today excludes personal shortcuts, personal Ask and private lists. Recheck access before acting on a previously open sheet. | [Board changes](../apps/ios/Tests/BoardMotionTests.swift), [keyboard and focus](../apps/web/tests/board-focus.spec.ts), [shared actions](../apps/web/tests/frame-actions.spec.ts) |
| Change a picture | Keep Automatic distinct from a named colour, even if both look the same. Fit or cancel a photo. | If Jo changes the page, refuse Sam’s old letter, drawing or crop. Show the conflict and keep the choice for review. After reopening, Jo’s choice wins. Undo targets the actual saved change. | [Android portrait](../apps/android/app/src/androidTest/java/org/homefellow/app/PortraitChecks.kt), [concurrent change](../apps/web/tests/picture.spec.ts) |
| Household maintenance | Review the Honda visit, including a zero reading, and the appliance’s selected tasks. Record where a furnace filter is sold with an unknown size. | An interrupted Save reopens the same new visit. A repeated Save must not add a second one. Jo sees the same visit and completed work. Undo restores the work. Only an enabled, writable list accepts a supply. | [Apple window](../apps/macos/Tests/MacVisitWindowTests.swift), [Android editor](../apps/android/app/src/androidTest/java/org/homefellow/app/VisitEditorChecks.kt), [browser visit](../apps/web/tests/service.spec.ts), [supplies](../apps/web/tests/supplies.spec.ts) |
| Edit and sync | Save groceries while offline. Keep reading and editing the last local state while delivery is pending. | After reconnection both copies have the item once. An old response cannot overwrite a local edit or reveal a removed person’s result. A failed local save stays visible until retried or explicitly abandoned. | [Android background work](../apps/android/app/src/androidTest/java/org/homefellow/app/WorkerChecks.kt), [catch-up](../apps/web/tests/catch-up.spec.ts), [storage](../apps/web/tests/storage.spec.ts) |
| Reminders | Review the upcoming task and open the actual task from a notification. Choose Done or Skip for the reviewed occurrence. | Denying system permission still permits a local save. A changed title, completion, owner or time invalidates old actions. A shared display cannot inherit a personal alert. | [Android alarms](../apps/android/app/src/androidTest/java/org/homefellow/app/ReminderChecks.kt), [revision checks](../apps/web/tests/reminders.spec.ts), [browser tab](../apps/web/tests/tab-reminders.spec.ts) |
| Ask | On an eligible personal device, review the proposed items, choose what to save and confirm once. Stop an active answer. | Resuming uses the same turn. Discard stale output and prevent private chat, preferences, review and Undo from crossing an access change. A committed change remains attributable after interruption. | [Apple session](../apps/ios/Screens/Ask/AskSessionTests.swift), [browser review](../apps/web/tests/ask.spec.ts), [offline](../apps/web/tests/offline-ask.spec.ts) |
| Reset this copy | After checking pending work, explicitly confirm local removal. A locked device or newer database can be retried. | Keep the other copies intact. Cancel retains this copy. Never treat an unsupported database as corrupt. Clear sensitive state and retire the old session before another person enters. | [Startup failure](../apps/web/tests/launch-recovery.spec.ts), [local reset](../apps/web/tests/local-reset.spec.ts), [old and new formats](compatibility.md) |
| Backup and restore | Review the coverage of this copy and save the recovery code separately. Restore onto another disposable device. | A partial copy warns about gaps and keeps backup due. Preserve earlier verified output on failure. Confirm identity and permissions after restore. An offline edit on a different device cannot appear until received. | [Apple delivery](../apps/ios/Tests/BackupDeliveryTests.swift), [Android documents](../apps/android/app/src/androidTest/java/org/homefellow/app/AndroidDocumentChecks.kt), [recovery](../apps/web/tests/recovery.spec.ts) |

[Apple pair tests](../apps/ios/Tests/DevicePairTests.swift) and
[Android instrumentation](../apps/android/app/src/androidTest/java/org/homefellow/app/CoreOnAndroidTest.kt)
exercise the shared commands through installed apps. Run the
[installed checks](clients.md#installed-checks) with the named suites.
The [browser ledger](../apps/web/PARITY.md) distinguishes visitor actions,
simulated system integrations and native-only controls.

## Interaction checks

| Device | Exercise the control | Inspect the result |
| --- | --- | --- |
| iPhone and Android phone | Enter a field on a small screen, show and hide the keyboard, rotate with an unfinished edit, and cancel or save. | The field and commit action remain reachable. A return from the picker keeps the same person and draft. |
| iPad and Android tablet | Open a detail beside the board, narrow the window, rotate, then enter and leave Family Screen. | No empty schedule or duplicated action during the change. Restore personal navigation only after returning to personal use. |
| Mac | Put two edits in different windows. Use Tab, Return and Escape. Resize while a search field has focus. | Only the intended window responds. Retain keyboard focus when the inspector rearranges the board. |
| Shared tablet or Frame | Try the same action with the app hidden, with an incorrect code, then with the reviewed permission. | No private content in the public view. Denial preserves the last permitted state. A permission change retires an old action. |
| Browser | Follow the same named links and controls in Chromium and WebKit. Switch device while a reply is pending. | Preserve the active device, current draft and caret. A preview describes its simulated effects. |

Repeat at the largest supported text size, in dark appearance and with
motion reduced. Include empty Today, a pending delivery, lost connectivity,
a denied permission, a full store and a competing edit. Check actual
motion and input focus during the transition. A still image shows only
one instant.

On a dedicated test device, use VoiceOver or TalkBack to traverse each
journey with the screen reader running. Read the heading, field name,
selection, action and result in order. Check that errors and changes are
announced once, an outgoing page cannot receive an action, closing a
sheet restores focus and no private words reach Kitchen. Repeat with a
keyboard. On the browser’s Mac layout, check that an initial and its caption
are announced together when choosing a picture. In Customize Today, each
board preview has a different name from its controls in the drawer.
Record OS, device, app revision, appearance, motion, text size,
input method and any unreachable action. Keep the spoken checks separate
from accessibility-tree inspection and automated contrast results.
