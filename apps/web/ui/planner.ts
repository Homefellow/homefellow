import type { Checked } from './decode'
import type { repeatRule } from './contracts/records'
import type { AgendaItem } from './todayReading'
import { format } from './date'

// The Family Screen reserves room for an overflow count before wrapping
// labels. Longer titles get the spare lines first, as in ScreenMonth.kt.
export function monthLabels(labels: string[], limit: number, space: number, line: number) {
  // Each pill has 2px padding above and below it, with a 3px row gap.
  for (let count = Math.min(limit, labels.length); count > 0; count--) {
    const remaining = space - (labels.length > count ? line + 3 : 0)
    const spare = remaining - (line + 7) * count + 3
    if (spare < 0) continue
    const wrap = labels
      .slice(0, count)
      .map((label, i) => ({ i, length: label.length }))
      .sort((a, b) => b.length - a.length)
      .slice(0, Math.floor(spare / line))
      .map(({ i }) => i)
    return { count, wrap }
  }
  return { count: 0, wrap: [] }
}

// Partition each connected group separately. In a chain A ∩ B, B ∩ C,
// the middle event keeps the same lane even though A and C can share.
export const minutes = (value: string) => +value.slice(-5, -3) * 60 + +value.slice(-2)
type Timed = Pick<AgendaItem, 'starts' | 'ends'> & Partial<Pick<AgendaItem, 'all_day'>>

export function timeSlots<E extends Timed>(
  items: E[],
  day: string,
  pixelsPerHour: number,
  minHeight = 32,
) {
  const slots = items
    .map((event) => {
      const start = event.starts.startsWith(day) ? minutes(event.starts) : 0
      const end = event.ends.startsWith(day) ? minutes(event.ends) : 1440
      const top = (start / 60) * pixelsPerHour
      return {
        event,
        top,
        bottom: Math.max(top + minHeight, (end / 60) * pixelsPerHour),
        lane: 0,
        lanes: 1,
      }
    })
    .sort((a, b) => a.top - b.top || b.bottom - a.bottom)
  let first = 0
  let occupied: number[] = []
  function finish(end: number) {
    for (let j = first; j < end; j++) slots[j].lanes = occupied.length
    first = end
    occupied = []
  }
  slots.forEach((slot, i) => {
    if (occupied.every((end) => end <= slot.top)) finish(i)
    let lane = occupied.findIndex((end) => end <= slot.top)
    if (lane < 0) lane = occupied.length
    occupied[lane] = slot.bottom
    slot.lane = lane
  })
  finish(slots.length)
  return slots
}

export const eventPatterns: [string, string][] = [
  ['', 'Never'],
  ['FREQ=DAILY', 'Daily'],
  ['FREQ=WEEKLY', 'Weekly'],
  ['FREQ=WEEKLY;INTERVAL=2', 'Every 2 weeks'],
  ['FREQ=MONTHLY', 'Monthly'],
  ['FREQ=YEARLY', 'Yearly'],
  ['FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR', 'Weekdays'],
]

// We edit only the subset we can display exactly. Preserve other RFC 5545
// rules, and legacy UTC end stamps, byte for byte on unrelated changes.
export function editorRule(source: string) {
  const supported = source.match(
    /^(FREQ=(?:DAILY|WEEKLY|MONTHLY|YEARLY)(?:;BYDAY=MO,TU,WE,TH,FR)?)(?:;INTERVAL=(\d{1,2}))?(?:;UNTIL=(\d{4})(\d{2})(\d{2})(?:T235959Z)?)?$/,
  )
  if (!source || !supported || !eventPatterns.some(([v]) => v === supported[1]))
    return { pattern: source, every: '1', until: '', unknown: !!source }
  const [, base, every = '1', year, month, day] = supported
  const biweekly = base === 'FREQ=WEEKLY' && every === '2'
  return {
    pattern: biweekly ? base + ';INTERVAL=2' : base,
    every,
    until: year ? [year, month, day].join('-') : '',
    unknown: false,
  }
}
export function encodeRule(source: string, pattern: string, every: string, until: string) {
  if (!pattern) return undefined
  const previous = editorRule(source)
  if (pattern === previous.pattern && every === previous.every && until === previous.until) return source
  return (
    pattern +
    (+every > 1 && !pattern.includes(';INTERVAL=') ? ';INTERVAL=' + Number(every) : '') +
    (until ? ';UNTIL=' + until.replaceAll('-', '') : '')
  )
}

export function repeatText(rule: Checked<typeof repeatRule> | null) {
  if (!rule?.frequency || rule.complicated) return 'Repeats'
  const unit: Record<string, string> = { daily: 'day', weekly: 'week', monthly: 'month', yearly: 'year' }
  if (!unit[rule.frequency]) return 'Repeats'
  const days = (rule.weekdays || []).map((day: string) => day[0].toUpperCase() + day.slice(1))
  const on = days.length ? ' on ' + new Intl.ListFormat('en-US').format(days) : ''
  const through = rule.until
    ? ' through ' + format(rule.until, { month: 'short', day: 'numeric', year: 'numeric' })
    : ''
  const count = rule.interval > 1 ? rule.interval + ' ' : ''
  return 'Every ' + count + unit[rule.frequency] + (count ? 's' : '') + on + through
}

function hourSpans(events: Timed[], days: string[]) {
  return events
    .filter((e) => !e.all_day && days.includes(e.starts.slice(0, 10)))
    .map((e) => {
      const start = minutes(e.starts)
      const end = e.ends?.slice(0, 10) === e.starts.slice(0, 10) ? minutes(e.ends) : 1440
      return { start, end: Math.max(start + 15, end) }
    })
}

// CalendarPlace.hours keeps early starts and late finishes in the visible
// week. Exclude the extra days fetched for the supporting pane.
export function weekHours(timed: Timed[], days: string[]) {
  const spans = hourSpans(timed, days)
  return {
    first: Math.min(7, ...spans.map((s) => Math.floor(s.start / 60))),
    end: Math.min(24, Math.max(21, ...spans.map((s) => Math.ceil(s.end / 60)))),
  }
}

// DayOpening and Android OpeningHour. If now is past the bottom of a
// bounded week, start at the first event as on any other week.
export function openingHour(
  events: Timed[],
  days: string[],
  now: string,
  inSight: number,
  bounds?: ReturnType<typeof weekHours>,
) {
  const spans = hourSpans(events, days)
  const first = spans.length ? Math.floor(Math.min(...spans.map((s) => s.start)) / 60) : undefined
  const current = Math.floor(minutes(now) / 60)
  if (!days.includes(now.slice(0, 10)) || (bounds && current >= bounds.end))
    return first ?? bounds?.first ?? 6
  if (first !== undefined && first < current && current + 1 - first <= inSight) return first
  let hour = Math.max(0, current - 1)
  if (bounds) hour = Math.min(hour, Math.max(bounds.first, bounds.end - inSight))
  while (hour > 0) {
    const earlier = spans.filter((s) => s.end > hour * 60 - 20 && s.start < hour * 60)
    if (!earlier.length) break
    hour = Math.floor(Math.min(...earlier.map((s) => s.start)) / 60)
  }
  return Math.max(bounds?.first ?? 0, hour)
}

// A shared appointment may span consecutive family columns. Non-adjacent
// relatives get separate blocks. Split a span where another appointment
// needs only part of the same space, then assign lanes within each piece.
// See Android DayColumns.layout in ScreenData.kt.
export function dayPlacements<E extends Timed, Column>(
  events: E[],
  date: string,
  columns: Column[],
  applies: (event: E, p: Column) => boolean,
) {
  type Block = { event: E; start: number; end: number; left: number; right: number }
  function runs(indices: number[]) {
    const result: { left: number; right: number }[] = []
    for (const i of indices) {
      const last = result.at(-1)
      if (last && last.right === i) last.right++
      else result.push({ left: i, right: i + 1 })
    }
    return result
  }
  const initial = events.flatMap((event) => {
    const start = event.starts.startsWith(date) ? minutes(event.starts) : 0
    const end = Math.max(start + 30, event.ends.startsWith(date) ? minutes(event.ends) : 1440)
    const indices = columns.flatMap((column, i) => (applies(event, column) ? [i] : []))
    return runs(indices).map((run) => ({ ...run, start, end, event }))
  })
  const bands = new Map<string, Block[]>()
  for (const a of initial) {
    const cuts = new Set([a.left, a.right])
    if (a.right - a.left > 1) {
      for (const b of initial) {
        if (a.start >= b.end || a.end <= b.start || a.right <= b.left || a.left >= b.right) continue
        if (a.left === b.left && a.right === b.right) continue
        for (let i = Math.max(a.left, b.left); i < Math.min(a.right, b.right); i++) {
          cuts.add(i)
          cuts.add(i + 1)
        }
      }
    }
    const sorted = Array.from(cuts).sort((x, y) => x - y)
    for (let i = 1; i < sorted.length; i++) {
      const left = sorted[i - 1],
        right = sorted[i]
      const key = left + '-' + right
      if (!bands.has(key)) bands.set(key, [])
      bands.get(key)!.push({ ...a, left, right })
    }
  }
  return Array.from(bands.values()).flatMap((group) => {
    const { left, right } = group[0]
    return timeSlots(
      group.map((s) => s.event),
      date,
      60,
      30,
    ).map((slot) => ({ ...slot, column: left, span: right - left }))
  })
}
