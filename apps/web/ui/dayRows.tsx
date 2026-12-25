import { taskCaption } from './taskCaption'
import { findTodo, finishTodo, takeBack, standingTicks, type ReviewedTodo } from './todoActions'
import { useTaskMenu, type MarkTask } from './todoRowActions'
import { useId, useState, useLayoutEffect, type CSSProperties } from 'react'
import { CheckButton } from './formControls'
import { Face, colour } from './faces'
import { useDevice } from './deviceContext'
import type { AgendaItem, DueTodo } from './todayReading'
import { when, what, pendingTodo } from './todayReading'

export function EventRow({
  item: e,
  boardDay,
  tomorrow = false,
  quiet = tomorrow,
  byPerson = false,
  live = false,
  soon,
}: {
  item: AgendaItem
  boardDay?: string
  tomorrow?: boolean
  quiet?: boolean
  byPerson?: boolean
  live?: boolean
  soon?: number
}) {
  const d = useDevice()
  const p = e.title ? e.for_whom[0] : (e.calendar?.busy_owner ?? e.calendar?.whose)
  const calendar = e.title && boardDay && e.calendar?.colour
  const tint =
    calendar && /^#?[\da-f]{6}$/i.test(calendar) ? '#' + calendar.replace(/^#/, '') : undefined
  const person = p?.colour ?? (p && d.entity(p.entity)?.colour)
  const style = tint || !person ? ({ '--tint': tint || 'var(--gold)' } as CSSProperties) : colour(person)
  const people = byPerson ? '' : e.for_whom.map((p) => p.name).join(', ')
  return (
    <button
      data-origin={'event:' + e.event}
      aria-current={
        d.sheet?.name === 'event' &&
        d.sheet.id === e.event &&
        (d.sheet.occurrence ?? '') === (e.occurrence ?? '')
          ? true
          : undefined
      }
      data-recent={d.added?.id === e.event || undefined}
      data-arrived={d.arrived?.has(e.event) || undefined}
      className={
        'eventRow ' +
        (quiet ? 'quiet ' : '') +
        (live ? 'live' : !quiet && !e.all_day && (e.ends ?? e.starts) <= d.wall ? 'past' : '')
      }
      style={style}
      onClick={() =>
        d.shared
          ? d.push('day', { date: boardDay ?? e.starts.slice(0, 10) })
          : d.show('event', { id: e.event, occurrence: e.occurrence })
      }
    >
      <span className="eventTime">
        {when(e)}
        {live && <span className="timeLabel current">Now</span>}
        {soon && <span className="timeLabel">In {soon} min</span>}
      </span>
      <span className="grow">
        <strong>{what(e)}</strong>
        {!tomorrow && (people || e.place) && (
          <small>{[people, e.place].filter(Boolean).join(' · ')}</small>
        )}
      </span>
      {!byPerson &&
        e.for_whom
          .slice(0, d.layout === 'mac' ? 3 : 2)
          .map((who) => (
            <Face
              key={who.entity}
              who={d.entity(who.entity)}
              ring={false}
              size={d.shared ? 32 : d.layout === 'mac' ? 20 : 25}
            />
          ))}
    </button>
  )
}
export function TodoRow({
  todo: t,
  compact = false,
  held = false,
  onPage = false,
  doneLine,
  change,
  choose,
  chosen,
}: {
  todo: DueTodo
  compact?: boolean
  held?: boolean
  onPage?: boolean
  doneLine?: string
  change?: MarkTask
  choose?: (id: string) => void
  chosen?: boolean
}) {
  const d = useDevice()
  const { handlers, style, tools } = useTaskMenu(t, held || !!doneLine, change)
  const description = useId()
  const caption = compact || held || !pendingTodo(t) ? null : taskCaption(d, t)
  const who = d.entity(t.who)
  return (
    <div
      className={'todoRow line' + (held ? ' held' : '')}
      {...handlers}
      style={style}
      data-recent={d.added?.id === t.id || undefined}
      data-arrived={d.arrived?.has(t.id) || undefined}
    >
      {tools}
      <CheckButton
        done={held || !!doneLine || !pendingTodo(t)}
        disabled={!!doneLine || (!held && !pendingTodo(t))}
        label={(doneLine ? 'Done · ' : held ? 'Not done after all · ' : 'Complete ') + t.title}
        onClick={() => (change ? change() : d.shared ? d.show('who', { id: t.id }) : finishTodo(d, t))}
      />
      <button
        className="grow"
        data-origin={'todo:' + t.id}
        aria-describedby={compact ? undefined : description}
        aria-current={(chosen ?? (d.sheet?.name === 'todo' && d.sheet.id === t.id)) || undefined}
        disabled={d.shared && !pendingTodo(t)}
        onClick={() => (choose ? choose(t.id) : d.show(d.shared ? 'who' : 'todo', { id: t.id }))}
      >
        {t.title}
        {!compact && (
          // Read timing once as the button description. Its title is the
          // stable name for voice commands even when the date changes.
          <small aria-hidden id={description} className={!held && !onPage && t.overdue ? 'danger' : ''}>
            {doneLine ?? (held ? 'Done' : pendingTodo(t) ? caption : t.done ? 'Done' : 'Not needed')}
            {onPage && who && !doneLine && ' · ' + who.name}
          </small>
        )}
      </button>
      {!onPage && <Face who={who} size={24} ring={false} />}
    </div>
  )
}
// Remember local completions only in the open list. A new occurrence
// calculated by Rust belongs in the next visit. A remote correction or
// undo takes effect immediately, even if the first device is still here.
export function useHeldTasks(open: DueTodo[], visible: (t: DueTodo) => boolean, keepOnToday = false) {
  const d = useDevice()
  const todos = open.slice()
  const [held, keep] = useState<
    { id: string; tick: string; position: number; due: DueTodo['due']; until: number }[]
  >([])
  useLayoutEffect(() => keep((current) => (current.length ? [] : current)), [d.today])
  // Today keeps a local strike until the board is left. In other lists
  // release just this tick, even if a quick Undo and re-tick follow it.
  useLayoutEffect(() => {
    if (keepOnToday || !held.length) return
    const timers = held.map(({ tick, until }) =>
      window.setTimeout(
        () => keep((rows) => rows.filter((row) => row.tick !== tick)),
        Math.max(0, until - performance.now()),
      ),
    )
    return () => timers.forEach((timer) => window.clearTimeout(timer))
  }, [held, keepOnToday])
  const standing = new Map<string, ReviewedTodo>()
  if (!d.shared && held.length) {
    const due: DueTodo[] = d.read('due', { today: d.today }).todos
    for (const row of held) {
      const task = due.find((t) => t.id === row.id)
      if (!task || !visible(task) || task.stopped || !task.open) continue
      const detail = findTodo(d, task.id)
      if (!detail) continue
      const ticks = standingTicks(detail)
      if (!ticks.some((t) => t.id === row.tick)) continue
      const current = todos.findIndex((t) => t.id === row.id)
      if (current !== -1) todos.splice(current, 1)
      standing.set(task.id, detail)
      todos.splice(row.position, 0, { ...task, due: row.due })
    }
  }
  function change(task: DueTodo, position: number, by?: string) {
    if (d.shared) return d.show('who', { id: task.id })
    const detail = standing.get(task.id)
    if (detail) {
      if (!takeBack(d, detail)) return
      keep((rows) => rows.filter((r) => r.id !== task.id))
      return true
    }
    const result = finishTodo(d, task, { by })
    if (result?.tick) {
      const tick = result.tick
      const until =
        performance.now() + (matchMedia('(prefers-reduced-motion: reduce)').matches ? 1300 : 1350)
      keep((rows) => [
        ...rows.filter((r) => r.id !== task.id),
        { id: task.id, tick, position, due: task.due, until },
      ])
    }
    return !!result
  }

  return { todos, standing, change }
}
