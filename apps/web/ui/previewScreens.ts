import type { Household } from './store'
import type { Entity, EntityGroups } from './deviceContext'

// Preview links contain only fixed presets. Match a named example to an
// active page in the selected device's projection, never to its owner.
const examples: Record<string, [keyof EntityGroups, string]> = {
  biscuit: ['animals', 'Biscuit'],
  pictureBiscuit: ['animals', 'Biscuit'],
  fitBiscuit: ['animals', 'Biscuit'],
  eli: ['people', 'Eli'],
  eliBirthday: ['people', 'Eli'],
  biscuitBorn: ['animals', 'Biscuit'],
  biscuitService: ['animals', 'Biscuit'],
  hondaService: ['vehicles', 'The Honda'],
  sam: ['people', 'Sam'],
  honda: ['vehicles', 'The Honda'],
  hondaYear: ['vehicles', 'The Honda'],
  hondaModel: ['vehicles', 'The Honda'],
  hondaOil: ['vehicles', 'The Honda'],
  furnace: ['appliances', 'The furnace'],
  paws: ['providers', 'Paws & Claws'],
  policy: ['providers', 'Harbor Mutual'],
  editBiscuit: ['animals', 'Biscuit'],
  editSam: ['people', 'Sam'],
  editHonda: ['vehicles', 'The Honda'],
  editFurnace: ['appliances', 'The furnace'],
  editPaws: ['providers', 'Paws & Claws'],
  links: ['animals', 'Biscuit'],
  note: ['animals', 'Biscuit'],
  history: ['animals', 'Biscuit'],
}
export function examplePage(groups: EntityGroups, name: string) {
  if (!Object.hasOwn(examples, name)) return undefined
  const [group, label] = examples[name]
  return groups[group].find((p) => p.name === label)?.id ?? null
}

type Sections = Record<string, Record<string, string>>
const phone: Sections = {
  Today: {
    today: 'Today',
    todaySearch: 'Search for Biscuit',
    filter: 'Filter to Eli',
    quickAdd: 'Quick add',
    customize: 'Customize Today',
    apps: 'Apps',
    shortcuts: 'Edit shortcuts',
  },
  Calendar: {
    calendar: 'Calendar',
    calendarWeek: 'Week',
    calendarMonth: 'Month',
    day: 'Day',
    event: 'Event details',
    eventOwn: 'Biscuit’s grooming',
    editEvent: 'Edit grooming',
    newEvent: 'New event',
    eventCalendar: 'Choose a date',
  },
  'To-dos': {
    todos: 'All to-dos',
    todo: 'To-do details',
    editTodo: 'Edit grooming reminder',
    booking: 'Book an appointment',
    newTodo: 'New to-do',
    repeating: 'Repeating to-do',
    beforeEvent: 'Before the field trip',
    beforeTodo: 'Before another to-do',
    firstDue: 'First due date',
    todoAbout: 'What’s it about?',
    reminders: 'Reminders',
    reminderOffer: 'First reminder',
  },
  Home: {
    home: 'Home',
    homeSearch: 'Search for the vet',
    homeMore: 'More questions',
    searchFurnace: 'Search by room and part',
    airFilter: 'Air filter',
    homeKitchen: 'Kitchen',
    homeSystems: 'Home systems',
    homeVehicles: 'Vehicles',
    homePets: 'Pets',
    homeServices: 'Home services',
    homeUtilities: 'Utilities',
    homeGone: 'No longer here',
    homeInsurance: 'Household insurance',
    policy: 'Car insurance policy',
    homeCare: 'Family care',
    catalogHealth: 'Add health insurance',
    catalogCompany: 'Save a company',
    catalogDoctor: 'Choose a pediatrician',
    catalogVet: 'Choose a vet',
    catalogFridge: 'Add a fridge from search',
    catalogCar: 'Add a car from search',
    catalogPilot: 'Add a Pilot from search',
    sam: 'Sam',
    editSam: 'Edit Sam',
    eli: 'Eli',
    eliBirthday: 'Eli’s birthday',
    biscuitBorn: 'When Biscuit was born',
    biscuit: 'Biscuit',
    editBiscuit: 'Edit Biscuit',
    pictureBiscuit: 'Biscuit’s picture',
    fitBiscuit: 'Fit Biscuit’s photo',
    note: 'Add a note to Biscuit',
    links: 'Who helps Biscuit',
    history: 'Biscuit’s history',
    honda: 'The Honda',
    editHonda: 'Edit the Honda',
    biscuitService: 'Log care for Biscuit',
    hondaService: 'Log maintenance for the Honda',
    hondaYear: 'Change the model year',
    hondaModel: 'Change the model',
    hondaOil: 'Oil change interval',
    furnace: 'The furnace',
    editFurnace: 'Edit the furnace',
    paws: 'Paws & Claws',
    editPaws: 'Edit Paws & Claws',
  },
  'Add to Home': { add: 'Add to Home', addPerson: 'Add a person', addDog: 'Add a dog' },
  'Vehicle examples': {
    car: 'Choose a vehicle',
    carMake: 'Make',
    carModel: 'Model',
    carYear: 'Year',
    carAdded: 'Review a car',
    carRenewal: 'Registration renewal',
    vin: 'Enter a VIN',
    pilot: 'Search for a Pilot',
  },
  'Appliance examples': {
    appliance: 'Choose an appliance',
    solarBrand: 'Solar panel brand',
    solarReview: 'Review solar panels',
    batteryReview: 'Review a home battery',
    inverterReview: 'Review an inverter',
    furnaceBrand: 'Furnace brand',
    furnaceAge: 'Furnace age',
    service: 'Filter reminder',
    furnaceReview: 'Review a furnace',
    labelExample: 'Example label',
    fridge: 'Fridge brand',
    fridgeQuestion: 'Does the fridge have a filter?',
    waterFilter: 'Fridge water filter',
    smoke: 'Smoke alarm',
    water: 'Water heater',
  },
  'Provider examples': {
    helper: 'Choose a provider',
    searchVet: 'Search for a vet',
    vet: 'Which vet?',
    helperFor: 'Who the vet helps',
    provider: 'Review a provider',
    insurer: 'Choose an insurer',
    cover: 'Choose coverage',
  },
  Lists: {
    lists: 'Lists',
    groceries: 'Groceries',
    tickedItems: 'Checked items',
    privateList: 'Private list',
    listOptions: 'Private list options',
    deleteList: 'Confirm deleting a list',
    itemMenu: 'Item options',
    editItem: 'Edit an item',
    listSwipe: 'Swipe an item',
    shareList: 'Share a list',
    editList: 'Edit list',
    listen: 'Listen for items',
    addList: 'New list',
  },
  Chores: { chores: 'Chore charts', newChore: 'New chore', newReward: 'New reward' },
  'Address book': {
    contacts: 'Address book',
    contact: 'Contact details',
    missingAddress: 'Missing addresses',
    bookMenu: 'Address book options',
    addressCheck: 'Address check',
    editContact: 'Edit a contact',
    addContact: 'New contact',
    importCsv: 'Import contacts',
    exportCsv: 'Export contacts',
  },
  Photos: {
    photos: 'Photos',
    collection: 'Collection',
    photoGroups: 'Group shots',
    editCollection: 'Edit a collection',
    newCollection: 'New collection',
    addPhotos: 'Add photos',
    cardKit: 'Holiday cards',
    shot: 'Open a photo',
  },
  Ask: {
    ask: 'Ask',
    askVoice: 'Speak to Ask',
    voiceSettings: 'Voice settings',
    askAbout: 'Ask about a page',
    chats: 'Chat history',
    askModel: 'Local model',
    askHelp: 'Help with Ask',
  },
  'Share into Homefellow': {
    handoff: 'Share a file',
    openCsv: 'Open a CSV file',
    savePhotos: 'Save photos',
  },
  Settings: {
    settings: 'Settings',
    devices: 'Devices',
    newPhone: 'New phone',
    otherPhone: 'Another grown-up’s phone',
    removePhone: 'Confirm removing a phone',
    screenSettings: 'Family Screen settings',
    settingsCalendars: 'Calendar sharing',
    appSettings: 'Household apps',
    weather: 'Weather settings',
    pair: 'Invite a device',
    recovery: 'Recovery',
    movingOut: 'Moving out',
    about: 'About',
  },
}
const kitchen: Sections = {
  'Family Screen': {
    today: 'Today',
    filter: 'Filter to Eli',
    apps: 'Apps',
    who: 'Who did this?',
    help: 'Family Screen help',
  },
  Calendar: {
    week: 'Week',
    month: 'Month',
    day: 'Day',
    frameAllDay: 'All-day event',
    event: 'Event details',
    newEvent: 'New event',
  },
  Chores: { chores: 'Chore charts' },
  Lists: {
    lists: 'Lists',
    groceries: 'Groceries',
    tickedItems: 'Checked items',
    listen: 'Listen for items',
    type: 'Type an item',
  },
  Display: { rest: 'Resting clock', night: 'Night clock', dimmed: 'Dimmed', framePhotos: 'Photo frame' },
}
const names = (sections: Sections) => Object.values(sections).flatMap((group) => Object.keys(group))
const frameNames = names(kitchen),
  personalNames = names(phone)
export const scenes = (shared: boolean) => (shared ? frameNames : personalNames)

const apps: Record<string, string> = {
  Lists: 'lists',
  Chores: 'chores',
  'Address book': 'contacts',
  Photos: 'photos',
}
const grownUp = new Set([
  'biscuitService',
  'hondaService',
  'newPhone',
  'otherPhone',
  'removePhone',
  'recovery',
  'pair',
  'movingOut',
  'newChore',
  'newReward',
  'newCollection',
  'editCollection',
  'editContact',
  'addContact',
  'importCsv',
  'addList',
  'editList',
  'listOptions',
  'deleteList',
  'itemMenu',
  'editItem',
  'listSwipe',
])
const riveras = new Set([
  'todaySearch',
  'homeSearch',
  'event',
  'eventOwn',
  'editEvent',
  'editTodo',
  'booking',
  'beforeEvent',
  'beforeTodo',
  'frameAllDay',
])
export function previewSections(home: Household, i: number, shared: boolean) {
  const read: import('./contracts').Read = (name, ...input) => home.read(i, name, ...input)
  const adult = !shared && read('status').role === 'grown_up'
  const settings = read('device_settings').settings
  const groups = read('home_lists').lists
  const enabled = home.display(i).apps
  function shown(name: string) {
    if (!adult && grownUp.has(name)) return false
    if (name === 'homeGone') return !!groups.gone.length
    if (home.slot !== 'riveras' && riveras.has(name)) return false
    if (name === 'filter') return !!examplePage(groups, 'eli')
    if (name === 'who') return settings.todos
    if (['privateList', 'listOptions', 'deleteList'].includes(name))
      return read('lists').lists.some((l) => l.private && (name === 'privateList' || l.made))
    if (['otherPhone', 'removePhone', 'screenSettings'].includes(name))
      return read('devices').devices.some(
        (p) => !p.removed_at && (name === 'screenSettings' ? p.shared : p.adult && !p.this_device),
      )
    if (name === 'newChore') return groups.people.some((p: Entity) => p.kind === 'child')
    if (name === 'openCsv') return enabled.contacts
    if (name === 'savePhotos') return enabled.photos
    return examplePage(groups, name) !== null
  }
  return Object.entries(shared ? kitchen : phone).flatMap(([label, choices]) => {
    const app = apps[label]
    if (app && (!enabled[app] || (shared && ((app !== 'lists' && app !== 'chores') || !settings[app]))))
      return []
    const options = Object.entries(choices).filter(([name]) => shown(name))
    return options.length ? [{ label, options }] : []
  })
}

// These fixtures change the initial copy or its board, without requesting
// another page. Only a named seed can begin this way.
const boards = new Set([
  'byPerson',
  'threeDays',
  'basics',
  'todayChild',
  'emptyToday',
  'perfSeed',
  'restored',
  'removed',
  'waiting',
  'overdue',
  'copyGap',
  'copyBackup',
  'copyArrived',
  'joinWhich',
  'joinCalendar',
  'joinPicture',
])
export function startsOnBoard(scene: string) {
  return boards.has(scene)
}
