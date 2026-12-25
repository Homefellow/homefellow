import { householdJob, jobGroup } from './householdRules'
import { decode, type Checked, type value } from './decode'
import type { Read, Reply } from './contracts'
import { kindFields, type careHistory, type newTodo } from './contracts/records'
// Household entry follows AddDraft, VIN and AddAppliance in the release clients.
import { draftText, type AdditionInput } from './additionDraft'
import { energyFields } from './energyFields'
import { join, fieldValue, type Fact } from './factValues'
import { vehicleBody } from './equipmentCatalog'

export function proposedName(v: AdditionInput, label: string) {
  if (v.type === 'provider') return v.does && v.does !== 'other' ? 'Your ' + label.toLowerCase() : ''
  if (v.type === 'vehicle') {
    const item = (v.kind !== 'motorcycle' && v.model) || v.make
    if (item) return 'The ' + item
  }
  if (!v.kind || v.kind === 'other') return ''
  return 'The ' + (v.kind === 'smoke_alarm' ? 'smoke alarms' : label.toLowerCase())
}
export function validAlarmCount(count?: string) {
  return !count || (/^\d+$/.test(count.trim()) && +count > 0 && +count <= 99)
}
export const filterFrequency = (months: number) =>
  months === 1 ? 'Once a month' : 'Every ' + months + ' months'
export type Planned = Checked<typeof newTodo> & {
  timing: { way: 'on'; due: string } | { way: 'repeats'; every: string; first_due: string }
}

export function registrationPreview(name: string, { due }: Reply<'plan_registration'>): Planned[] {
  if (!due) return []
  const thing = name.replace(/^The /, 'the ')
  const owner = thing.endsWith('s') ? thing + "'" : thing + "'s"
  return [{ title: 'Renew ' + owner + ' registration', timing: { way: 'on', due } }]
}

// Keep existing preview links and their form values. The household command
// accepts only the typed answer, including an explicit "don't know".
const history = new Map<string, Checked<typeof careHistory>>([
  ['thisMonth', 'this_month'],
  ['oneToThree', 'one_to_three'],
  ['threeToSix', 'three_to_six'],
  ['thisYear', 'this_year'],
  ['lastYear', 'last_year'],
  ['longer', 'longer'],
  ['never', 'never'],
  ['unknown', 'unknown'],
])

function reminder(
  v: AdditionInput,
  name: string,
  step: Reply<'plan_appliance'>['tasks'][number],
): Planned {
  const timing = { way: 'repeats' as const, every: step.every, first_due: step.first_due }
  const thing = name.replace(/^The /, 'the ')
  switch (step.task) {
    case 'alarm_test':
      return { title: 'Test the smoke alarms', timing }
    case 'batteries':
      return {
        title: 'Change the smoke alarm batteries',
        note:
          v.alarm_count || v.battery_type ? join(v.alarm_count, v.battery_type, 'batteries') : undefined,
        timing,
      }
    case 'flush':
      return { title: 'Flush ' + thing, timing }
    case 'air_filter':
    case 'water_filter': {
      const water = step.task === 'water_filter'
      const part = (water ? v.water_filter_model : v.filter_size)?.trim()
      const owner = thing + (thing.endsWith('s') ? '’' : '’s')
      return {
        title: 'Change ' + owner + (water ? ' water filter' : ' filter'),
        note: part ? 'Filter: ' + part : undefined,
        timing,
      }
    }
  }
}

/** The displayed tasks and the committed tasks come from the same read. */
export function reviewAppliance(read: Read, v: AdditionInput, name: string, today: string, id: string) {
  const draft = newEntity(v, name)
  const last = v.last ? history.get(v.last) : undefined
  if (v.last && !last) throw new TypeError('Choose the last change again.')
  const choices = {
    today,
    last,
    filter_months: v.filterMonths,
    monthly_tests: v.monthlyTests ?? false,
  }
  const extras = { ...draft.with, id }
  const plan = read('plan_appliance', { entity: draft.entity, with: extras, choices })
  const appliance = { choices, revision: plan.revision }
  const todos = plan.tasks.map((job) => reminder(v, name, job))
  return { entity: draft.entity, with: { ...extras, appliance, todos } }
}
// Match HomeWords.sameWords, keeping the same token boundaries in all scripts.
export function familyWords(value: string) {
  return (
    value
      .toLowerCase()
      .replaceAll('&', 'and')
      .match(/[\p{Letter}\p{Number}]+/gu)
      ?.join(' ') || ''
  )
}
const columns: Record<string, (keyof AdditionInput)[]> = {
  person: ['role', 'lives_here', 'birthday', 'phone', 'email'],
  animal: ['kind', 'breed', 'born'],
  provider: ['does', 'phone', 'address', 'website', 'email', 'account'],
  vehicle: ['kind', 'make', 'model', 'year', 'vin', 'plate', 'registration_expires'],
  appliance: ['kind', 'make', 'model', 'serial', 'location', 'installed', 'warranty_until'],
}
export function newEntity(v: AdditionInput, name: string, extra?: Fact[]) {
  const fields: Record<string, unknown> = { type: v.type },
    details: Record<string, Checked<typeof value>> = {}
  const picture = v.type === 'vehicle' ? 'body-' + vehicleBody(v) : v.picture
  for (const col of columns[v.type]) {
    const value = typeof v[col] === 'string' ? v[col].trim() : v[col]
    if (value != null && value !== '') fields[col] = col === 'year' ? Number(value) : value
  }
  if (typeof fields.plate === 'string') fields.plate = fields.plate.toUpperCase()
  const keys =
    v.type === 'provider' && !extra
      ? ['coverage_type', 'medical_specialty', 'dental_specialty']
      : v.type === 'appliance'
        ? [
            'installed_between',
            ...(energyFields[v.kind ?? ''] ?? []),
            ...(v.kind === 'smoke_alarm' ? ['alarm_count', 'battery_type'] : []),
            ...(v.kind === 'dryer' ? ['dryer_venting'] : []),
            ...(v.kind === 'water_heater' ? ['fuel', 'water_heater_type'] : []),
            ...(v.kind === 'fridge' && v.waterFilter === 'yes'
              ? ['water_filter_model', 'water_filter_location']
              : []),
            ...(['furnace', 'air_conditioner'].includes(v.kind ?? '')
              ? ['filter_size', 'filter_location']
              : []),
          ]
        : []
  for (const key of keys) {
    const text = draftText(v, key).trim()
    if (text) details[key] = ['alarm_count', 'panel_count'].includes(key) ? Number(text) : text
  }
  for (const fact of extra ?? []) {
    const answer = draftText(v, fact.id)
    if (answer.trim()) details[fact.id] = fieldValue(fact, answer)
  }
  if (v.kind === 'fridge' && ['yes', 'no'].includes(v.waterFilter ?? ''))
    details.has_water_filter = v.waterFilter === 'yes'
  if (v.kind === 'water_heater' && v.fuelOther?.trim()) details['free:Other fuel'] = v.fuelOther.trim()
  const looks_after =
    v.type === 'provider'
      ? v.for?.map((entity) => {
          if (!v.does) throw new TypeError('Choose what this provider does before linking.')
          return { entity: entity === 'all' ? null : entity, job: v.does }
        })
      : []
  return {
    entity: { name, picture, fields: decode(kindFields, fields) },
    // Store::add_entity creates the registration rule's own to-do. The
    // vehicle line in registrationPreview() previews it before the vehicle exists.
    with: { details, looks_after, todos: [] },
  }
}
export const familyHelp = jobGroup('family')
export const houseHelp = jobGroup('house')
export const bills = jobGroup('bills')
export const householdWide = (job: string) => householdJob(job)?.wide === true

export function providerQuestion(job: string, label: string) {
  if (job === 'other') return 'Who are they?'
  if (job === 'insurer') return 'Who’s your insurer?'
  if (job === 'heating_and_cooling') return 'Who looks after your heating and cooling?'
  return bills.includes(job)
    ? 'Who’s your ' + label.toLowerCase() + ' with?'
    : 'Which ' + label.toLowerCase() + '?'
}

export function providerHint(job: string) {
  if (bills.includes(job)) return 'Company name'
  return ['vet', 'doctor', 'dentist'].includes(job) ? 'Dr. Patel, or the clinic' : 'Their name'
}
export const applianceKinds = [
  'furnace',
  'air_conditioner',
  'water_heater',
  'smoke_alarm',
  'solar_panels',
  'inverter',
  'home_battery',
  'fridge',
  'dishwasher',
  'oven',
  'washer',
  'dryer',
  'other',
]
