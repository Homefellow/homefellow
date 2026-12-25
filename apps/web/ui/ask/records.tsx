import { CalendarDays, ChevronRight, ListChecks, ShoppingBasket } from 'lucide-react'
import { useState, type ReactNode } from 'react'
import { Face } from '../faces'
import { useDevice, type DeviceState } from '../deviceContext'
import type { Source } from '../contracts/ask'
import { dayName, time } from '../date'
import { agenda } from '../todayReading'

type RecordCard = { title: string; note: string; icon: ReactNode; open: () => void }
const date = (s: string) => /^\d{4}-\d{2}-\d{2}$/.test(s)
// Rust lookup results are a snapshot. A tap resolves against today's visible
// records, so an ambiguous or deleted item can never open an unrelated editor.
function cards(d: DeviceState, results: Source[]) {
  const rows = new Map<string, RecordCard>()
  // Put the matching records first even when a later tool returns the same
  // event alongside a longer list of unrelated household records.
  const highlighted = new Set<string>()
  const add = (key: string, card: RecordCard, first = false) => {
    if (first) highlighted.add(key)
    rows.set(key, card)
  }
  const day = (value: string) => (date(value) ? dayName(value, d.today) : value)
  for (const { records: r, lookup, highlight } of results) {
    const entity = lookup.entity && d.entity(lookup.entity)
    if (entity && !entity.left) {
      const details =
        (r.providers ?? []).slice(0, 3).join(' · ') ||
        Object.values(r.details || {})
          .filter((v) => typeof v === 'string')
          .slice(0, 2)
          .join(' · ')
      add('entity' + entity.id, {
        title: entity.name,
        note: details || 'Home',
        icon: <Face who={entity} size={34} />,
        open: () => d.push('entity', { id: entity.id }),
      })
    }
    if (d.appAccess.has('lists')) {
      const lists = r.list ? [{ ...r, name: r.list }] : (r.lists ?? [])
      for (const list of lists) {
        const matches = d.read('lists').lists.filter((l) => l.name === list.name)
        if (matches.length !== 1) continue
        const id = matches[0].id
        add('list' + id, {
          title: list.name,
          note: (list.items ?? []).slice(0, 5).join(', ') || 'Open list',
          icon: <ShoppingBasket />,
          open: () => d.push('list', { id }),
        })
      }
    }
    for (const e of r.events ?? []) {
      if (!e.title || !date(e.day)) continue
      const clock = e.time && /^\d\d:\d\d$/.test(e.time) ? time(e.time) : ''
      add(
        JSON.stringify(['event', e.day, e.title, e.time]),
        {
          title: e.title,
          note: [day(e.day), clock, e.place].filter(Boolean).join(' · '),
          icon: <CalendarDays />,
          open: () => {
            const matches = agenda(d, e.day, 1, false).filter((x) => x.title === e.title && !x.gone)
            if (matches.length === 1 && matches[0].event)
              d.show('event', { id: matches[0].event, occurrence: matches[0].occurrence })
            else d.push('day', { date: e.day })
          },
        },
        e === highlight,
      )
    }
    for (const task of r.todos ?? []) {
      if (!task.title) continue
      add(
        JSON.stringify(['task', task.title, task.due]),
        {
          title: task.title,
          note: [task.due ? day(task.due) : 'To-do', task.who].filter(Boolean).join(' · '),
          icon: <ListChecks />,
          open: () => {
            const matches = d
              .read('due', { today: d.today })
              .todos.filter((t) => t.open && t.title === task.title)
            if (matches.length === 1) d.show('todo', { id: matches[0].id })
            else d.push('todos')
          },
        },
        task === highlight,
      )
    }
  }
  return [...highlighted]
    .map((key) => rows.get(key)!)
    .concat([...rows].filter(([key]) => !highlighted.has(key)).map(([, row]) => row))
}

export function Records({ results }: { results?: Source[] }) {
  const d = useDevice()
  const [expanded, expand] = useState(false)
  if (!results?.length || d.shared) return null
  const all = cards(d, results)
  if (!all.length) return null
  return (
    <div className="askRecords stack smallGap" aria-label="Records Ask found" role="group">
      {all.slice(0, expanded ? undefined : 2).map((row, i) => (
        <button type="button" className="card" key={i} onClick={row.open}>
          {row.icon}
          <span className="grow">
            <strong>{row.title}</strong>
            <small>{row.note}</small>
          </span>
          <ChevronRight />
        </button>
      ))}
      {all.length > 2 && (
        <button className="chip" type="button" onClick={() => expand(!expanded)}>
          {expanded ? 'Show fewer records' : 'Show ' + (all.length - 2) + ' more'}
        </button>
      )}
    </div>
  )
}
