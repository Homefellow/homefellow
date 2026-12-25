import catalog from '../../../assets/lists/household.json'
import type { EntityGroups } from './deviceContext'

const jobs = new Map(catalog.providers.map((rule) => [rule.id, rule]))
const coverage = new Map(Object.entries(catalog.coverage))
const targets = new Map(Object.entries(catalog.targets))
const equipment = new Map(
  Object.entries(catalog.equipment).flatMap(([area, kinds]) =>
    kinds.map((kind) => [kind, area] as const),
  ),
)

export const householdJob = (job?: string | null) => jobs.get(job ?? '')
export const jobGroup = (group: string) =>
  catalog.providers.filter((r) => r.group === group).map((r) => r.id)
export const equipmentGroup = (kind?: string | null) => equipment.get(kind ?? '') ?? 'systems'

// Manual choices can be broader than automatic prompts. The same policy
// resolves both the preview and the confirmed links, including old records.
export function manualTargets(job: string, focus?: string) {
  const base = householdJob(job)?.targets
  const ref = base === 'policy' && focus ? (coverage.get(focus) ?? base) : base
  return targets.get(ref ?? 'default') ?? catalog.targets.default
}
export function targetRecords(groups: EntityGroups, job: string, focus?: string) {
  return manualTargets(job, focus).groups.flatMap((key) => {
    switch (key) {
      case 'people':
      case 'vehicles':
      case 'animals':
      case 'appliances':
        return groups[key]
      case 'residents':
        return groups.people.filter((p) => p.lives_here !== false)
      case 'motor':
        return groups.vehicles.filter((p) => catalog.motor.includes(p.kind ?? ''))
      default:
        return []
    }
  })
}
