import { householdJob, manualTargets, targetRecords } from './householdRules'
import type { Entity, EntityGroups } from './deviceContext'
import { draftText, type AdditionDraft } from './additionDraft'
import type { Reply } from './contracts'
import providers from '../../../assets/lists/providers.json'

// Same bundled choices as ProviderCatalog. A company can offer many types of
// insurance, so the name alone never determines the kind of coverage.
export const profiles: Record<string, string[]> = providers.profiles
// Keep the directory in the core's subject order. Within each subject show
// jobs in picker order even if two links arrived in the opposite order.
export function providerDirectory(
  rows: Reply<'home_lists'>['lists']['providers'],
  roles: Reply<'choices'>['choices'],
) {
  const rank = new Map(roles.map((r, index) => [r.id, index]))
  return rows.map((row) => {
    const jobs = row.jobs
    if (jobs.length < 2) return row
    const bySubject = new Map<string, typeof jobs>()
    for (const job of jobs) {
      const key = job.other ?? 'all'
      if (!bySubject.has(key)) bySubject.set(key, [])
      bySubject.get(key)!.push(job)
    }
    const ordered = Array.from(bySubject.values()).flatMap((group) =>
      group.sort(
        (a, b) => (rank.get(a.job ?? '') ?? roles.length) - (rank.get(b.job ?? '') ?? roles.length),
      ),
    )
    return { ...row, jobs: ordered }
  })
}
export const companies = [...new Set(Object.values(providers.companies).flat())].sort()
export const profileField = (job: string) => householdJob(job)?.field ?? ''
export const profileLabel = (id: string) => id.charAt(0).toUpperCase() + id.slice(1).replaceAll('_', ' ')
export function companySuggestions(focus: string, query: string) {
  const byFocus: Record<string, string[]> = providers.companies
  const names = focus ? byFocus[focus] || [] : query.length >= 2 ? companies : []
  return names.filter((name) => name.toLowerCase().includes(query.toLowerCase()))
}
export function relevantProvider(p: Entity, job: string) {
  const roles = [p.kind, ...(p.jobs ?? []).map((j) => j.job)]
  return roles.includes(job) || !!householdJob(job)?.related?.some((other) => roles.includes(other))
}
export function providerMatch(records: Entity[], job: string, focus?: string) {
  const matches = records.filter((p) => relevantProvider(p, job))
  if (job === 'insurer' && focus)
    return matches.find((p) => p.provider_focus?.id === focus) ?? matches.find((p) => !p.provider_focus)
  return matches[0]
}
export const opensCompany = (p: Entity, job: string, focus?: string) =>
  job === 'insurer' && p.kind === job && !!focus && !p.provider_focus
export const providerTargets = targetRecords
export const offersHousehold = (job: string, focus?: string) => manualTargets(job, focus).whole
export function toggleSubject(ids: string[], id: string) {
  if (ids.includes(id)) return ids.filter((key) => key !== id)
  return id === 'all' ? [id] : [...ids.filter((key) => key !== 'all'), id]
}

// Use the same filtered selection for the preview and the write. A practice
// may already be a vet for this pet but still be available as a groomer.
export function providerLinks(groups: EntityGroups, v: AdditionDraft) {
  const saved = groups.providers.find((p) => p.id === v.existing)
  const job = v.does
  const focus = v.existing
    ? saved && saved.kind === job
      ? saved.provider_focus?.id
      : undefined
    : draftText(v, profileField(job)) || undefined
  const jobs = (saved?.jobs ?? []).filter((j) => (j.job ?? saved?.kind) === job)
  const linked = new Set(jobs.map((j) => j.other || 'all'))
  const faces = providerTargets(groups, job, focus).filter((p) => !linked.has(p.id))
  const whole = offersHousehold(job, focus) && !linked.has('all')
  const missing = !!v.existing && !saved
  const requested: string[] = v.for ?? []
  const pending = requested.filter((id) => (id === 'all' ? whole : faces.some((p) => p.id === id)))
  return { saved, missing, focus, jobs, faces, whole, pending }
}

// PageLinks uses all visible words, preserving the row id across a query
// change. Never include account values, phone numbers or private notes.
export function matchesRecord(p: Entity, query: string, line?: string | null) {
  const normalize = (value: string) =>
    value
      .normalize('NFD')
      .replace(/\p{Mark}/gu, '')
      .toLocaleLowerCase()
  const text = normalize([p.name, p.kind_label, line].filter(Boolean).join(' '))
  return normalize(query)
    .split(/\s+/)
    .every((word) => text.includes(word))
}
export const emptyContact = {
  phone: '',
  address: '',
  website: '',
  email: '',
  account: '',
  existing: undefined,
  source: '',
}
export function selectProfile(job: string, focus: string) {
  return { [profileField(job)]: focus, for: [], account: '' }
}
