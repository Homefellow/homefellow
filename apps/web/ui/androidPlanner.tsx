import type { PlannerView } from './destinations'
import {
  CalendarCheck,
  ChevronLeft,
  ChevronRight,
  ListChecks,
  Plus,
  Search,
  SlidersHorizontal,
} from 'lucide-react'
import { useLayoutEffect, useRef, useState } from 'react'
import { IconButton } from './toolbar'
import { useDevice } from './deviceContext'
import type { AgendaItem, DueTodo } from './todayReading'
import { DateDots, eventTint, spokenDate, weekend } from './calendarRows'
import { dayRows, coveringDay } from './schedule'
import { format, plus } from './date'
import { ScheduleRows } from './agenda'
import { what } from './todayReading'
import type { useHeldTasks } from './dayRows'

export function AndroidPlannerTools({
  title,
  grid,
  mode,
  selected,
  select,
  today,
  move,
  filters,
  toggleFilters,
}: {
  title: string
  grid: boolean
  mode: PlannerView
  selected: string
  select: (mode: PlannerView) => void
  today: () => void
  move: (delta: number) => void
  filters: boolean
  toggleFilters: () => void
}) {
  const d = useDevice()
  return (
    <div className="plannerToolbar">
      <div className="line">
        <div className="grow">
          <h1>{grid ? title : 'Planner'}</h1>
          {grid && <small>{spokenDate(selected)}</small>}
        </div>
        <div className="line">
          <IconButton label="To-dos" icon={ListChecks} onClick={() => d.push('todos')} />
          {grid && <IconButton label="Today" icon={CalendarCheck} onClick={today} />}
          <IconButton label="Search" icon={Search} onClick={() => d.show('search')} />
          <IconButton
            label="Filter calendar"
            icon={SlidersHorizontal}
            pressed={filters}
            onClick={toggleFilters}
          />
          <IconButton label="Add" icon={Plus} onClick={() => d.show('dayAdd', { day: selected })} />
        </div>
      </div>
      <div className="line">
        <div className="segments">
          {(['day', 'week', 'month', 'agenda'] as const).map((key) => (
            <button key={key} aria-pressed={key === mode} onClick={() => select(key)}>
              {key[0].toUpperCase() + key.slice(1)}
            </button>
          ))}
        </div>
        {grid && mode !== 'agenda' && (
          <div className="line">
            <IconButton label={'Previous ' + mode} icon={ChevronLeft} onClick={() => move(-1)} />
            <IconButton label={'Next ' + mode} icon={ChevronRight} onClick={() => move(1)} />
          </div>
        )}
      </div>
    </div>
  )
}

// In CalendarPlace the date button and event titles have separate actions.
// Keep them separate for keyboard and screen readers too.
export function AndroidMonthDate({
  day,
  selected,
  events,
  tasks,
  titled,
  pick,
  select,
}: {
  day: string
  selected: string
  events: AgendaItem[]
  tasks: DueTodo[]
  titled: boolean
  pick: (day: string) => void
  select: (day: string) => void
}) {
  const d = useDevice()
  const column = useRef<HTMLDivElement>(null)
  const [slots, setSlots] = useState(1)
  useLayoutEffect(() => {
    const el = column.current
    if (!el || events.length < 2) return
    const update = () => {
      const count = Math.floor(el.clientHeight / 32)
      setSlots(
        count >= events.length ? events.length : Math.max(1, Math.floor((el.clientHeight - 16) / 32)),
      )
    }
    update()
    const observer = new ResizeObserver(update)
    observer.observe(el)
    return () => observer.disconnect()
  }, [titled, events.length])
  return (
    <div
      className={
        'androidMonthDate' +
        (weekend(day) ? ' weekend' : '') +
        (day.slice(0, 7) !== selected.slice(0, 7) ? ' outside' : '')
      }
    >
      <button
        className="monthDateTarget"
        aria-label={spokenDate(day)}
        aria-pressed={day === selected}
        aria-current={day === d.today ? 'date' : undefined}
        onClick={() => pick(day)}
      >
        <span>{Number(day.slice(-2))}</span>
        {!titled && <DateDots events={events} tasks={tasks} />}
      </button>
      {titled && (
        <div className="monthTitles" ref={column}>
          {events.slice(0, slots).map((e) => (
            <button
              key={e.event + (e.occurrence ?? '')}
              title={what(e)}
              style={eventTint(e)}
              data-origin={'event:' + e.event}
              onClick={() => {
                select(day)
                d.show('event', { id: e.event, occurrence: e.occurrence })
              }}
            >
              <span>{what(e)}</span>
            </button>
          ))}
          {events.length > slots && <small>+{events.length - slots} more</small>}
        </div>
      )}
    </div>
  )
}

export function AndroidPlannerDay({
  selected,
  events,
  tasks,
  held,
}: {
  selected: string
  events: AgendaItem[]
  tasks: DueTodo[]
  held: ReturnType<typeof useHeldTasks>
}) {
  const d = useDevice()
  const side = useRef<HTMLElement>(null)
  useLayoutEffect(() => {
    if (side.current) side.current.scrollTop = 0
  }, [selected])
  const section = (day: string) => {
    const items = events.filter((e) => coveringDay(e, day))
    const due = tasks.filter((t) => t.due === day)
    if (day !== selected && !items.length && !due.length) return null
    return (
      <section key={day} className="agendaDay">
        <button className="dayLink" onClick={() => d.push('day', { date: day })}>
          <h2>{format(day, { weekday: 'long' })}</h2>
          <small>{format(day, { month: 'long', day: 'numeric' })}</small>
        </button>
        {!items.length && !due.length && <p className="muted">Nothing scheduled</p>}
        <ScheduleRows row={dayRows(day, items, due)} held={held} />
        {day === selected && (
          <button className="line addHere" onClick={() => d.show('newEvent', { day })}>
            <Plus />
            Add to{' '}
            {day === d.today
              ? 'today'
              : day === plus(d.today, 1)
                ? 'tomorrow'
                : format(day, { weekday: 'long' })}
          </button>
        )}
      </section>
    )
  }
  const following = Array.from({ length: 6 }, (_, i) => section(plus(selected, i + 1))).filter(Boolean)
  return (
    <aside ref={side} aria-label="Selected day" className="card agendaList plannerDay">
      {section(selected)}
      {!!following.length && <h2 className="sectionTitle">Coming up</h2>}
      {following}
    </aside>
  )
}
