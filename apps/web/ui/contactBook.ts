import type { DeviceState } from './deviceContext'
import type { cardYear, contact, exportFormat } from './contracts/records'
import type { Checked } from './decode'

export type Contact = Checked<typeof contact>
export type CardYear = Checked<typeof cardYear>

export const fields = {
  label: 'Name on the envelope',
  greeting: 'Greeting',
  members: 'Who’s in it',
  street1: 'Street',
  street2: 'Apartment or suite',
  city: 'City',
  region: 'State or region',
  postal_code: 'ZIP or postal code',
  country: 'Country',
  phone: 'Phone',
  email: 'Email',
  verified_on: 'Address checked',
  notes: 'Notes',
}
export function isColumn(key: string): key is keyof typeof fields {
  return Object.hasOwn(fields, key)
}

export const tagName = (s: string) => s.replaceAll('_', ' ').replace(/^./, (v) => v.toUpperCase())
export const tagsOf = (rows: Contact[]) => [...new Set<string>(rows.flatMap((c) => c.tags))].sort()
export const where = (c: Partial<Pick<Contact, 'city' | 'region'>>) =>
  [c.city, c.region].filter(Boolean).join(', ')
const missingNames: Record<string, string> = { street1: 'street', city: 'city', postal_code: 'ZIP code' }
export const missing = (c: Pick<Contact, 'missing_address'>) =>
  c.missing_address.length >= 3
    ? 'Missing an address'
    : c.missing_address.length
      ? 'Missing the ' + c.missing_address.map((k: string) => missingNames[k] || k).join(' and ')
      : ''
export const envelope = (c: Contact) =>
  [c.street1, c.street2, [where(c), c.postal_code].filter(Boolean).join(' '), c.country].filter(Boolean)
export function years(d: DeviceState) {
  const now = +d.today.slice(0, 4)
  return [now - 1, now, now + 1].map(String)
}
export function cardList(d: DeviceState, year: string): Contact[] {
  return d.read('contacts_list', { year }).contacts
}
export function cardSummary(book: Contact[], year?: string) {
  const rows = book.filter((p) => p.card_year?.include)
  if (!rows.length) return 'Nobody on the list yet'
  const incomplete = rows.filter((p) => p.missing_address.length).length
  return (
    rows.length +
    ' on the ' +
    (year ? year + ' card ' : '') +
    'list' +
    (incomplete ? ' · ' + incomplete + ' missing an address' : '')
  )
}
export function addressCheck(c: Contact) {
  const lines = envelope(c)
  return (
    'Hi ' +
    (c.greeting || c.label) +
    ', we’re getting our holiday cards ready. ' +
    (lines.length
      ? 'Is this still the best address for you? ' + lines.join(', ')
      : 'What’s the best address for you?')
  )
}
export const formats: [Checked<typeof exportFormat>, string][] = [
  ['shutterfly', 'Shutterfly'],
  ['minted', 'Minted'],
  ['avery', 'Avery labels (5160)'],
  ['generic', 'Everything'],
]
export const isCsv = (file: File) =>
  /\.(csv|tsv)$/i.test(file.name) ||
  ['text/csv', 'application/csv', 'text/comma-separated-values', 'text/tab-separated-values'].includes(
    file.type,
  )
