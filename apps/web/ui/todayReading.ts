import { rangeText } from './schedule'
import type { DeviceState } from './deviceContext'
import { plus, moment } from './date'
import type { Args, Reply } from './contracts'

export type DueTodo = Reply<'due'>['todos'][number]
export type BoardWidget = Reply<'today_board'>['board']['widgets'][number]
export type AgendaItem = Reply<'agenda'>['agenda']['items'][number]

// Use household midnights, including days when the UTC offset changes.
// Rust chooses which birthday occurrence appears on every device.
export function displayRange(first: string, days: number, zone: string): Args<'agenda'> {
  return {
    from: moment(first + 'T00:00', zone),
    to: moment(plus(first, days) + 'T00:00', zone),
    for_display: true,
  }
}

export function agenda(d: DeviceState, first: string, n: number, filtered = true): AgendaItem[] {
  return readAgenda(d, first, n, filtered).items
}
export function readAgenda(d: DeviceState, first: string, n: number, filtered = true) {
  const result = d.read('agenda', displayRange(first, n, d.household.time_zone)).agenda
  const screenOrder = d.shared && new Map(d.family.map((p, i) => [p.id, i]))
  const items: AgendaItem[] = result.items
    .map((e) => {
      if (!e.title) return { ...e, for_whom: [], place: null, note: null }
      if (screenOrder)
        return {
          ...e,
          for_whom: e.for_whom
            .filter((p) => screenOrder.has(p.entity))
            .sort((a, b) => screenOrder.get(a.entity)! - screenOrder.get(b.entity)!),
        }
      if (e.for_whom.length < 2) return e
      // Keep the faces in a stable order on all devices.
      // Core relationships are an unordered set keyed by random IDs.
      return {
        ...e,
        for_whom: [...e.for_whom].sort(
          (a, b) => (a.name ?? '').localeCompare(b.name ?? '', 'en') || a.entity.localeCompare(b.entity),
        ),
      }
    })
    .filter((e) => !filtered || !d.filter || involves(e, d.filter))
  return { items, cutShort: !!result.cut_short, missing: !!result.not_worked_out?.length }
}
// The core keeps completed one-offs open until they are marked not needed.
export const pendingTodo = (t: DueTodo) => t.open && !t.done
export function due(d: DeviceState, filtered = true): DueTodo[] {
  return d
    .read('due', { today: d.today })
    .todos.filter((t) => !filtered || !d.filter || t.who === d.filter || t.about.includes(d.filter))
}
export const when = rangeText
export function what(e: AgendaItem | DueTodo) {
  if (!('for_whom' in e)) return e.title
  return e.title || (e.calendar?.busy_owner?.name ?? e.calendar?.whose?.name ?? 'Someone') + ' is busy'
}
export function involves(e: AgendaItem, id: string) {
  return (
    e.for_whom.some((p) => p.entity === id) ||
    (!e.title && (e.calendar?.busy_owner ?? e.calendar?.whose)?.entity === id)
  )
}
