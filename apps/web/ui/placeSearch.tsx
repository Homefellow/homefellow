import { showAirFilter } from './airFilter'
import { taskCaption } from './taskCaption'
import { entryFor, rankedCatalog } from './catalog'
import { Fragment, useRef, useState, useEffect } from 'react'
import { ArrowLeft, CalendarDays, ListChecks, Phone, Search, XCircle } from 'lucide-react'
import { Face } from './faces'
import { IconButton } from './toolbar'
import { Message, Row } from './tableRows'
import { useDevice, type Entity } from './deviceContext'
import { usePageCommands, usePageState } from './pageState'
import { SearchBox } from './formControls'
import type { Reply, Query, Payload } from './contracts'
import { dayName, plus, time } from './date'
import { displayRange, type AgendaItem } from './todayReading'
import { firstUpper, join, whereItIs } from './factValues'

// The field stays in the iPad toolbar. The phone opens it below the
// toolbar. Keep the query with its navigation entry through rotation,
// opening a result, switching tabs, and returning from a pushed page.
export function usePlaceSearch() {
  const d = useDevice()
  const householdSearch = d.android && d.route.name === 'home'
  const tablet =
    d.layout === 'tablet' && !(d.android && ['home', 'todos', 'today'].includes(d.route.name))
  const active = !d.shared && (d.layout !== 'mac' || d.route.name === 'home')
  const [query, set] = usePageState<string>('placeQuery', d.route.query ?? '')
  const [shown, show] = usePageState('showSearch', d.route.query != null)
  const drawer = useRef<HTMLDivElement>(null)
  const toggle = () => {
    set('')
    show(!shown)
  }
  usePageCommands(active && !tablet ? d.layout : null, (key) => {
    if (key === 'escape' && shown) {
      toggle()
      return true
    }
    if (key !== 'f') return false
    if (!shown) show(true)
    else {
      const box = drawer.current?.querySelector('input')
      box?.focus()
      box?.select()
    }
    return true
  })
  const input = tablet && active && (
    <TabletSearch
      value={query}
      change={(value) => {
        set(value)
        show(!!value)
      }}
    />
  )
  const name = d.household.name?.replace(/^The /, 'the ')
  const label = name
    ? 'Search ' + name + (name.endsWith('s') ? '’' : '’s') + ' home'
    : 'Search your home'
  return {
    input,
    toggle,
    drawer: active && shown && !tablet && (
      <div className="line searchDrawer" ref={drawer}>
        {householdSearch && <IconButton label="Close search" icon={ArrowLeft} onClick={toggle} />}
        {/* Returning from a result restores the query without reopening the Android keyboard. */}
        <SearchBox focus={!d.android || !query} value={query} change={set} placeholder={label} />
        {householdSearch ? (
          query && (
            <IconButton
              label="Clear search"
              icon={XCircle}
              onClick={() => {
                set('')
                drawer.current?.querySelector('input')?.focus()
              }}
            />
          )
        ) : (
          <button type="button" onClick={toggle}>
            Cancel
          </button>
        )}
      </div>
    ),
    results:
      active &&
      shown &&
      (query.trim() ? (
        <Results query={query} />
      ) : (
        d.route.name === 'home' && (
          <div className="stack">
            <p>
              {householdSearch
                ? 'Try a room and item, like “kitchen fridge”, or a job, like “mechanic”.'
                : 'Try a name, room or model'}
            </p>
            <div className="wrap">
              {['Kitchen fridge', 'Mechanic', 'Furnace', 'Vet'].map((word) => (
                <button key={word} className="chip" onClick={() => set(word)}>
                  {word}
                </button>
              ))}
            </div>
          </div>
        )
      )),
  }
}
export function TabletSearch({ value, change }: { value: string; change: (v: string) => void }) {
  const box = useRef<HTMLInputElement>(null)
  usePageCommands('tablet', (key) => {
    if (key === 'f') {
      box.current?.focus()
      box.current?.select()
      return true
    }
    if (key === 'escape' && (value || document.activeElement === box.current)) {
      change('')
      box.current?.blur()
      return true
    }
    return false
  })
  return (
    <div className="placeSearch pill">
      <Search aria-hidden="true" />
      <input
        type="search"
        enterKeyHint="search"
        aria-label="Search"
        placeholder="Search"
        ref={box}
        value={value}
        onChange={(e) => change(e.target.value)}
      />
      {value && (
        <button
          type="button"
          aria-label="Clear search"
          onClick={() => {
            change('')
            box.current?.focus()
          }}
        >
          <XCircle />
        </button>
      )}
    </div>
  )
}

const normalized = (text: string) =>
  text
    .normalize('NFD')
    .replace(/\p{Mark}/gu, '')
    .toLocaleLowerCase()
type SearchMatch = Reply<'find'>['found'][number]
type SearchRow = Pick<Entity, 'id' | 'name' | 'entity_type'> &
  Partial<Pick<SearchMatch, 'gone' | 'matched' | 'score'>>
export function searchDetail(p: SearchRow, entity?: Entity) {
  if (p.gone) return 'No longer here'
  if (entity?.entity_type === 'provider') return summary(entity)
  if (entity?.location || entity?.year)
    return [
      summary(entity),
      p.matched && p.matched !== p.name && !summary(entity)?.includes(p.matched) && p.matched,
    ]
      .filter(Boolean)
      .join(' · ')
  const match = p.matched?.trim()
  const words = (s: string) => normalized(s).replace(/[^\p{L}\p{N}]/gu, '')
  if (match && words(match) !== words(p.name)) return firstUpper(match)
  return entity && summary(entity)
}
export function Results({ query }: { query: string }) {
  const d = useDevice()
  const q = query.trim()
  const [retry, again] = useState(0)
  const request = JSON.stringify([q, d.home.revision, d.today, retry])
  const [ready, loaded] = useState('')
  useEffect(() => {
    // Paint names before reading the six-month agenda and contact pages.
    const timer = setTimeout(() => loaded(request), 0)
    return () => clearTimeout(timer)
  }, [request])
  const complete = ready === request
  let failed = false,
    partial = false
  function read<K extends Query>(op: K, ...input: Payload<NoInfer<K>>) {
    try {
      return d.read(op, ...input)
    } catch {
      if (op === 'find') failed = true
      else partial = true
      return undefined
    }
  }
  const key = normalized(q)
  const people: SearchRow[] = q
    ? (read('find', { query: q, limit: 20 })?.found ?? [])
    : d.entities.filter((p) => !p.left)
  const providers = (p: SearchRow) => (p.entity_type ?? d.entity(p.id)?.entity_type) === 'provider'
  const additions = q && d.route.name === 'home' ? rankedCatalog(d, q).slice(0, 4) : []
  const number = (p: SearchRow) =>
    complete && q && !p.gone && (p.score ?? 0) >= 70 && providers(p)
      ? read('entity_page', { entity: p.id, today: d.today })?.page.columns.find((f) => f.id === 'phone')
          ?.value
      : undefined
  const matches = (item: Pick<AgendaItem, 'title'>) => item.title && normalized(item.title).includes(key)
  const tasks =
    q && complete
      ? (read('due', { today: d.today })?.todos ?? [])
          .filter((t) => t.open && !t.done && matches(t))
          .slice(0, 20)
      : []
  // Search the same six-month agenda as the release, preserving occurrence
  // identifiers (including a rescheduled instance) and skipping busy rows.
  const zone = d.household.time_zone
  const events: AgendaItem[] = []
  if (q && complete) {
    const rows = read('agenda', displayRange(plus(d.today, -30), 210, zone))?.agenda.items ?? []
    const seen = new Set<string>()
    for (const row of rows) {
      if (row.gone || !matches(row) || seen.has(row.event)) continue
      seen.add(row.event)
      events.push(row)
      if (events.length === 20) break
    }
  }
  return (
    <div className="placeResults stack">
      {!!people.length && (
        <section className="card">
          {people.map((p) => {
            const entity = d.entity(p.id)
            const phone = number(p)
            return (
              <Fragment key={p.id}>
                <Row
                  title={p.name}
                  note={searchDetail(p, entity)}
                  icon={<Face who={entity} size={38} />}
                  onClick={() => d.push('entity', { id: p.id })}
                />
                {typeof phone === 'string' && !!phone && (
                  <button
                    className="row"
                    type="button"
                    aria-label={'Call ' + p.name + ', ' + phone}
                    onClick={() => d.show('localAction', { label: 'Call', detail: phone })}
                  >
                    <Phone />
                    {phone}
                  </button>
                )}
              </Fragment>
            )
          })}
        </section>
      )}
      {!!tasks.length && (
        <section className="card">
          <h2 className="sectionTitle">To-dos</h2>
          {tasks.map((t) => (
            <Row
              key={t.id}
              origin={'todo:' + t.id}
              current={d.sheet?.name === 'todo' && d.sheet.id === t.id}
              title={t.title}
              note={d.android ? taskCaption(d, t) : t.due ? dayName(t.due, d.today) : 'To-do'}
              icon={!d.android && <ListChecks />}
              arrow={!d.android}
              onClick={() => d.show('todo', { id: t.id })}
            />
          ))}
        </section>
      )}
      {!!events.length && (
        <section className="card">
          <h2 className="sectionTitle">Events</h2>
          {events.map((e) => (
            <Row
              key={e.event}
              origin={'event:' + e.event}
              current={d.sheet?.name === 'event' && d.sheet.id === e.event}
              title={e.title}
              note={
                e.starts
                  ? [dayName(e.starts.slice(0, 10), d.today), !e.all_day && time(e.starts)]
                      .filter(Boolean)
                      .join(', ')
                  : 'Event'
              }
              icon={!d.android && <CalendarDays />}
              arrow={!d.android}
              onClick={() => d.show('event', { id: e.event, occurrence: e.occurrence })}
            />
          ))}
        </section>
      )}
      {(failed || partial) && (
        <button onClick={() => again((n) => n + 1)}>
          {failed ? 'Couldn’t search saved items. Try again' : 'Some results are missing. Try again'}
        </button>
      )}
      {!!additions.length && (
        <section className="card">
          <h2 className="sectionTitle">Add new</h2>
          {additions.map((a, i) => (
            <Row
              key={i}
              title={a.title}
              note={a.note}
              onClick={() => (a.type === 'filter' ? showAirFilter(d) : d.show('add', entryFor(a)))}
            />
          ))}
        </section>
      )}
      {complete &&
        !failed &&
        !partial &&
        !additions.length &&
        !people.length &&
        !tasks.length &&
        !events.length && (
          <div role="status">
            <Message>Nothing matches “{q}”.</Message>
          </div>
        )}
    </div>
  )
}

export function summary(p: Entity) {
  switch (p.entity_type) {
    case 'vehicle':
      return join(p.year, p.make, p.model) || p.kind_label
    case 'appliance':
      return [p.make, p.location && whereItIs(p.location)].filter(Boolean).join(', ') || p.kind_label
    case 'provider': {
      const jobs = new Map<string, Set<string>>()
      for (const j of p.jobs || []) {
        const name = j.other ? j.other_name : ''
        if (!jobs.has(name)) jobs.set(name, new Set())
        const role = j.job_label || j.job
        if (j.job !== 'other' && role) jobs.get(name)!.add(role.toLowerCase())
      }
      const list = new Intl.ListFormat('en-GB')
      const byTask = new Map<string, string[]>()
      const parts: string[] = []
      for (const [name, tasks] of jobs) {
        const label = list.format([...tasks])
        if (!name) {
          parts.push(label || 'for the whole household')
          continue
        }
        byTask.set(label, [...(byTask.get(label) || []), name])
      }
      for (const [job, people] of byTask) {
        const names = list.format(people)
        parts.push(job ? names + (names.endsWith('s') ? '’ ' : '’s ') + job : 'for ' + names)
      }
      if (p.provider_focus && !parts.length) return p.provider_focus.label
      return [p.provider_focus?.label, parts.length ? firstUpper(parts.join(', ')) : p.kind_label]
        .filter(Boolean)
        .join(' · ')
    }
    case 'animal':
      return p.breed || p.kind_label
    default:
      return p.lives_here === false ? 'Doesn’t live here' : p.kind_label
  }
}
