import { useEffect, useRef, useState } from 'react'
import type { Household } from './store'

// Only compare consecutive reads on the same personal device. Opening the
// calendar, changing a filter or switching devices isn't a new delivery.
export function useArrivals(
  home: Household,
  index: number,
  watching: boolean,
  today: string,
  added?: string,
) {
  const known = useRef<Set<string> | undefined>(undefined)
  const [fresh, flash] = useState<Set<string>>()
  useEffect(() => {
    known.current = undefined
    flash(undefined)
  }, [home, index, watching])
  useEffect(() => {
    if (!watching) return
    const events = home.read(index, 'events').events
    const tasks = home.read(index, 'due', { today }).todos
    const ids = new Set<string>([
      ...events.filter((e) => !e.gone && e.status !== 'gone_from_its_calendar').map((e) => e.id),
      ...tasks.filter((t) => t.open && !t.done).map((t) => t.id),
    ])
    const previous = known.current
    known.current = ids
    if (!previous) return
    const arrived = [...ids].filter((id) => id !== added && !previous.has(id))
    if (arrived.length && arrived.length <= 5) flash(new Set(arrived))
  }, [home, index, watching, today, home.revision, added])
  useEffect(() => {
    if (!fresh) return
    const timer = window.setTimeout(() => flash(undefined), 2350)
    return () => clearTimeout(timer)
  }, [fresh])
  return watching ? fresh : undefined
}
