import type { Reply } from './contracts'
import type { Fact } from './factValues'

type Page = Reply<'entity_page'>['page']
export type DisplayPage = Omit<Page, 'free'> & { free: Fact[] }

export function columnText(page: DisplayPage, id: string) {
  const answer = page.columns.find((f) => f.id === id)?.value
  return typeof answer === 'string' ? answer : undefined
}

const order = [
  'Details',
  'Policy',
  'Contact',
  'Registration & inspection',
  'Installation & warranty',
  'Specifications',
  'Parts & supplies',
  'Maintenance',
  'Care & records',
  'Other details',
]
const policy = ['coverage_type', 'plan_name', 'account', 'policy_renews']
export const phoneFields = [
  'phone',
  'after_hours_phone',
  'outage_phone',
  'claims_phone',
  'roadside_phone',
]
// A website may be a bare domain, including addresses from the example directory.
// Request the URL keyboard without requiring an absolute URL to save it.
export function contactField(id: string) {
  if (phoneFields.includes(id)) return { type: 'tel' }
  if (id === 'account' || id === 'email' || id === 'website')
    return {
      type: id === 'email' ? 'email' : 'text',
      keyboard: {
        inputMode: id === 'website' ? ('url' as const) : undefined,
        autoCorrect: 'off',
        autoComplete: id === 'account' ? 'off' : undefined,
        autoCapitalize: 'none',
        spellCheck: false,
      },
    }
  if (id === 'name' || id === 'address')
    return { keyboard: { autoCapitalize: 'words', autoCorrect: 'off' } }
  return {}
}
const supplies = [
  'tire_size',
  'battery_size',
  'oil_grade',
  'cabin_filter_model',
  'engine_filter_model',
  'filter_size',
  'filter_location',
  'has_water_filter',
  'water_filter_model',
  'water_filter_location',
  'battery_type',
]
const labels: Record<string, string> = {
  location: 'Where it is',
  serial: 'Serial number',
  registration_expires: 'Registration renews',
  vin: 'VIN',
  does: 'What they do',
  lives_here: 'Lives here',
}
const policyLabels: Record<string, string> = {
  account: 'Policy or member number',
  coverage_type: 'Coverage',
  phone: 'Support number',
}
export function isPolicy(page: Pick<Page, 'entity_type' | 'columns'>) {
  return (
    page.entity_type === 'provider' &&
    page.columns.some((f: Fact) => f.id === 'does' && f.value === 'insurer')
  )
}
export function pageFacts(page: Page) {
  const insurer = isPolicy(page)
  const rename = (f: Page['columns'][number]) => ({
    ...f,
    label:
      (insurer && Object.hasOwn(policyLabels, f.id) && policyLabels[f.id]) ||
      (Object.hasOwn(labels, f.id) && labels[f.id]) ||
      f.label,
  })
  return {
    ...page,
    columns: page.columns.map(rename),
    typed: page.typed.map(rename),
    typed_unfilled: page.typed_unfilled.map(rename),
  }
}
function group(page: DisplayPage, id: string) {
  if (id.startsWith('free:')) return 'Other details'
  const column = page.columns.some((c: Fact) => c.id === id)
  switch (page.entity_type) {
    case 'provider':
      return isPolicy(page) && policy.includes(id) ? 'Policy' : 'Contact'
    case 'person':
      return ['phone', 'email'].includes(id) ? 'Contact' : 'Details'
    case 'animal':
      return column ? 'Details' : 'Care & records'
    default:
      if (['plate', 'registration_expires', 'inspection_due'].includes(id))
        return 'Registration & inspection'
      if (['installed', 'installed_between', 'warranty_until'].includes(id))
        return 'Installation & warranty'
      if (id === 'oil_change_every') return 'Maintenance'
      if (supplies.includes(id)) return 'Parts & supplies'
      return column ? 'Details' : 'Specifications'
  }
}
export function sections(page: DisplayPage, fields: Fact[]) {
  const groups = new Map<string, Fact[]>()
  for (const f of fields) {
    if (['does', 'role', 'lives_here', 'colour'].includes(f.id)) continue
    if (f.id === 'kind' && page.entity_type === 'appliance' && f.value === 'other') continue
    if (
      f.id === 'installed_between' &&
      (f.value == null || page.columns.some((c: Fact) => c.id === 'installed' && c.value != null))
    )
      continue
    const key = group(page, f.id)
    if (!groups.has(key)) groups.set(key, [])
    groups.get(key)!.push(f)
  }
  return order.flatMap((key) => {
    const rows = groups.get(key)
    if (!rows) return []
    const priority = key === 'Policy' ? policy : key === 'Contact' ? phoneFields : []
    const rank = (f: Fact) => (priority.includes(f.id) ? priority.indexOf(f.id) : priority.length)
    rows.sort((a, b) => rank(a) - rank(b))
    const heading =
      key === 'Details' && ['person', 'animal'].includes(page.entity_type) ? 'About ' + page.name : key
    return [{ key, heading, rows }]
  })
}

export function detailAddress(page: DisplayPage, field: string) {
  const column = page.columns.some((f: Fact) => f.id === field)
  return {
    table: column ? page.entity_type : 'entity',
    row: page.id,
    column: column ? field : 'details/' + field,
  }
}
