import { type CSSProperties } from 'react'
import type { AgendaItem, DueTodo } from './todayReading'
import { colour } from './faces'
import { useDevice } from './deviceContext'
import { format, time, dayDate, plus } from './date'
import { ChevronRight, ListChecks } from 'lucide-react'
import { coveringDay } from './schedule'
import { what } from './todayReading'
import { WeekWeather } from './weather'

export const weekend = (day: string) => [0, 6].includes(dayDate(day).getUTCDay())
export const spokenDate = (day: string) =>
  format(day, { weekday: 'long', month: 'long', day: 'numeric' })
type Tint = { id: string; style: CSSProperties }
function markers(event: AgendaItem): Tint[] {
  const colours = event.for_whom.flatMap((p) => (p.colour ? [p.colour] : []))
  const calendar = event.calendar
  const owner = calendar?.busy_owner ?? calendar?.whose
  if (colours.length) return colours.map((id) => ({ id, style: colour(id) }))
  if (!event.title && owner?.colour) return [{ id: owner.colour, style: colour(owner.colour) }]
  if (calendar?.colour) return [{ id: calendar.colour, style: { backgroundColor: calendar.colour } }]
  const fallback = calendar ? 'var(--sub)' : 'var(--sun)'
  return [{ id: fallback, style: { backgroundColor: fallback } }]
}
export function EventRule({ event }: { event: AgendaItem }) {
  return (
    <span className="agendaRule" aria-hidden>
      {markers(event).map((c, i) => (
        <span key={i} style={c.style} />
      ))}
    </span>
  )
}
export function eventTint(e: AgendaItem) {
  const mark = markers(e)[0].style
  return mark.backgroundColor ? ({ '--tint': mark.backgroundColor } as CSSProperties) : mark
}

function weekTime(event: AgendaItem, day: string) {
  if (event.all_day) return 'All day'
  if (event.starts.slice(0, 10) < day)
    return event.ends?.startsWith(day) ? 'Until ' + time(event.ends) : 'All day'
  return time(event.starts)
}
export function weekTitle(days: string[]) {
  const first = days[0],
    last = days[6]
  if (first.slice(0, 7) === last.slice(0, 7)) return format(first, { month: 'long', year: 'numeric' })
  const options: Intl.DateTimeFormatOptions = {
    day: 'numeric',
    month: 'long',
    year: first.slice(0, 4) === last.slice(0, 4) ? undefined : 'numeric',
  }
  return format(first, options) + ' – ' + format(last, options)
}

type Rows = { events: AgendaItem[]; tasks: DueTodo[] }
export function WeekRows({
  days,
  events,
  tasks,
  pick,
}: { days: string[]; pick: (day: string) => void } & Rows) {
  const d = useDevice()
  return (
    <div className="weekRows">
      {days.map((day) => {
        const items = events.filter((e) => coveringDay(e, day))
        const todos = tasks.filter((t) => t.due === day)
        const lines = [
          ...items.map((item) => ({
            title: what(item),
            clock: weekTime(item, day),
            colours: markers(item),
          })),
          ...todos.map((t) => ({ title: t.title, clock: '', colours: [] })),
        ]
        return (
          <div
            key={day}
            className={'compactDay' + (day === d.today ? ' current' : weekend(day) ? ' weekend' : '')}
          >
            <button
              className="weekLink"
              onClick={() => pick(day)}
              aria-current={day === d.today ? 'date' : undefined}
            >
              <span className="srOnly">
                {day === d.today ? 'Today, ' : ''}
                {spokenDate(day)}
              </span>
              <span className="weekContent">
                <span className="weekDate">
                  <span aria-hidden>
                    {format(day, { weekday: 'short' })} <b>{Number(day.slice(-2))}</b>
                  </span>
                  <WeekWeather day={day} />
                </span>
                <span className="weekLines">
                  {lines.slice(0, 4).map(({ title, clock, colours }, i) => (
                    <span className="weekLine" key={i}>
                      {colours.length ? (
                        <span className="weekRule" aria-hidden>
                          {colours.map((c, j) => (
                            <i key={j} style={c.style} />
                          ))}
                        </span>
                      ) : (
                        <i className="taskDot" />
                      )}
                      <span>
                        {clock && <span className="weekTime">{clock} </span>}
                        {title}
                      </span>
                    </span>
                  ))}
                  {lines.length > 4 && (
                    <small>
                      {lines.length - 4} more
                      <span className="srOnly">
                        {' '}
                        ·{' '}
                        {lines
                          .slice(4)
                          .map((l) => (l.clock ? l.clock + ' ' : '') + l.title)
                          .join(', ')}
                      </span>
                    </small>
                  )}
                </span>
                {d.android && !d.largeType && <ChevronRight aria-hidden className="weekDayArrow" />}
              </span>
            </button>
          </div>
        )
      })}
    </div>
  )
}

export function DateDots({ events, tasks }: Rows) {
  const dots = new Map<string, CSSProperties>()
  for (const e of events) for (const marker of markers(e)) dots.set(marker.id, marker.style)
  if (!events.length && tasks.length) dots.set('task', { backgroundColor: 'var(--sub)' })
  return (
    <span className="monthDots" aria-hidden>
      {[...dots].slice(0, 3).map(([id, style]) => (
        <i key={id} style={style} />
      ))}
    </span>
  )
}

export function MonthCell({
  day,
  selected,
  pick,
  events,
  tasks,
  wide,
}: { day: string; selected: string; pick: (day: string) => void; wide: boolean } & Rows) {
  const { today } = useDevice()
  if (day.slice(0, 7) !== selected.slice(0, 7)) return <span aria-hidden className="outsideMonth" />
  const titles = [...events.map(what), ...tasks.map((t) => t.title)]
  return (
    <button
      className={'monthDay' + (today === day ? ' current' : weekend(day) ? ' weekend' : '')}
      onClick={() => pick(day)}
      aria-current={day === today ? 'date' : undefined}
      aria-pressed={day === selected}
    >
      <span className="srOnly">
        {spokenDate(day)}
        {!wide && titles.length ? ', Something on' : ''}
      </span>
      <span aria-hidden className="dayNumber">
        {Number(day.slice(-2))}
      </span>
      <DateDots events={events} tasks={tasks} />
      {wide && (
        <span className="monthNames">
          {titles.slice(0, 2).map((title, i) => (
            <small key={i}>{title}</small>
          ))}
          {titles.length > 2 && (
            <>
              <small>+{titles.length - 2}</small>
              <span className="srOnly">{titles.slice(2).join(', ')}</span>
            </>
          )}
        </span>
      )}
    </button>
  )
}

// The second column scans the next six calendar days, including the start
// of the next month. Month includes the selection before those six days.
export function ComingUp({
  selected,
  events,
  tasks,
  includeSelected = false,
}: { selected: string; includeSelected?: boolean } & Rows) {
  const d = useDevice()
  function section(day: string) {
    const items = events.filter((e) => coveringDay(e, day))
    const todos = tasks.filter((t) => t.due === day)
    if (!items.length && !todos.length && day !== selected) return null
    return (
      <div key={day}>
        <button className="dayLink" onClick={() => d.push('day', { date: day })}>
          <h2>{day === d.today ? 'Today' : day === plus(d.today, 1) ? 'Tomorrow' : spokenDate(day)}</h2>
          <ChevronRight />
        </button>
        {items.map((e) => (
          <button
            key={e.event + (e.occurrence || '')}
            className="comingEvent"
            data-origin={'event:' + e.event}
            data-recent={d.added?.id === e.event || undefined}
            data-arrived={d.arrived?.has(e.event) || undefined}
            onClick={() => d.show('event', { id: e.event, occurrence: e.occurrence })}
          >
            <EventRule event={e} />
            <span>
              <small>{weekTime(e, day)}</small>
              {what(e)}
            </span>
          </button>
        ))}
        {todos.map((t) => (
          <button
            key={t.id}
            className="comingTodo"
            data-recent={d.added?.id === t.id || undefined}
            data-arrived={d.arrived?.has(t.id) || undefined}
            data-origin={'todo:' + t.id}
            onClick={() => d.show('todo', { id: t.id })}
          >
            <ListChecks />
            {t.title}
          </button>
        ))}
        {!items.length && !todos.length && <p className="muted">Nothing scheduled</p>}
      </div>
    )
  }
  const following = Array.from({ length: 6 }, (_, i) => section(plus(selected, i + 1))).filter(Boolean)
  return (
    <section key={selected} className="card agendaList comingUp" aria-label="Upcoming days">
      {includeSelected && section(selected)}
      <h2>Coming up</h2>
      {following.length ? following : <p className="muted">Nothing on in the six days after.</p>}
    </section>
  )
}
