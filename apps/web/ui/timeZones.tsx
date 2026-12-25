import { householdDelivery } from './householdActions'
import { useState } from 'react'
import { Check } from 'lucide-react'
import { Sheet } from './actionSheet'
import { useDevice } from './deviceContext'
import { SearchBox } from './formControls'

const fallback = [
  'America/New_York',
  'America/Chicago',
  'America/Denver',
  'America/Phoenix',
  'America/Los_Angeles',
  'America/Anchorage',
  'Pacific/Honolulu',
  'Europe/London',
  'Europe/Madrid',
  'Asia/Tokyo',
  'Australia/Sydney',
  'UTC',
]

export function zoneName(id: string) {
  try {
    return (
      new Intl.DateTimeFormat('en-US', { timeZone: id, timeZoneName: 'longGeneric' })
        .formatToParts()
        .find((p) => p.type === 'timeZoneName')?.value || id
    )
  } catch {
    return id
  }
}

const simplify = (s: string) =>
  s.normalize('NFD').replace(/\p{M}/gu, '').replaceAll('_', ' ').trim().toLowerCase()
function describe(id: string) {
  const name = zoneName(id)
  const city = id.split('/').at(-1)!.replaceAll('_', ' ')
  return { id, name, city, search: simplify([name, city, id].join(' ')) }
}
let catalog: ReturnType<typeof describe>[] | undefined
// Build the searchable list only when a grown-up opens the editor. Keep
// the household's own id even when the browser uses a different alias.
export function timeZones(value: string, query: string) {
  catalog ??= [...new Set([...(Intl.supportedValuesOf?.('timeZone') || []), ...fallback])]
    .map(describe)
    .sort(
      (a, b) =>
        a.name.localeCompare(b.name, 'en') ||
        a.city.localeCompare(b.city, 'en') ||
        a.id.localeCompare(b.id),
    )
  const rows = catalog.some((z) => z.id === value) ? catalog : [describe(value), ...catalog]
  const q = simplify(query)
  return q ? rows.filter((z) => z.search.includes(q)) : rows
}

export function TimeZonePage() {
  const d = useDevice()
  const value: string = d.household.time_zone
  const [query, search] = useState('')
  const [problem, report] = useState('')
  const zones = timeZones(value, query)
  const [save] = useState(householdDelivery)
  function choose(time_zone: string) {
    if (!d.adult) return
    if (time_zone === value || save(d, { time_zone }, 'Household updated', report)) d.close()
  }
  return (
    <Sheet title="Time zone">
      <SearchBox value={query} change={search} placeholder="Find a time zone" />
      {problem && <p role="alert">{problem}</p>}
      {!zones.length ? (
        <small>No matching time zones. Try a city or a time zone name.</small>
      ) : (
        <section className="card" aria-label="Time zones">
          {zones.map((z) => (
            <button
              type="button"
              key={z.id}
              className="row zoneRow"
              disabled={!d.adult}
              aria-pressed={z.id === value}
              onClick={() => choose(z.id)}
            >
              <span className="grow">
                {z.name}
                <small>{z.city}</small>
              </span>
              {z.id === value && <Check aria-hidden />}
            </button>
          ))}
        </section>
      )}
    </Sheet>
  )
}
