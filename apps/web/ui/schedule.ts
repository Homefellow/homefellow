import type { AgendaItem, DueTodo } from './todayReading'
import { format, plus, time } from './date'

// Layout helpers need wall times only. Keep the caller’s full row
// on a sorted result, including its original occurrence or task ID.
type Span = Pick<AgendaItem, 'starts'> &
  Partial<Pick<AgendaItem, 'ends' | 'all_day' | 'gone' | 'status'>>
type Task = Pick<DueTodo, 'title' | 'due'>

// Same thresholds as AgendaRows and AgendaBreaks in TodayLogic.swift.
// All ranges and occurrences come from Rust. These are display decisions.
export const firstReach = 56
export const lastReach = 365
const longDate = (day: string) => format(day, { weekday: 'long', month: 'long', day: 'numeric' })

export function coveringDay(e: Span, day: string) {
  const first = e.starts.slice(0, 10)
  if (first > day) return false
  if (first === day) return true
  if (!e.ends) return false
  const last = e.ends.slice(0, 10)
  return day < last || (day === last && !e.all_day && e.ends.slice(-5) !== '00:00')
}

export function spansDay(e: Span) {
  return !!e.ends && !e.all_day && e.ends >= plus(e.starts, 1) + e.starts.slice(10)
}
export function atTop(e: Span, day: string) {
  return e.all_day || e.starts.slice(0, 10) < day || spansDay(e)
}
export function rangeText(e: Span) {
  if (e.all_day) return 'All day'
  const a = time(e.starts)
  if (!e.ends || e.ends <= e.starts)
    return a.replace(/ ([ap]m)$/, e.starts.endsWith(':00') ? ':00 $1' : ' $1')
  if (spansDay(e)) return 'From ' + a
  const b = time(e.ends)
  const same = e.starts.slice(0, 10) === e.ends.slice(0, 10) && a.slice(-2) === b.slice(-2)
  return (same ? a.slice(0, -3) : a) + ' to ' + b
}

// ScreenReading and Android's ScreenData repeat an all-day span in
// every occupied day column, and show a timed event on its start day.
// Mac uses the same day index as its Calendar, including overnight events.
export function boardEventsOn<E extends Span>(events: E[], day: string, mac: boolean) {
  return events.filter(
    (e) =>
      !e.gone &&
      e.status !== 'cancelled' &&
      (mac || e.all_day ? coveringDay(e, day) : e.starts.slice(0, 10) === day),
  )
}

// Local, minute-precision wall times, just like the native Today boards.
// Only the first upcoming appointment gets a countdown. Mac puts Now on
// each active appointment instead of drawing a line between events.
export function timelineTiming(items: Span[], wall: string, mac: boolean) {
  const live = items.map((e) => mac && !e.all_day && e.starts <= wall && !!e.ends && wall < e.ends)
  if (!items.length || live.some(Boolean) || (mac && items.every((e) => e.all_day)))
    return { live, line: -1 }
  const line = items.findIndex((e) => !e.all_day && e.starts >= wall)
  if (line < 0) return { live, line: items.length }
  const minutes = (Date.parse(items[line].starts + 'Z') - Date.parse(wall + 'Z')) / 60000
  return { live, line, soon: minutes > 0 && minutes <= 60 ? minutes : undefined }
}
export function untilText(e: Span, day: string) {
  if (!e.ends) return
  const start = e.starts.slice(0, 10),
    end = e.ends.slice(0, 10)
  if (e.all_day) {
    const last = plus(end, -1)
    if (last > start) return 'Until ' + longDate(last)
  } else if (day > start || spansDay(e)) {
    return 'Until ' + (end === day ? '' : longDate(end) + ', ') + time(e.ends)
  }
}
export type AgendaDay<E extends Span = AgendaItem, T extends Task = DueTodo> = {
  day: string
  head: E[]
  timed: E[]
  todos: T[]
  later?: boolean
  month?: string
}
// Agenda shows an event only once, including one already in progress.
// Day and Month instead call dayRows with all events touching that day.
export function dayRows<E extends Span, T extends Task>(
  day: string,
  items: E[],
  todos: T[],
): AgendaDay<E, T> {
  const head: E[] = [],
    timed: E[] = []
  for (const event of items) (atTop(event, day) ? head : timed).push(event)
  const order = (e: Span) => (e.starts.slice(0, 10) < day ? 0 : e.all_day ? 1 : 2)
  head.sort((a, b) => order(a) - order(b) || a.starts.localeCompare(b.starts))
  return {
    day,
    head,
    timed: timed.sort((a, b) => a.starts.localeCompare(b.starts)),
    todos: [...todos].sort((a, b) => a.title.localeCompare(b.title, 'en')),
  }
}
export function agendaRows<E extends Span, T extends Task>(
  items: E[],
  todos: T[],
  start: string,
  last: string,
  today: string,
) {
  const groups = new Map<string, { events: E[]; todos: T[] }>()
  function group(day: string) {
    if (!groups.has(day)) groups.set(day, { events: [], todos: [] })
    return groups.get(day)!
  }
  for (const e of items) {
    const first = e.starts.slice(0, 10),
      day = first < start ? start : first
    if (day <= last && coveringDay(e, day)) group(day).events.push(e)
  }
  for (const t of todos) if (t.due && t.due >= start && t.due <= last) group(t.due).todos.push(t)
  let month = ''
  const later = plus(today, 35)
  return [...groups.keys()].sort().map((day) => {
    const g = groups.get(day)!
    const row = dayRows(day, g.events, g.todos)
    if (day >= later && month !== day.slice(0, 7)) {
      row.later = !month
      month = day.slice(0, 7)
      row.month = format(day, { month: 'long', year: 'numeric' })
    }
    return row
  })
}
