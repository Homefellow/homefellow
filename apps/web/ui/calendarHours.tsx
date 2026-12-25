import { useRef, useLayoutEffect } from 'react'
import { ListChecks } from 'lucide-react'
import type { AgendaItem, DueTodo } from './todayReading'
import { type DeviceState, useDevice } from './deviceContext'
import { colour } from './faces'
import { ScheduleRows } from './agenda'
import { dayRows, atTop, coveringDay as contains } from './schedule'
import { WeekWeather } from './weather'
import { EventRule, eventTint, weekend, spokenDate } from './calendarRows'
import { format, time } from './date'
import { useHeldTasks, TodoRow } from './dayRows'
import { what, when } from './todayReading'
import { openingHour, timeSlots, minutes, weekHours } from './planner'

const openEvent = (d: DeviceState, e: AgendaItem) =>
  d.show('event', { id: e.event, occurrence: e.occurrence })

export function TimeGrid({
  held,
  days,
  events,
  tasks,
  pick,
  select,
  selected,
}: {
  held: ReturnType<typeof useHeldTasks>
  days: string[]
  events: AgendaItem[]
  tasks: DueTodo[]
  pick: (day: string) => void
  select?: (day: string) => void
  selected?: string
}) {
  const d = useDevice(),
    many = days.length > 1
  const personal = !d.shared && d.layout !== 'mac'
  const mac = d.layout === 'mac'
  const header = (e: AgendaItem, day: string) => (!d.shared ? atTop(e, day) : e.all_day)
  const first = days[0]
  const pinned =
    !d.shared && !many
      ? dayRows(
          first,
          events.filter((e) => contains(e, first)),
          tasks.filter((t) => t.due === first),
        )
      : undefined
  const grid = useRef<HTMLDivElement>(null)
  const hour = mac || (d.android && many) ? 52 : (many && personal) || d.android ? 64 : 56
  const timed = pinned?.timed ?? events.filter((e) => !header(e, e.starts.slice(0, 10)))
  const bounds = d.android && many ? weekHours(timed, days) : undefined
  const latest = bounds?.end ?? 24
  const earliest =
    personal && pinned
      ? Math.min(
          6,
          ...pinned.timed.map((e) => Math.floor(minutes(e.starts) / 60)),
          first === d.today ? Math.floor(minutes(d.wall) / 60) : 6,
        )
      : (bounds?.first ?? 0)
  const hasPins = days.some(
    (day) => events.some((e) => header(e, day) && contains(e, day)) || tasks.some((t) => t.due === day),
  )
  useLayoutEffect(() => {
    const el = grid.current
    if (!el) return
    const inSight = Math.max(1, Math.floor(el.clientHeight / hour))
    const start =
      many && d.shared
        ? 7
        : mac && many && !days.includes(d.today)
          ? 8
          : openingHour(timed, days, d.wall, inSight, bounds)
    el.scrollTop = hour * Math.max(0, start - earliest)
  }, [first, hour, many, earliest, latest, personal, mac])
  const columns = {
    gridTemplateColumns:
      (many && personal ? '56px' : '52px') + ' repeat(' + days.length + ',minmax(0,1fr))',
  }

  return (
    <div className={'gridPanel card' + (!d.shared ? ' personalHours' : '')}>
      {many && !d.shared && (
        <div className="weekHeader" style={columns}>
          <span />
          {days.map((day) => (
            <button
              key={day}
              className={mac && day !== d.today && weekend(day) ? 'weekend' : undefined}
              data-day={mac ? day : undefined}
              aria-pressed={selected ? selected === day : undefined}
              aria-keyshortcuts={mac ? 'Shift+F10' : undefined}
              onClick={() => pick(day)}
            >
              <span aria-current={day === d.today ? 'date' : undefined}>
                <span className="srOnly">{spokenDate(day)}</span>
                <span aria-hidden>
                  {format(day, { weekday: 'short' })}{' '}
                  {mac || d.android ? <b>{Number(day.slice(-2))}</b> : Number(day.slice(-2))}
                </span>
              </span>
              <WeekWeather day={day} />
            </button>
          ))}
        </div>
      )}
      {pinned
        ? (!!pinned.head.length || !!pinned.todos.length) && (
            <div className="gridHead agendaList pinnedDay">
              <ScheduleRows held={held} row={{ ...pinned, timed: [] }} notes />
            </div>
          )
        : (d.shared || hasPins) && (
            <div className="gridHead" style={columns}>
              <small>{many && d.shared ? '' : 'All day'}</small>
              {days.map((day) => (
                <div key={day}>
                  {many && d.shared && (
                    <button className={day === d.today ? 'current' : ''} onClick={() => pick(day)}>
                      {format(day, { weekday: 'short', day: 'numeric' })}
                    </button>
                  )}
                  {events
                    .filter((e) => header(e, day) && contains(e, day))
                    .map((e) => (
                      <button
                        data-recent={d.added?.id === e.event || undefined}
                        data-arrived={d.arrived?.has(e.event) || undefined}
                        className="mark"
                        key={e.event + e.occurrence}
                        style={!d.shared ? eventTint(e) : colour(e.for_whom[0]?.colour)}
                        onClick={() => {
                          select?.(day)
                          openEvent(d, e)
                        }}
                      >
                        {what(e)}
                      </button>
                    ))}
                  {tasks
                    .filter((t) => t.due === day)
                    .map((t) =>
                      many ? (
                        <button
                          key={t.id}
                          className="tinyTask"
                          data-recent={d.added?.id === t.id || undefined}
                          data-arrived={d.arrived?.has(t.id) || undefined}
                          onClick={() =>
                            d.shared ? d.show('who', { id: t.id }) : d.show('todo', { id: t.id })
                          }
                        >
                          {personal ? <ListChecks aria-hidden /> : '○ '} {t.title}
                        </button>
                      ) : (
                        <TodoRow key={t.id} todo={t} compact />
                      ),
                    )}
                </div>
              ))}
            </div>
          )}
      <div className="gridScroll" ref={grid}>
        <div className="gridBody" style={{ ...columns, height: (latest - earliest) * hour }}>
          <div className="timeRail">
            {mac && days.includes(d.today) && (
              <span
                className="nowPill"
                aria-hidden
                style={{ top: (minutes(d.wall) / 60 - earliest) * hour }}
              >
                {(+d.wall.slice(-5, -3) % 12 || 12) + d.wall.slice(-3)}
              </span>
            )}
            {Array.from({ length: latest - earliest }, (_, i) => (
              <small
                style={{
                  height: hour,
                  visibility:
                    mac && days.includes(d.today) && Math.abs(minutes(d.wall) - (i + earliest) * 60) < 23
                      ? 'hidden'
                      : undefined,
                }}
                key={i}
              >
                {time(String(i + earliest).padStart(2, '0') + ':00')}
              </small>
            ))}
          </div>
          {days.map((day) => {
            const items = events.filter((e) => !header(e, day) && contains(e, day))
            return (
              <div
                className={
                  'hourColumn ' +
                  (day === d.today ? 'current' : many && !d.shared && weekend(day) ? 'weekend' : '')
                }
                key={day}
                style={{ backgroundSize: '100% ' + hour + 'px' }}
              >
                {timeSlots(items, day, hour, personal ? hour / 4 : 32).map(
                  ({ event: e, top, bottom, lane, lanes }) => {
                    const height = personal ? Math.max(16, bottom - top - 2) : bottom - top
                    const note = e.title && e.calendar_notes?.split(/\r?\n/)[0]
                    return (
                      <button
                        data-recent={d.added?.id === e.event || undefined}
                        data-arrived={d.arrived?.has(e.event) || undefined}
                        key={e.event + e.occurrence}
                        data-origin={'event:' + e.event}
                        className={'timeBlock mark' + (personal && !e.calendar ? ' owned' : '')}
                        style={{
                          ...(!d.shared ? eventTint(e) : colour(e.for_whom[0]?.colour)),
                          top: top - earliest * hour,
                          height,
                          width: 100 / lanes + '%',
                          left: (lane * 100) / lanes + '%',
                        }}
                        onClick={() => {
                          select?.(day)
                          openEvent(d, e)
                        }}
                      >
                        {!d.shared && <EventRule event={e} />}
                        <strong>{what(e)}</strong>
                        <small className={!d.shared && height < 42 ? 'srOnly' : undefined}>
                          {d.android && many ? time(e.starts) : when(e)}
                        </small>
                        {!d.shared && note && ((!mac && !d.android) || !many) && (
                          <small className={height < 42 ? 'srOnly' : undefined}>{note}</small>
                        )}
                        {!personal && !many && e.place && <small>{e.place}</small>}
                      </button>
                    )
                  },
                )}
                {day === d.today &&
                  minutes(d.wall) >= earliest * 60 &&
                  minutes(d.wall) < latest * 60 && (
                    <div
                      className="timeLine"
                      style={{ top: (minutes(d.wall) / 60 - earliest) * hour }}
                    />
                  )}
              </div>
            )
          })}
        </div>
      </div>
    </div>
  )
}
