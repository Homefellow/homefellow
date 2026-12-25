import type { AddStep, AddSeed } from './additionDraft'
import type { DeviceState } from './deviceContext'
import { choices, join, firstUpper } from './factValues'
import { applianceStep } from './household'
import { applianceKinds } from './entry'
import { brandsFor, carMakes, makes } from './equipmentCatalog'
import { companies, profiles, profileField, profileLabel } from './providers'

// Search terms and ordering in AddSearch.swift and AddKinds.swift.
const aliases: Record<string, string[]> = {
  vet: ['veterinarian', 'animal'],
  doctor: ['gp', 'physician', 'clinic'],
  dentist: ['dental'],
  school: ['preschool', 'kindergarten'],
  childcare: ['daycare', 'nursery', 'babysitter', 'nanny', 'sitter'],
  plumber: ['plumbing', 'pipes', 'drain'],
  electrician: ['electrical', 'wiring'],
  handyman: ['odd jobs', 'repairs', 'handyperson'],
  heating_and_cooling: ['hvac', 'heating', 'cooling', 'air conditioning', 'furnace repair', 'heat pump'],
  mechanic: ['garage', 'auto', 'car repair', 'tires'],
  cleaning: ['cleaner', 'housekeeper', 'maid'],
  landscaping: ['lawn', 'gardener', 'yard', 'garden', 'snow'],
  internet: ['wifi', 'wi-fi', 'broadband', 'cable', 'isp'],
  electricity: ['power', 'electric'],
  insurer: ['insurance', 'policy'],
  phone: ['mobile', 'cell'],
  groomer: ['grooming'],
  car: ['auto', 'vehicle', 'suv', 'truck', 'minivan'],
  motorcycle: ['motorbike', 'bike', 'scooter'],
  bicycle: ['bike', 'ebike', 'e-bike', 'cycle'],
  fridge: ['refrigerator', 'water filter', 'fridge filter', 'refrigerator filter'],
  air_conditioner: ['ac', 'hvac', 'air con', 'aircon', 'cooling', 'heat pump'],
  furnace: ['heater', 'heating', 'hvac'],
  water_heater: ['hot water', 'tank'],
  solar_panels: ['solar', 'pv', 'photovoltaic', 'solar array'],
  inverter: ['solar inverter', 'microinverter', 'micro inverter'],
  home_battery: ['battery backup', 'powerwall', 'energy storage', 'battery storage', 'solar battery'],
  smoke_alarm: ['smoke detector', 'detector', 'alarm', 'co alarm', 'carbon monoxide'],
  washer: ['washing machine', 'laundry'],
  dryer: ['tumble dryer', 'laundry'],
  oven: ['stove', 'range', 'cooker'],
  dishwasher: ['dish'],
  dog: ['puppy'],
  cat: ['kitten'],
}
type Result = {
  type: 'filter' | 'vehicle' | 'provider' | 'appliance' | 'person' | 'animal'
  kind: string
  title: string
  note?: string
  customName?: string
  focus?: string
  company?: string
  make?: string
  model?: string
  body?: string
}

// Expand known catalog words only. Names, models and custom text are never stemmed.
const searches: Record<string, string> = {
  filters: 'filter',
  'air filters': 'air filter',
  'water filters': 'water filter',
  'hvac filters': 'hvac filter',
  'furnace filters': 'furnace filter',
  washers: 'washer',
  'washing machines': 'washing machine',
  dryers: 'dryer',
  fridges: 'fridge',
  refrigerators: 'refrigerator',
  furnaces: 'furnace',
  'air conditioners': 'air conditioner',
  cars: 'car',
  vets: 'vet',
  veterinarian: 'vet',
  veterinarians: 'vet',
  groomers: 'groomer',
  grooming: 'groomer',
  doctors: 'doctor',
  physician: 'doctor',
  dentists: 'dentist',
  mechanics: 'mechanic',
  'car repair': 'mechanic',
  policies: 'insurance',
  policy: 'insurance',
}
function score(query: string, key: string) {
  const text = key.toLowerCase()
  if (text === query) return 3
  if (text.startsWith(query)) return 2
  return text.split(/[ -]/).some((word) => word.startsWith(query)) ? 1 : 0
}

export function rankedCatalog(d: DeviceState, query: string): Result[] {
  const text = query.trim().toLowerCase()
  const q = Object.hasOwn(searches, text) ? searches[text] : text
  if (!q) return []
  const found: { item: Result; weight: number }[] = []
  function candidate(item: Result, keys: string[], model = false) {
    const rank = Math.max(...keys.map((key) => score(q, key)))
    if (rank > 0) found.push({ item, weight: rank * 2 - Number(model) })
  }
  candidate(
    { type: 'filter', title: 'Air filter', kind: 'air_filter', note: 'Choose a furnace or AC' },
    [
      'filter',
      'air filter',
      'filter size',
      'air filter size',
      'furnace filter',
      'hvac filter',
      'ac filter',
      'air conditioner filter',
    ],
  )
  const extra: Record<string, string[]> = {
    health_insurance: ['medical insurance'],
    car_insurance: ['auto insurance'],
    home_insurance: ['homeowners insurance'],
    pediatrician: ['pediatrics'],
  }
  for (const [kind, values] of Object.entries(profiles))
    for (const focus of values) {
      if (focus === 'other') continue
      const title = profileLabel(focus)
      candidate({ type: 'provider', kind, focus, title, note: firstUpper(kind) }, [
        title,
        ...(extra[focus] ?? []),
      ])
    }
  for (const company of companies)
    candidate(
      { type: 'provider', kind: 'insurer', company, title: company, note: 'Insurance company' },
      [company],
      true,
    )
  for (const customName of ['Microwave', 'Freezer', 'Boiler'])
    candidate(
      { type: 'appliance', title: customName, kind: 'other', customName, note: 'Something at home' },
      [customName],
    )
  for (const type of ['provider', 'vehicle', 'appliance'] as const) {
    for (const item of choices(d, type, type === 'provider' ? 'does' : 'kind')) {
      if (item.id === 'other') continue
      candidate({ type, title: item.label, kind: item.id }, [item.label, ...(aliases[item.id] || [])])
    }
  }
  const cars = new Set(carMakes.map((m) => m.name))
  for (const kind of ['car', 'motorcycle', 'bicycle']) {
    for (const make of makes(kind, true)) {
      if (kind !== 'car' && cars.has(make)) continue
      candidate({ type: 'vehicle', kind, title: make, note: firstUpper(kind), make }, [make])
    }
  }
  for (const make of carMakes)
    for (const model of make.models) {
      const title = join(make.name, model.name)
      candidate(
        {
          type: 'vehicle',
          kind: 'car',
          make: make.name,
          model: model.name,
          body: model.body,
          title,
          note: 'Car',
        },
        [model.name, title],
        true,
      )
    }
  for (const kind of applianceKinds)
    for (const brand of brandsFor(kind)) {
      candidate(
        {
          type: 'appliance',
          kind,
          make: brand,
          title: brand,
          note: firstUpper(kind.replaceAll('_', ' ')),
        },
        [brand],
        true,
      )
    }
  candidate({ type: 'person', title: 'Someone', kind: '' }, [
    'someone',
    'person',
    'grandparent',
    'grandma',
    'grandpa',
    'baby',
    'child',
    'grown-up',
    'family',
  ])
  const animals = choices(d, 'animal').filter((a) => a.id !== 'other')
  const names = (id: string) => [id, ...(aliases[id] || [])]
  const matches = animals.filter((a) => names(a.id).some((key) => score(q, key) >= 2))
  const pet = matches.length === 1 ? matches[0] : undefined
  candidate(
    {
      type: 'animal',
      title: 'A pet',
      kind: pet?.id || '',
      note: pet?.label || 'Dog, cat or another animal',
    },
    ['pet', ...animals.flatMap((a) => names(a.id))],
  )
  return found.sort((a, b) => b.weight - a.weight).map((r) => r.item)
}

// Both the board and Add search can start directly from a ranked choice.
export function entryFor({ type, kind, make, model, body, customName, focus, company }: Result): {
  step: AddStep
  draft?: AddSeed
} {
  if (type === 'person') return { step: 'person' }
  if (type === 'animal') return { step: 'animal', draft: { kind } }
  if (type === 'provider')
    return {
      step: company ? 'helperFor' : 'helperWho',
      draft: {
        does: kind,
        for: [],
        ...(focus ? { [profileField(kind)]: focus } : {}),
        ...(company ? { name: company } : {}),
      },
    }
  if (type === 'appliance')
    return { step: applianceStep(kind, make), draft: { kind, make, name: customName } }
  const step = ['boat', 'trailer', 'other'].includes(kind)
    ? 'vehicleMore'
    : !make
      ? 'vehicleMake'
      : model
        ? 'vehicleYear'
        : kind === 'bicycle'
          ? 'vehicleMore'
          : 'vehicleModel'
  return { step, draft: { kind, make, model, body } }
}
