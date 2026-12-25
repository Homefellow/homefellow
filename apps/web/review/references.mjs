// Only explicitly reviewed fictional simulator and emulator images can be copied.
// No directory scans. Sources missing on a clean checkout stay marked as gaps.
const release = 'iphone-ux-release/tools/harness/out/'
const pad = 'center-ask/tools/harness/out/pad3/'
const desktop = 'device-polish/tools/harness/out/mac-final/'
const wall = 'device-polish/tools/harness/out/frame5/'
const frame = 'frame-home/apps/android/out/screen/'
const study = 'household-service/tools/harness/out/first-look/'
const trades = 'household-service/tools/harness/out/'
const tabletTrades = {
  honda: 'HFHousehold-pad-page-honda',
  waterFilter: 'FilterPad-add-fridge-remind',
  furnace: 'savedfacts/after-pad-large-page-furnace',
  eli: 'care/wide-pad-large-page-eli',
}
const manualStudy = {
  add: 'add-search',
  service: 'add-furnace-remind',
  furnace: 'page-furnace',
  furnaceBrand: 'add-home-brand',
  furnaceAge: 'add-home-age',
  furnaceReview: 'add-furnace-review',
  pilot: 'add-search-pilot',
}
const manual = 'household-entry/tools/harness/out/'
const previous = 'iphone-ux-review/tools/harness/out/'
const alternate = {
  addDog: 'add-dog',
  calendars: 'calendars',
  chores: 'chores',
  newChore: 'newchore',
  editBiscuit: 'page-biscuit-edit',
  devices: 'settings-phones',
  recovery: 'settings-recovery',
  todo: 'todo',
  event: 'event-own',
}
const polish = 'iphone-polish/tools/harness/out/'
// "typing" is the household name. "name" shows Sam in the family form.
const setup = { naming: 'typing', meetEmpty: 'meet', typingName: 'name', emptyToday: 'finish' }
const smallPhone = {
  today: 'today',
  eventOwn: 'event-own',
  settings: 'settings',
  day: 'day',
  groceries: 'groceries',
  chores: 'chores',
  newTodo: 'newtodo',
  newEvent: 'newevent',
  lists: 'lists',
  contacts: 'contacts',
  home: 'home',
  ask: 'ask',
}
const smallFlow = {
  askVoice: 'phone-voice',
  byPerson: 'iphone-by-person',
  threeDays: 'iphone-three-day',
  quickAdd: 'iphone-today-plus-menu',
  filter: 'iphone-filtered',
  calendarWeek: 'phone-calendar-week',
  calendarMonth: 'phone-calendar-month',
  calendar: 'phone-calendar-agenda',
  apps: 'iphone-apps',
  photos: 'iphone-photos-from-apps',
  customize: 'iphone-layout',
}
const eliFilter =
  'The archive shows a swim-bag task for Eli. The release and browser assign the task to Sam, so Eli’s filter hides it.'
const fullPhone = [
  'apps',
  'filter',
  'byPerson',
  'threeDays',
  'quickAdd',
  'customize',
  'calendar',
  'askVoice',
]
const compactStudy = {
  darkAsk: 'checkSE/dark-ask',
  darkHome: 'checkSE/dark-home',
  darkGroceries: 'checkSE/dark-groceries',
  darkNewTodo: 'verifiedSE/dark-newtodo',
  contact: 'checkSE/light-contacts-household',
  recover: 'se/light-largest-recover',
}
const phoneDark = {
  darkContacts: 'contacts',
  darkNewEvent: 'newevent',
  darkSettings: 'settings',
  darkTodo: 'todo',
}
// The compact simulator at the largest accessibility size. These are
// separate captures, not enlargements of the standard-size references.
const largest = {
  today: 'today',
  dayList: 'day',
  eventOwn: 'event-own',
  newTodo: 'newtodo',
  home: 'home',
  lists: 'lists',
  groceries: 'groceries',
  chores: 'chores',
  contacts: 'contacts',
  contact: 'contacts-household',
  ask: 'ask',
}
// A standard iPhone and the earlier 404 × 880 simulator at their largest text sizes.
const largerPhone = {
  eli: [
    'care/ax-phone-accessibility-extra-extra-extra-large-page-eli',
    'The earlier care page shows River Dental. The current release leads with upcoming family activity.',
  ],
  fridge: [
    'entry/phone-accessibility-extra-extra-extra-large-catalog-fridge',
    'The earlier fridge draft includes room and water filter chips.',
  ],
  fridgeQuestion: [
    'entry/phone-accessibility-extra-extra-extra-large-add-fridge-remind',
    'The release keeps the age in a button above the filter question.',
  ],
  carYear: [
    'entry/phone-accessibility-extra-extra-extra-large-catalog-pilot',
    'Earlier vehicle entry has different picker controls.',
  ],
  carAdded: [
    'entry/phone-accessibility-extra-extra-extra-large-add-car-added',
    'The older review ends with Save. The release uses Done and month buttons.',
  ],
  honda: [
    'vehicles/verified-phone-accessibility-extra-extra-extra-large-page-honda',
    'The sample car and insurer differ. The browser shows the Riveras’ CR-V and registration renewal.',
  ],
  furnace: [
    'savedfacts/max-phone-accessibility-extra-extra-extra-large-page-furnace',
    'The earlier page highlights a custom filter. The browser shows the upcoming maintenance task.',
  ],
}
export const largerPhoneViews = ['today', 'home', ...Object.keys(largerPhone)]

const largeStudy = {
  calendarMonth: [
    'se/light-largest-today-month',
    'The earlier simulator has clipped card text above Month. The browser opens Month in Calendar.',
  ],
  welcome: [
    'se/light-largest-setup',
    'The archive predates the inline household name. The web welcome also offers a fictional example household.',
  ],
  naming: ['se/light-largest-meet-household', 'A software keyboard is visible only in the simulator.'],
  calendars: [
    'se/light-largest-calendars',
    'The older simulator is on the introduction. The browser has reached the calendar chooser.',
  ],
  invite: [
    'se/light-largest-invite',
    'The simulator offers Jo a link. The browser offers invitations to simulated devices at the end of setup.',
  ],
  calendar: [
    'se/light-largest-today-agenda',
    'The simulator shows the agenda within Today. The release opens a separate calendar.',
  ],
  calendarWeek: [
    'finalSE/light-largest-today-week',
    'The older week is within Today and starts on Sunday. The browser uses the household’s first day.',
  ],
  newEvent: [
    'finalSE/light-largest-newevent',
    'The simulator includes its keyboard. A browser uses the device keyboard.',
  ],
  todos: [
    'se/light-largest-todos',
    'The same overdue registration is visible. The web has a longer to-do list.',
  ],
  todo: [
    'se/light-largest-todo',
    'Both show Biscuit’s grooming task. The overdue date and edit actions differ.',
  ],
  addDog: [
    'se/light-largest-add-dog',
    'Both open the dog draft for Pepper with extra fields expanded. The browser offers the Rivera sample portraits.',
  ],
  photos: [
    'se/light-largest-photos',
    'The archived household has no collections. The browser opens the Riveras’ collection list.',
  ],
  chats: [
    'se/light-largest-ask-chats',
    'An empty local history. The release moved New chat into the drawer.',
  ],
  settings: ['se/light-largest-settings', 'The household section and device type differ.'],
}
export const largeTypeViews = [...Object.keys(largest), ...Object.keys(largeStudy)]
export const compactViews = [
  ...Object.keys(smallPhone),
  'groceryDraft',
  'discardEvent',
  'groceryEdit',
  'groceryCheck',
  'groceryUndo',
  'packingList',
  'renamedList',
  ...Object.keys(smallFlow),
  'itemMenu',
  'addList',
  ...Object.keys(compactStudy),
]
const phone = {
  darkHome: 'after17/dark-home',
  darkLists: 'after17/dark-lists',
  darkGroceries: 'after17/dark-groceries',
  darkAsk: 'after17/dark-ask',
  welcome: 'setup/phone-welcome',
  meet: 'setup/phone-family',
  week: 'setup/phone-week',
  invite: 'setup/phone-bring',
  today: 'after17/light-today',
  dark: 'after17/dark-today',
  home: 'after17/light-home',
  lists: 'after17/light-lists',
  groceries: 'after17/light-groceries',
  day: 'after17/light-day',
  calendarWeek: 'after17/light-today-week',
  calendarMonth: 'after17/light-today-month',
  event: 'afterSE/light-event-own',
  newEvent: 'after17/light-newevent',
  newTodo: 'after17/light-newtodo',
  todos: 'after17/light-todos',
  chores: 'afterSE/light-chores',
  contacts: 'after17/light-contacts',
  photos: 'after17/light-photos',
  ask: 'after17/light-ask',
  chats: 'after17/light-ask-chats',
  settings: 'after17/light-settings',
}
const tablet = {
  portrait: {
    event: 'ipad-portrait-event',
    apps: 'ipad-apps',
    groceries: 'ipad-groceries',
    home: 'ipad-home',
    calendar: 'pad-calendar-agenda',
    calendarMonth: 'pad-month-upright',
  },
  landscape: {
    today: 'ipad-landscape-today',
    event: 'ipad-landscape-event',
    calendarMonth: 'pad-calendar-month',
    calendarWeek: 'pad-calendar-week',
    home: 'pad-wide-home',
    chores: 'pad-wide-chores',
    lists: 'pad-wide-lists',
    groceries: 'pad-wide-lists',
    contacts: 'pad-wide-contacts',
    photos: 'pad-wide-photos',
  },
}
const mac = {
  askAbout: 'home-page-ask',
  addList: 'lists-new-list',
  today: 'today',
  apps: 'apps',
  ask: 'ask',
  calendarWeek: 'calendar',
  day: 'calendar-in-day',
  calendarMonth: 'calendar-in-month',
  chores: 'chores',
  contacts: 'contacts',
  home: 'home',
  biscuit: 'home-page-animal',
  lists: 'lists',
  groceries: 'lists',
  photos: 'photos',
  event: 'today-inspector-event',
  todo: 'today-inspector-todo',
  todos: 'todos',
}
const macSetup = {
  welcome: [
    'start',
    'The original title sits above the house. The release moved the title and the household name field to the right.',
  ],
  meetEmpty: [
    'meet-household',
    'The release separates grown-ups, children and pets. These rows replaced the older single family field.',
  ],
  familySetup: [
    'meet-who-else',
    'The same four people in an earlier form. The web draft also includes Biscuit and uses the current face editor.',
  ],
  familyWeek: [
    'week-connect',
    'The release shows columns by person. The earlier example offered weather on this page.',
  ],
}
const windowViews = [
  ...Object.keys(macSetup),
  'today',
  'calendarWeek',
  'calendarMonth',
  'day',
  'todos',
  'home',
  'sam',
  'biscuit',
  'apps',
  'chores',
  'lists',
  'groceries',
  'addList',
  'contacts',
  'photos',
  'ask',
]
export const macWindowViews = [
  ...windowViews,
  'newEvent',
  'editEvent',
  'eventCalendar',
  'newTodo',
  'editTodo',
  'repeating',
  'todoAbout',
  'firstDue',
  'beforeTodo',
  'missingAddress',
  'bookMenu',
  'photoSources',
  'curateFolder',
  'event',
  'todo',
  'askAbout',
  'familyCalendars',
  'calendarReview',
  'familyInvite',
]
const entry = {
  biscuit: 'seed/light-page-biscuit',
  carAdded: 'latest/add-car-added',
  waterFilter: 'latest/add-fridge-remind',
  helperFor: 'latest/add-helper-for',
  carModel: 'add-car-model',
  carMake: 'catalog-car',
  vet: 'catalog-vet',
  fridge: 'catalog-fridge',
}
export const layouts = {
  phone: ['iPhone', 402, 874, 'phone'],
  phoneWide: ['iPhone landscape', 874, 402, 'phone'],
  phoneLarge: ['iPhone · largest text', 402, 874, 'phone'],
  compact: ['iPhone SE', 375, 667, 'phone'],
  large: ['iPhone SE · largest text', 375, 667, 'phone'],
  tablet: ['iPad upright', 834, 1210, 'tablet'],
  wide: ['iPad landscape', 1210, 834, 'tablet'],
  mac: ['Mac wide', 1520, 920, 'mac'],
  desk: ['Mac regular', 1240, 800, 'mac'],
  laptop: ['Mac compact', 900, 640, 'mac'],
  kitchen: ['Family Screen wide', 1280, 800, 'frame'],
  wall: ['Family Screen upright', 800, 1280, 'frame'],
}
const ref = (path, note = '', rotate = 0, status = 'Comparable') => ({
  path: path + '.png',
  note,
  rotate,
  status,
})
const old = 'Earlier navigation and fixture. Use the release tab names and current app shell.'
const tabletNotes = {
  apps: 'The archive shows a full-page app grid. The release and this preview use a popover anchored to Apps.',
  event: 'Both inspect Dentist from Agenda. Appointment notes and the space left for the agenda differ.',
  home: 'Both use inline search. The guided questions and household groups differ.',
  today: 'Both have inline search. The browser uses local sample art and a busier grocery list.',
  dark: 'The browser follows this dark palette with different sample photos, weather and appointments.',
  contacts:
    'The sample address book has an additional household. The browser uses its own search and scrolling behavior.',
  photos:
    'Both show the holiday collection. The browser uses local sample paintings and different vote totals.',
  lists: 'Both open Groceries. The Riveras also have a private birthday list and a packing list here.',
  groceries: 'Both show additions and checked items. Suggestions depend on the local list history.',
  chores: 'The children, routines, reward progress and available stars reflect different weeks.',
  calendar: 'Appointments and the date range reflect the fixed browser week.',
  calendarWeek: 'The browser week includes a longer family trip and a linked packing task.',
  calendarMonth: 'The appointment markers and selection reflect the sample week in December.',
}
export function reference(device, name) {
  // The reviewed archive contains no landscape iPhone counterparts.
  if (device === 'phoneWide') return
  if (device === 'phoneLarge' && (name === 'today' || name === 'home'))
    return ref(
      release + 'glass17/light-largest-' + name,
      name === 'today'
        ? 'An earlier iPhone build at largest text. The day and events differ.'
        : 'An earlier iPhone build at largest text. Compare the family grid and wrapping at the same point width.',
      0,
      'Earlier build',
    )
  if (device === 'phoneLarge' && largerPhone[name]) {
    const [path, note] = largerPhone[name]
    return ref(trades + path, 'Earlier 404 × 880 iPhone at largest text. ' + note, 0, 'Earlier build')
  }
  if (device === 'compact' && name === 'discardEvent')
    return ref(
      previous + 'sechecks/discard',
      'The simulator uses a system popover above the keyboard. Keep editing and the date change remain accessible in the browser.',
      0,
      'Earlier build',
    )
  if (device === 'phone' && (name === 'hondaModel' || name === 'hondaYear'))
    return ref(
      manual + 'seed/light-page-honda-' + (name === 'hondaYear' ? 'year' : 'model'),
      name === 'hondaYear'
        ? 'The older tile grid has been replaced by a year wheel in the release. The browser uses a scrolling picker.'
        : 'The older illustrated editor differs from the release text field. The browser suggests models as you type.',
      0,
      'Earlier build',
    )
  if (device === 'phone' && name === 'groceryDraft')
    return ref(
      previous + 'real3/typed',
      'The simulator displays the software keyboard. The earlier list layout and number of items differ.',
      0,
      'Earlier build',
    )
  const shopping = {
    groceryDraft: 'typed',
    groceryEdit: 'edit',
    groceryCheck: 'checked',
    groceryUndo: 'undo',
    packingList: 'packing',
    renamedList: 'renamed',
  }
  if (device === 'compact' && shopping[name])
    return ref(
      release + 'probe/' + shopping[name],
      (name === 'groceryDraft' ? 'Only the simulator shows the system keyboard. ' : '') +
        (name.endsWith('List')
          ? 'The browser uses a round Back chevron and a microphone.'
          : 'Earlier list contents, shortcuts and placement of confirmations differ.'),
      0,
      'Earlier build',
    )
  if (device === 'large' && largeStudy[name]) {
    const [path, note] = largeStudy[name]
    return ref(
      previous + path,
      'Compact iPhone at the largest accessibility size. ' + note,
      0,
      'Earlier build',
    )
  }
  if (device === 'phone' && name === 'insurer')
    return ref(
      trades + 'CareShot-catalog-health',
      'This earlier iPhone flow starts with health insurance tiles. The release offers Contacts, a business and manual entry. The browser uses local examples.',
      0,
      'Earlier build',
    )
  if (device === 'phone' && name === 'cover')
    return ref(
      trades + 'links/phone-large-catalog-company',
      'The earlier insurer flow combines coverage and who is covered. The browser uses a fictional company and asks for details on the next step.',
      0,
      'Earlier build',
    )
  if (device === 'large' && largest[name])
    return ref(
      release + 'afterSE/light-largest-' + largest[name],
      'Earlier compact iPhone at its largest accessibility text size. The browser approximates the type sizes and line breaks. ' +
        (name === 'newTodo'
          ? 'The native keyboard is open.'
          : name === 'dayList' || name === 'eventOwn'
            ? 'Dates and appointments differ.'
            : 'Household contents and navigation have changed.'),
      0,
      'Earlier build',
    )
  if (device === 'phone' && (name === 'boardChores' || name === 'boardDraft'))
    return ref(
      release + 'uitest/iphone-' + (name === 'boardChores' ? 'lists-and-stars' : 'grocery-typing'),
      (name === 'boardDraft' ? 'The simulator includes the system keyboard. ' : '') +
        'The starting scroll position and number of groceries differ.',
      0,
      'Different state',
    )
  if (device === 'phone' && (name === 'groceryCheck' || name === 'groceryUndo'))
    return ref(
      previous + 'real3/' + (name === 'groceryCheck' ? 'checked' : 'undo'),
      'Earlier list style, tab order and contents. The browser offers a separate Dismiss action.',
      0,
      'Earlier build',
    )

  if (['mac', 'desk', 'laptop'].includes(device) && macSetup[name]) {
    const [file, note] = macSetup[name]
    return ref(
      'unified-bento-today/tools/harness/out/mac-shots/setup-' + file,
      'Earlier 1100 × 720 Mac window. ' + note,
      0,
      'Earlier build',
    )
  }
  if (device === 'wide' && name === 'todo')
    return ref(
      'center-ask/tools/harness/out/pad4-current',
      old + ' The grooming reminder opens from Today in the archive and from To-dos in the browser.',
      270,
      'Earlier build',
    )
  if (device === 'wide' && name === 'collection')
    return ref(
      pad + 'ipad-photos-from-apps',
      old + ' Both show the holiday card collection. Sample paintings and vote totals differ.',
      270,
      'Earlier build',
    )
  if (device === 'tablet' && name === 'lists')
    return ref(
      pad + 'ipad-groceries-back',
      old + ' Lists opens the current grocery list in both detail panes.',
      0,
      'Earlier build',
    )
  if (device === 'tablet' && name === 'insurer')
    return ref(
      trades + 'PadShot-catalog-health',
      'The earlier tablet study has health insurance tiles. The release uses a company name, Contacts or business search for all insurers.',
      0,
      'Earlier build',
    )
  if (device === 'tablet' && name === 'fridge')
    return ref(
      trades + 'entry/read-padroom3',
      'The earlier iPad study starts with the location and label. The release asks for a brand and age first.',
      0,
      'Different state',
    )
  if (device === 'tablet' && name === 'vet')
    return ref(
      trades + 'links/pad-large-catalog-vet',
      'Earlier reduced-size iPad capture. The vet search uses the same existing provider and new provider choices.',
      0,
      'Different size',
    )
  if (device === 'phone' && name === 'forecast')
    return ref(
      polish + 'polishPhoneFinal/phone-weather',
      'The iOS forecast uses a painted summary followed by hourly and daily sections. Browser readings use the Chicago example.',
      0,
      'Earlier build',
    )
  if (device === 'phone' && name === 'addList')
    return ref(
      release + 'probe/newlist',
      'The available release capture is on an iPhone SE with the keyboard open.',
      0,
      'Different size',
    )
  if (device === 'phone' && fullPhone.includes(name)) {
    const details = {
      filter: eliFilter,
      askVoice:
        'The iPhone is playing a reply. The browser starts before recording or downloading speech.',
      calendar: 'The times, calendar owners and to-dos reflect the fixed gallery date.',
      threeDays: 'The browser includes sample weather and additional household appointments.',
      quickAdd: 'Button labels and menu glyphs differ.',
      customize: 'The current layout catalog includes additional styles and sizes.',
      apps: 'The browser uses Lucide icons in place of system symbols.',
    }
    return ref(
      release + 'uitest/' + smallFlow[name],
      details[name] ?? 'The browser has additional appointments and a local sample calendar.',
      0,
      name === 'askVoice' || name === 'filter' ? 'Different state' : 'Comparable',
    )
  }
  if (device === 'phone' && phoneDark[name])
    return ref(
      previous + 'base/dark-' + phoneDark[name],
      old + (name === 'darkNewEvent' ? ' The iPhone shows the system keyboard.' : ''),
      0,
      'Earlier build',
    )
  if (device === 'phone' && name === 'itemMenu')
    return ref(
      previous + 'real3/menu',
      'Earlier tab bar. The native item was added by Sam and the browser one by Jo.',
      0,
      'Earlier build',
    )
  if (device === 'compact' && name === 'addList')
    return ref(release + 'probe/newlist', 'iOS shows a keyboard. The name and icon choices differ.')
  if (device === 'compact' && compactStudy[name])
    return ref(
      previous + compactStudy[name],
      name === 'recover'
        ? 'Older large-type iCloud recovery example. The browser only restores a simulated local key.'
        : old,
      0,
      name === 'recover' ? 'Different state' : 'Earlier build',
    )
  if (device === 'compact' && name === 'itemMenu')
    return ref(
      release + 'probe/menu',
      'The browser item is from Jo, and the native example is from Sam.',
      0,
      'Different state',
    )
  if (device === 'phone' && name === 'tickedItems')
    return ref(
      polish + 'polishPhoneFinal/drawer',
      'Earlier lists study with fewer groceries and a different tab bar.',
      0,
      'Earlier build',
    )
  if (device === 'phone' && name === 'listSwipe')
    return ref(
      polish + 'polishPhoneFinal/swipe',
      'Earlier version with Edit next to Remove. The release moves Edit into the item menu.',
      0,
      'Earlier build',
    )
  if (device === 'compact') {
    const different = {
      filter: eliFilter,
      askVoice:
        'The simulator is playing a reply. The web opens before recording, with an optional local voice download.',
      quickAdd: 'The browser labels the first two actions Add an event and Add a to-do.',
      day: 'Both show three days ahead. The web also has a field trip, so it opens earlier.',
      ask: 'The browser asks before installing the model.',
      eventOwn: 'Different date and notification controls.',
    }
    const path = smallPhone[name] ? 'afterSE/light-' + smallPhone[name] : 'sefull/' + smallFlow[name]
    return ref(
      release + path,
      different[name] ?? 'iPhone SE simulator. The status bar and keyboard are system UI.',
      0,
      different[name] ? 'Different state' : 'Comparable',
    )
  }
  if (device === 'phone' && setup[name])
    return ref(
      release + 'setup/phone-' + setup[name],
      'The system keyboard, time and sample shortcut differ.',
    )
  if (device === 'phone' && name === 'carYear')
    return ref(
      manual + 'latest/catalog-pilot',
      'Year picker for the Honda Pilot in an earlier entry study.',
      0,
      'Earlier build',
    )
  if (device === 'phone' && name === 'todo')
    return ref(
      previous + 'base/light-todo',
      old + ' The booking reminder is the same.',
      0,
      'Earlier build',
    )
  if (device === 'tablet' && name === 'darkForecast')
    return ref(
      polish + 'polishPadDark/pad-weather',
      old + ' Both use a painted summary. The browser uses the household clock and the Chicago example.',
      0,
      'Earlier build',
    )
  if (device === 'tablet' && name === 'forecast')
    return ref(
      polish + 'polishPadFinal/pad-weather',
      old + ' The web weather reading is a local example.',
      0,
      'Earlier build',
    )
  if (device === 'wide' && name === 'apps')
    return ref(pad + 'ipad-photos-pinned', old + ' ' + tabletNotes.apps, 270, 'Earlier build')
  if (device === 'desk' || device === 'laptop') {
    const short = device === 'laptop'
    if (short && ['event', 'todo', 'askAbout'].includes(name)) return
    const file = name === 'sam' ? 'home-page' : mac[name]
    if (!file) return
    const popover = short && name === 'addList'
    return ref(
      desktop + file + (short ? '-min' : ''),
      old +
        (popover
          ? ' The popover makes this Mac capture wider than the window.'
          : ' Mac window controls differ.'),
      0,
      popover ? 'Different size' : 'Earlier build',
    )
  }
  if (device === 'mac' && name === 'sam')
    return ref(
      desktop + 'home-page-wide',
      old + ' The native record has fewer details.',
      0,
      'Earlier build',
    )
  if (device === 'mac' && name === 'forecast')
    return ref(
      desktop + 'weather-day',
      'The earlier archive shows only the popover. The release uses a 390-point panel with a painted summary above the hourly strip and daily ranges.',
      0,
      'Different size',
    )
  if (['phone', 'tablet'].includes(device) && ['searchVet', 'homeSearch'].includes(name)) {
    const size = device === 'phone' ? 'phone-accessibility-extra-large' : 'pad-extra-extra-extra-large'
    return ref(
      trades + 'lookup/final-' + size + (name === 'searchVet' ? '-add-search-vet' : '-home-search'),
      'Older household study with large accessibility text and system keyboard.',
      0,
      'Different size',
    )
  }
  if (device === 'tablet' && tabletTrades[name])
    return ref(
      trades + tabletTrades[name],
      'Earlier household study. Navigation, care records and appliance reminders changed for release.',
      0,
      'Earlier build',
    )
  if (device === 'phone') {
    if (name === 'honda')
      return ref(
        trades + 'HFHousehold-page-honda',
        'Earlier household study with separate service logging and a shorter Honda entry.',
        0,
        'Earlier build',
      )
    if (name === 'eli')
      return ref(
        trades + 'care/after-phone-accessibility-extra-extra-extra-large-page-eli',
        'Accessibility text size with only a sample dentist on the page.',
        0,
        'Different size',
      )
    if (manualStudy[name])
      return ref(
        study + manualStudy[name],
        'An earlier iPhone study used a different tab bar, appliance categories and maintenance controls.',
        0,
        'Earlier build',
      )
    if (name === 'eventOwn')
      return ref(
        previous + 'base/light-event-own',
        old + ' The selected household event matches.',
        0,
        'Earlier build',
      )
    if (name === 'calendars')
      return ref(
        previous + 'base/light-calendars',
        'The native example shows the calendar introduction, one step before the chooser.',
        0,
        'Different state',
      )
    if (alternate[name])
      return ref(
        previous + 'base/light-' + alternate[name],
        old + (name === 'event' ? ' The native example is a household event.' : ''),
        0,
        'Earlier build',
      )
    if (name === 'contact')
      return ref(
        previous + 'checkSE/light-contacts-household',
        'iPhone SE, earlier tab bar and smaller viewport.',
        0,
        'Different size',
      )
    if (phone[name])
      return ref(
        release + phone[name],
        phone[name].includes('afterSE')
          ? 'Smaller iPhone SE viewport.'
          : ['newEvent', 'newTodo'].includes(name)
            ? 'iOS shows the system keyboard.'
            : 'Status area and safe insets differ.',
        0,
        phone[name].includes('afterSE') ? 'Different size' : 'Comparable',
      )
    if (entry[name]) return ref(manual + entry[name], 'Earlier manual-entry study.', 0, 'Earlier build')
  }
  if (device === 'tablet' && ['today', 'dark'].includes(name))
    return ref(
      polish + (name === 'today' ? 'polishPadFinal' : 'polishPadDark') + '/pad-today',
      old + ' ' + tabletNotes[name],
      0,
      'Earlier build',
    )
  if (device === 'wall' && name === 'apps')
    return ref(wall + 'ipad-wall-apps', 'Shared iPad with shorter app menu.', 0, 'Different size')
  if (device === 'mac' && mac[name])
    return ref(
      desktop + mac[name] + '-wide',
      old + ' Window controls belong to macOS.',
      0,
      'Earlier build',
    )
  if (device === 'tablet' || device === 'wide') {
    const wide = device === 'wide'
    const file = tablet[wide ? 'landscape' : 'portrait'][name]
    if (file) return ref(pad + file, old + ' ' + tabletNotes[name], wide ? 270 : 0, 'Earlier build')
  }
  if (device === 'kitchen' || device === 'wall') {
    const wide = device === 'kitchen'
    if (name === 'calendarWeek') name = 'week'
    if (name === 'type')
      return ref(
        frame + (wide ? 'landscape-' : 'portrait-') + 'type',
        'Android shows the system keyboard and an earlier list design.',
        0,
        'Earlier build',
      )
    if (name === 'give' || name === 'code')
      return ref(
        frame + (wide ? 'landscape-' : 'portrait-') + 'code',
        name === 'give'
          ? 'Android also prompts before marking a reward given. An earlier layout is shown.'
          : 'The Android reference asks for a code to give a reward. The browser asks to undo a chore.',
        0,
        name === 'give' ? 'Earlier build' : 'Different state',
      )
    if (name === 'today')
      return ref(
        wall + (wide ? 'ipad-wall-wide' : 'ipad-wall'),
        'Shared iPad reference. The frame has a different aspect ratio.',
        wide ? 270 : 0,
        'Different size',
      )
    if (!wide && ['groceries', 'lists'].includes(name))
      return ref(
        wall + 'ipad-wall-lists',
        'Shared iPad, with the household list selected.',
        0,
        'Different size',
      )
    if (
      ['week', 'chores', 'day', 'lists', 'groceries', 'rest', 'night', 'code', 'filter', 'who'].includes(
        name,
      )
    ) {
      return ref(
        frame + (wide ? 'landscape-' : 'portrait-') + (name === 'groceries' ? 'lists' : name),
        name === 'night'
          ? 'The archived night shot shows the resting painting. Current night mode uses a dark background.'
          : 'Older Android build with a painted header and previous navigation.',
        0,
        name === 'night' ? 'Incomparable' : 'Earlier build',
      )
    }
  }
}
