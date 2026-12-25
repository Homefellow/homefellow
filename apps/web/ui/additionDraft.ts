// A shortcut can prefill answers, but cannot replace the form's type,
// a live photo, or the ID of an existing provider being linked.
import * as d from './decode'
import type { FittedPicture } from './fitPicture'
import type { entityType } from './contracts/records'

const word = d.optional(d.text)
type Type = d.Checked<typeof entityType> | ''
const kinds = {
  search: '',
  person: 'person',
  animal: 'animal',
  vehicleKind: 'vehicle',
  vehicleMake: 'vehicle',
  vehicleAllMakes: 'vehicle',
  vehicleModel: 'vehicle',
  vehicleYear: 'vehicle',
  vehicleMore: 'vehicle',
  vin: 'vehicle',
  applianceKind: 'appliance',
  applianceBrand: 'appliance',
  applianceAge: 'appliance',
  applianceRemind: 'appliance',
  applianceReview: 'appliance',
  applianceLabel: 'appliance',
  applianceExample: 'appliance',
  helperDoes: 'provider',
  helperWho: 'provider',
  helperFor: 'provider',
  helperReview: 'provider',
  maps: 'provider',
  contacts: 'provider',
} satisfies Record<string, Type>
export type AddStep = keyof typeof kinds
export const addStep = (v: unknown): v is AddStep => d.text(v) && Object.hasOwn(kinds, v)
export const typeFor = (step: AddStep) => kinds[step]

export const addSeed = d.closedFields(undefined, {
  name: word,
  kind: word,
  showMore: d.optional(d.flag),
  does: word,
  coverage_type: word,
  medical_specialty: word,
  dental_specialty: word,
  for: d.optional(d.arrayOf(d.either(d.rowId, d.oneOf('all')))),
  make: word,
  model: word,
  body: word,
  year: d.optional(d.either(d.natural, d.text)),
  registration_expires: word,
  registrationYear: word,
  location: word,
  installed_between: word,
  filter_size: word,
  waterFilter: word,
  last: word,
  alarm_count: word,
  battery_type: word,
  fuel: word,
  water_heater_type: word,
  panel_count: word,
  system_size: word,
})
export type AddSeed = d.Checked<typeof addSeed>

export const addSheet = d.refine(
  d.shape({
    draft: d.optional(addSeed),
    trail: d.optional(d.arrayOf(addStep)),
    step: d.optional(addStep),
    area: word,
    query: word,
  }),
  ({ trail, step }) => {
    if (!trail) return true
    const end = trail.at(-1)
    if (!end || (step && end !== step)) return false
    return trail.every(
      (item, index) => (item === 'search' && index === 0) || typeFor(item) === typeFor(end),
    )
  },
)

export type AdditionInput = AddSeed & {
  type: Type
  role?: string
  lives_here?: boolean
  picture?: string | null
  colour?: string
  birthday?: string
  born?: string
  breed?: string
  phone?: string
  email?: string
  website?: string
  address?: string
  account?: string
  existing?: string
  source?: string
  vin?: string
  plate?: string
  serial?: string
  installed?: string
  warranty_until?: string
  filter_location?: string
  water_filter_model?: string
  water_filter_location?: string
  filterMonths?: number
  monthlyTests?: boolean
  fuelOther?: string
  dryer_venting?: string
}
export type AdditionDraft = AdditionInput & {
  kind: string
  does: string
  lives_here: boolean
  query: string
  sourceStep?: string
  typing?: boolean
  typingName?: boolean
  pending?: string
  registrationOpen?: boolean
  fromVIN?: boolean
  vinInput?: string
  vinInputSource?: string
  vinSource?: string
  yearDigits?: string
  unfinishedDate?: boolean
  fitted?: FittedPicture
}
export type DraftChange = Partial<Omit<AdditionDraft, 'type'>>

// The field list can also contain detail IDs supplied by the current
// core. Only text entered into a control can be a typed answer.
export function draftText(values: Record<string, unknown>, key: string) {
  const value = values[key]
  return typeof value === 'string' ? value : ''
}

// Changing steps, filtering options or opening an empty text box is reversible
// without a prompt. A shortcut's initial choices are the starting point.
export function answers(draft: AdditionDraft) {
  return JSON.stringify(
    Object.entries<unknown>({ ...draft, fitted: draft.fitted ? true : undefined })
      .filter(
        ([key, value]) =>
          !['query', 'sourceStep', 'typing', 'typingName', 'registrationOpen'].includes(key) &&
          value != null &&
          value !== '',
      )
      .sort(([a], [b]) => a.localeCompare(b)),
  )
}

// Empty strings are unselected controls. The save omits both values until chosen.
export function startAddition(step: AddStep, query: string, changes: DraftChange = {}): AdditionDraft {
  return {
    lives_here: true,
    query,
    ...changes,
    type: typeFor(step),
    kind: changes.kind ?? '',
    does: changes.does ?? '',
  }
}
