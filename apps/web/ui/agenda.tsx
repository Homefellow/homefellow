import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { ChevronRight } from 'lucide-react'
import { Face } from './faces'
import { Message } from './tableRows'
import { useDevice, type Route } from './deviceContext'
import { usePageState } from './pageState'
import { what } from './todayReading'
import { TodoRow, useHeldTasks } from './dayRows'
import type { AgendaItem, DueTodo } from './todayReading'
import { format, plus, week } from './date'
import { DateDots, EventRule, spokenDate, weekTitle } from './calendarRows'
import { agendaRows, coveringDay, lastReach, rangeText, untilText, type AgendaDay } from './schedule'
import { useCalendarPaging, useRowMenu } from './swipe'

const names = new Intl.ListFormat('en', { type: 'conjunction', style: 'long' })

function Appointment({
  item: e,
  day,
  notes = false,
}: {
  item: AgendaItem
  day: string
  notes?: boolean
}) {
  const d = useDevice()
  const people = e.for_whom
  const until = untilText(e, day)
  const note = notes && e.title && e.calendar_notes?.split(/\r?\n/)[0]
  const details = [names.format(people.flatMap((p) => (p.name ? [p.name] : []))), e.place]
    .filter(Boolean)
    .join(' · ')
  return (
    <button
      className="agendaEvent"
      data-origin={'event:' + e.event}
      data-recent={d.added?.id === e.event || undefined}
      data-arrived={d.arrived?.has(e.event) || undefined}
      aria-current={
        (d.sheet?.name === 'event' &&
          d.sheet.id === e.event &&
          (d.sheet.occurrence ?? '') === (e.occurrence ?? '')) ||
        undefined
      }
      onClick={() => d.show('event', { id: e.event, occurrence: e.occurrence })}
    >
      <EventRule event={e} />
      <span className="agendaTime">
        {rangeText(e)
          .split(' to ')
          .map((t) => t.replaceAll(' ', '\u00a0'))
          .join(' to ')}
      </span>
      <span className="agendaWords">
        <strong className={e.calendar ? '' : 'ownEvent'}>{what(e)}</strong>
        {note && <span className="noteLine">{note}</span>}
        {until && <span>{until}</span>}
        {details && (
          <span className="agendaPeople">
            {!!people.length && (
              <span className="agendaFaces">
                {people.slice(0, 3).map((p) => (
                  <Face size={19} key={p.entity} who={d.entity(p.entity)} ring={false} />
                ))}
              </span>
            )}
            <span>{details}</span>
          </span>
        )}
      </span>
    </button>
  )
}

type Held = ReturnType<typeof useHeldTasks>
export function ScheduleRows({
  row,
  held,
  notes = false,
}: {
  row: AgendaDay
  held: Held
  notes?: boolean
}) {
  const render = (e: AgendaItem) => (
    <Appointment key={e.event + (e.occurrence ?? '')} day={row.day} item={e} notes={notes} />
  )
  return (
    <>
      {row.head.map(render)}
      {row.todos.map((t) => (
        <TodoRow
          key={t.id}
          todo={t}
          held={held.standing.has(t.id)}
          change={(by) => held.change(t, held.todos.indexOf(t), by)}
        />
      ))}
      {row.timed.map(render)}
    </>
  )
}

type Choice = {
  chosen: string
  choose: (day: string) => void
}

function StripDay({
  day,
  chosen,
  choose,
  events,
  tasks,
}: Choice & {
  day: string
  events: AgendaItem[]
  tasks: DueTodo[]
}) {
  const d = useDevice()
  const menu = useRowMenu(d.canOpenMenu, () => {
    if (d.android) choose(day)
    d.push('day', { date: day })
  })
  return (
    <button
      {...menu}
      aria-pressed={day === chosen}
      aria-current={day === d.today ? 'date' : undefined}
      data-strip-day={day}
      onClick={() => choose(day)}
    >
      <span className="srOnly">
        Go to {spokenDate(day)}
        {events.length || tasks.length ? ', Something on' : ''}
      </span>
      <span aria-hidden>{format(day, { weekday: 'narrow' })}</span>
      <strong aria-hidden>{Number(day.slice(-2))}</strong>
      <DateDots events={events} tasks={tasks} />
    </button>
  )
}

function AgendaWeek({
  first,
  chosen,
  choose,
  items,
  tasks,
}: Choice & {
  first: string
  items: AgendaItem[]
  tasks: DueTodo[]
}) {
  const d = useDevice()
  const days = Array.from({ length: 7 }, (_, i) => plus(first, i))
  const strip = useRef<HTMLDivElement>(null)
  const focus = useRef('')
  const earliest = week(d.today, d.household.week_starts === 'monday')
  const last = plus(d.today, lastReach)
  const move = (amount: number) => {
    const start = plus(first, 7 * amount)
    if (start >= earliest && start <= last) choose(start < d.today ? d.today : start)
  }
  const paging = useCalendarPaging(true, move)
  useLayoutEffect(() => {
    if (!focus.current) return
    strip.current
      ?.querySelector<HTMLButtonElement>('[data-strip-day="' + focus.current + '"]')
      ?.focus({ preventScroll: true })
    focus.current = ''
  })
  return (
    <div
      ref={strip}
      className="agendaWeek"
      role="group"
      aria-label="Agenda week"
      {...paging}
      onKeyDown={(e) => {
        if (e.defaultPrevented || e.ctrlKey || e.metaKey || e.altKey) return
        const day = (e.target as HTMLElement).closest<HTMLButtonElement>('button')?.dataset.stripDay
        if (!day) return
        const amount = { ArrowLeft: -1, ArrowRight: 1, PageUp: -7, PageDown: 7 }[e.key]
        if (!amount) return
        e.preventDefault()
        const target = plus(day, amount)
        if (target < earliest || target > last) return
        focus.current = target
        choose(target)
      }}
    >
      <h2 aria-live="polite">{weekTitle(days)}</h2>
      <div>
        {days.map((day) => (
          <StripDay
            key={day}
            day={day}
            chosen={chosen}
            choose={choose}
            events={items.filter((e) => coveringDay(e, day))}
            tasks={tasks.filter((t) => t.due === day)}
          />
        ))}
      </div>
    </div>
  )
}

type Props = Choice & {
  compact: boolean
  items: AgendaItem[]
  held: Held
  limit: number
  extend: (n: number) => void
  start: string
  cutShort: boolean
  missing: boolean
}
const scrollPositions = new WeakMap<Route, number>()
export function Agenda({
  items,
  held,
  limit,
  extend,
  start,
  cutShort,
  missing,
  compact,
  chosen,
  choose,
}: Props) {
  const d = useDevice()
  const route = d.route
  const list = useRef<HTMLElement>(null)
  const next = useRef<HTMLButtonElement>(null)
  const [anchor, setAnchor] = usePageState('agendaWeek:' + start, start)
  const [jump, seek] = useState('')
  const [lastSelection, rememberSelection] = usePageState('agendaSelection:' + start, start)
  // Week and Month can select a date before this strip is mounted.
  // A return from Day with the same selection should keep the scroll offset.
  useLayoutEffect(() => {
    if (!d.android || lastSelection === chosen) return
    rememberSelection(chosen)
    const target =
      chosen < start ? start : chosen > plus(start, lastReach) ? plus(start, lastReach) : chosen
    setAnchor(target)
    seek(target)
  }, [d.android, chosen, start, lastSelection, rememberSelection, setAnchor])
  const placed = useRef<number | undefined>(undefined)
  const monday = d.household.week_starts === 'monday'
  const first = week(anchor, monday)
  useLayoutEffect(() => {
    const current = list.current!
    const top = scrollPositions.get(route)
    if (top === undefined && route.later)
      current.querySelector('.later')?.scrollIntoView({ block: 'start' })
    else if (top !== undefined) {
      current.scrollTop = top
      placed.current = current.scrollTop
    }
    return () => {
      scrollPositions.set(route, current.scrollTop)
    }
  }, [route])
  const through = plus(start, limit)
  const more = () => extend(Math.min(lastReach, limit * 2))
  const rows = agendaRows(items, held.todos, start, through, d.today)
  const upcoming = limit < lastReach && !cutShort
  // The pinned week follows scrolling, while Add keeps the explicitly
  // selected date. A date without entries seeks the next populated day.
  function follow() {
    const current = list.current!
    // Resizing the pinned week near a month boundary can leave the
    // sentinel intersecting across two reads in WebKit.
    if (upcoming && current.scrollHeight - current.scrollTop - current.clientHeight <= 220) more()
    if (placed.current !== undefined && Math.abs(current.scrollTop - placed.current) < 1) return
    placed.current = undefined
    const edge = current.getBoundingClientRect().top
    for (const row of current.querySelectorAll<HTMLElement>('[data-agenda-day]')) {
      if (row.getBoundingClientRect().bottom <= edge + 2) continue
      const date = current.scrollTop === 0 ? start : row.dataset.agendaDay!
      if (week(date, monday) !== first) setAnchor(date)
      break
    }
  }
  useLayoutEffect(() => {
    if (!jump) return
    const current = list.current!
    const match = rows.find((row) => row.day >= jump)
    if ((!match || jump > through) && upcoming && jump > start) {
      more()
      return
    }
    const row = match && current.querySelector<HTMLElement>('[data-agenda-day="' + match.day + '"]')
    if (jump <= start) current.scrollTop = 0
    else if (row) {
      const rect = current.getBoundingClientRect()
      current.scrollTop +=
        ((row.getBoundingClientRect().top - rect.top) * current.offsetWidth) / rect.width
    }
    placed.current = current.scrollTop
    seek('')
  }, [jump, limit, upcoming])
  useEffect(() => {
    const button = next.current
    if (!upcoming || !button || !('IntersectionObserver' in window)) return
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          observer.disconnect()
          more()
        }
      },
      { root: list.current, rootMargin: '0px 0px 220px' },
    )
    observer.observe(button)
    return () => observer.disconnect()
  }, [upcoming, limit])
  const tomorrow = plus(d.today, 1)
  return (
    <>
      {compact && (
        <AgendaWeek
          first={first}
          chosen={chosen}
          items={items}
          tasks={held.todos}
          choose={(day) => {
            setAnchor(day)
            choose(day)
            seek(day)
          }}
        />
      )}
      <section ref={list} className="card agendaList personalAgenda" onScroll={follow}>
        {(!d.android || compact) && <h1>Agenda</h1>}
        {cutShort ? (
          <Message>There’s more on the calendar than this list can show.</Message>
        ) : missing ? (
          <Message>Some repeating events couldn’t be worked out, so they aren’t shown.</Message>
        ) : null}
        {rows.map((row) => (
          <div className="agendaDay" data-agenda-day={row.day} key={row.day}>
            {row.later && <h2 className="later">Later</h2>}
            {row.month && <h2 className="agendaMonth">{row.month}</h2>}
            <button
              className="dayLink"
              onClick={() => {
                if (d.android) choose(row.day)
                d.push('day', { date: row.day })
              }}
            >
              <h2 className="sectionTitle">
                {row.day === d.today
                  ? 'Today'
                  : row.day === tomorrow
                    ? 'Tomorrow'
                    : format(row.day, { weekday: 'long', month: 'long', day: 'numeric' })}
              </h2>
              <ChevronRight />
            </button>
            <ScheduleRows row={row} held={held} />
          </div>
        ))}
        {!rows.length && !upcoming && !cutShort && !missing && <Message>Nothing coming up.</Message>}
        {upcoming && (
          <button className="soft extendAgenda" ref={next} onClick={more}>
            Show later dates
          </button>
        )}
      </section>
    </>
  )
}
