import portraits from '../../../assets/faces/avatars.json'

// The kind only orders the suggestions. All painted faces except the
// household's own lit house can be used for any person, pet or thing.
const files = new Map(portraits.map((f) => [f.id, '/art/faces/' + f.file]))
export const paintedFace = (id: string) => files.get(id)

const faces = portraits
  .filter((f) => f.id !== 'thing-01')
  .sort((a, b) => (a.order ?? Infinity) - (b.order ?? Infinity) || a.id.localeCompare(b.id, 'en'))
export type Portrait = (typeof faces)[number]

const headings = {
  'grown-ups': 'Grown-ups',
  older: 'Older',
  teenagers: 'Teenagers',
  children: 'Children',
  babies: 'Babies',
  animal: 'Animals',
  vehicles: 'Cars and bikes',
  thing: 'Things',
}
const group = (f: Portrait) => f.group ?? f.kind
export function groupedFaces(first?: string) {
  return Object.entries(headings)
    .sort(([a], [b]) => Number(b === first) - Number(a === first))
    .map(([key, title]) => ({ title, items: faces.filter((f) => group(f) === key) }))
    .filter((section) => section.items.length)
}

const animalWords: Record<string, string[]> = {
  dog: ['dog', 'spaniel', 'terrier', 'whippet', 'puppy'],
  cat: ['cat'],
  bird: ['budgie', 'hen', 'bird'],
  fish: ['fish'],
  rabbit: ['rabbit', 'guinea pig'],
}
const vehicleWords: Record<string, string[]> = {
  car: ['car', 'suv', 'van', 'pickup', 'camper'],
  motorcycle: ['motorbike'],
  bicycle: ['bike'],
}
function suggestions(type: string, kind: string) {
  if (type === 'person') {
    const groups =
      kind === 'child' ? ['children', 'babies', 'teenagers'] : ['grown-ups', 'older', 'teenagers']
    return faces.filter((f) => f.kind === 'person' && groups.includes(group(f)))
  }
  if (type !== 'animal' && type !== 'vehicle') return faces.filter((f) => group(f) === 'thing')
  const pet = type === 'animal'
  const all = faces.filter((f) => group(f) === (pet ? 'animal' : 'vehicles'))
  const words = (pet ? animalWords : vehicleWords)[kind]
  const selected = words
    ? all.filter((f) => words.some((word) => (pet ? f.label.toLowerCase() : f.id).includes(word)))
    : []
  return selected.length ? selected : all
}

export function trayFaces({
  type,
  kind,
  used,
  initial,
  current,
  mac,
  android,
  limit,
}: {
  type: string
  kind: string
  used?: Set<string>
  initial?: string
  current?: string
  mac: boolean
  android: boolean
  limit?: number
}) {
  const own = suggestions(type, kind)
  const first = mac
    ? undefined
    : !android && type === 'person' && kind === 'child'
      ? 'children'
      : own[0] && group(own[0])
  if (used?.size) own.sort((a, b) => Number(used.has(a.id)) - Number(used.has(b.id)))
  let items = android ? own : own.slice(0, 24)
  function promote(id?: string) {
    const chosen = id && faces.find((f) => f.id === id)
    if (chosen) items = [chosen, ...items.filter((f) => f !== chosen)]
  }
  // Keep an existing picture visible without moving tiles under a finger.
  if (!mac) promote(initial)
  if (limit || !items.some((f) => f.id === current)) promote(current)
  return { first, items: items.slice(0, limit) }
}
