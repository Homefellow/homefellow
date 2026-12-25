import { Bolt, Car, Fan, HeartPulse, PawPrint, Refrigerator, Shield, Wrench } from 'lucide-react'
import type { DeviceState, Entity } from './deviceContext'
import { type AddSeed, type AddStep } from './additionDraft'
import { applianceKinds, bills, familyHelp, houseHelp } from './entry'
import { brandsFor } from './equipmentCatalog'
import { equipmentGroup, householdJob } from './householdRules'
import { energyFields } from './energyFields'
import { choices, firstUpper } from './factValues'
import providers from '../../../assets/lists/providers.json'

export const areas = [
  {
    id: 'kitchen',
    title: 'Kitchen',
    icon: Refrigerator,
    tint: 1,
    hint: 'Add a fridge or oven',
    add: 'Add a kitchen appliance',
  },
  {
    id: 'systems',
    title: 'Home systems',
    icon: Fan,
    tint: 2,
    hint: 'Add heating or laundry equipment',
    add: 'Add equipment or a filter',
  },
  {
    id: 'vehicles',
    title: 'Vehicles',
    icon: Car,
    tint: 0,
    hint: 'Add a car or bike',
    add: 'Add a vehicle or mechanic',
  },
  {
    id: 'care',
    title: 'Family care',
    icon: HeartPulse,
    tint: 4,
    hint: 'Add a doctor or dentist',
    add: 'Add a care provider',
  },
  {
    id: 'pets',
    title: 'Pets',
    icon: PawPrint,
    tint: 5,
    hint: 'Add a vet or groomer',
    add: 'Add a pet or provider',
  },
  {
    id: 'insurance',
    title: 'Insurance',
    icon: Shield,
    tint: 3,
    hint: 'Add a policy',
    add: 'Add a policy',
  },
  {
    id: 'services',
    title: 'Home services',
    icon: Wrench,
    tint: 0,
    hint: 'Add a plumber or repair service',
    add: 'Add a home service',
  },
  {
    id: 'bills',
    title: 'Utilities',
    icon: Bolt,
    tint: 2,
    hint: 'Add power or internet',
    add: 'Add a utility',
  },
] as const
export type Area = (typeof areas)[number]
export type AreaId = Area['id']
type Choice = 'later' | 'hidden'
export type Progress = { paused?: boolean; choices?: Record<string, Choice>; saved?: string[] }
export type Suggestion = { key: string; kind: string; label: string; step: AddStep; draft?: AddSeed }
const knownArea = (id?: string) => areas.find((a) => a.id === id)?.id
export const equipmentArea = (kind?: string | null): AreaId =>
  knownArea(equipmentGroup(kind)) ?? 'systems'
export const jobArea = (kind?: string | null): AreaId =>
  knownArea(householdJob(kind)?.area) ?? 'services'

export function records(groups: DeviceState['groups'], id: AreaId) {
  const ordered = groups.guide?.areas[id]?.rows ?? []
  const byID = new Map(
    [...groups.vehicles, ...groups.animals, ...groups.appliances, ...groups.providers].map((p) => [
      p.id,
      p,
    ]),
  )
  return ordered.flatMap((key) => byID.get(key) ?? [])
}
export function itemName(p: Entity) {
  let title = p.name
  if (p.entity_type === 'appliance' && p.make && p.name === 'The ' + p.kind_label?.toLowerCase())
    title = p.make + ' ' + p.name.slice(4)
  if (
    p.entity_type === 'vehicle' &&
    p.make &&
    p.model &&
    ['The car', 'The ' + p.make, 'The ' + p.model].includes(p.name)
  )
    title = p.make + ' ' + p.model
  return title + (p.location ? ' (' + p.location + ')' : '')
}
export function qualifiedName(p: Entity) {
  if (p.provider_focus) return p.name + ' (' + p.provider_focus.label + ')'
  const name = itemName(p)
  return p.entity_type === 'vehicle' && p.year && !name.includes(String(p.year))
    ? name + ' (' + p.year + ')'
    : name
}
const categories: Record<string, string> = {
  furnace: 'Heating',
  air_conditioner: 'Cooling',
  washer: 'Laundry',
  dryer: 'Laundry',
  solar_panels: 'Solar',
  inverter: 'Solar',
}
export function preview(area: Area, rows: Entity[]) {
  if (!rows.length) return area.hint
  if (rows.length > 2) {
    const shop = rows.find((p) => p.entity_type === 'provider')
    if (area.id === 'vehicles' && rows[0].entity_type === 'vehicle' && shop)
      return rows[0].name + ' · ' + shop.name + ' +' + (rows.length - 2)
    const labels = [
      ...new Set(
        rows
          .map((p) => {
            if (p.entity_type === 'provider' && jobArea(p.kind) !== area.id)
              return p.jobs.find((j) => jobArea(j.job) === area.id)?.job_label
            return (
              (area.id === 'systems' && categories[p.kind ?? '']) ||
              p.provider_focus?.label ||
              p.kind_label
            )
          })
          .filter(Boolean),
      ),
    ]
    if (labels.length > 1) return labels.slice(0, 3).join(' · ') + (labels.length > 3 ? ' + more' : '')
  }
  const names = rows.map(itemName)
  if (names[0] === names[1]) names.splice(0, 2, ...rows.slice(0, 2).map(qualifiedName))
  return rows.length > 2 || names[0] === names[1]
    ? names[0] + ' +' + (rows.length - 1)
    : names.join(' · ')
}
export function savedLabel(id: AreaId, rows: Entity[]) {
  const helpers = rows.filter((p) => p.entity_type === 'provider').length
  if (!helpers || !['pets', 'vehicles'].includes(id)) return rows.length + ' saved'
  const count = (n: number, word: string) => n + ' ' + word + (n === 1 ? '' : 's')
  const primary = rows.length - helpers
  const kind =
    id === 'pets'
      ? 'pet'
      : rows.every((p) => p.entity_type === 'provider' || p.kind === 'car')
        ? 'car'
        : 'vehicle'
  return (
    (primary ? count(primary, kind) + ' · ' : '') +
    count(helpers, id === 'pets' ? 'provider' : 'mechanic')
  )
}
export const coverageTypes = providers.profiles.insurer.filter((k) => k !== 'other')
export function applianceStep(kind: string, make?: string): AddStep {
  if (kind === 'other') return 'applianceReview'
  if (!make && brandsFor(kind).length) return 'applianceBrand'
  return energyFields[kind] ? 'applianceReview' : 'applianceAge'
}
export const filterUnits = (d: DeviceState) =>
  d.groups.appliances.filter((p) => d.groups.guide?.filter_units.includes(p.id))

// A manual add menu shows all registered kinds. Only the core suggests work
// for this snapshot. Keep the released review key, including its trailing dot.
export function areaChoices(d: DeviceState, id: AreaId, menu = false): Suggestion[] {
  const options: Suggestion[] = []
  const add = (kind: string, label: string, step: AddStep, draft?: AddSeed, subject?: Entity) => {
    const name = subject?.name.replace(/^The /, 'the ')
    options.push({
      key: kind + '.' + (subject?.id ?? ''),
      kind,
      label: name ? name + (name.endsWith('s') ? '’ ' : '’s ') + label.toLowerCase() : label,
      step,
      draft,
    })
  }
  const coverage = (kind: string) => {
    if (coverageTypes.includes(kind))
      add(kind, firstUpper(kind.replaceAll('_', ' ')), 'helperWho', {
        does: 'insurer',
        coverage_type: kind,
        for: [],
      })
  }
  const labels = id === 'insurance' ? [] : choices(d, 'provider', 'does')
  const appliances = id === 'systems' || id === 'kitchen' ? choices(d, 'appliance') : []
  const equipment = (kind: string) => {
    if (!applianceKinds.includes(kind) || kind === 'other') return
    const caption = appliances.find((c) => c.id === kind)?.label
    const label =
      d.android && kind === 'smoke_alarm'
        ? 'Smoke alarms'
        : (caption ?? firstUpper(kind.replaceAll('_', ' ')))
    add(kind, label, applianceStep(kind), { kind })
  }
  const helper = (job: string, subject?: string | null) => {
    if (!householdJob(job)) return
    const target = subject ? d.entity(subject) : undefined
    if (subject && !target) return
    const label = labels.find((c) => c.id === job)?.label ?? firstUpper(job.replaceAll('_', ' '))
    add(job, label, 'helperWho', { does: job, for: target ? [target.id] : [] }, target)
  }
  if (menu) {
    if (id === 'insurance') coverageTypes.forEach(coverage)
    if (id === 'systems' || id === 'kitchen') {
      applianceKinds.filter((kind) => equipmentArea(kind) === id).forEach(equipment)
      add('other', 'Something else', 'applianceReview', { kind: 'other' })
    }
    if (id === 'vehicles') add('vehicle', 'Car or bike', 'vehicleKind')
    if (id === 'pets') add('pet', 'Pet', 'animal')
    for (const job of [...familyHelp, ...houseHelp, ...bills])
      if (job !== 'insurer' && jobArea(job) === id) helper(job)
  } else {
    for (const suggestion of d.groups.guide?.areas[id]?.suggestions ?? []) {
      const { kind } = suggestion
      switch (suggestion.action) {
        case 'coverage':
          coverage(kind)
          break
        case 'appliance':
          equipment(kind)
          break
        case 'vehicle':
          add(kind, firstUpper(kind), 'vehicleMake', { kind })
          break
        case 'provider':
          helper(kind, suggestion.subject)
          break
      }
    }
  }
  return options
}

// These choices are private UI preferences. A changed role or identity on the
// same device must not inherit the previous person's hidden suggestions.
export function areaContent(d: DeviceState, area: Area) {
  const { id } = area
  const rows = records(d.groups, id)
  // The released browser stored the literal "undefined" here. V1 status
  // has no household field. The preference is already scoped by slot and
  // device. Preserve the key for upgrades and older tabs.
  const key = (areaId: AreaId) => 'household.undefined.' + d.status.person + '.' + areaId
  const progress = (areaId: AreaId) => d.pref<Progress>(key(areaId), {})
  const current = progress(id)
  const bookmarkArea = (p: Entity) => knownArea(d.groups.guide?.bookmark_areas[p.id]) ?? id
  const marked = rows.filter((p) => progress(bookmarkArea(p)).saved?.includes(p.id))
  const toggle = (p: Entity) => {
    const target = bookmarkArea(p)
    const previous = progress(target)
    const saved = new Set(previous.saved)
    if (!saved.delete(p.id)) saved.add(p.id)
    d.setPref(key(target), { ...previous, saved: [...saved] })
  }
  const pause = (paused: boolean) => d.setPref(key(id), { ...current, paused })
  const choose = (item: Suggestion, choice?: Choice) => {
    const choices = { ...current.choices }
    if (choice) choices[item.key] = choice
    else delete choices[item.key]
    d.setPref(key(id), { ...current, choices, paused: !!choice && current.paused })
  }
  const items = areaChoices(d, id)
  const later = items.filter((s) => current.choices?.[s.key] === 'later')
  const hidden = items.filter((s) => current.choices?.[s.key] === 'hidden')
  const first: Suggestion[] = [],
    rest: Suggestion[] = []
  for (const s of items)
    if (!current.choices?.[s.key]) (first.some((i) => i.kind === s.kind) ? rest : first).push(s)
  return {
    area,
    rows,
    marked,
    toggle,
    pause,
    paused: current.paused,
    choose,
    later,
    hidden,
    suggestions: [...first, ...rest],
    count: marked.length + later.length,
  }
}
export type AreaContent = ReturnType<typeof areaContent>
