import { useLayoutEffect, useRef, type CSSProperties } from 'react'
import { Header } from './toolbar'
import { Message, Row } from './tableRows'
import { Sheet } from './actionSheet'
import { colour } from './faces'
import { useDevice, type Entity } from './deviceContext'
import { usePageState } from './pageState'
import type { DisplayPage } from './factGroups'
import type { DueTodo } from './todayReading'
import { format, plus, time } from './date'
import type { Fact } from './factValues'
import { finishTodo, lengthLabel, standingTicks } from './todoActions'
import { taskCaption } from './taskCaption'
import { pendingTodo } from './todayReading'
import { TodoRow } from './dayRows'

function birthdayRow(birthday: Fact, name: string, next: NonNullable<DisplayPage['next_birthday']>) {
  return {
    id: 'birthday',
    kind: 'birthday' as const,
    fact: birthday,
    title: name + (name.endsWith('s') ? '’' : '’s') + ' birthday',
    day: next.day,
    turns: next.turns ? 'Turns ' + next.turns : '',
  }
}

// The leaf and ordering use the same day. Android PageComing uses the
// start of a flexible target week. Swift HomeComing prefers the due date.
type Occurrence = DisplayPage['events'][number]
type Coming =
  (Occurrence & { kind: 'event' }) | (DueTodo & { kind: 'todo' }) | ReturnType<typeof birthdayRow>
function dayOf(item: Coming, android: boolean) {
  if (item.kind !== 'todo') return item.day
  return (android && item.target ? item.week_of : null) ?? item.due ?? item.week_of
}

function eventLine(e: Occurrence, today: string) {
  const day =
    e.day === today
      ? 'Today'
      : e.day === plus(today, 1)
        ? 'Tomorrow'
        : format(e.day, { weekday: 'long' })
  const when = e.all_day || !e.starts ? day : day + ', ' + time(e.starts)
  return [when, e.place].filter(Boolean).join(' · ')
}

function Rhythm({ todo, done }: { todo: DueTodo; done: boolean }) {
  const d = useDevice()
  const length = todo.repeats_every
  if (!todo.repeats || !todo.last_done || !todo.due || !length) return null
  const start = Date.parse(todo.last_done),
    span = Date.parse(todo.due) - start
  if (!(span > 0)) return null
  const elapsed = done ? 0 : (Date.parse(d.today) - start) / span
  const unit = length.at(-1),
    count = Number(length.slice(1, -1))
  const segments = Math.max(
    2,
    Math.min(
      12,
      unit === 'Y' ? 12 * count : unit === 'D' && count >= 14 ? Math.round(count / 7) : count,
    ),
  )
  const from = done ? 'Today' : 'Last done ' + format(todo.last_done)
  const every = 'Every ' + lengthLabel(length)
  return (
    <div className="rhythm">
      <div className="line" aria-hidden="true">
        {Array.from({ length: segments }, (_, i) => (
          <span key={i}>
            <i style={{ width: Math.max(0, Math.min(1, elapsed * segments - i)) * 100 + '%' }} />
          </span>
        ))}
      </div>
      <small>{from}</small>
      <small>{every}</small>
    </div>
  )
}

type Completion = { id: string; tick: string; day: string; due?: string | null; week?: string | null }
export function ComingUp({
  p,
  page,
  expanded = false,
}: {
  p: Entity
  page: DisplayPage
  expanded?: boolean
}) {
  const d = useDevice()
  const [saved, remember] = usePageState<Completion | undefined>('pageCompletion', d.route.completion)
  const birthdayRule = 'person.birthday_event'
  const next = page.next_birthday
  const birthday = next && page.columns.find((f) => f.id === 'birthday')
  const items: Coming[] = page.events
    .filter((e) => !birthday || e.event !== next.event)
    .map((e) => ({ ...e, kind: 'event' }))
  if (birthday && next) items.push(birthdayRow(birthday, p.name, next))
  // Stable sorting leaves calendar occurrences and birthdays before tasks
  // on the same day. Undated work trails all dated entries.
  items.push(...page.todos.filter(pendingTodo).map((t) => ({ ...t, kind: 'todo' as const })))
  const date = (row: Coming) => dayOf(row, d.android)
  items.sort((a, b) => (date(a) || '9999').localeCompare(date(b) || '9999'))

  // Pin only a repeating next item completed on this visit. A correction,
  // Undo, different tick, change of schedule or new day releases it.
  const pinned =
    saved && saved.day === d.today
      ? items.findIndex(
          (v) =>
            v.kind === 'todo' &&
            v.id === saved.id &&
            v.repeats &&
            !v.stopped &&
            v.due === saved.due &&
            v.week_of === saved.week &&
            standingTicks(d.read('todo', { todo: v.id, today: d.today }).todo)[0]?.id === saved.tick,
        )
      : -1
  if (pinned > 0) items.unshift(...items.splice(pinned, 1))
  const top = useRef<HTMLDivElement>(null)
  const marked = useRef(false)
  useLayoutEffect(() => {
    if (!marked.current || pinned < 0) return
    marked.current = false
    // The Undo notice changes the reading height. Reveal the new date
    // after that change, even if the title alone fills a small screen.
    const frame = requestAnimationFrame(() =>
      top.current?.querySelector('.todoRow small')?.scrollIntoView({ block: 'nearest' }),
    )
    return () => cancelAnimationFrame(frame)
  }, [saved?.tick, pinned])
  const rest = items.slice(1)
  function activity(v: Coming, i: number) {
    const day = date(v)
    const isTask = v.kind === 'todo'
    const held = pinned >= 0 && i === 0
    const when =
      isTask && (v.target && v.week_of ? 'the week of ' + format(v.week_of) : v.due && format(v.due))
    const done = held ? 'Done today.' + (when ? ' Next, ' + when + '.' : '') : undefined
    const mark = (by?: string) => {
      if (!isTask || held) return false
      const result = finishTodo(d, v, { by })
      if (result?.tick && i === 0 && v.repeats) {
        marked.current = true
        remember({
          id: v.id,
          tick: result.tick,
          day: d.today,
          due: result.next?.due,
          week: result.next?.week_of,
        })
      }
      return !!result
    }
    const open = () => {
      if (expanded && d.android) d.close()
      if (v.kind === 'birthday') d.show('fact', { id: p.id, f: v.fact })
      else if (v.kind === 'event')
        d.show('event', { id: v.event, occurrence: v.original_start ?? undefined })
      else d.show('todo', { id: v.id })
    }
    const leaf = day && (
      <time className="dateLeaf" dateTime={day} aria-hidden="true">
        <small>{day === d.today ? 'Today' : format(day, { month: 'short' })}</small>
        {Number(day.slice(-2))}
      </time>
    )
    const who = isTask && d.entity(v.who)?.name
    const label = v.kind === 'birthday' || (v.kind === 'event' && v.made_by === birthdayRule)
    const tint = label
      ? 'var(--gold)'
      : v.kind === 'event' && v.colour && /^#?[0-9a-f]{6}$/i.test(v.colour)
        ? '#' + v.colour.replace(/^#/, '')
        : undefined
    const style = tint
      ? ({ '--tint': tint } as CSSProperties)
      : d.android && p.colour
        ? colour(p.colour)
        : ({ '--tint': 'var(--hint)' } as CSSProperties)
    return (
      <div
        className={'activity line' + (label ? ' birthday' : '')}
        key={v.kind === 'event' ? v.event + (v.original_start || v.day) : v.id}
      >
        {isTask && !expanded ? (
          <>
            {i > 0 && day && (
              <button type="button" className="openLeaf" onClick={open}>
                <span className="srOnly">
                  Open {v.title}, {day === d.today ? 'Today, ' : ''}
                  {format(day)}
                </span>
                {leaf}
              </button>
            )}
            <div className="grow">
              <TodoRow todo={v} onPage doneLine={done} change={mark} />
              {i === 0 && <Rhythm todo={v} done={held} />}
            </div>
          </>
        ) : (
          <Row
            title={
              <>
                {v.title || 'Busy'}
                {day && <span className="srOnly">{', ' + format(day)}</span>}
              </>
            }
            note={
              v.kind === 'birthday' ? (
                v.turns
              ) : isTask ? (
                <>
                  {taskCaption(d, v)}
                  {who && ' · ' + who}
                </>
              ) : (
                eventLine(v, d.today)
              )
            }
            arrow={false}
            origin={v.kind === 'event' ? 'event:' + v.event : isTask ? 'todo:' + v.id : undefined}
            icon={
              <>
                {leaf}
                {!isTask && <i className="pageRule" style={style} aria-hidden="true" />}
              </>
            }
            onClick={open}
          />
        )}
      </div>
    )
  }

  if (expanded) {
    const rows =
      rest.length && !page.left ? (
        <div className="card allComing">{rest.map((v, i) => activity(v, i + 1))}</div>
      ) : (
        <Message>Nothing else coming up.</Message>
      )
    return d.route.name !== 'comingUp' ? (
      <Sheet title="Coming up">{rows}</Sheet>
    ) : (
      <div className="stack">
        <Header title="Coming up" back />
        {rows}
      </div>
    )
  }
  if (!items.length || page.left) return null
  return (
    <section className="stack upcoming">
      <div className="card nextUp" ref={top}>
        {activity(items[0], 0)}
      </div>
      {rest.length > 0 && (
        <div className="stack smallGap">
          <h2 className="sectionTitle">
            {page.entity_type === 'person' ? 'What’s on for ' + p.name : 'Coming up'}
          </h2>
          <div className="card">
            {rest.slice(0, 3).map((v, i) => activity(v, i + 1))}
            {rest.length > 3 && (
              <Row
                title={'See all ' + rest.length}
                onClick={() =>
                  d.android || d.layout === 'mac'
                    ? d.show('comingUp', { id: p.id, completion: saved })
                    : d.push('comingUp', { id: p.id, completion: saved })
                }
              />
            )}
          </div>
        </div>
      )}
    </section>
  )
}
