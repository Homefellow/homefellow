import type { Reply } from './contracts'
import type { DeviceState } from './deviceContext'
import { format } from './date'
import { invalidPanelCount } from './energyFields'
import { lengthLabel } from './todoActions'

type Shown = Reply<'entity_page'>['page']['columns'][number]
type EntryChoice = Reply<'choices'>['choices'][number]

export type Fact = {
  id: string
  label: string
  value_kind: Shown['value_kind']
  choices?: EntryChoice[]
  value?: Shown['value']
  value_label?: string | null
  requires_unlock?: boolean
}
export const firstUpper = (v: string) => v.charAt(0).toUpperCase() + v.slice(1)
export const join = (...words: (string | number | null | undefined)[]) => words.filter(Boolean).join(' ')
export function whereItIs(location: string) {
  const place = location.trim()
  if (
    /^(in |on |at |under |by |behind |beside |next to |outside|upstairs|downstairs|above |below )/i.test(
      place,
    )
  )
    return place
  if (/^the /i.test(place)) return 'in the ' + place.slice(4)
  if (/^\S+['’]s?\b/i.test(place)) return 'in ' + place
  const first = place.split(' ')[0]
  const room =
    first.length > 1 && first === first.toUpperCase()
      ? place
      : place.charAt(0).toLowerCase() + place.slice(1)
  return 'in the ' + room
}
export const inputValue = (v: unknown) => (v == null ? '' : String(v))
// The empty choice deliberately clears an answer. A partial integer, an
// unknown boolean or a missing interval count must leave the draft open.
export function invalidAnswer(f: Fact, v?: string) {
  if (!v?.trim()) return false
  if (f.value_kind === 'length') return invalidInterval(v)
  if (f.value_kind === 'yes_no') return v !== 'true' && v !== 'false'
  if (f.id === 'panel_count') return invalidPanelCount(v)
  if (f.value_kind === 'number') return !/^[+-]?\d+$/.test(v.trim()) || !Number.isSafeInteger(Number(v))
  return false
}
export function fieldValue(f: Fact, v: string) {
  if (!v?.trim()) return null
  if (invalidAnswer(f, v)) throw new TypeError('Finish this answer before saving.')
  if (f.value_kind === 'number') return Number(v)
  if (f.value_kind === 'yes_no') return v === 'true'
  return v.trim()
}
export function choices(d: DeviceState, table: string, column = 'kind'): EntryChoice[] {
  return d.read('choices', { table, column }).choices
}
export const options = (values: EntryChoice[], empty = 'Not said'): [string, string][] => [
  ['', empty],
  ...values.map((v): [string, string] => [v.id, v.label]),
]
export function dateWords(value: string | null) {
  if (!value) return ''
  if (value.startsWith('--')) return format('2000' + value.slice(1))
  if (value.length === 4) return value
  if (value.length === 7) return format(value + '-01', { month: 'long', year: 'numeric' })
  if (value.length === 10) return format(value, { month: 'long', day: 'numeric', year: 'numeric' })
  return value
}
export function factWords(f: Fact) {
  if (f.requires_unlock) return '••••'
  const value = inputValue(f.value)
  if (f.id === 'account') {
    const digits = Array.from(value.replace(/\s/g, ''))
    return '••••' + (digits.length > 4 ? digits.slice(-4).join('') : '')
  }
  if (f.id === 'installed_between') {
    const [a, b] = value.split('/')
    return a && b ? 'Between ' + a + ' and ' + b : b ? 'Before ' + b : 'Since ' + a
  }
  if (f.value_kind.startsWith('day')) return dateWords(value)
  if (f.value_kind === 'length') return (value.slice(1, -1) === '1' ? '1 ' : '') + lengthLabel(value)
  if (f.value_kind === 'yes_no') return f.value ? 'Yes' : 'No'
  return f.value_label || value
}
export function installationOptions(year: number) {
  return [
    ['', 'Don’t know'],
    [year - 5 + '/', 'Under 5 years'],
    [year - 10 + '/' + (year - 5), '5 to 10 years'],
    ['/' + (year - 10), 'More than 10'],
  ] as [string, string][]
}
export function customFact(f: Reply<'entity_page'>['page']['free'][number]): Fact {
  return {
    id: 'free:' + f.name,
    label: f.label || f.name,
    value: f.value,
    requires_unlock: f.requires_unlock,
    value_kind: 'text',
  }
}

// A cleared number keeps the unit in the draft. Only "Not said" removes the answer.
export const invalidInterval = (value?: string) => !!value && !/^P[1-9]\d{0,3}[DWMY]$/.test(value)
