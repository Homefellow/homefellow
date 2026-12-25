import type { AddStep, AddSeed } from './additionDraft'
import { undoEntries } from './undoActions'
import { editItem, tickItem } from './listActions'
import { listDraftKey } from './deviceAccess'
import { findTodo } from './todoActions'
import { overlay, type Layer } from './sheets'
import { page, isTab, type Page as PageRoute } from './destinations'
import { airFilterRoute } from './airFilter'
import { examplePage, scenes, startsOnBoard } from './previewScreens'
import { homeHub } from './hubAccess'
import { addressCheck } from './contactBook'
import type { DeviceState } from './deviceContext'
import type { GoalRow } from './choreActions'
import { due, agenda } from './todayReading'
import { plus } from './date'
import { scenario } from './store'

// Preserve the choices a reviewer can back up to after opening an Add link.
function entryTrail(step?: AddStep): AddStep[] {
  if (!step) return ['search']
  const trails: AddStep[][] = [
    ['vehicleKind', 'vin'],
    ['vehicleKind', 'vehicleMake', 'vehicleModel', 'vehicleYear', 'vehicleMore'],
    [
      'applianceKind',
      'applianceBrand',
      'applianceAge',
      'applianceRemind',
      'applianceReview',
      'applianceLabel',
      'applianceExample',
    ],
    ['helperDoes', 'helperWho', 'helperFor', 'helperReview'],
  ]
  const trail = trails.find((options) => options.includes(step)) ?? [step]
  return ['search', ...trail.slice(0, trail.indexOf(step) + 1)]
}
const entries: Record<string, { draft?: AddSeed; step?: AddStep; trail?: AddStep[]; query?: string }> = {
  searchVet: { query: 'vet' },
  solarBrand: { step: 'applianceBrand', draft: { kind: 'solar_panels' } },
  solarReview: {
    step: 'applianceReview',
    draft: { kind: 'solar_panels', make: 'Canadian Solar', panel_count: '24', system_size: '7.25' },
  },
  batteryReview: { step: 'applianceReview', draft: { kind: 'home_battery', make: 'Tesla' } },
  inverterReview: { step: 'applianceReview', draft: { kind: 'inverter', make: 'Enphase' } },
  labelExample: {
    step: 'applianceExample',
    draft: { kind: 'furnace', make: 'Carrier', location: 'Basement', last: 'oneToThree' },
  },
  smoke: {
    step: 'applianceRemind',
    draft: {
      kind: 'smoke_alarm',
      make: 'First Alert',
      alarm_count: '6',
      battery_type: '9-volt',
      last: 'lastYear',
    },
  },
  water: {
    step: 'applianceRemind',
    draft: {
      kind: 'water_heater',
      make: 'Rheem',
      fuel: 'gas',
      water_heater_type: 'tank',
      last: 'never',
    },
  },
  pilot: { query: 'Pilot' },
  furnaceBrand: { step: 'applianceBrand', draft: { kind: 'furnace' } },
  furnaceAge: { step: 'applianceAge', draft: { kind: 'furnace', make: 'Carrier' } },
  furnaceReview: {
    step: 'applianceReview',
    draft: {
      kind: 'furnace',
      make: 'Carrier',
      filter_size: '16 × 25 × 1',
      location: 'Basement',
      last: 'threeToSix',
    },
  },
  add: {},
  addDog: { step: 'animal', draft: { kind: 'dog', name: 'Pepper', showMore: true } },
  addPerson: { step: 'person' },
  car: { step: 'vehicleKind' },
  carMake: { step: 'vehicleMake', draft: { kind: 'car' } },
  carModel: { step: 'vehicleModel', draft: { kind: 'car', make: 'Honda' } },
  carAdded: { step: 'vehicleMore', draft: { kind: 'car', make: 'Honda', model: 'Pilot', year: 2019 } },
  carYear: {
    step: 'vehicleYear',
    query: 'Pilot',
    trail: ['search', 'vehicleYear'],
    draft: { kind: 'car', make: 'Honda', model: 'Pilot' },
  },
  vin: { step: 'vin' },
  fridge: { step: 'applianceBrand', draft: { kind: 'fridge' } },
  appliance: { step: 'applianceKind' },
  fridgeQuestion: { step: 'applianceRemind', draft: { kind: 'fridge', make: 'LG' } },
  waterFilter: {
    step: 'applianceRemind',
    draft: { kind: 'fridge', make: 'LG', waterFilter: 'yes', last: 'oneToThree' },
  },
  service: {
    step: 'applianceRemind',
    draft: { kind: 'furnace', make: 'Carrier', filter_size: '16 × 25 × 1', last: 'threeToSix' },
  },
  helper: { step: 'helperDoes' },
  vet: { step: 'helperWho', draft: { does: 'vet' } },
  insurer: { step: 'helperWho', draft: { does: 'insurer', for: [] } },
  cover: { step: 'helperFor', draft: { does: 'insurer', name: 'Prairie Cover', for: [] } },
  helperFor: { step: 'helperFor', draft: { does: 'vet', name: 'Riverside Vets' } },
  provider: { step: 'helperReview', draft: { does: 'vet', name: 'Maple Animal Clinic' } },
}
const areaScenes: Record<string, string> = {
  homeKitchen: 'kitchen',
  homeSystems: 'systems',
  homeVehicles: 'vehicles',
  homeCare: 'care',
  homePets: 'pets',
  homeInsurance: 'insurance',
  homeServices: 'services',
  homeUtilities: 'bills',
}
export function initial(
  d: DeviceState,
  n: string,
  openingLink = false,
): [PageRoute, Layer?] | undefined {
  if (scenario && startsOnBoard(n)) return [{ name: 'today' }]
  // Only a fresh temporary Riveras link may replay actions. Entering a named
  // page in an open household never adds items or changes an unsent draft.
  if (n === 'homeGone' && !d.shared) {
    if (openingLink && scenario && d.home.slot === 'riveras' && d.adult) {
      const car = examplePage(d.groups, 'honda')
      if (car) d.write('mark_gone', { entity: car, why: 'sold', on: d.today }, false)
    }
    return [{ name: 'home', revealGone: true }]
  }
  if (n === 'policy' && openingLink && scenario && d.home.slot === 'riveras' && d.adult && !d.shared) {
    const car = d.groups.vehicles.find((p) => p.name === 'The Honda')
    if (car && !examplePage(d.groups, n)) {
      const added = d.write(
        'add_entity',
        {
          entity: {
            name: 'Harbor Mutual',
            fields: { type: 'provider', does: 'insurer', account: 'RIV-4471' },
          },
          with: {
            details: {
              coverage_type: 'car_insurance',
              claims_phone: '555-0102',
              policy_renews: '2027-04',
            },
            looks_after: [{ entity: car.id, job: 'insurer' }],
          },
        },
        false,
      )
      if (added) return [{ name: 'entity', id: added.id }]
    }
  }
  if (openingLink && scenario && d.home.slot === 'riveras' && d.adult && d.appAccess.has('lists')) {
    const route = exampleList(d, n)
    if (route) return [route]
  }
  if (n === 'filter')
    return [{ name: 'today', filter: d.groups.people.find((p) => p.name === 'Eli')?.id }]
  if (n === 'quickAdd' && !d.shared) return [{ name: 'today' }, { name: 'create' }]
  if (n === 'apps' && d.shared) return [{ name: 'today' }, { name: 'picker' }]
  if (n === 'shortcuts' && d.layout === 'phone') return [{ name: 'apps' }]
  if (n === 'shortcuts' && !d.shared)
    return [{ name: 'apps' }, { name: 'picker', edit: true, library: true }]
  if (n === 'weatherToday') return [{ name: 'today' }]
  if (d.shared && openingLink && n === 'hubFrameStart') return [{ name: 'today' }]
  if (d.shared && openingLink && n === 'photoRest') return [{ name: 'rest', example: true }]
  if (n === 'forecast' && d.household.weather_place) return [{ name: 'today' }, { name: 'forecast' }]
  if (n === 'rewardReached' && !d.shared && d.appAccess.has('chores')) {
    const chart = d.read('chores', { on: d.today }).chores
    const goals = [...chart.children.map((p) => p.goal), chart.family].filter(
      (g): g is GoalRow => !!g?.reached,
    )
    return [
      { name: 'chores' },
      goals.length ? { name: 'reached', goal: goals[0], next: goals[1] } : undefined,
    ]
  }
  if (d.shared) {
    if (
      ['ticked', 'code', 'give', 'rewardReached'].includes(n) &&
      d.settings.chores &&
      d.appAccess.has('chores')
    ) {
      const p = d.read('chores', { on: d.today }).chores.children.find((p) => p.name === 'Eli')
      const c = p?.chores.find((v) => v.done)
      const prompt: Layer | undefined =
        n === 'code' && p && c?.done
          ? {
              name: 'takeStar',
              tick: c.done.id,
              title: c.title,
              child: p.child,
              done: c.done,
              stars: c.stars,
            }
          : (n === 'give' || n === 'rewardReached') && p?.goal?.reached
            ? { name: n === 'give' ? 'give' : 'reached', goal: p.goal }
            : undefined
      return [{ name: 'chores' }, prompt]
    }
    if (n === 'night' || n === 'rest') return [{ name: n, example: true }]
    if (n === 'dimmed') return [{ name: 'today', dim: true }]

    if (n === 'help') return [{ name: 'today' }, { name: 'help' }]
    if (['framePhotos', 'framePhotoGate', 'framePicker', 'hubFrame'].includes(n))
      return [
        { name: 'today' },
        {
          name: 'framePhotos',
          sampleCode: openingLink && n !== 'framePhotoGate',
          demoPicker: openingLink && n === 'framePicker',
        },
      ]
    if (n === 'who' && d.settings.todos && due(d).length)
      return [{ name: 'today' }, { name: n, id: due(d)[0].id }]
    if (n === 'calendarWeek') return [{ name: 'week' }]
    if (n === 'frameAllDay') return [{ name: 'day', date: plus(d.today, 3), source: 'week' }]
    if (![...scenes(true), 'calendarMonth', 'eventOwn', 'eventBusy', 'groceries'].includes(n)) return
  }
  if (['newPhone', 'otherPhone', 'removePhone'].includes(n)) {
    if (!d.adult) return initial(d, 'devices')
    const page: PageRoute = { name: 'settings', section: 'devices' }
    if (n === 'newPhone' && d.me) return [page, { name: 'pair', own: true, person: d.me.id }]
    const p = d.read('devices').devices.find((row) => row.adult && !row.this_device && !row.removed_at)
    if (!p) return initial(d, 'devices')
    return [
      page,
      n === 'removePhone' ? { name: 'removeDevice', p } : { name: 'settingsDevice', id: p.device },
    ]
  }
  if (n === 'hubStart') return initial(d, 'settings')
  if (n === 'hubReady') return initial(d, d.layout === 'phone' ? 'home' : 'apps')
  if (n === 'hub') return initial(d, 'devices')
  if (n === 'hubSettings') {
    const hub = homeHub(d)
    if (hub)
      return [
        { name: 'settings', section: 'devices' },
        { name: 'settingsDevice', id: hub.device },
      ]
    return initial(d, 'devices')
  }
  if (['hubPhotos', 'hubLibrary', 'hubSelection', 'hubPhoto'].includes(n)) {
    if (n === 'hubPhotos' || !homeHub(d)) return [{ name: 'photos' }]
    return [
      { name: 'photos', library: true, selecting: n === 'hubSelection' },
      n === 'hubPhoto' ? { name: 'hubPhoto', items: [2] } : undefined,
    ]
  }
  if (n === 'carRenewal') {
    const year = Number(d.today.slice(0, 4)) + (d.today.slice(5, 7) > '03' ? 1 : 0)
    return [
      { name: 'home' },
      {
        name: 'add',
        trail: entryTrail('vehicleMore'),
        ...entries.carAdded,
        draft: {
          ...entries.carAdded.draft,
          registration_expires: year + '-03',
          registrationYear: String(year),
        },
      },
    ]
  }
  if (Object.hasOwn(entries, n))
    return [
      { name: 'home' },
      {
        name: 'add',
        trail: ['solarReview', 'batteryReview', 'inverterReview'].includes(n)
          ? ['search', 'applianceKind', 'applianceBrand', 'applianceReview']
          : entryTrail(entries[n].step),
        ...entries[n],
        draft: ['service', 'furnaceReview'].includes(n)
          ? {
              ...entries[n].draft,
              installed_between: +d.today.slice(0, 4) - 10 + '/' + (+d.today.slice(0, 4) - 5),
            }
          : n === 'water'
            ? { ...entries[n].draft, installed_between: '/' + (+d.today.slice(0, 4) - 10) }
            : ['fridgeQuestion', 'waterFilter'].includes(n)
              ? { ...entries[n].draft, installed_between: Number(d.today.slice(0, 4)) - 5 + '/' }
              : entries[n].draft,
      },
    ]
  if (
    [
      'devices',
      'settingsCalendars',
      'pair',
      'movingOut',
      'recovery',
      'screenSettings',
      'appSettings',
      'weather',
      'about',
    ].includes(n)
  ) {
    if (!d.adult && ['pair', 'movingOut', 'recovery'].includes(n)) return [{ name: 'settings' }]
    const section = n === 'settingsCalendars' ? 'calendars' : n === 'screenSettings' ? 'devices' : n
    const screen =
      n === 'screenSettings' && d.read('devices').devices.find((p) => p.shared && !p.removed_at)
    const page: PageRoute = { name: 'settings', section }
    if (screen) return [page, { name: 'settingsDevice', id: screen.device }]
    return d.wide ? [page] : [page, overlay.make(section)]
  }
  if (
    [
      'collection',
      'editCollection',
      'newCollection',
      'addPhotos',
      'photoSources',
      'sampleFiles',
      'curate',
      'curateFolder',
      'collectionMenu',
      'photoFilter',
      'photoGroups',
      'cardKit',
      'shot',
    ].includes(n) &&
    d.appAccess.has('photos')
  ) {
    const c =
      d.read('photo_collections').collections.find((p) => p.kind === 'holiday_card') ||
      d.read('photo_collections').collections[0]
    if (n === 'newCollection' && d.adult) return [{ name: 'photos' }, { name: 'editCollection' }]
    if (!c || (!d.adult && ['newCollection', 'editCollection', 'collectionMenu'].includes(n)))
      return [{ name: 'photos' }]
    if (n === 'photoGroups') return [{ name: 'photos', id: c.id, groups: true }]
    if (n === 'photoFilter' && d.layout === 'mac') return [{ name: 'photos', id: c.id }]
    if (n === 'curateFolder')
      return [
        { name: 'photos', id: c.id },
        { name: 'curate', collection: c.id, folder: 0 },
      ]
    const id = d.read('photo_collection', { collection: c.id }).picks[0]?.id
    return [
      { name: 'photos', id: c.id },
      n === 'collection' || (n === 'shot' && !id)
        ? undefined
        : overlay.make(n, { collection: c.id, id }),
    ]
  }
  if (n === 'missingAddress' && d.appAccess.has('contacts'))
    return [{ name: 'contacts', incomplete: true }]
  if (n === 'bookMenu' && d.appAccess.has('contacts')) {
    const first = d.layout === 'mac' ? d.read('contacts_list').contacts[0]?.id : undefined
    return [{ name: 'contacts' }, { name: 'bookMenu', year: d.today.slice(0, 4), contact: first }]
  }
  if (
    ['contact', 'editContact', 'removeContact', 'addressCheck'].includes(n) &&
    d.appAccess.has('contacts')
  ) {
    const rows = d.read('contacts_list').contacts
    const id = (rows.find((p) => p.label === 'The Miller Family') || rows[0])?.id
    return [
      { name: 'contacts', id },
      n === 'addressCheck' && id
        ? {
            name: 'addressCopy',
            title: 'Address check',
            contact: id,
            share: d.layout !== 'mac',
            value: addressCheck(d.read('contact_get', { contact: id }).contact),
          }
        : ['editContact', 'removeContact'].includes(n) && d.adult && id
          ? overlay.make(n, { contact: id })
          : undefined,
    ]
  }
  if (['addContact', 'importCsv', 'exportCsv'].includes(n))
    return [
      { name: 'contacts' },
      d.adult || n === 'exportCsv'
        ? overlay.make(n === 'addContact' ? 'editContact' : n, { year: d.today.slice(0, 4) })
        : undefined,
    ]
  if (n === 'askUntagged' || n === 'askDemo' || n === 'tryAsk') return [{ name: 'ask' }]
  if (n === 'voiceSettings') return [{ name: 'askVoice', direct: true }, { name: n }]
  if (n === 'askVoice') return [{ name: n, direct: true }]
  if (n === 'chats' || n === 'askModel' || n === 'askHelp')
    return [{ name: 'ask' }, { name: n === 'askModel' ? 'askSettings' : n }]
  if (n === 'askAbout') {
    const p = d.groups.animals[0] || d.me
    return p
      ? [
          { name: 'entity', id: p.id },
          { name: 'askAbout', id: p.id },
        ]
      : [{ name: 'ask' }]
  }
  if (n === 'todaySearch' && !d.shared)
    return d.layout === 'mac'
      ? [{ name: 'today' }, { name: 'search', query: 'Biscuit' }]
      : [{ name: 'today', query: 'Biscuit' }]
  if (n === 'airFilter') return [{ name: 'home', query: 'air filter' }, airFilterRoute(d)]
  if (n === 'searchFurnace') return [{ name: 'home', query: 'basement filter' }]
  if (Object.hasOwn(areaScenes, n))
    return [
      d.android
        ? { name: 'home', area: areaScenes[n], origin: areaScenes[n] }
        : d.layout === 'mac'
          ? { name: 'home' }
          : { name: 'area', id: areaScenes[n] },
    ]
  if (n === 'catalogHealth')
    return [
      { name: 'home', query: 'medical insurance' },
      {
        name: 'add',
        step: 'helperWho',
        draft: { does: 'insurer', coverage_type: 'health_insurance', for: [] },
      },
    ]
  if (n === 'catalogCompany')
    return [
      { name: 'home', query: 'Aetna' },
      { name: 'add', step: 'helperFor', draft: { does: 'insurer', name: 'Aetna', for: [] } },
    ]
  if (n === 'catalogDoctor')
    return [
      { name: 'home', query: 'pediatrics' },
      {
        name: 'add',
        step: 'helperWho',
        draft: { does: 'doctor', medical_specialty: 'pediatrician', for: [] },
      },
    ]
  if (n === 'catalogVet')
    return [
      { name: 'home', query: 'vet' },
      { name: 'add', step: 'helperWho', draft: { does: 'vet', for: [] } },
    ]
  if (n === 'catalogFridge')
    return [
      { name: 'home', query: 'fridge' },
      { name: 'add', step: 'applianceBrand', draft: { kind: 'fridge' } },
    ]
  if (n === 'catalogCar')
    return [
      { name: 'home', query: 'car' },
      { name: 'add', step: 'vehicleMake', draft: { kind: 'car' } },
    ]
  if (n === 'catalogPilot')
    return [
      { name: 'home', query: 'pilot' },
      { name: 'add', step: 'vehicleYear', draft: { kind: 'car', make: 'Honda', model: 'Pilot' } },
    ]
  if (n === 'homeSearch') return [{ name: 'home', query: 'the vet' }]
  if (n === 'homeMore') return [{ name: 'home', origin: 'moreQuestions' }, { name: 'moreQuestions' }]
  const id = examplePage(d.groups, n)
  if (id === null) return [{ name: 'home' }]
  if (id) {
    if ((n === 'biscuitService' || n === 'hondaService') && d.adult)
      return [
        { name: 'entity', id },
        { name: 'service', id },
      ]
    if (n === 'pictureBiscuit' || n === 'fitBiscuit')
      return [
        { name: 'entity', id },
        { name: 'picture', id, sample: n === 'fitBiscuit' ? 'animal-01' : undefined },
      ]
    const detail: Record<string, string> = {
      biscuitBorn: 'born',
      eliBirthday: 'birthday',
      hondaYear: 'year',
      hondaModel: 'model',
      hondaOil: 'oil_change_every',
    }
    if (Object.hasOwn(detail, n)) {
      const page = d.read('entity_page', { entity: id, today: d.today }).page
      const f = [...page.columns, ...page.typed, ...page.typed_unfilled].find((f) => f.id === detail[n])
      if (f)
        return [
          { name: 'entity', id, origin: f.value == null ? 'addDetail:' + id : 'detail:' + f.id },
          { name: 'fact', id, f },
        ]
    }
    const sheet = n.startsWith('edit')
      ? 'editEntity'
      : n === 'links' || n === 'note' || n === 'history'
        ? n
        : null
    return [
      { name: 'entity', id, origin: n === 'note' ? 'pageActions:' + id : undefined },
      sheet ? { name: sheet, id } : undefined,
    ]
  }
  if (['handoff', 'openCsv', 'savePhotos'].includes(n) && !d.shared)
    return [
      { name: 'today' },
      {
        name: 'incoming',
        app: n === 'openCsv' ? 'contacts' : n === 'savePhotos' ? 'photos' : undefined,
      },
    ]
  if (
    ['privateList', 'listOptions', 'deleteList'].includes(n) &&
    !d.shared &&
    d.appAccess.has('lists')
  ) {
    const privateList = d.read('lists').lists.find((list) => list.private)
    if (!privateList) return [{ name: 'lists' }]
    const id = privateList.id
    const route: PageRoute = { name: 'list', id }
    if (n === 'privateList' || !d.adult || !privateList.made) return [route]
    return [route, { name: n === 'listOptions' ? 'listMore' : 'removeList', id }]
  }
  if (n === 'addList') return [{ name: 'lists' }, { name: 'addList' }]
  if (n === 'newChore' || n === 'newReward')
    return d.adult && !d.shared
      ? [{ name: 'chores', origin: n }, { name: n === 'newChore' ? 'chore' : 'reward' }]
      : [{ name: 'chores' }]
  if ((n === 'listen' || n === 'type') && (!d.shared || d.settings.lists) && d.appAccess.has('lists')) {
    const id = d.read('list').list.id
    return [
      { name: 'list', id },
      { name: n, id },
    ]
  }
  if (
    ['groceries', 'tickedItems', 'itemMenu', 'editItem', 'listSwipe', 'shareList', 'editList'].includes(
      n,
    ) &&
    (!d.shared || d.settings.lists) &&
    d.appAccess.has('lists')
  ) {
    const list = d.read('list').list
    const id = list.id,
      itemId = list.to_get[0]?.id
    const route: PageRoute = {
      name: 'list',
      id,
      drawer: n === 'tickedItems',
      reveal: n === 'listSwipe' && d.adult ? itemId : undefined,
    }
    if (n === 'shareList' && !d.shared) return [route, { name: n, id }]
    if (n === 'editList' && d.adult && list.made) return [route, { name: n, id }]
    if (n === 'listSwipe' && d.adult && itemId && d.layout === 'mac')
      return [route, { name: 'itemMenu', id, itemId }]
    if (n === 'editItem' && d.adult && itemId && d.layout !== 'mac') {
      const text = list.to_get[0].text
      return [{ ...route, itemDraft: { list: id, id: itemId, original: text, text } }]
    }
    if ((n === 'itemMenu' || n === 'editItem') && d.adult && itemId)
      return [route, { name: n === 'itemMenu' ? n : 'item', id, itemId }]
    return [route]
  }
  if (n === 'calendarAdd')
    return [{ name: 'calendar' }, { name: 'dayAdd', day: d.layout === 'mac' ? d.today : undefined }]
  if (n === 'agendaLater') return [{ name: 'calendar', mode: 'agenda', later: true }]
  if (n === 'calendarWeather') return [{ name: 'calendar', mode: 'week' }]
  if (n === 'dayEmpty' && d.layout === 'mac')
    return [{ name: 'calendar', mode: 'day', date: plus(d.today, 6) }]
  if (n === 'dayList' || n === 'dayEmpty')
    return [{ name: 'day', date: plus(d.today, n === 'dayList' ? 3 : 6), asList: n === 'dayList' }]
  if (n === 'calendarWeek' || n === 'calendarMonth')
    return [{ name: 'calendar', mode: n === 'calendarWeek' ? 'week' : 'month' }]
  if (n === 'day')
    return [
      d.layout === 'mac'
        ? { name: 'calendar', mode: 'day', date: d.today }
        : { name: 'day', date: d.shared ? d.today : plus(d.today, 3) },
    ]
  if (['editEvent', 'eventOwn', 'eventBusy'].includes(n)) {
    const e = agenda(d, d.today, 8, false).find((e) =>
      n === 'eventBusy' ? !e.title : e.title === 'Biscuit’s grooming',
    )
    if (e) {
      const item = d.read('event', { event: e.event, occurrence: e.occurrence }).event?.item
      if (item)
        return [
          d.shared ? { name: 'day', date: e.starts.slice(0, 10), source: 'today' } : { name: 'today' },
          n === 'editEvent'
            ? { name: n, event: item }
            : { name: 'event', id: e.event, occurrence: e.occurrence },
        ]
    }
  }
  if (n === 'editTodo' || n === 'booking') {
    const t = d
      .read('due', { today: d.today })
      .todos.find((t) => t.title === 'Take Biscuit to the groomer' && t.open)
    const todo = findTodo(d, t?.id)
    if (todo)
      return [
        { name: 'todos', chosen: todo.id },
        { name: n, todo },
      ]
  }
  if (n === 'event' || n === 'beforeEvent') {
    const e = agenda(d, d.today, 8, false).find((e) =>
      n === 'event' ? e.title === 'Dentist' : e.title?.includes('trip'),
    )
    if (e)
      return [
        d.shared
          ? { name: 'day', date: e.starts.slice(0, 10), source: 'today' }
          : n === 'beforeEvent'
            ? { name: 'calendar', origin: d.layout === 'mac' ? undefined : 'event:' + e.event }
            : d.layout === 'tablet'
              ? { name: 'calendar', mode: 'agenda' }
              : { name: 'today' },
        n === 'event'
          ? { name: 'event', id: e.event }
          : { name: 'newTodo', event: e.event, occurrence: e.occurrence, sourceEvent: e },
      ]
  }
  if (n === 'todo' && due(d).length) {
    const title = d.layout === 'mac' ? "Renew the Honda's registration" : 'Book Biscuit’s grooming'
    const id = (due(d).find((t) => t.title === title) ?? due(d)[0]).id
    return [{ name: d.layout === 'mac' ? 'today' : 'todos' }, { name: 'todo', id }]
  }
  if (n === 'beforeTodo') {
    const t = d
      .read('due', { today: d.today })
      .todos.find((t) => t.title === 'Take Biscuit to the groomer' && t.open)
    if (t)
      return [
        { name: 'todos', chosen: t.id },
        { name: 'newTodo', before: t.id },
      ]
  }
  if (n === 'firstDue')
    return [{ name: 'today' }, { name: 'newTodo', way: 'repeats', interval: 'P1M', firstDue: d.today }]
  if (n === 'eventCalendar') return [{ name: 'today' }, { name: 'newEvent', openPicker: 'day' }]
  if (n === 'discardEvent')
    return [
      { name: 'today' },
      { name: 'newEvent', originalDay: d.today, day: plus(d.today, 1), confirmDiscard: true },
    ]
  if (n === 'todoAbout') return [{ name: 'today' }, { name: 'newTodo', openPicker: 'about' }]
  if (n === 'repeating') return [{ name: 'today' }, { name: 'newTodo', way: 'repeats' }]
  if (n === 'reminders') return [{ name: 'todos' }, { name: 'reminders' }]
  if (n === 'reminderOffer') return [{ name: 'today' }, { name: 'reminders', offer: true }]
  if (n === 'newEvent' || n === 'newTodo') return [{ name: 'today' }, { name: n }]
  if (n === 'customize')
    return d.layout === 'mac' && !d.shared
      ? [{ name: 'today', customize: true }]
      : [{ name: 'today' }, { name: n }]
  if (scenes(d.shared).includes(n) && isTab(n)) return [page.make(n)]
}
function exampleList(d: DeviceState, scene: string): PageRoute | undefined {
  if (scene === 'boardChores') return { name: 'today', origin: 'today:chores' }
  if (scene === 'boardDraft') {
    const { id } = d.read('list').list
    d.home.listDrafts.set(listDraftKey(d, id), 'Apricots')
    return { name: 'today', typing: true }
  }
  if (scene === 'packingList' || scene === 'renamedList') {
    const id = d.write('add_list', { name: 'Packing', icon: 'list' }, false)?.id
    if (!id) return { name: 'lists' }
    if (scene === 'renamedList')
      d.write('change_list', { list: id, name: 'Packing checklist', icon: 'list' }, false)
    return { name: 'list', id }
  }
  if (!['groceryDraft', 'groceryEdit', 'groceryCheck', 'groceryUndo'].includes(scene)) return
  const { id, to_get } = d.read('list').list
  if (scene === 'groceryDraft') {
    d.home.listDrafts.set(listDraftKey(d, id), 'Pears')
    return { name: 'list', id, typing: true }
  }
  const text = 'Pears ripe'
  const edited = editItem(d, to_get[0].id, text)
  if (edited && scene === 'groceryEdit') d.listActivity(id, 'Item changed', edited.entry ?? undefined)
  else if (edited) {
    const item = d.read('list').list.to_get.find((r) => r.text === text)
    if (item) {
      const tick = tickItem(d, item.id, true)
      if (tick && scene === 'groceryCheck')
        d.listActivity(id, 'Ticked off ' + text, tick.entry ?? undefined)
      if (tick?.entry && scene === 'groceryUndo') undoEntries(d, tick.entry)
    }
  }
  return { name: 'list', id }
}
