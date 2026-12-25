import {
  boardScenes,
  personalScenes,
  collectionScenes,
  macPhotoScenes,
  formScenes,
  homeScenes,
  settingsScenes,
  familyScenes,
  listExamples,
  frameScenes,
  setupScenes,
} from '../review/scenes.mjs'
import { capture, runWorkers } from '../review/capture.mjs'
import { chromium } from '@playwright/test'
import { createHash } from 'node:crypto'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import {
  copyFileSync,
  existsSync,
  readFileSync,
  mkdirSync,
  renameSync,
  rmSync,
  writeFileSync,
} from 'node:fs'
import { resolve } from 'node:path'
import sharp from 'sharp'
import { androidReference } from '../review/android.mjs'
import {
  reference,
  layouts,
  compactViews,
  largerPhoneViews,
  largeTypeViews,
  macWindowViews,
} from '../review/references.mjs'
const titles = {
  calendar: 'Agenda',
  agendaLater: 'Later in the year',
  calendarAdd: 'Add from Calendar',
  calendarWeather: 'Week with weather',
  dayList: 'Day as a list',
  dayEmpty: 'Open day',
  calendarWeek: 'Week',
  calendarMonth: 'Month',
  day: 'Day',
  event: 'Calendar event',
  newEvent: 'New event',
  discardEvent: 'Discard an event draft',
  todo: 'To-do',
  todos: 'All to-dos',
  newTodo: 'New to-do',
  beforeEvent: 'Before an event',
  repeating: 'Repeating to-do',
  reminders: 'Reminders',
  reminderOffer: 'First reminder',
  welcome: 'Welcome',
  meet: 'Who lives here?',
  week: 'First week',
  invite: 'Invite',
  today: 'Today',
  dark: 'Today at night',
  customize: 'Customize Today',
  home: 'Home',
  lists: 'Lists',
  groceries: 'Groceries',
  chores: 'Chores',
  rest: 'Resting',
  night: 'Night',
  apps: 'Apps',
}
const personalCalendars = [
  'calendar',
  'agendaLater',
  'calendarAdd',
  'calendarWeather',
  'dayList',
  'dayEmpty',
]
const personal = [
  'today',
  'dark',
  'filter',
  'naming',
  'meetEmpty',
  'typingName',
  ...Object.keys(boardScenes),
  ...Object.keys(personalScenes),
  'welcome',
  'meet',
  'familySetup',
  'parentPicture',
  'childPicture',
  'petPicture',
  'familyWeek',
  'familyCalendars',
  'calendarReview',
  'familyInvite',
  'week',
  'calendars',
  'invite',
  'join',
  'waiting',
  'copyArrived',
  'overdue',
  'copyGap',
  'copyBackup',
  'joinWhich',
  'joinPicture',
  'joinCalendar',
  'recover',
  'removed',
  'restored',
  'customize',
  ...personalCalendars,
  'calendarWeek',
  'calendarMonth',
  'day',
  'event',
  'newEvent',
  ...Object.keys(formScenes),
  'todos',
  'todo',
  'newTodo',
  'repeating',
  'beforeEvent',
  'reminders',
  'reminderOffer',
  'home',
  ...Object.keys(homeScenes),
  'lists',
  'groceries',
  'chores',
  ...Object.keys(familyScenes),
  ...Object.keys(collectionScenes),
  'apps',
  ...Object.keys(settingsScenes),
]
const shared = [
  'today',
  ...Object.keys(boardScenes),
  'calendarWeek',
  'calendarMonth',
  'day',
  'event',
  'newEvent',
  'chores',
  'lists',
  'groceries',
  'listen',
  'tickedItems',
  'apps',
  'rest',
  'night',
  ...Object.keys(frameScenes),
  'joinFrame',
]
titles.shortcuts = 'Edit shortcuts'
const notes = {
  shortcuts: 'Order the first two apps on this device for the library and expanded sidebar.',
  calendar: 'The agenda starts at the fixed fixture day. More dates load as you scroll, up to one year.',
  agendaLater: 'After five weeks, the agenda groups upcoming plans by month. This view starts at Later.',
  calendarAdd: 'Choose a new event or a to-do. The selected day carries into either form.',
  calendarWeather:
    'Fictional Chicago forecast for the next seven days. The grid follows the household’s first day of the week.',
  dayList: 'List option for the same Thursday as Day. Notes and attendees depend on calendar privacy.',
  dayEmpty: 'Sunday, December 20 has no plans. Add an event opens the form on Sunday.',
  calendarWeek: 'Hour labels and task markers depend on the available width.',
  calendarMonth: 'The selected day opens a list of events and tasks.',
  day: 'The timeline opens at the first event or near the current hour. Personal phones and tablets show three days ahead.',
  event: 'The web event is on a sample calendar. Native ownership and controls can differ.',
  discardEvent: 'Tomorrow has been selected. Keep editing returns to the same draft.',
  newEvent:
    'Date controls follow the layout. Mac uses a calendar popover and a menu in five-minute steps.',
  todos: 'Open and completed tasks come from the core.',
  todo: 'The booking task is linked to grooming.',
  newTodo: 'Timing options open below the selected row. On Mac, start in the When menu.',
  beforeEvent: 'One day before Eli’s field trip.',
  repeating: 'The default is weekly, from the last completion.',
  reminders:
    'Opens the plan for this person. Hold a row for Done or Skip. No system notifications are scheduled.',
  reminderOffer:
    'Shown after adding a dated to-do. Not now defers the offer on this device for a week. Reopening shows the offer without creating another to-do.',

  welcome: 'The browser adds a one-tap demo and local storage notice.',
  meet: 'The demo uses a saved draft. The browser does not draw an onscreen keyboard.',
  week: 'Local calendars are optional examples.',
  invite: 'Devices join the in-browser mailbox.',
  today: 'The dates, tasks and sample paintings vary between fixtures.',
  dark: 'The browser uses the shared dark palette. Time and events differ.',
  customize: 'The available cards come from the current Rust catalog.',
  home: 'The Riveras have extra maintenance records in this demo.',
  lists: 'The sample includes a private gift list on personal devices.',
  groceries: 'The order and contents differ by device.',
  chores: 'Goals and stars use the browser fixture.',
  rest: 'Tap the clock or leave the screen idle to rest.',
  night: 'The simulated clock stays at the test time.',
  apps: 'Search permitted apps and lists. A grown-up can enable other apps on a personal device.',
}
for (const [name, [title, note]] of Object.entries({
  ...boardScenes,
  ...personalScenes,
  ...homeScenes,
  ...familyScenes,
  ...listExamples,
  ...collectionScenes,
  ...macPhotoScenes,
  ...formScenes,
  ...frameScenes,
  ...setupScenes,
  ...settingsScenes,
})) {
  titles[name] = title
  notes[name] = note
}
const out = '.build/review'
const refs = JSON.parse(readFileSync('review/reviewed.json', 'utf8'))
const base = resolve(process.env.HF_REFERENCE_ROOT || '../../..')
function category(scene) {
  if (['welcome', 'meet', 'week', 'invite', ...Object.keys(setupScenes)].includes(scene)) return 'Setup'
  if (
    [
      'today',
      'dark',
      'emptyToday',
      'quickAdd',
      'byPerson',
      'basics',
      'threeDays',
      'forecast',
      'todayChild',
      'boardChores',
      'boardDraft',
      'todaySearch',
      'customize',
      'filter',
    ].includes(scene)
  )
    return 'Today'
  if (
    [
      ...personalCalendars,
      'calendarWeek',
      'calendarMonth',
      'day',
      'frameAllDay',
      'event',
      'eventOwn',
      'eventBusy',
      'editEvent',
      'eventCalendar',
      'newEvent',
      'discardEvent',
    ].includes(scene)
  )
    return 'Calendar'
  if (
    [
      'todos',
      'todo',
      'editTodo',
      'todoAbout',
      'beforeTodo',
      'firstDue',
      'newTodo',
      'repeating',
      'beforeEvent',
      'reminders',
      'reminderOffer',
      'booking',
      'who',
    ].includes(scene)
  )
    return 'To-dos'
  if (['home', ...Object.keys(homeScenes)].includes(scene)) return 'Home'
  if (
    [
      'lists',
      'groceries',
      ...Object.keys(listExamples),
      'addList',
      'listen',
      'type',
      'tickedItems',
      'privateList',
      'listOptions',
      'deleteList',
      'itemMenu',
      'editItem',
      'shareList',
      'editList',
      'listSwipe',
    ].includes(scene)
  )
    return 'Lists'
  if (['chores', 'newChore', 'newReward', 'ticked', 'code', 'give', 'rewardReached'].includes(scene))
    return 'Chores'
  if (
    [
      'contacts',
      'missingAddress',
      'bookMenu',
      'addressCheck',
      'removeContact',
      'contact',
      'editContact',
      'addContact',
      'importCsv',
      'exportCsv',
      'openCsv',
    ].includes(scene)
  )
    return 'Address book'
  if (
    [
      'photos',
      'collectionMenu',
      'photoFilter',
      'photoGroups',
      ...Object.keys(macPhotoScenes),
      'hubPhotos',
      'hubLibrary',
      'hubSelection',
      'hubPhoto',
      'collection',
      'editCollection',
      'shot',
      'newCollection',
      'addPhotos',
      'cardKit',
      'framePhotoGate',
      'framePhotos',
      'framePicker',
      'photoRest',
      'hubFrame',
      'savePhotos',
    ].includes(scene)
  )
    return 'Photos'
  if (scene.startsWith('ask') || scene === 'chats' || scene === 'voiceSettings') return 'Ask'
  if (Object.hasOwn(settingsScenes, scene)) return 'Settings'
  if (scene === 'apps' || scene === 'shortcuts' || scene === 'handoff') return 'Apps'
  return 'Family Screen'
}
const darkPages = {
  dark: 'today',
  darkHome: 'home',
  darkAsk: 'ask',
  darkForecast: 'forecast',
  darkLists: 'lists',
  darkGroceries: 'groceries',
  darkSettings: 'settings',
  darkNewEvent: 'newEvent',
  darkNewTodo: 'newTodo',
  darkContacts: 'contacts',
  darkTodo: 'todo',
}
for (const [key, scene] of Object.entries(darkPages))
  if (key !== 'dark') {
    titles[key] = titles[scene] + ' · Dark'
    notes[key] = 'Dark appearance. ' + notes[scene]
  }
// A phone in landscape keeps its tabs and uses short sheets. Exercise
// their content and actions at the reduced height on the same device.
const phoneLandscape = [
  'today',
  'welcome',
  'meet',
  'week',
  'customize',
  'todaySearch',
  'calendar',
  'calendarWeek',
  'calendarMonth',
  'day',
  'event',
  'newEvent',
  'todos',
  'todo',
  'newTodo',
  'home',
  'biscuit',
  'add',
  'carYear',
  'carRenewal',
  'lists',
  'groceries',
  'editItem',
  'chores',
  'newChore',
  'contacts',
  'contact',
  'photos',
  'collection',
  'ask',
  'chats',
  'apps',
  'settings',
  'devices',
]
function screens(device, kind) {
  switch (device) {
    case 'phoneLarge':
      return largerPhoneViews
    case 'phoneWide':
      return phoneLandscape
    case 'large':
      return largeTypeViews
    case 'compact':
      return compactViews
    case 'desk':
    case 'laptop':
      return macWindowViews
  }
  if (kind === 'frame') return shared
  if (kind === 'phone')
    return [
      ...personal,
      'boardChores',
      'boardDraft',
      'groceryDraft',
      'groceryCheck',
      'groceryUndo',
      'darkHome',
      'darkLists',
      'darkGroceries',
      'darkAsk',
      'darkContacts',
      'darkNewEvent',
      'darkTodo',
      'darkSettings',
    ]
  if (kind === 'tablet')
    return [...personal, ...(device === 'tablet' ? ['darkForecast'] : []), 'shortcuts', 'joinFrame']
  if (kind === 'mac')
    return [
      ...Object.keys(macPhotoScenes),
      ...personal.filter(
        (scene) => !['calendar', 'agendaLater', 'dayList', 'photoFilter'].includes(scene),
      ),
      'shortcuts',
    ]
  throw Error('Missing review layout ' + device)
}
const rows = Object.entries(layouts).flatMap(([device, [layout, width, height, kind]]) =>
  screens(device, kind).map((scene) => {
    const theme = darkPages[scene] ? 'dark' : 'light'
    const url =
      '/?' +
      new URLSearchParams({
        scene: darkPages[scene] ?? (scene === 'week' ? 'firstWeek' : scene),
        layout: kind,
        preview: '1',
        theme,
        ...(device === 'phoneLarge'
          ? { text: 'largest' }
          : device === 'large'
            ? { size: 'compact', text: 'largest' }
            : device === 'compact'
              ? { size: 'compact' }
              : kind === 'mac'
                ? { size: device }
                : {}),
        ...(['wide', 'wall', 'phoneWide'].includes(device) ? { rotate: '1' } : {}),
      })
    const id = device + '-' + scene
    const popup = device === 'laptop' && ['event', 'todo'].includes(scene)
    return {
      id,
      device,
      category: category(darkPages[scene] ?? scene),
      layout,
      width,
      height,
      scene,
      title: titles[scene],
      // Keep the original comparison available from the temporary
      // preview. The fragment never reaches the static server.
      url: url + '#' + id,
      web: id + '.png',
      status: 'Missing',
      notes: popup
        ? 'Below 1200 pt, the Mac uses a popover. When the originating control is visible, the popover follows it. ' +
          notes[scene]
        : notes[scene],
    }
  }),
)
const androidDir = resolve(process.env.HF_ANDROID_REFERENCES || '.build/android/references')
async function addNative(row) {
  const android = androidReference(row)
  const archive = reference(row.device, row.scene)
  const options = []
  if (android) options.push({ ...android, folder: androidDir, label: 'Android' })
  const ipad = archive?.path.includes('/ipad-wall')
  if (archive)
    options.push({
      ...archive,
      folder: base,
      digest: refs[archive.path],
      label: ipad ? 'iPad' : 'Archive',
    })
  const sources = []
  for (const ref of options) {
    // The alternate picker is for comparing platforms. Retain the older
    // Android archive as a fallback when the newer capture is unavailable.
    if (sources.length && ref.label !== 'iPad') continue
    const file = resolve(ref.folder, ref.path)
    if (!existsSync(file)) continue
    const bytes = readFileSync(file)
    if (createHash('sha256').update(bytes).digest('hex') !== ref.digest) {
      console.warn('Unreviewed file omitted', ref.path)
      continue
    }
    const name = row.id + (sources.length ? '-ipad.png' : '-native.png')
    const info = await sharp(bytes)
      .rotate(ref.rotate || 0)
      .png()
      .toFile(out + '/' + name)
    sources.push({
      label: ref.label,
      source: ref.source || ref.path + (ref.rotate ? ' · rotated upright' : ''),
      reference: name,
      nativeSize: info.width + ' × ' + info.height + ' px',
      status: ref.status,
      notes: [ref.note, row.notes].filter(Boolean).join(' '),
    })
  }
  if (sources.length) Object.assign(row, sources[0])
  if (sources.length > 1) row.alternates = sources.slice(1)
}
const server = spawn(process.execPath, ['scripts/serve.mjs'], {
  env: { ...process.env, PORT: '0', BUILD_DIR: process.env.BUILD_DIR || 'dist', GALLERY_DIR: out },
})
server.stderr.pipe(process.stderr)
let browser
try {
  const port = (await once(server.stdout, 'data'))[0].toString().trim().split(' ').pop()
  const host = 'http://127.0.0.1:' + port
  browser = await chromium.launch()
  rmSync(out, { recursive: true, force: true })
  mkdirSync(out, { recursive: true })
  for (const f of ['index.html', 'review.js', 'review.css']) copyFileSync('review/' + f, out + '/' + f)
  const queue = rows.slice()
  const failures = []
  async function work() {
    while (queue.length) {
      const r = queue.shift()
      try {
        const panel =
          r.id === 'mac-forecast'
            ? (bytes) => {
                r.panel = r.id + '-panel.png'
                writeFileSync(out + '/' + r.panel, bytes)
              }
            : undefined
        const image = await capture(browser, host, r, false, panel)
        writeFileSync(out + '/' + r.web, image)
        // The thumbnail list can contain nearly 200 screens. Keep the
        // original viewport PNG for the selected pair and Inspect.
        r.thumbnail = r.id + '-thumb.webp'
        await sharp(image)
          .resize(336, 220, { fit: 'inside', withoutEnlargement: true })
          .webp({ quality: 78, effort: 3 })
          .toFile(out + '/' + r.thumbnail)
        await addNative(r)
        console.log(r.id, r.status)
      } catch (error) {
        failures.push(error)
        console.error(r.id, error.message)
      }
    }
  }
  await runWorkers(work)
  if (failures.length)
    throw new AggregateError(
      failures,
      failures.length + ' gallery captures failed. The previous gallery is intact.',
    )
  writeFileSync(out + '/pairs.json', JSON.stringify(rows, null, 2))
  const gallery = await browser.newPage()
  await gallery.goto(host + '/gallery/')
  await gallery.locator('#right img').waitFor()
  for (const row of rows) {
    await gallery.evaluate((id) => (location.hash = id), row.id)
    await gallery.waitForFunction(
      (web) => document.querySelector('#right img')?.getAttribute('src') === web,
      row.panel ?? row.web,
    )
    await gallery.evaluate(() =>
      Promise.all(Array.from(document.querySelectorAll('figure img'), (im) => im.decode())),
    )
    if ((await gallery.locator('#try').getAttribute('href')) !== row.url)
      throw Error('Wrong link ' + row.id)
  }
  rmSync('.build/last-gallery', { recursive: true, force: true })
  if (existsSync('gallery')) renameSync('gallery', '.build/last-gallery')
  renameSync(out, 'gallery')
  console.log(
    rows.length,
    'web captures,',
    rows.filter((i) => i.reference).length,
    'reviewed native references',
  )
} finally {
  await browser?.close()
  server.kill()
}
