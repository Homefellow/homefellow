import { painting } from './painting'
import { wakeNote } from './keepAwake'
import { DisplayOptions } from './fullScreen'
import { minutes, dayPlacements } from './planner'
import { SampleWeather, WeekWeather } from './weather'
import { EventRule } from './calendarRows'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { Plus, ChevronLeft, ChevronRight, SlidersHorizontal, X } from 'lucide-react'
import { Face, colour } from './faces'
import { Sheet } from './actionSheet'
import { Filters } from './boardFilters'
import { IconButton } from './toolbar'
import { Field, Toggle } from './formControls'
import { useDevice } from './deviceContext'
import { usePageState } from './pageState'
import { agenda, due, what, when, pendingTodo, involves } from './todayReading'
import { Code } from './screenCode'
import type { AgendaItem } from './todayReading'
import { format, plus, time } from './date'
import { RestingPhotos, frameSummary, framePhotoSettings } from './framePhotos'
import { isNight, useFrameImage, clock, restNow, FrameBar } from './frameDisplay'

export function Rest() {
  const d = useDevice()
  const night = d.route.example ? d.route.name === 'night' : isNight(d.wall, d.settings)
  // Start a new slide and clock position when the night begins or ends.
  return <RestView key={night ? 'night' : 'day'} night={night} />
}
function RestView({ night }: { night: boolean }) {
  const d = useDevice()
  const start = useRef(Date.now())
  const [seed] = useState(() => crypto.getRandomValues(new BigUint64Array(1))[0])
  const [seconds, set] = useState(0)
  const options = framePhotoSettings(d)
  const period = Math.max(15, Number(options.seconds) || 60)
  useEffect(() => {
    const t = setInterval(
      () => set(Math.floor((Date.now() - start.current) / 1000)),
      Math.min(60, period) * 1000,
    )
    return () => clearInterval(t)
  }, [period])
  const preview = night && d.route.example
  const wall = d.wall
  const hour = +wall.slice(-5, -3)
  const tomorrow = night && hour >= 12
  const day = tomorrow ? plus(d.today, 1) : d.today
  const events = agenda(d, day, 1, false)
    .filter((e) => night || e.all_day || e.starts >= wall)
    .slice(0, 3)
  const slide = useFrameImage(d, Math.max(0, Math.floor(seconds / period)), seed, night)
  const src =
    !options.enabled && slide.file === 'plate-night' ? '/art/paintings/ending-night.jpg' : slide.src
  const spot = ((night ? 4 : 2) + Math.floor(seconds / (night ? 360 : 180))) % 5
  const title = night
    ? (tomorrow ? 'Tomorrow' : 'Today') +
      (events[0]?.all_day && events[0]?.title
        ? ' is ' + events[0].title
        : ', ' + format(day, { weekday: 'long', month: 'long', day: 'numeric' }))
    : format(day, { weekday: 'long', month: 'long', day: 'numeric' })
  return (
    <button
      type="button"
      className={'resting ' + (night ? 'night' : 'daytime') + ' spot' + spot}
      onClick={() => {
        d.setFilter('')
        d.go('today', { dim: !!preview })
      }}
    >
      <span className="srOnly">Wake the Family Screen </span>
      {!night && (
        <div
          className={options.enabled ? 'restImage photosOn' : 'restImage'}
          style={{
            backgroundImage:
              'url(' +
              src +
              ')' +
              (slide.photo && options.source !== 'paintings'
                ? ', url(/art/paintings/' + painting(hour) + '.jpg)'
                : ''),
          }}
        />
      )}
      <div className="restBlock">
        <time>{clock(wall)}</time>
        <div className="restDate">{title}</div>
        {!night && <SampleWeather rest />}
        <div className="stack nextUp">
          {events.map((e) => (
            <div key={e.event} className="line" style={colour(e.for_whom[0]?.colour)}>
              <span>{e.all_day ? 'All day' : time(e.starts)}</span>
              <i />
              <strong>{what(e)}</strong>
            </div>
          ))}
        </div>
      </div>
    </button>
  )
}
export function FrameHelp() {
  const d = useDevice(),
    s = d.sheet!
  const [code, set] = useState('')
  const [text, note] = useState(d.pref('wallNote', ''))
  const gate = d.status.role === 'shared'
  const save = (v: () => void) => {
    if (gate && !d.write('check_screen_code', { code }, false)) {
      set('')
      return
    }
    v()
    d.finish()
  }
  if (s.name === 'frameNote')
    return (
      <Sheet
        title="Family note"
        submit={() => save(() => d.setPref('wallNote', text))}
        disabled={gate && code.length !== 4}
      >
        <Field label="Note on this device" value={text} change={note} type="textarea" />
        {gate && <Code value={code} set={set} />}
      </Sheet>
    )
  if (s.name === 'framePhotos')
    return (
      <RestingPhotos
        key={
          d.status.role +
          String(d.settings.code_set) +
          ':' +
          (d.home.frameLocks.get(d.status.device) ?? 0)
        }
      />
    )
  return (
    <Sheet title="Keep it on this screen" center>
      <section className="keepGuide">
        <div className="line">
          <h1 className="grow">Keep it on this screen</h1>
          <IconButton label="Close" icon={X} onClick={d.close} />
        </div>
        <p>
          Put {d.settings.name || 'this screen'} where everyone can see it. Keep the tablet on its
          charger if it’s on all day.
        </p>
        <p>Tap the clock to rest. Touch anywhere to wake it. Hold the clock to open this guide again.</p>
        <div className="guideRow">
          <Toggle
            label="Keep the display awake"
            on={d.awake.wanted}
            disabled={d.awake.status === 'unsupported'}
            change={d.awake.set}
          />
          <small role="status">{wakeNote[d.awake.status]}</small>
        </div>
        <DisplayOptions />
        <div className="guideRow line">
          <div className="grow">
            Resting screen photos
            <small>{frameSummary(d)}</small>
          </div>
          <button type="button" className="chip" onClick={() => d.show('framePhotos')}>
            Photo frame
          </button>
        </div>
        <div className="wrap">
          <button className="solid" type="button" onClick={d.close}>
            Done
          </button>
          <button type="button" className="chip" onClick={() => restNow(d)}>
            Rest now
          </button>
        </div>
      </section>
    </Sheet>
  )
}
function ShiftDates({
  step,
  date,
  select,
}: {
  step: 'week' | 'day'
  date: string
  select: (value: string) => void
}) {
  const d = useDevice(),
    size = step === 'week' ? 7 : 1
  return (
    <div className="line shiftDates">
      <IconButton
        icon={ChevronLeft}
        label={'Previous ' + step}
        onClick={() => select(plus(date, -size))}
      />
      <button className="soft" onClick={() => select(d.today)}>
        Today
      </button>
      <IconButton icon={ChevronRight} label={'Next ' + step} onClick={() => select(plus(date, size))} />
    </div>
  )
}
function WeekEvent({ event, open }: { event: AgendaItem; open: () => void }) {
  const d = useDevice()
  const residents = d.family.filter((p) => p.entity_type === 'person')
  const everyone =
    residents.length >= 3 &&
    residents.every((p) => event.for_whom.some((member) => member.entity === p.id))
  return (
    <button
      data-recent={d.added?.id === event.event || undefined}
      type="button"
      className="weekEvent"
      onClick={open}
    >
      <EventRule
        event={
          everyone
            ? {
                ...event,
                for_whom: residents.map(({ id, name, colour }) => ({
                  entity: id,
                  name,
                  colour: colour ?? null,
                })),
              }
            : event
        }
      />
      <span className="line">
        <small>{!event.title ? when(event) : event.all_day ? 'All day' : time(event.starts)}</small>
        {!everyone &&
          event.for_whom.map((p) => (
            <Face who={d.entity(p.entity)} key={p.entity} ring={false} size={23} />
          ))}
      </span>
      <strong>{what(event)}</strong>
    </button>
  )
}
export function FrameWeek() {
  const d = useDevice()
  const [first, select] = usePageState('date', d.today)
  const [filter, toggle] = usePageState('showFilters', !!d.filter)
  const days = Array.from({ length: 7 }, (_, i) => plus(first, i))
  const items = agenda(d, first, 7)
  const tasks = d.settings.todos ? due(d).filter(pendingTodo) : []
  const title =
    first === d.today
      ? 'This week'
      : format(first, { month: 'short', day: 'numeric' }) +
        ' – ' +
        format(days[6], { month: 'short', day: 'numeric' })
  return (
    <div className="stack screenWeek">
      <FrameBar
        title={title}
        actions={
          <div className="line weekControls">
            <ShiftDates step="week" date={first} select={select} />
            <IconButton
              label="Filter calendar"
              icon={SlidersHorizontal}
              onClick={() => {
                if (filter) d.setFilter('')
                toggle(!filter)
              }}
            />
            {d.settings.events_edit !== 'off' && (
              <IconButton
                label="Add event"
                icon={Plus}
                className="sun"
                onClick={() => d.show('newEvent', { day: first })}
              />
            )}
          </div>
        }
      />
      {filter && <Filters />}
      <section className="card sevenDays">
        {days.map((day) => {
          const forDay = items.filter(
            (e) =>
              e.starts.slice(0, 10) === day ||
              (e.starts < day && e.ends > day + (e.all_day ? '' : 'T00:00')),
          )
          const todos = tasks.filter((t) => t.due === day)
          const open = () => d.push('day', { date: day })
          return (
            <div
              key={day}
              className={'weekDay ' + (day === d.today ? 'current' : '')}
              onClick={(e) => {
                // Empty space belongs to the date too. Route it through
                // the real button, including focus restoration on Back.
                if (e.target === e.currentTarget)
                  e.currentTarget.querySelector<HTMLButtonElement>('.dayTitle')?.click()
              }}
            >
              <button
                className="dayTitle"
                aria-description={format(day, { weekday: 'long', month: 'long', day: 'numeric' })}
                onClick={open}
              >
                <span className="dayLabel">
                  {format(day, { weekday: 'short' })} <b>{Number(day.slice(-2))}</b>
                </span>
                <WeekWeather day={day} />
              </button>
              {forDay.map((e) => (
                <WeekEvent event={e} open={open} key={e.event + e.starts} />
              ))}
              {todos.map((t) => (
                <button
                  type="button"
                  className="weekTask"
                  key={t.id}
                  onClick={() => d.show('who', { id: t.id })}
                >
                  ○ {t.title}
                </button>
              ))}
              {!forDay.length && !todos.length && (
                <button type="button" className="muted" onClick={open}>
                  Nothing on
                </button>
              )}
            </div>
          )
        })}
      </section>
    </div>
  )
}
export function FrameDay() {
  const d = useDevice()
  const [date, select] = usePageState('date', d.route.date || d.today)
  useEffect(() => {
    if (d.added?.day) select(d.added.day)
  }, [d.added])
  // The selected face belongs to the board behind this day. Ask the
  // current screen's core for the full day it is allowed to see.
  const items = agenda(d, date, 1, false)
  const household = d.family.filter((p) => p.entity_type === 'person')
  const everyone = (e: AgendaItem) => household.length >= 3 && household.every((p) => involves(e, p.id))
  const members = d.family.filter(
    (p) => p.entity_type === 'person' || items.some((e) => !everyone(e) && involves(e, p.id)),
  )
  const unassigned = (e: AgendaItem) => !members.some((p) => involves(e, p.id))
  const people = items.some((e) => !e.all_day && unassigned(e))
    ? [...members, { name: 'Household', id: 'all', colour: null }]
    : members
  const forWho = (e: AgendaItem, p: { id: string }) =>
    p.id === 'all' ? unassigned(e) : everyone(e) || involves(e, p.id)
  const tasks = d.settings.todos ? due(d, false).filter((t) => pendingTodo(t) && t.due === date) : []
  const timed = items.filter((e) => !e.all_day)
  const fixed = items.filter((e) => e.all_day)
  const placed = dayPlacements(timed, date, people, forWho)
  // Match DayColumns.hours in the release app. Midnight boundaries and
  // events crossing this day need a full first or last hour.
  const first = Math.min(
    7,
    ...timed.map((e) => (e.starts.startsWith(date) ? Math.floor(minutes(e.starts) / 60) : 0)),
  )
  const last = Math.max(
    21,
    ...timed.map((e) => (e.ends.startsWith(date) ? Math.ceil(minutes(e.ends) / 60) : 24)),
  )
  const length = last - first
  const offset = (minute: number) => ((minute - first * 60) / length / 60) * 100 + '%'
  const now = minutes(d.wall)
  const panel = useRef<HTMLDivElement>(null)
  const selected = d.sheet?.name === 'event' ? d.sheet.id : undefined
  const active = (e: AgendaItem) =>
    selected === e.event && (!d.sheet?.occurrence || e.occurrence === d.sheet.occurrence)
  // A side inspector takes space from the day columns. Keep the selected
  // appointment and its person visible when the grid becomes narrower.
  const opener = useRef<HTMLButtonElement | null>(null)
  useLayoutEffect(() => {
    const viewport = panel.current
    if (!viewport || !selected) return
    function reveal() {
      const clicked = opener.current
      const target =
        clicked?.isConnected && clicked.matches('[aria-pressed=true]')
          ? clicked
          : viewport!.querySelector<HTMLButtonElement>('button[aria-pressed=true]')
      target?.scrollIntoView({ block: 'nearest', inline: 'center' })
    }
    reveal()
    const resize = new ResizeObserver(reveal)
    resize.observe(viewport)
    return () => resize.disconnect()
  }, [selected, d.sheet?.occurrence, date])
  const open = (e: AgendaItem, trigger: HTMLButtonElement) => {
    if (e.all_day && e.title && d.settings.events_edit !== 'off') {
      const view = d.read('event', { event: e.event, occurrence: e.occurrence }).event
      if (view?.own && !view.item.repeats && !view.item.gone)
        return d.show('editEvent', { event: view.item })
    }
    opener.current = trigger
    d.show('event', { id: e.event, occurrence: e.occurrence })
  }
  const hourText = (hour: number) => time(String(hour % 24).padStart(2, '0') + ':00')
  return (
    <div className="stack frameDay">
      <div className="line dayHeading">
        <h1 className="grow">{format(date, { weekday: 'long', month: 'long', day: 'numeric' })}</h1>
        <ShiftDates step="day" date={date} select={select} />
        {d.settings.events_edit !== 'off' && (
          <button
            className="solid"
            aria-label="Add event"
            onClick={() => d.show('newEvent', { day: date })}
          >
            <Plus />
            Add event
          </button>
        )}
        <IconButton label="Back" icon={X} className="soft" onClick={d.back} />
      </div>
      {!!fixed.length && (
        <div className="line frameAllDay" aria-label="All day" role="group">
          <strong>All day</strong>
          {fixed.map((e) => (
            <button
              key={e.event + e.occurrence}
              className={'chip' + (!e.calendar && e.title ? ' localEvent' : '')}
              data-recent={d.added?.id === e.event || undefined}
              aria-pressed={active(e)}
              onClick={(click) => open(e, click.currentTarget)}
            >
              {what(e)}
            </button>
          ))}
        </div>
      )}
      {!!tasks.length && (
        <div className="wrap dayTaskList">
          {tasks.map((t) => (
            <button className="chip" key={t.id} onClick={() => d.show('who', { id: t.id })}>
              ○ {t.title}
            </button>
          ))}
        </div>
      )}
      <div ref={panel} className="byPerson">
        <div
          className="familyGrid"
          style={{
            gridTemplateColumns: '66px repeat(' + Math.max(people.length, 1) + ',minmax(138px,1fr))',
            // Short appointments still need room for one readable line.
            // Longer ones can show the time and place below the title.
            minHeight:
              100 +
              length *
                Math.max(
                  32,
                  ...placed.map(({ top, bottom }) => (28 * 60) / Math.max(30, bottom - top)),
                ) +
              'px',
          }}
        >
          <div className="timeCorner" />
          {people.map((p) => (
            <div key={p.id} className="stack dayPerson">
              <div className="stack">
                <Face who={p} size={44} />
                <h2>{p.name}</h2>
              </div>
            </div>
          ))}
          <div className="familyTime">
            {Array.from({ length: Math.floor(length / 2) + 1 }, (_, i) => (
              <small key={i} style={{ top: offset((first + 2 * i) * 60) }}>
                {hourText(first + 2 * i)}
              </small>
            ))}
          </div>
          {people.map((p, i) => (
            <div
              className="personTime"
              key={p.id}
              style={{ ...colour(p.colour), backgroundSize: '100% ' + 200 / length + '%' }}
            >
              {placed
                .filter((s) => s.column === i)
                .map(({ event: e, top, bottom, lane, lanes, span }) => {
                  const start = Math.min(top, last * 60 - 30)
                  const end = Math.min(last * 60, bottom)
                  return (
                    <button
                      data-recent={d.added?.id === e.event || undefined}
                      key={e.event + e.occurrence}
                      className={end - start >= 90 ? 'weekEvent longBlock' : 'weekEvent'}
                      title={[what(e), when(e), e.title && e.place].filter(Boolean).join(' · ')}
                      style={{
                        top: offset(start),
                        height: ((end - start) / length / 60) * 100 + '%',
                        width: (span * 100) / lanes + '%',
                        left: (lane * span * 100) / lanes + '%',
                      }}
                      aria-pressed={active(e)}
                      onClick={(click) => open(e, click.currentTarget)}
                    >
                      <strong>{what(e)}</strong>
                      <small>
                        {when(e)}
                        {e.title && e.place ? ' · ' + e.place : ''}
                      </small>
                    </button>
                  )
                })}
              {d.today === date && now >= first * 60 && now < last * 60 && (
                <div className="timeLine" style={{ top: offset(now) }} />
              )}
            </div>
          ))}
        </div>
      </div>
    </div>
  )
}
