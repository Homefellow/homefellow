import type { ReactNode } from 'react'
import { Plus, Sun } from 'lucide-react'
import { useDevice } from './deviceContext'
import type { AgendaItem, DueTodo } from './todayReading'
import { format, plus } from './date'
import { dayRows, coveringDay } from './schedule'
import { ScheduleRows } from './agenda'
import { useHeldTasks } from './dayRows'
import { what } from './todayReading'
import { eventTint, spokenDate, weekend } from './calendarRows'

type Plans = { events: AgendaItem[]; tasks: DueTodo[] }
type OpenDay = (day: string) => void

// Keep both representations on the button. The card's actual width
// determines which fits when the inspector or sidebar opens.
export function MacMonthCell({
  day,
  selected,
  pick,
  events,
  tasks,
}: Plans & { day: string; selected: string; pick: OpenDay }) {
  const { today } = useDevice()
  if (day.slice(0, 7) !== selected.slice(0, 7)) return <span aria-hidden className="outsideMonth" />
  const shown = events.slice(0, events.length > 3 ? 2 : 3)
  return (
    <button
      className={weekend(day) ? 'weekend' : ''}
      data-day={day}
      aria-keyshortcuts="Shift+F10"
      aria-label={[
        spokenDate(day),
        ...shown.map(what),
        events.length > shown.length && events.length - shown.length + ' more',
        tasks.length > 0 && (tasks.length === 1 ? '1 to-do' : tasks.length + ' to-dos'),
      ]
        .filter(Boolean)
        .join(' ')}
      aria-current={day === today ? 'date' : undefined}
      aria-pressed={day === selected}
      onClick={() => pick(day)}
    >
      <b aria-hidden>{Number(day.slice(-2))} </b>
      <div aria-hidden className="tileTitles">
        {shown.map((e, i) => (
          <div key={i} style={eventTint(e)} className="mark">
            {what(e)}{' '}
          </div>
        ))}
        {events.length > shown.length && <small>{events.length - shown.length} more</small>}
      </div>
      <div className="tileDots" aria-hidden>
        {events.slice(0, 4).map((e, i) => (
          <i key={i} style={eventTint(e)} />
        ))}
        {tasks.length > 0 && events.length < 4 && <i className="hasTask" />}
      </div>
    </button>
  )
}

function dayName(day: string, today: string) {
  return day === today ? 'today' : day === plus(today, 1) ? 'tomorrow' : format(day, { weekday: 'long' })
}

// The month selection is always present. The next six dates only
// contribute rows when there is something on them, even across months.
export function MacCalendarColumn({
  selected,
  events,
  tasks,
  held,
  open,
  includeSelected = false,
}: Plans & {
  selected: string
  held: ReturnType<typeof useHeldTasks>
  open: OpenDay
  includeSelected?: boolean
}) {
  const d = useDevice()
  function section(day: string) {
    const items = events.filter((e) => coveringDay(e, day)),
      todos = tasks.filter((t) => t.due === day)
    if (day !== selected && !items.length && !todos.length) return null
    const title = day === d.today ? 'Today' : day === plus(d.today, 1) ? 'Tomorrow' : spokenDate(day)
    return (
      <div key={day} className="agendaDay">
        <button className="dayLink" onClick={() => open(day)}>
          <h2>{title}</h2>
        </button>
        <ScheduleRows row={dayRows(day, items, todos)} held={held} />
        {day === selected && (
          <button className="addHere" onClick={() => d.show('newEvent', { day })}>
            <Plus />
            Add to {dayName(day, d.today)}
          </button>
        )}
      </div>
    )
  }
  const following = Array.from({ length: 6 }, (_, i) => section(plus(selected, i + 1))).filter(Boolean)
  return (
    <section key={selected} className="card agendaList macDays" aria-label="Upcoming days">
      {includeSelected ? section(selected) : <h2>Coming up</h2>}
      {following}
      {!includeSelected && !following.length && (
        <p className="muted">Nothing on in the six days after.</p>
      )}
    </section>
  )
}

export function MacEmptyDay({ day, children }: { day: string; children: ReactNode }) {
  const d = useDevice()
  const invite = d.read('calendars').calendars.length === 0
  return (
    <div className="macEmptyDay">
      <div inert aria-hidden>
        {children}
      </div>
      <section className="card stack">
        <Sun aria-hidden />
        <h2>Nothing on {format(day, { weekday: 'long' })}.</h2>
        {invite && <p>Connect the calendars you already use and what’s on them shows here.</p>}
        <button className="solid" onClick={() => d.show('newEvent', { day })}>
          Add to {dayName(day, d.today)}
        </button>
        {invite && (
          <button className="soft" onClick={() => d.show('calendars')}>
            Connect calendars
          </button>
        )}
      </section>
    </div>
  )
}
