// Each allowed PNG came from a fresh Android Virtual Device running the release
// source with a local debug bridge. See ANDROID.md for the fixture and review.
import { readFileSync } from 'node:fs'
const digests = JSON.parse(readFileSync(new URL('./android.json', import.meta.url), 'utf8'))
const differences = {
  today: 'Browser controls also support a mouse and keyboard.',
  apps: 'Android uses a short menu. This gallery uses the iPad grid. The Android browser comparison shows the short menu.',
  threeDays: 'Weather is off on the offline emulator. The browser includes an example forecast.',
  calendarWeek: 'The browser also includes linked tasks and date controls.',
  calendarMonth: 'System and browser calendar controls differ.',
  day: 'The browser keeps linked tasks available above the calendar.',
  frameAllDay: 'Both open a day sheet over Week. The browser adds previous and next day controls.',
  framePhotoGate: 'Both require the grown-up code. The browser also explains where to change the code.',
  framePicker:
    'The emulator uses the Android photo picker. The browser offers a file picker and eleven sample pictures.',
  photoRest: 'Both show Skipping stones. Clock movement and the contrast overlay differ.',
  hubFrame:
    'Android accepts a hub address. Browser choices use only local examples. Both start without an address.',
  event:
    'Tapping an event on Today opens the family day view on Android. The browser also shows the event.',
  eventOwn: 'Android opens the day containing the grooming appointment. The browser shows its details.',
  eventBusy: 'The native day view and web event details both hide the appointment title.',
  newEvent:
    'Both editors have 15-minute steps and check the code on save. The web form also supports direct input and repeating events.',
  listen:
    'Microphone access was denied on the emulator. The browser offers typing and a sample transcript. Speech builds also offer a local model.',
  type: 'The landscape Android capture includes the software keyboard. The browser capture uses a hardware keyboard.',
  framePhotos:
    'Both can import from the tablet. The browser also offers sample pictures and a separate paintings choice.',
  help: 'Android has system pinning options. Browser instructions cover staying awake and choosing photos.',
  dimmed: 'Both captures show the night palette at 10:13 pm.',
  night: 'The resting clock changes position to protect the display. Both clocks show 10:13 pm.',
  rest: 'The position of the resting clock changes over time.',
}
export function androidReference(row) {
  const id = row.device + '-' + (row.scene === 'groceries' ? 'lists' : row.scene)
  if (!Object.hasOwn(digests, id)) return
  const note = differences[row.scene] || ''
  const state = ['event', 'eventOwn', 'eventBusy', 'threeDays', 'listen'].includes(row.scene)
  return {
    path: id + '.png',
    digest: digests[id],
    note,
    status: state ? 'Different state' : 'Release source',
    source: 'Android 16 emulator · release/1.0 a78ecefa debug · 240 dpi · December 14, 2026',
  }
}
