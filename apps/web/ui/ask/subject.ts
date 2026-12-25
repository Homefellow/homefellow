import type { DeviceState, Entity, EntityGroups } from '../deviceContext'
import { familyWords } from '../entry'
import { qualifiedName } from '../household'

const commonNames = new Set([
  'washing machine',
  'tumble dryer',
  'freezer',
  'fridge freezer',
  'boiler',
  'heat pump',
  'microwave',
  'car',
  'bike',
  'van',
  'boat',
  'trailer',
  'motorbike',
  'scooter',
  'lawn mower',
  'lawnmower',
  'dehumidifier',
  'kettle',
])
const inSentence = (name: string) => name.replace(/^The /, 'the ')

// PageAction and HomeWords use the household's name on the page button.
export function pageName(
  p: Pick<Entity, 'name' | 'entity_type'> & Partial<Pick<Entity, 'kind' | 'kind_label'>>,
) {
  const name = inSentence(p.name.trim())
  if (p.entity_type !== 'vehicle' && p.entity_type !== 'appliance') return name
  const first = name.split(/\s/)[0]
  if (/^(the|a|an|my|our|your)$/i.test(first) || /(['’]s|s['’])$/i.test(first)) return name
  const word = name.toLowerCase()
  const common =
    commonNames.has(word) ||
    word === p.kind?.replaceAll('_', ' ') ||
    word === p.kind_label?.toLowerCase()
  return 'the ' + (common ? name.charAt(0).toLowerCase() + name.slice(1) : name)
}

// HomeLists.askSubject qualifies ambiguous pages using public directory
// facts only. The same subject appears on the removable chip and in the
// submitted turn. The user's question is kept intact.
export function askSubject(groups: EntityGroups, p: Entity) {
  const fallback = pageName(p)
  const records = [...groups.vehicles, ...groups.appliances, ...groups.providers, ...groups.gone]
  if (!records.some((row) => row.id === p.id)) return fallback
  const peers = records.filter(
    (row) =>
      row.id !== p.id &&
      (familyWords(row.name) === familyWords(p.name) ||
        (row.entity_type === p.entity_type && !!p.kind && row.kind === p.kind)),
  )
  if (!peers.length) return fallback
  const name = qualifiedName(p)
  const job = p.jobs?.length === 1 ? p.jobs[0] : undefined
  if (
    p.entity_type === 'provider' &&
    job?.other &&
    job.other_name &&
    peers.some((row) => familyWords(qualifiedName(row)) === familyWords(name))
  ) {
    return inSentence(
      p.name + ' (' + [p.provider_focus?.label, job.other_name].filter(Boolean).join(', ') + ')',
    )
  }
  return name === p.name ? fallback : inSentence(name)
}

export const pageQuestion = (words: string, subject?: string) =>
  subject && words.trim() ? 'About ' + subject + ': ' + words : words

// This topic belongs to the local composer, never to the entity directory.
// Give it its own draft even before the user starts a chat or removes the chip.
export const householdTopic = 'household'
export function topicName(d: DeviceState, topic?: string) {
  if (topic === householdTopic) return String(d.household.name || 'our home')
  const page = topic && d.entity(topic)
  return page ? askSubject(d.groups, page) : undefined
}
