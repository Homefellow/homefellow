import type { Args } from './contracts'
import { decode, rowId } from './decode'
import { layer } from './sheets'
import { plannerView, type PlannerView } from './destinations'
import { AndroidPlannerDay, AndroidMonthDate, AndroidPlannerTools } from './androidPlanner'
import { MonthCell, WeekRows, weekTitle, ComingUp, spokenDate, EventRule } from './calendarRows'
import { TimeGrid } from './calendarHours'
import { MacCalendarColumn, MacMonthCell, MacEmptyDay } from './calendarMac'
import { useCalendarPaging } from './swipe'
import { minutes, editorRule, encodeRule, eventPatterns, repeatText, monthLabels } from './planner'
import { DateChoice, EventDay } from './eventDay'
import { EventParticipants, PersonalText } from './personalFields'
import { FrameBar, FrameClock } from './frameDisplay'
import { readAgenda, due, what, when, pendingTodo } from './todayReading'
import { EventRow, TodoRow, useHeldTasks } from './dayRows'
import { CodePad } from './pad'
import { useState, useEffect, useRef, useLayoutEffect } from 'react'
import {
  CalendarDays,
  List,
  ListChecks,
  ChevronLeft,
  ChevronRight,
  Clock3,
  MapPin,
  Plus,
  Minus,
  Repeat2,
  SlidersHorizontal,
} from 'lucide-react'
import { Back, IconButton, More } from './toolbar'
import { Choice, Field, PeoplePicker, Toggle } from './formControls'
import { Face, colour } from './faces'
import { Filters } from './boardFilters'
import { Message, Row } from './tableRows'
import { Sheet } from './actionSheet'
import { useDevice } from './deviceContext'
import { showsInspector } from './screenPlacement'
import { usePageState } from './pageState'

import { Agenda, ScheduleRows } from './agenda'
import { CalendarNotes } from './calendarNotes'
import { firstReach, lastReach, dayRows, coveringDay as contains } from './schedule'
import { format, plus, dayDate, month, week, time } from './date'
import { Refusal } from './core'
import type { AgendaItem } from './todayReading'
import { draftChanges } from './changes'
import { bookingFor } from './todoActions'
import { eventDelivery } from './eventActions'

function Shifts({
  day,
  change,
  step,
}: {
  day: string
  change: (day: string) => void
  step: 'day' | 'month' | 'week'
}) {
  const d = useDevice()
  const personal = !d.shared && d.layout !== 'mac'
  const current =
    step === 'month'
      ? month(day, 0) === month(d.today, 0)
      : step === 'week'
        ? week(day, d.household.week_starts === 'monday') ===
          week(d.today, d.household.week_starts === 'monday')
        : day === d.today
  const shift = (n: number) =>
    change(step === 'month' ? month(day, n) : plus(day, step === 'week' ? 7 * n : n))
  return (
    <div className="line shifts">
      <IconButton icon={ChevronLeft} label={'Previous ' + step} onClick={() => shift(-1)} />
      {(!personal || !current) && (
        <button disabled={d.layout === 'mac' && current} onClick={() => change(d.today)}>
          {!d.shared && step !== 'day' ? 'This ' + step : 'Today'}
        </button>
      )}
      <IconButton icon={ChevronRight} label={'Next ' + step} onClick={() => shift(1)} />
    </div>
  )
}
function FrameMonthEvents({ items, rows }: { items: AgendaItem[]; rows: number }) {
  const ref = useRef<HTMLDivElement>(null)
  const [{ height, line }, measure] = useState({ height: 0, line: 18 })
  useLayoutEffect(() => {
    const node = ref.current!
    const update = () => {
      const height = node.clientHeight,
        line = parseFloat(getComputedStyle(node).lineHeight)
      measure((prev) => (prev.height === height && prev.line === line ? prev : { height, line }))
    }
    update()
    const resize = new ResizeObserver(update)
    resize.observe(node)
    return () => resize.disconnect()
  }, [])
  const labels = items.map(
    (event) => (event.all_day ? '' : time(event.starts).slice(0, -3) + ' ') + what(event),
  )
  const { count, wrap } = monthLabels(labels, rows === 6 ? 2 : 3, height, line)
  const extra = items.length - count
  return (
    <div ref={ref} className="marks">
      {items.slice(0, count).map((event, i) => {
        const tint = event.for_whom[0]?.colour ?? event.calendar?.busy_owner?.colour
        return (
          <div
            className={
              'mark' + (wrap.includes(i) ? ' wrapLabel' : '') + (event.title ? '' : ' busyLabel')
            }
            key={event.event + event.starts}
            style={tint ? colour(tint) : undefined}
          >
            {labels[i]}
          </div>
        )
      })}
      {extra > 0 && (
        <small>{count ? '+' + extra + ' more' : extra + (extra === 1 ? ' event' : ' events')}</small>
      )}
    </div>
  )
}
export function Calendar() {
  const d = useDevice(),
    { route: r, today, shared } = d
  const [chosenView, set] = usePageState<PlannerView>(
    'view',
    (plannerView(r.mode) ? r.mode : undefined) ??
      (plannerView(r.name) ? r.name : d.android || d.layout === 'mac' ? 'week' : 'agenda'),
  )
  const personal = !shared && d.layout !== 'mac'
  const mode =
    chosenView === 'agenda' && !personal
      ? 'week'
      : chosenView === 'day' && r.name !== 'day' && personal
        ? 'agenda'
        : chosenView
  // iPhone and iPad keep independent segment positions. Mac uses one
  // anchor for Day, Week and Month, including after a keyboard move.
  const [positions, remember] = usePageState<Record<string, string>>('dates', {})
  const mac = d.layout === 'mac'
  // Android has one selected date for the grid, the agenda and Add.
  const dateKey = d.android ? 'selected:' + today : mac ? 'anchor' : mode
  const anchor = positions[dateKey] ?? r.date ?? today
  const selected =
    mode === 'agenda' && !d.android
      ? today
      : mac && mode === 'month'
        ? positions.monthChoice?.slice(0, 7) === anchor.slice(0, 7)
          ? positions.monthChoice
          : anchor.slice(0, 7) === today.slice(0, 7)
            ? today
            : month(anchor, 0)
        : anchor
  const choose = (date: string) =>
    remember({ ...positions, [dateKey]: date, ...(mac && mode === 'month' ? { monthChoice: '' } : {}) })
  const [limit, extend] = usePageState('reach', r.later ? lastReach : firstReach)
  const [agendaDay, selectAgendaDay] = usePageState('agendaDay:' + today, '')
  const [filters, showFilters] = usePageState('filters', !!d.filter)
  // Only follow an addition made while this calendar was open. A saved
  // event's toast can still be visible when the user opens a different day.
  const previousAdd = useRef(d.added)
  useEffect(() => {
    if (d.added === previousAdd.current) return
    previousAdd.current = d.added
    if (!d.added?.day) return
    if (mode === 'agenda') {
      if (d.added.day > plus(today, limit)) extend(lastReach)
    } else if (mac && mode === 'month')
      remember({ ...positions, anchor: d.added.day, monthChoice: d.added.day })
    else choose(d.added.day)
  }, [d.added])
  const [asList, toggleList] = usePageState('asList', !!r.asList)
  const detail = r.name === 'day' && personal
  const weekStart = d.household.week_starts === 'monday'
  function changePeriod(date: string) {
    if (d.android && mode === 'week') {
      const first = week(date, weekStart)
      choose(first === week(today, weekStart) ? today : first)
      return
    }
    choose(!shared && mode === 'month' && month(date, 0) === month(today, 0) ? today : date)
  }
  const stepBy = (n: number) =>
    changePeriod(mode === 'month' ? month(selected, n) : plus(selected, n * (mode === 'day' ? 1 : 7)))
  const paging = useCalendarPaging(personal && mode !== 'agenda', stepBy)
  useEffect(() => {
    d.pageKeys.set(r, (key) => {
      if (mode !== 'agenda' && (key === 'arrowleft' || key === 'arrowright')) {
        const n = key === 'arrowleft' ? -1 : 1
        stepBy(n)
        return true
      }
      if (key === 't' && d.layout === 'mac') {
        choose(today)
        return true
      }
      return false
    })
    return () => {
      d.pageKeys.delete(r)
    }
  }, [r, mode, selected, today, d.layout])
  // The inspector and rail can take a third of a tablet. Measure the
  // calendar's own pane when choosing rows or the hours grid.
  const root = useRef<HTMLDivElement>(null)
  const [room, measure] = useState({ width: 0, height: 0 })
  useLayoutEffect(() => {
    const pane = root.current?.closest('.content')
    if (shared || !pane) return
    const update = () => measure({ width: pane.clientWidth, height: pane.clientHeight })
    update()
    const observer = new ResizeObserver(update)
    observer.observe(pane)
    return () => observer.disconnect()
  }, [shared, personal])
  const grid =
    d.android &&
    d.layout === 'tablet' &&
    !d.largeType &&
    d.pageWidth >= 560 &&
    room.height >= 450 &&
    !detail
  const supporting = grid && d.width >= 840 && d.pageWidth >= 920
  const dayBesideGrid = supporting && !showsInspector(d)
  const wide = d.android
    ? grid
    : personal
      ? !d.largeType && room.width >= (detail ? 940 : 910) && room.height >= 390
      : d.wide
  const compact = personal && !wide && (mode === 'week' || mode === 'month')
  const start =
    mode === 'agenda'
      ? today
      : mode === 'month'
        ? week(month(selected, 0), weekStart)
        : mode === 'week'
          ? week(selected, weekStart)
          : selected
  const days = Array.from(
    { length: mode === 'month' ? 42 : mode === 'week' ? 7 : mode === 'day' ? 1 : 0 },
    (_, i) => plus(start, i),
  )
  const {
    items: events,
    cutShort,
    missing,
  } = readAgenda(d, start, mode === 'agenda' ? limit + 1 : days.length + 7)
  const selectedEvents =
    dayBesideGrid && mode === 'agenda' && (selected < today || plus(selected, 6) > plus(today, limit))
      ? readAgenda(d, selected, 7).items
      : events
  const visible = shared && !d.settings.todos ? [] : due(d)
  const open = visible.filter((t) => pendingTodo(t) && (!personal || (!t.target && !t.stopped)))
  const held = useHeldTasks(open, (t) => visible.some((v) => v.id === t.id))
  const tasks = held.todos
  const emptyDay =
    (detail || (mac && mode === 'day')) &&
    !events.some((e) => contains(e, selected)) &&
    !tasks.some((t) => t.due === selected)
  const add = !shared || d.settings.events_edit !== 'off'
  function openDay(day: string) {
    if (d.android) choose(day)
    if (!mac) return d.push('day', { date: day })
    remember({ ...positions, anchor: day })
    set('day')
  }
  function pick(day: string) {
    if (mac) {
      if (mode === 'month' && day !== selected) remember({ ...positions, monthChoice: day })
      else openDay(day)
      return
    }
    choose(day)
    if (supporting) {
      if (showsInspector(d)) d.close()
      return
    }
    if (!grid && !shared && mode === 'month' && day !== selected) return
    d.push('day', { date: day })
  }
  function dateMenu(e: React.MouseEvent | React.KeyboardEvent) {
    if (!mac || !(e.target instanceof Element)) return
    const button = e.target.closest<HTMLButtonElement>('button[data-day]')
    const day = button?.dataset.day
    if (!button || !day) return
    e.preventDefault()
    button.focus({ preventScroll: true })
    d.show('dayAdd', { day, open: () => openDay(day) })
  }
  function name(day: string) {
    return day === today
      ? 'Today'
      : day === plus(today, 1)
        ? 'Tomorrow'
        : format(day, { weekday: 'long', month: 'long', day: 'numeric' })
  }
  const dayToAdd = (day: string) =>
    'Add to ' +
    (day === today ? 'today' : day === plus(today, 1) ? 'tomorrow' : format(day, { weekday: 'long' }))
  function list(day: string, expand = false) {
    const items = events.filter((e) => contains(e, day)),
      todos = tasks.filter((t) => t.due === day)
    if (personal)
      return (
        <div className="agendaDay" key={day}>
          <h2 className="chosenDay">{name(day)}</h2>
          <ScheduleRows row={dayRows(day, items, todos)} held={held} />
          <button className="addHere" onClick={() => d.show('newEvent', { day })}>
            <Plus />
            {dayToAdd(day)}
          </button>
        </div>
      )
    if (!expand && day !== selected && !items.length && !todos.length) return null
    return (
      <div className="agendaDay" key={day}>
        <button className="dayLink" onClick={() => d.push('day', { date: day })}>
          <h2 className="sectionTitle">{name(day)}</h2>
          <ChevronRight />
        </button>
        {todos.map((t) => (
          <TodoRow key={t.id} todo={t} compact />
        ))}
        {items.map((e) => (
          <EventRow key={e.event + e.occurrence} item={e} quiet />
        ))}
        {!todos.length && !items.length && <Message>Nothing scheduled.</Message>}
        {expand && add && (
          <button className="muted" onClick={() => d.show('newEvent', { day })}>
            <Plus />
            Add an event
          </button>
        )}
      </div>
    )
  }
  const title =
    mode === 'agenda'
      ? 'Agenda'
      : mode === 'day'
        ? d.layout === 'mac'
          ? format(selected, { weekday: 'long', month: 'long', day: 'numeric' })
          : name(selected)
        : !shared && mode === 'week'
          ? weekTitle(days)
          : format(selected, { month: 'long', year: 'numeric' })
  const addDay = mac && mode === 'week' && days.includes(today) ? today : selected
  function summary() {
    const range =
      mode === 'month' ? days.filter((day) => day.slice(0, 7) === selected.slice(0, 7)) : days
    const count = new Set(
      events
        .filter((e) => range.some((day) => contains(e, day)))
        .map((e) => e.event + '|' + (e.occurrence ?? '')),
    ).size
    const due = new Set(tasks.filter((t) => t.due && range.includes(t.due)).map((t) => t.id)).size
    return (
      [
        count ? count + (count === 1 ? ' event' : ' events') : '',
        due ? due + (due === 1 ? ' to-do' : ' to-dos') : '',
      ]
        .filter(Boolean)
        .join(' · ') || 'Nothing on the calendar'
    )
  }
  const heading = mode !== 'agenda' && (
    <div className="calTitle line">
      {mac ? (
        <div className="grow macPeriod">
          <h1>{title}</h1>
          <small>{summary()}</small>
        </div>
      ) : (
        <h1 className="grow">{title}</h1>
      )}
      <Shifts day={selected} change={changePeriod} step={mode} />
    </div>
  )
  const sixWeeks = mode === 'month' && days[35].slice(0, 7) === selected.slice(0, 7)
  const monthGrid = mode === 'month' && (
    <section
      className={
        'monthGrid' +
        (shared || compact ? '' : ' card') +
        (personal ? ' personalMonth' : mac ? ' macMonth' : '') +
        (wide ? ' roomy' : '')
      }
    >
      {days.slice(0, 7).map((day) => (
        <span className="weekday" key={day}>
          {format(day, { weekday: wide && !personal ? 'short' : 'narrow' })}
        </span>
      ))}
      {days.slice(0, sixWeeks ? 42 : 35).map((day) => {
        const items = events.filter((e) => contains(e, day))
        const todos = tasks.filter((t) => t.due === day)
        if (mac)
          return (
            <MacMonthCell
              key={day}
              day={day}
              selected={selected}
              pick={pick}
              events={items}
              tasks={todos}
            />
          )
        if (grid)
          return (
            <AndroidMonthDate
              key={day}
              day={day}
              selected={selected}
              pick={pick}
              select={choose}
              events={items}
              tasks={todos}
              titled={d.pageWidth - (supporting ? 360 : 0) - 48 >= 644}
            />
          )
        if (personal)
          return (
            <MonthCell
              key={day}
              day={day}
              selected={selected}
              pick={pick}
              events={items}
              tasks={todos}
              wide={wide}
            />
          )
        return (
          <button
            key={day}
            aria-current={day === today ? 'date' : undefined}
            aria-pressed={day === selected}
            className={
              (day === today ? 'current ' : '') +
              (day.slice(0, 7) !== selected.slice(0, 7) ? 'outside' : '')
            }
            onClick={() => pick(day)}
          >
            <span className="srOnly">
              {format(day, { weekday: 'long' })}, {format(day, { month: 'long' })}{' '}
            </span>
            <span>{Number(day.slice(8))}</span>
            {shared ? (
              items.length > 0 && <FrameMonthEvents items={items} rows={sixWeeks ? 6 : 5} />
            ) : (
              <div className="marks">
                {[...items, ...todos].slice(0, wide ? 3 : 4).map((e, i) => (
                  <div
                    className="mark"
                    key={i}
                    style={colour('for_whom' in e ? e.for_whom[0]?.colour : d.entity(e.who)?.colour)}
                  >
                    {what(e)}
                  </div>
                ))}
              </div>
            )}
          </button>
        )
      })}
    </section>
  )
  if (shared && mode === 'month')
    return (
      <div className="frameCalendar stack">
        <FrameBar
          title={format(
            selected,
            selected.slice(0, 4) === today.slice(0, 4)
              ? { month: 'long' }
              : { month: 'long', year: 'numeric' },
          )}
        />
        <div className="card frameMonth stack">
          <div className="line monthTools">
            <Shifts step="month" day={selected} change={choose} />
            <div className="grow line monthFaces">
              {d.family
                .filter((p) => p.entity_type === 'person' || p.id === d.filter)
                .map((person) => (
                  <button
                    key={person.id}
                    aria-label={person.name}
                    aria-pressed={person.id === d.filter}
                    onClick={() => d.setFilter(person.id === d.filter ? '' : person.id)}
                  >
                    <Face who={person} size={38} />
                  </button>
                ))}
            </div>
            {add && (
              <button
                className="solid"
                aria-label="Add event"
                onClick={() => d.show('newEvent', { day: selected })}
              >
                <Plus />
                Add event
              </button>
            )}
          </div>
          {monthGrid}
        </div>
      </div>
    )
  return (
    <div
      ref={root}
      className={
        'calendar stack ' +
        mode +
        (compact ? ' compactCalendar' : '') +
        (personal && wide ? ' roomy' : '') +
        (dayBesideGrid ? ' withPlannerDay' : '')
      }
      {...paging}
      onContextMenu={dateMenu}
      onKeyDown={(e) => {
        if (e.key === 'ContextMenu' || (e.shiftKey && e.key === 'F10')) dateMenu(e)
      }}
    >
      {detail ? (
        <div className="dayTools calTitle line">
          <Back />
          <h1 className="grow" aria-label={spokenDate(selected)}>
            {room.width < 600
              ? format(selected, { weekday: 'short', day: 'numeric', month: 'short' })
              : spokenDate(selected)}
          </h1>
          {d.android && (
            <div className="line dayStep">
              <IconButton label="Previous day" icon={ChevronLeft} onClick={() => stepBy(-1)} />
              <IconButton label="Next day" icon={ChevronRight} onClick={() => stepBy(1)} />
            </div>
          )}
          <div className="line pill">
            <IconButton
              label="Day options"
              icon={CalendarDays}
              onClick={() => d.show('dayMenu', { asList, toggleList, selected, choose })}
            />
            <IconButton
              label={'Add to ' + format(selected, { weekday: 'long' })}
              icon={Plus}
              onClick={() => d.show('dayAdd', { day: selected })}
            />
          </div>
        </div>
      ) : (
        <>
          {d.android ? (
            <AndroidPlannerTools
              title={mode === 'week' && days.includes(today) ? 'This week' : title}
              grid={grid}
              mode={mode}
              selected={selected}
              select={(next) => {
                if (showsInspector(d)) d.close()
                if (next === 'day') openDay(selected)
                else set(next)
              }}
              today={() => {
                if (showsInspector(d)) d.close()
                choose(today)
                root.current?.querySelector('.personalAgenda')?.scrollTo(0, 0)
              }}
              move={(n) => {
                if (showsInspector(d)) d.close()
                stepBy(n)
              }}
              filters={filters}
              toggleFilters={() => {
                if (filters) d.setFilter('')
                showFilters(!filters)
              }}
            />
          ) : (
            <div className="calTools line">
              {shared && <FrameClock />}
              {personal && r.name !== 'day' && (
                <IconButton
                  label="To-dos"
                  icon={ListChecks}
                  className="pill plannerTodos"
                  onClick={() => d.push('todos')}
                />
              )}
              {r.name === 'day' && !mac && <Back />}
              {(r.name !== 'day' || mac) && !shared && (
                <div className="segments">
                  {(d.layout === 'mac'
                    ? (['day', 'week', 'month'] as const)
                    : (['agenda', 'week', 'month'] as const)
                  ).map((k) => (
                    <button key={k} aria-pressed={mode === k} onClick={() => set(k)}>
                      {k[0].toUpperCase() + k.slice(1)}
                    </button>
                  ))}
                </div>
              )}
              <div className="grow" />
              <IconButton
                className={filters ? 'sun' : 'pill'}
                label="Filter calendar"
                icon={SlidersHorizontal}
                onClick={() => {
                  if (filters) d.setFilter('')
                  showFilters(!filters)
                }}
              />
              {add && (
                <IconButton
                  className="pill addDate"
                  label={
                    mac
                      ? 'Add to ' + format(addDay, { weekday: 'long' })
                      : personal
                        ? 'Add'
                        : 'Add event'
                  }
                  icon={Plus}
                  onClick={() => {
                    if (mac) return d.show('dayAdd', { day: addDay })
                    if (!personal) return d.show('newEvent', { day: selected })
                    const day =
                      mode === 'agenda' && !wide && agendaDay
                        ? agendaDay
                        : mode === 'month'
                          ? selected
                          : mode === 'week' && !days.includes(today)
                            ? start
                            : undefined
                    d.show('dayAdd', { day })
                  }}
                />
              )}
            </div>
          )}
          {filters && <Filters />}
          {!grid && mode !== 'agenda' && !compact && heading}
        </>
      )}
      {detail && personal ? (
        <div className="calPanels personalDay">
          {emptyDay ? (
            <section className="card emptyDay stack" key={selected}>
              <p className="muted">Nothing on {format(selected, { weekday: 'long' })}.</p>
              <button className="solid" onClick={() => d.show('newEvent', { day: selected })}>
                {dayToAdd(selected)}
              </button>
            </section>
          ) : asList || d.largeType ? (
            <section className="card agendaList dayAsList" key={selected}>
              <h2>{spokenDate(selected)}</h2>
              <ScheduleRows
                row={dayRows(
                  selected,
                  events.filter((e) => contains(e, selected)),
                  tasks.filter((t) => t.due === selected),
                )}
                held={held}
                notes
              />
            </section>
          ) : (
            <TimeGrid days={days} held={held} tasks={tasks} events={events} pick={pick} />
          )}
          {wide && <ComingUp selected={selected} events={events} tasks={tasks} />}
        </div>
      ) : mode === 'agenda' ? (
        <Agenda
          compact={!wide}
          chosen={d.android ? selected : agendaDay || today}
          choose={d.android ? choose : selectAgendaDay}
          items={events}
          held={held}
          limit={limit}
          extend={extend}
          start={start}
          cutShort={cutShort}
          missing={missing}
        />
      ) : compact ? (
        <section key={mode} className="card calendarPaper">
          {heading}
          {mode === 'week' ? (
            <WeekRows days={days} events={events} tasks={tasks} pick={pick} />
          ) : (
            <>
              {monthGrid}
              <section className="agendaList chosenDate">{list(selected, true)}</section>
            </>
          )}
        </section>
      ) : mode === 'month' ? (
        <div className="calPanels">
          {monthGrid}
          {mac ? (
            <MacCalendarColumn
              selected={selected}
              events={events}
              tasks={tasks}
              held={held}
              open={openDay}
              includeSelected
            />
          ) : grid ? null : personal ? (
            <ComingUp selected={selected} events={events} tasks={tasks} includeSelected />
          ) : (
            <section className="card agendaList">
              {list(selected, true)}
              {wide &&
                days
                  .filter((day) => day > selected)
                  .slice(0, 7)
                  .map((day) => list(day))}
            </section>
          )}
        </div>
      ) : (
        <div className="calPanels">
          {emptyDay ? (
            <MacEmptyDay day={selected}>
              <TimeGrid days={days} held={held} tasks={tasks} events={events} pick={pick} />
            </MacEmptyDay>
          ) : (
            <TimeGrid
              days={days}
              held={held}
              tasks={grid ? [] : tasks}
              events={events}
              pick={pick}
              selected={grid ? selected : undefined}
              select={grid ? choose : undefined}
            />
          )}
          {mac && room.width >= 900 && mode === 'day' && (
            <MacCalendarColumn
              selected={selected}
              events={events}
              tasks={tasks}
              held={held}
              open={openDay}
            />
          )}
          {shared && wide && mode === 'day' && (
            <section className="card agendaList">
              <h2>Coming up</h2>
              {Array.from({ length: 7 }, (_, i) => list(plus(selected, i + 1)))}
            </section>
          )}
        </div>
      )}
      {dayBesideGrid && (
        <AndroidPlannerDay selected={selected} events={selectedEvents} tasks={tasks} held={held} />
      )}
    </div>
  )
}
export function DayMenu() {
  const d = useDevice(),
    s = layer(d.sheet, 'dayMenu', 'dayAdd')
  const change = (n: number) => {
    if (s.name !== 'dayMenu') return
    s.choose(plus(s.selected, n))
    d.close()
  }
  const create = (name: 'newTodo' | 'newEvent') => d.show(name, { day: s.day })
  const weekday = s.open && s.day ? format(s.day, { weekday: 'long' }) : ''
  const on = weekday ? ' on ' + weekday : ''
  return (
    <Sheet title={s.name === 'dayMenu' ? 'Day options' : 'Add'}>
      <section className="card">
        {s.name === 'dayMenu' ? (
          <>
            {!d.largeType && (
              <Row
                title={s.asList ? 'Show hours' : 'Show as list'}
                icon={s.asList ? <Clock3 /> : <List />}
                onClick={() => {
                  s.toggleList(!s.asList)
                  d.close()
                }}
              />
            )}
            <Row title="Previous day" icon={<ChevronLeft />} onClick={() => change(-1)} />
            <Row title="Next day" icon={<ChevronRight />} onClick={() => change(1)} />
          </>
        ) : (
          <>
            {s.open && (
              <Row
                title={'Open ' + weekday}
                icon={<CalendarDays />}
                onClick={() => {
                  d.close()
                  s.open?.()
                }}
              />
            )}
            <Row title={'New event' + on} icon={<CalendarDays />} onClick={() => create('newEvent')} />
            <Row title={'New to-do' + on} icon={<ListChecks />} onClick={() => create('newTodo')} />
          </>
        )}
      </section>
    </Sheet>
  )
}
function longDate(value: string) {
  return format(value, { weekday: 'long', month: 'long', day: 'numeric' })
}

export function eventWhen(item: AgendaItem) {
  const day = item.starts.slice(0, 10)
  const end = item.all_day ? plus(item.ends, -1) : item.ends.slice(0, 10)
  if (end === day) return longDate(day) + ', ' + when(item)
  if (item.all_day) return longDate(day) + ' through ' + longDate(end) + ', all day'
  return longDate(day) + ', ' + time(item.starts) + ' to ' + longDate(end) + ', ' + time(item.ends)
}

function findEvent(d: ReturnType<typeof useDevice>, event: string, occurrence?: string | null) {
  try {
    const view = d.read('event', { event, occurrence }).event
    if (view?.item && !view.item.gone && view.item.status !== 'gone_from_its_calendar') return view
  } catch (error) {
    if (!(error instanceof Refusal) || !['not_there', 'not_a_repeating_event'].includes(error.code))
      throw error
  }
}

export function EventDetail() {
  const d = useDevice(),
    { id: event, occurrence } = d.sheet!
  const view = event && findEvent(d, event, occurrence)
  if (!view)
    return (
      <Sheet title="Event">
        <Message>This event is no longer here.</Message>
      </Sheet>
    )
  const e = view.item
  const busy = !e.title
  const editable = !busy && view.own && (!d.shared || (d.settings.events_edit !== 'off' && !e.repeats))
  const origin = e.calendar
  const calendar =
    !busy && origin && !d.shared
      ? d.read('calendars').calendars.find((c) => c.id === origin.id)
      : undefined
  const source =
    calendar?.sent_here && view.can_change ? d.read('example_event', { event }).source : undefined
  const sender =
    calendar &&
    !calendar.sender_removed &&
    d.read('devices').devices.find((v) => v.device === calendar.sent_by)?.name
  const linked =
    busy || (d.shared && !d.settings.todos)
      ? []
      : d.read('event_todos', { event, occurrence, today: d.today }).todos
  const provenance =
    !busy && e.note && !d.shared
      ? d.read('who_set', { table: 'event', row: event, column: 'note' }).set_by
      : null
  const author = provenance?.by?.name || d.entity(provenance?.by?.entity)?.name
  const noteBy = author && author + (provenance?.on ? ', ' + format(provenance.on) : '')
  const addBefore = () => d.show('newTodo', { event, occurrence, sourceEvent: e })
  const editNote = () => d.show('eventNote', { event: e })
  if (d.sheet!.name === 'eventMenu' && !d.shared && !busy)
    return (
      <Sheet title="Event options">
        <section className="card">
          <Row title="Add a to-do before this" icon={<Plus />} onClick={addBefore} />
          <Row title={e.note ? 'Edit note' : 'Add a note'} icon={<Plus />} onClick={editNote} />
        </section>
      </Sheet>
    )
  return (
    <Sheet
      title="Event"
      trailing={
        <>
          {!busy && !d.shared && d.wide && (
            <More onClick={() => d.show('eventMenu', { id: event, occurrence })} />
          )}
          {(editable || source) && (
            <button
              type="button"
              aria-label={source ? 'Edit in ' + source.name : undefined}
              onClick={() => d.show('editEvent', { event: e, source })}
            >
              Edit
            </button>
          )}
        </>
      }
    >
      <div className="detailSummary">
        {!busy && e.calendar && (
          <small className="line">
            <i className="eventDot" style={{ backgroundColor: e.calendar.colour ?? undefined }} />
            {e.calendar.name}
          </small>
        )}
        <div className="eventHeading">
          {!busy && <EventRule event={e} />}
          <h1>{what(e)}</h1>
        </div>
        <p>{eventWhen(e)}</p>
        {!busy && e.place && (
          <div className="line">
            <span className="grow muted">{e.place}</span>
            {!d.shared && (
              <button
                type="button"
                className="directions"
                onClick={() =>
                  d.show('localAction', { label: 'Directions', detail: e.place ?? undefined })
                }
              >
                <MapPin size={16} />
                Directions
              </button>
            )}
          </div>
        )}
        {!busy && e.calendar_notes && (
          <CalendarNotes text={e.calendar_notes} cut={e.calendar_notes_cut} shared={d.shared} />
        )}
        {!busy && e.repeats && (
          <small className="line">
            <Repeat2 size={16} />
            {repeatText(e.repeat_rule)}
          </small>
        )}
      </div>
      {!busy && (
        <>
          <section className="detailGroup">
            <h2 className="sectionTitle">Who’s it for?</h2>
            {e.for_whom_from_calendar && <small>From the calendar</small>}
            <Row
              onClick={d.shared ? undefined : () => d.show('eventPeople', { event: e })}
              title={
                <span className="wrap">
                  {e.for_whom.length
                    ? e.for_whom.map((p) => (
                        <span key={p.entity} className="line">
                          <Face who={d.entity(p.entity)} size={30} />
                          {p.name}
                        </span>
                      ))
                    : 'Nobody yet'}
                </span>
              }
            />
          </section>
          {(!d.shared || linked.length > 0) && (
            <section className="detailGroup">
              <h2 className="sectionTitle">To-dos for this</h2>
              {linked.map((t) => (
                <TodoRow key={t.id} todo={t} />
              ))}
              {!d.shared && (
                <Row title="Add a to-do before this" arrow={false} icon={<Plus />} onClick={addBefore} />
              )}
            </section>
          )}
          {(!d.shared || e.note) && (
            <section className="detailGroup">
              <h2 className="sectionTitle">Note</h2>
              <Row
                title={e.note || 'Add a note'}
                icon={!e.note ? <Plus /> : undefined}
                note={noteBy}
                arrow={false}
                className="eventNote"
                onClick={d.shared ? undefined : editNote}
              />
            </section>
          )}
          <small className="detailSource">
            {e.calendar
              ? 'From the ' + e.calendar.name + ' calendar, a local example.'
              : 'Kept in Homefellow.'}
            {calendar?.sent_here
              ? ' This device keeps it up to date.'
              : sender
                ? ' ' +
                  sender +
                  ' keeps it up to date. To change the calendar event, use ' +
                  sender +
                  '.'
                : calendar?.sender_removed
                  ? ' Choose another sender in Connected calendars.'
                  : ''}
            {view.added_by?.name && ' Added by ' + view.added_by.name + '.'}
          </small>
          {editable && (
            <button type="button" className="danger" onClick={() => d.show('removeEvent', { event: e })}>
              Remove event
            </button>
          )}
        </>
      )}
    </Sheet>
  )
}

const changedEvent = 'This event changed. Reopen it to review the latest version before trying again.'
function annotations(e: AgendaItem) {
  return { note: e.note ?? null, for: e.for_whom.map((p) => p.entity) }
}

// Calendar text belongs to its source. These two fields belong to the household
// even for an imported event. Change only the field the person opened.
export function EventAnnotation() {
  const d = useDevice()
  const { name, event: e } = layer(d.sheet, 'eventNote', 'eventPeople')
  const event = e.event
  const [note, change] = useState<string>(e.note || '')
  const [ids, pick] = useState<string[]>(e.for_whom.map((p) => p.entity))
  const writing = name === 'eventNote'
  const view = findEvent(d, event, e.occurrence)
  if (!view?.item.title || d.shared)
    return (
      <Sheet title="Event">
        <Message>This event is no longer available.</Message>
      </Sheet>
    )
  const { item: current, edit_revision: revision } = view
  const changed = writing
    ? note.trim() !== (e.note || '')
    : ids.length !== e.for_whom.length || e.for_whom.some((p) => !ids.includes(p.entity))
  const save = () => {
    if (!changed) return d.close()
    const edit = draftChanges(
      annotations(e),
      writing ? { note: note.trim() || null } : { for: ids },
      annotations(current),
    )
    if (!edit) return d.alert(changedEvent)
    if (!Object.keys(edit).length) return d.close()
    const result = writing
      ? d.write('set_event_note', { event, revision, note: note.trim() || undefined }, 'Note saved')
      : d.write('set_event_whom', { event, revision, for: ids }, 'Saved')
    if (result) d.close()
  }
  return (
    <Sheet
      title={writing ? 'Note' : 'Who’s it for?'}
      submit={save}
      discard={changed ? 'Discard changes to this event?' : undefined}
    >
      {e.repeats && <small>Changes apply to the whole series.</small>}
      {writing ? (
        <Field label="Note" type="textarea" value={note} change={change} focus />
      ) : (
        <PeoplePicker
          label={e.title ?? undefined}
          people={d.entities.filter((p) => !p.left)}
          selected={ids}
          change={pick}
        />
      )}
      {!writing && e.for_whom.length > 0 && (
        <div className="card">
          {e.for_whom.map(
            (p) =>
              d.entity(p.entity) && (
                <Row
                  key={p.entity}
                  title={'Open ' + p.name}
                  icon={<Face who={d.entity(p.entity)} />}
                  onClick={() => d.push('entity', { id: p.entity })}
                />
              ),
          )}
        </div>
      )}
    </Sheet>
  )
}
function FrameTime({
  label,
  value,
  change,
}: {
  label: string
  value: string
  change: (v: string) => void
}) {
  function shift(delta: number) {
    const next = Math.min(23 * 60 + 45, Math.max(0, minutes(value || '09:00') + delta))
    change(String(Math.floor(next / 60)).padStart(2, '0') + ':' + String(next % 60).padStart(2, '0'))
  }
  return (
    <div className="line frameTime">
      <strong className="grow">{label}</strong>
      <button
        type="button"
        className="icon"
        disabled={value === '00:00'}
        aria-label={label.slice(0, -1) + ' 15 minutes earlier'}
        onClick={() => shift(-15)}
      >
        <Minus />
      </button>
      <input
        aria-label={label}
        type="time"
        value={value}
        onChange={(event) => change(event.target.value)}
      />
      <button
        type="button"
        className="icon"
        disabled={value >= '23:45'}
        aria-label={label.slice(0, -1) + ' 15 minutes later'}
        onClick={() => shift(15)}
      >
        <Plus />
      </button>
    </div>
  )
}
function hourMinute(value: number) {
  return String(Math.floor(value / 60)).padStart(2, '0') + ':' + String(value % 60).padStart(2, '0')
}
const fiveMinuteSteps = Array.from({ length: 288 }, (_, n) => hourMinute(n * 5))

function MacTimeMenu({
  label,
  value,
  change,
}: {
  label: string
  value: string
  change: (v: string) => void
}) {
  // Existing appointments may have times off the usual five-minute steps.
  const [initial] = useState(value)
  const options = [...new Set([...fiveMinuteSteps, initial, value])].sort()
  return (
    <label className="line">
      <span>{label}</span>
      <select aria-label={label} value={value} onChange={(e) => change(e.target.value)}>
        {options.map((v) => (
          <option value={v} key={v}>
            {time(v)}
          </option>
        ))}
      </select>
    </label>
  )
}

function eventSource(d: ReturnType<typeof useDevice>, e: AgendaItem) {
  return d.shared ? e : (d.read('events').events.find((x) => x.id === e.event) ?? e)
}
type EventSource = ReturnType<typeof eventSource>
function sourceZone(e?: EventSource) {
  return e && 'time_zone' in e ? e.time_zone : undefined
}
function scheduleKey(e: EventSource) {
  return JSON.stringify([e.starts, e.ends, e.all_day, sourceZone(e), e.repeats])
}

export function EventForm() {
  const d = useDevice(),
    s = layer(d.sheet, 'newEvent', 'editEvent', 'removeEvent'),
    e = s.event,
    calendarSource = s.source
  const mac = d.layout === 'mac'
  const [opening] = useState<EventSource | undefined>(() => e && (s.opening ?? eventSource(d, e)))
  const [original] = useState<EventSource | undefined>(() => {
    if (!e || d.shared) return e
    const source = opening
    if (!source || source.all_day || sourceZone(source) === d.household.time_zone) return source ?? e
    // The saved start belongs to the event's original zone. Ask the same
    // Rust projection as the agenda for the first occurrence in household
    // time. Keep the source rule and leave times untouched on a rename.
    const first = d.read('event', { event: e.event }).event?.item
    if (!first) return source
    return { ...source, starts: first.starts, ends: first.ends, time_zone: d.household.time_zone }
  })
  const start = original?.starts || s.day || d.today
  const [title, setTitle] = useState<string>(original?.title || s.title || '')
  const [on, setDay] = useState<string>(start.slice(0, 10))
  // End holds the additional calendar days, excluding a midnight crossed by
  // the clock. Moving an overnight event back to morning must not add a day.
  const [end, setEnd] = useState<string>(() => {
    if (!original?.ends || !original.starts) return on
    const last = original.ends.slice(0, 10)
    const wraps = original.all_day || original.ends.slice(11) <= original.starts.slice(11)
    return wraps && last > on ? plus(last, -1) : last
  })
  const [firstHour] = useState(() => (d.shared ? 9 : Math.min(23, Number(d.wall.slice(11, 13)) + 1)))
  const wholeHour = (h: number) => String(h % 24).padStart(2, '0') + ':00'
  const [from, setFrom] = useState<string>(original?.starts?.slice(11) || wholeHour(firstHour))
  const [to, setTo] = useState<string>(original?.ends?.slice(11) || wholeHour(firstHour + 1))
  const [all, allDay] = useState<boolean>(!!original?.all_day)
  const [place, setPlace] = useState<string>(original?.place || '')
  const [note, setNote] = useState<string>((calendarSource ? calendarSource.row.notes : e?.note) || '')
  const [who, setWho] = useState<string[]>(e?.for_whom.map((p) => p.entity) || s.who || [])
  const [deliver] = useState(eventDelivery)
  const [approving, approve] = useState(false)
  const rule =
    typeof original?.repeats === 'string'
      ? original.repeats
      : e?.repeat_rule?.frequency
        ? 'FREQ=' + e.repeat_rule.frequency.toUpperCase()
        : ''
  const preset = editorRule(rule)
  const [repeat, setRepeat] = useState<string>(preset.pattern)
  const [interval, period] = useState(preset.every)
  const [limit, until] = useState(preset.until)
  const unknown = preset.unknown && repeat === rule
  const changeDay = (v: string) => {
    if (v && on && end)
      setEnd(plus(v, Math.round((dayDate(end).getTime() - dayDate(on).getTime()) / 86400000)))
    setDay(v)
  }
  const remove = s.name === 'removeEvent'
  const target =
    !d.shared &&
    !e &&
    d.household.new_events_calendar &&
    d.read('calendars').calendars.find((v) => v.id === d.household.new_events_calendar && v.key)
  const needsCode = d.status.role === 'shared' && (!!e || d.settings.events_edit === 'code')
  const wraps = !all && !!from && !!to && to <= from
  const overnight = wraps && on && end === on
  const lastDay = wraps && end ? plus(end, 1) : end
  const starts = on + (all ? '' : 'T' + from),
    ends = all && end ? plus(end, 1) : lastDay + 'T' + to
  const repeats = encodeRule(rule, repeat, interval, limit)
  const moved =
    !!original && (starts !== original.starts || ends !== original.ends || all !== original.all_day)
  const invalid =
    !remove &&
    (!on ||
      !end ||
      !title.trim() ||
      ends <= starts ||
      (!all && (!from || !to)) ||
      (!!limit && limit < on) ||
      (unknown && moved) ||
      (!!repeat && (!Number.isInteger(+interval) || +interval < 1 || +interval > 99)))
  const draft = (first = on, last = end) =>
    JSON.stringify([
      title,
      first,
      last,
      from,
      to,
      all,
      place,
      note,
      [...who].sort(),
      repeat,
      interval,
      limit,
    ])
  const [initial] = useState(() => draft(s.originalDay, s.originalDay))
  const dirty = !remove && draft() !== initial
  const current = e && findEvent(d, e.event, e.occurrence)
  const unavailable =
    e &&
    (!current?.item.title ||
      (calendarSource
        ? d.shared || !current.can_change || !d.read('example_event', { event: e.event }).source
        : !current.own))
  if (unavailable)
    return (
      <Sheet title="Event">
        <Message>This event is no longer available to edit on this device.</Message>
      </Sheet>
    )
  const confirmRemoval = () => e && d.show('removeEvent', { event: e, source: calendarSource, opening })
  const removeLabel = calendarSource ? 'Remove from ' + calendarSource.name : 'Remove event'
  const noteLabel = calendarSource ? 'Calendar notes' : 'Note'
  const truncated = calendarSource?.row.partial && (
    <small>Only part of the calendar notes is on this device. These notes will stay as they are.</small>
  )
  const dayLabel =
    on === d.today
      ? 'today'
      : on === plus(d.today, 1)
        ? 'tomorrow'
        : on
          ? format(on, { weekday: 'long' })
          : 'calendar'
  function save(code?: string, refused?: (r: Refusal) => void) {
    if (needsCode && !code) {
      approve(true)
      return
    }
    let result
    if (calendarSource) {
      if (!remove && !dirty) return d.close()
      // Preserve the original zone and instants on a text-only change.
      if (!e || !current) return d.alert(changedEvent)
      const row = calendarSource.row
      const sourceTime = moved
        ? { starts, ends, all_day: all, time_zone: d.household.time_zone }
        : { starts: row.starts, ends: row.ends, all_day: row.all_day, time_zone: row.time_zone }
      result = d.write(
        'save_example_event',
        {
          event: e.event,
          before: calendarSource,
          remove,
          change: {
            ...sourceTime,
            repeats: repeats || null,
            title: title.trim(),
            place: place.trim() || null,
            notes: note.trim() || null,
          },
        },
        remove ? 'Removed from ' + calendarSource.name : 'Updated in ' + calendarSource.name,
      )
      if (result) d.finish()
      return
    }
    if (remove) {
      if (!e || !current) return d.alert(changedEvent)
      if (
        JSON.stringify(current.item) !== JSON.stringify(e) ||
        (opening && scheduleKey(opening) !== scheduleKey(eventSource(d, current.item)))
      )
        return d.alert(changedEvent)
      result = d.write(
        'remove_own_event',
        { event: e.event, code, revision: current.edit_revision },
        'Event removed',
        refused,
      )
    } else {
      const args = {
        title: title.trim(),
        starts,
        ends,
        all_day: all,
        time_zone: sourceZone(original) || d.household.time_zone,
        place: place.trim() || undefined,
        repeats,
        for: who,
        code,
      }
      if (!e) {
        const eventArgs = { ...args, note: note.trim() || undefined }
        result = deliver(d, { ...eventArgs, booking: s.booking && bookingFor(s.booking) }, refused)
        if (result && !s.booking)
          d.alert('Added to ' + dayLabel, result.entry ?? undefined, {
            id: decode(rowId, result.event),
            day: on,
          })
      } else {
        if (!current) return d.alert(changedEvent)
        const latest = eventSource(d, current.item)
        const change = draftChanges<Args<'change_own_event'>['change']>(
          original ?? e,
          { title: args.title, place: args.place ?? null },
          latest,
        )
        const family = draftChanges(
          annotations(e),
          { for: who, note: d.shared ? undefined : note.trim() || null },
          annotations(current.item),
        )
        if (!change || !family || (moved && opening && scheduleKey(opening) !== scheduleKey(latest)))
          return d.alert(changedEvent)
        // Time is one calendar value. The core can also change just its
        // recurrence, without reverting a day moved on a different device.
        if (moved) change.time = { starts, ends, all_day: all, time_zone: args.time_zone, repeats }
        else if ((repeats || '') !== rule && (repeats ?? null) !== latest.repeats) {
          if (opening?.repeats !== latest.repeats) return d.alert(changedEvent)
          change.repeats = repeats ?? null
        }
        if (!d.shared && 'note' in family) change.note = note.trim() || null
        if (!Object.keys(change).length && !family.for) return d.finish()
        result = d.write(
          'change_own_event',
          {
            event: e.event,
            change,
            for: family.for,
            code: args.code,
            revision: current.edit_revision,
          },
          'Event changed',
          refused,
        )
      }
    }
    if (result) {
      d.finish()
    }
  }
  // The editor owns the draft, the keypad owns its short-lived digits.
  // Recheck the current occurrence and permissions on every attempt.
  if (needsCode && (approving || remove))
    return (
      <CodePad
        title={remove ? 'Remove event?' : e ? 'Save changes?' : 'Add event?'}
        why={title.trim()}
        action={save}
        label={remove ? 'Remove' : e ? 'Save' : 'Add event'}
        cancel={remove ? undefined : () => approve(false)}
      />
    )
  const choices: [string, string][] = unknown
    ? [...eventPatterns, [repeat, 'Keep current rule']]
    : eventPatterns
  function changeStart(value: string) {
    setFrom(value)
    if (!d.shared && value && from && to) {
      // Equal clock times span a full day. The end date carries any additional days.
      const length = (minutes(to) - minutes(from) + 1440) % 1440
      setTo(hourMinute((minutes(value) + length) % 1440))
    } else if (value && value >= to && on === end)
      setTo(wholeHour(+value.slice(0, 2) + 1).slice(0, 2) + value.slice(2))
  }
  const details = (
    <>
      {' '}
      <DateChoice
        label="End date"
        required
        min={wraps && on ? plus(on, 1) : on}
        value={lastDay}
        change={(v) => setEnd(wraps && v ? plus(v, -1) : v)}
      />
      {!s.booking && (
        <Choice
          label="Repeat"
          value={repeat}
          change={(v) => {
            setRepeat(v)
            period(v.endsWith(';INTERVAL=2') ? '2' : '1')
            if (!v) until('')
          }}
          options={choices}
        />
      )}
      {unknown && moved && <p role="alert">Choose how it repeats before changing the time.</p>}
      {!!repeat && !unknown && (
        <>
          <Field
            type="number"
            min="1"
            max="99"
            label="Repeat interval"
            value={interval}
            change={(v) => {
              period(v)
              if (repeat.includes(';INTERVAL=2') && v !== '2') setRepeat('FREQ=WEEKLY')
            }}
          />
          <DateChoice label="Repeat until (optional)" min={on} value={limit} change={until} />
        </>
      )}
    </>
  )
  return (
    <Sheet
      actionsBelow={d.shared && !remove}
      mainButton={!mac && !d.shared && !remove}
      footer={
        (mac || d.shared) &&
        e &&
        !remove &&
        (!e.calendar || calendarSource) && (
          <button type="button" className="danger" onClick={confirmRemoval}>
            {removeLabel}
          </button>
        )
      }
      discard={dirty ? (e ? 'Discard changes to this event?' : 'Discard this event?') : undefined}
      title={
        remove
          ? 'Remove event?'
          : calendarSource
            ? 'Edit calendar event'
            : e
              ? 'Edit event'
              : 'New event'
      }
      label={
        remove
          ? 'Remove'
          : !mac && !d.android && !title.trim()
            ? 'Give it a title'
            : unknown && moved
              ? 'Choose how it repeats'
              : e
                ? 'Save'
                : 'Add to ' + dayLabel
      }
      submit={save}
      disabled={!!invalid}
    >
      {remove ? (
        <p>
          Remove {title}
          {e?.repeats ? ' and all its occurrences' : ''} from{' '}
          {calendarSource ? 'the ' + calendarSource.name + ' example calendar' : 'the family calendar'}?
        </p>
      ) : (
        <>
          {calendarSource && (
            <p className="notice">
              This changes the {calendarSource.name} example calendar in this browser. The family note
              and who it’s for stay separate.
            </p>
          )}
          {e?.repeats && <p className="notice">Changes apply to the whole series.</p>}

          {mac ? (
            <div className="macColumnForm macEventForm">
              <label className="macLead">
                <input
                  aria-label="Title"
                  required
                  autoFocus
                  placeholder="Dentist"
                  value={title}
                  onChange={(event) => setTitle(event.target.value)}
                />
              </label>
              <EventDay day={on} change={changeDay} />
              {!all && (
                <div className="line macHours">
                  <MacTimeMenu label="Starts" value={from} change={changeStart} />
                  <MacTimeMenu label="Ends" value={to} change={setTo} />
                </div>
              )}
              {overnight && <small>Ends the next day.</small>}
              <Toggle label="All day" on={all} change={allDay} />
              {details}
              {!calendarSource && <EventParticipants selected={who} change={setWho} />}
              <Field label="Place" placeholder="Optional" value={place} change={setPlace} />
              {!target && !calendarSource && <small>Kept in Homefellow.</small>}
              {truncated || (
                <Field
                  label={noteLabel}
                  type={calendarSource ? 'textarea' : undefined}
                  placeholder="Optional"
                  value={note}
                  change={setNote}
                />
              )}
            </div>
          ) : d.shared ? (
            <div className="frameEvent stack">
              <input
                aria-label="Title"
                required
                autoFocus
                placeholder="What’s on?"
                value={title}
                onChange={(event) => setTitle(event.target.value)}
              />
              <div className="line frameDate">
                <IconButton
                  label="Previous day"
                  icon={ChevronLeft}
                  onClick={() => changeDay(plus(on || d.today, -1))}
                />
                <label className="grow">
                  {on ? format(on, { weekday: 'long', month: 'long', day: 'numeric' }) : 'Choose day'}
                  <input
                    type="date"
                    aria-label="Date"
                    required
                    value={on}
                    onChange={(event) => changeDay(event.target.value)}
                  />
                </label>
                <IconButton
                  label="Next day"
                  icon={ChevronRight}
                  onClick={() => changeDay(plus(on || d.today, 1))}
                />
                <button
                  type="button"
                  className="chip"
                  role="switch"
                  aria-checked={all}
                  aria-label={all ? 'All day' : 'Timed, switch to All day'}
                  onClick={() => allDay(!all)}
                >
                  {all ? 'All day' : 'Timed'}
                </button>
              </div>
              {!all && (
                <div className="two">
                  <FrameTime label="Starts" value={from} change={changeStart} />
                  <FrameTime label="Ends" value={to} change={setTo} />
                </div>
              )}
              <input
                aria-label="Place"
                placeholder="Where? (optional)"
                value={place}
                onChange={(event) => setPlace(event.target.value)}
              />
              <details open={!!repeat || end !== on || undefined}>
                <summary>End date and repeat</summary>
                {details}
              </details>
            </div>
          ) : (
            <>
              <div className="card personalTitle">
                <PersonalText
                  title
                  label="Title"
                  focus={!e && d.sheet?.openPicker !== 'day'}
                  placeholder="Dentist"
                  value={title}
                  change={setTitle}
                  hint={
                    d.android && d.layout === 'tablet' && !title.trim() ? 'Give it a title' : undefined
                  }
                />
              </div>
              <EventDay day={on} change={changeDay} />
              <section className="card stack eventTiming">
                {!all && (
                  <div className="eventHours">
                    <label className="row">
                      <span className="grow">Starts</span>
                      <input
                        aria-label="Starts"
                        type="time"
                        step={Number(from.slice(3)) % 5 ? 60 : 300}
                        value={from}
                        onChange={(e) => changeStart(e.target.value)}
                        required
                      />
                    </label>
                    <label className="row">
                      <span className="grow">Ends</span>
                      <input
                        aria-label="Ends"
                        type="time"
                        step={Number(to.slice(3)) % 5 ? 60 : 300}
                        value={to}
                        onChange={(e) => setTo(e.target.value)}
                        required
                      />
                    </label>
                  </div>
                )}
                <Toggle label="All day" on={all} change={allDay} />
                {details}
              </section>
            </>
          )}
          {!mac && overnight && <small>Ends the next day.</small>}
          {ends <= starts && <p role="alert">Choose an end after the start.</p>}
          {target && (
            <small>
              Goes to {target.name} in this browser’s example calendar. Nothing is sent to an external
              account.
            </small>
          )}
          {d.shared ? (
            <PeoplePicker selected={who} change={setWho} people={d.family} />
          ) : (
            !mac && (
              <>
                {!calendarSource && <EventParticipants selected={who} change={setWho} />}
                <section className="personalSection">
                  <h3>Place</h3>
                  <div className="card personalTitle">
                    <PersonalText label="Place" placeholder="Optional" value={place} change={setPlace} />
                  </div>
                  {!target && !calendarSource && (
                    <small className="timingNote">
                      {e ? 'Kept in Homefellow.' : 'Stays in Homefellow.'}
                    </small>
                  )}
                </section>
                <section className="personalSection">
                  <h3>{noteLabel}</h3>
                  {truncated || (
                    <div className="card personalTitle">
                      <PersonalText
                        label={noteLabel}
                        placeholder="Optional"
                        value={note}
                        change={setNote}
                      />
                    </div>
                  )}
                </section>
                {e && (!e.calendar || calendarSource) && (
                  <button type="button" className="card danger personalRemove" onClick={confirmRemoval}>
                    {removeLabel}
                  </button>
                )}
              </>
            )
          )}
        </>
      )}
    </Sheet>
  )
}
