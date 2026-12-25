import { layer } from './sheets'
import { useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { Check, ChevronDown, Minus, Plus } from 'lucide-react'
import { Choice } from './formControls'
import { IconButton } from './toolbar'
import { useDevice } from './deviceContext'
import type { AgendaItem, DueTodo } from './todayReading'
import { format } from './date'
import { DateChoice } from './eventDay'
import { agenda, pendingTodo, what, when } from './todayReading'
import { before, lengthLabel } from './todoActions'

const ways: [string, string][] = [
  ['none', 'No particular day'],
  ['on', 'By a day'],
  ['before_event', 'Before something on the calendar'],
  ['before_todo', 'Before another to-do'],
  ['repeats', 'Again and again'],
]
const commonIntervals = ['P1W', 'P2W', 'P1M', 'P3M', 'P6M', 'P1Y']
const leadDays = [0, 1, 2, 7]
function every(length: string) {
  return 'Every ' + lengthLabel(length)
}
export function showingOptions(value?: string): [string, string][] {
  const standard: [string, string][] = [
    ['', 'On the day'],
    ['P1D', 'The day before'],
    ['P1W', 'A week before'],
    ['P1M', 'A month before'],
  ]
  if (value && !standard.some(([v]) => v === value))
    standard.push([value, lengthLabel(value) + ' before'])
  return standard
}

// The same draft backs the phone rows and Mac menu. Dates from different
// choices stay separate, including the two ways to start a repeat.
export function useTaskTiming() {
  const d = useDevice(),
    s = layer(d.sheet, 'newTodo', 'editTodo'),
    t = s.todo,
    old = t?.timing
  const [way, choose] = useState<string>(
    old?.way ?? (s.event ? 'before_event' : s.before ? 'before_todo' : s.day ? 'on' : (s.way ?? 'none')),
  )
  const [due, setDue] = useState<string>(old?.due ?? s.day ?? d.today)
  const [firstDue, setFirstDue] = useState<string>(old?.first_due ?? s.firstDue ?? d.today)
  const [lastDone, setLastDone] = useState('')
  const [unsure, notSure] = useState(!!s.firstDue)
  const [interval, pickInterval] = useState<string>(() =>
    old?.every ? (commonIntervals.includes(old.every) ? old.every : 'other') : (s.interval ?? ''),
  )
  const [initialCount] = useState<string>(old?.every?.slice(1, -1) ?? '8')
  const [initialUnit] = useState<string>(old?.every?.slice(-1) ?? 'W')
  const [count, setCount] = useState(initialCount)
  const [unit, setUnit] = useState(initialUnit)
  const [days, setDays] = useState<number>(old?.days_before ?? 1)
  const [custom, other] = useState(!leadDays.includes(days))
  const [event, setEvent] = useState<string>(old?.event ?? s.event ?? '')
  const [occurrence, setOccurrence] = useState<string | undefined>(
    old?.occurrence ?? s.occurrence ?? undefined,
  )
  const [todo, setTodo] = useState<string>(old?.todo ?? s.before ?? '')
  const repeats = way === 'repeats',
    keepsTicks = repeats && old?.way === 'repeats'
  const length = interval === 'other' ? 'P' + count + unit : interval
  const last = repeats && !keepsTicks && !unsure ? lastDone : undefined
  const first = keepsTicks ? old.first_due : unsure ? firstDue : undefined

  // A series is one choice, even if it appears several times this week.
  // A link made from a series follows its next occurrence. Preserve any
  // older explicit occurrence when editing that link.
  const candidates: AgendaItem[] = []
  const seen = new Set<string>()
  if (way === 'before_event') {
    for (const e of agenda(d, d.today, 91, false)) {
      if (!e.title || e.starts.slice(0, 10) < d.today || seen.has(e.event)) continue
      seen.add(e.event)
      if (candidates.length < 40 || e.event === event) candidates.push(e)
    }
  }
  const selectedEvent =
    candidates.find((e) => e.event === event) ?? (event && event === s.event ? s.sourceEvent : undefined)
  const tasks: DueTodo[] =
    way === 'before_todo'
      ? d
          .read('due', { today: d.today })
          .todos.filter((task: DueTodo) => pendingTodo(task) && !task.stopped && task.id !== t?.id)
      : []
  const selectedTodo = tasks.find((row) => row.id === todo)
  const eventTitle = selectedEvent ? what(selectedEvent) : 'Linked calendar event'
  const todoTitle = selectedTodo?.title ?? 'Linked to-do'
  const timing =
    way === 'on'
      ? { way, due }
      : repeats
        ? { way, every: length, first_due: first }
        : way === 'before_event'
          ? {
              way,
              event,
              occurrence:
                old?.event === event ? occurrence : selectedEvent?.repeats ? undefined : occurrence,
              days_before: days,
            }
          : way === 'before_todo'
            ? { way, todo, days_before: days }
            : { way }
  let missing = ''
  if (way === 'on' && !due) missing = 'Choose a day'
  if (way === 'before_event' && !event) missing = 'Choose something on the calendar'
  if (way === 'before_todo' && !todo) missing = 'Choose a to-do'
  if (repeats && !length) missing = 'Choose how often'
  else if (repeats && !keepsTicks && !first && !last)
    missing = unsure ? 'Choose the first due date' : 'Say when it was last done, or Not sure'

  const anchor = useRef<HTMLHeadingElement>(null)
  useLayoutEffect(() => {
    if (!unsure || !repeats || keepsTicks) return
    const frame = requestAnimationFrame(() =>
      anchor.current?.scrollIntoView({ block: 'start', inline: 'nearest' }),
    )
    return () => cancelAnimationFrame(frame)
  }, [unsure, repeats, keepsTicks])
  function selectRepeat(v: string) {
    pickInterval(v)
    if (!keepsTicks)
      requestAnimationFrame(() => {
        anchor.current?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
      })
  }

  const Heading = d.layout === 'mac' ? 'h3' : 'h4'
  const advance = (
    <section className="timingGroup">
      <Heading>How long before?</Heading>
      {leadDays.map((n) => (
        <Option
          key={n}
          selected={!custom && days === n}
          pick={() => {
            other(false)
            setDays(n)
          }}
        >
          {n === 0 ? 'The same day' : before(n)}
        </Option>
      ))}
      <Option
        selected={custom}
        pick={() => {
          other(true)
          if (leadDays.includes(days)) setDays(3)
        }}
      >
        Another…
      </Option>
      {custom && (
        <div className="line timingStep">
          <span aria-live="polite" className="grow">
            {days} {days === 1 ? 'day' : 'days'} before
          </span>
          <IconButton
            icon={Minus}
            label="One day less"
            disabled={days <= 1}
            onClick={() => setDays(days - 1)}
          />
          <IconButton
            icon={Plus}
            label="One day more"
            disabled={days >= 365}
            onClick={() => setDays(days + 1)}
          />
        </div>
      )}
    </section>
  )
  function reading(k: string, words: string) {
    if (k !== way) return words
    if (k === 'on' && due) return 'By ' + format(due)
    if (k === 'before_event' && event) return before(days) + ' ' + eventTitle
    if (k === 'before_todo' && todo) return before(days) + ' ' + todoTitle
    if (k === 'repeats' && length)
      return (
        every(length) +
        (first && !keepsTicks
          ? ', first on ' + format(first)
          : last
            ? ', last done ' + format(last)
            : '')
      )
    return words
  }
  const body =
    way === 'on' ? (
      <DateChoice
        label="Due"
        calendar
        min={due === (old?.due ?? s.day) && due < d.today ? due : d.today}
        value={due}
        change={setDue}
        required
      />
    ) : way === 'before_event' ? (
      <>
        <div className="timingGroup">
          {event ? (
            <Option
              selected
              line={selectedEvent && eventLine(selectedEvent)}
              pick={() => {
                setEvent('')
                setOccurrence(undefined)
              }}
            >
              {eventTitle}
            </Option>
          ) : candidates.length ? (
            candidates.map((e) => (
              <Option
                key={e.event}
                selected={false}
                line={eventLine(e)}
                pick={() => {
                  setEvent(e.event)
                  setOccurrence(e.repeats ? undefined : (e.occurrence ?? undefined))
                }}
              >
                {what(e)}
              </Option>
            ))
          ) : (
            <p>Nothing coming up.</p>
          )}
        </div>
        {event && advance}
      </>
    ) : way === 'before_todo' ? (
      <>
        <div className="timingGroup">
          {todo ? (
            <Option selected line={selectedTodo && taskLine(selectedTodo)} pick={() => setTodo('')}>
              {todoTitle}
            </Option>
          ) : tasks.length ? (
            tasks.map((task) => (
              <Option key={task.id} selected={false} line={taskLine(task)} pick={() => setTodo(task.id)}>
                {task.title}
              </Option>
            ))
          ) : (
            <p>No other to-dos yet.</p>
          )}
        </div>
        {todo && advance}
      </>
    ) : repeats ? (
      <>
        <section className="timingGroup">
          <Heading>How often?</Heading>
          {commonIntervals.map((v) => (
            <Option key={v} selected={interval === v} pick={() => selectRepeat(v)}>
              {every(v)}
            </Option>
          ))}
          <Option selected={interval === 'other'} pick={() => selectRepeat('other')}>
            Another…
          </Option>
          {interval === 'other' && (
            <div className="line timingCustom">
              <Choice
                label="Every"
                value={count}
                change={setCount}
                options={[
                  ...new Set([...Array.from({ length: 52 }, (_, i) => String(i + 1)), initialCount]),
                ]}
              />
              <Choice
                label="Unit"
                value={unit}
                change={setUnit}
                options={['W', 'M', ...(['D', 'Y'].includes(initialUnit) ? [initialUnit] : [])].map(
                  (u) =>
                    [u, lengthLabel('P' + (count === '1' ? '1' : '2') + u).replace(/^2 /, '')] as [
                      string,
                      string,
                    ],
                )}
              />
            </div>
          )}
        </section>
        {keepsTicks && t ? (
          <div className="timingNote">
            <small>
              {t.ticks[0]
                ? (t.ticks[0].skipped ? 'Last skipped ' : 'Last done ') + format(t.ticks[0].on)
                : old.first_due
                  ? 'First due ' + format(old.first_due)
                  : ''}
            </small>
          </div>
        ) : (
          <section className="timingGroup">
            <Heading ref={anchor}>
              {unsure ? 'When should the first one be?' : 'When was it last done?'}
            </Heading>
            {unsure ? (
              <>
                <DateChoice
                  label="First due"
                  calendar
                  min={d.today}
                  value={firstDue}
                  change={setFirstDue}
                  required
                />
                <Option selected={false} pick={() => notSure(false)}>
                  I know when it was last done
                </Option>
              </>
            ) : (
              <>
                <Option
                  selected={!!lastDone}
                  pick={() => {
                    if (!lastDone) setLastDone(d.today)
                  }}
                >
                  {lastDone ? 'Last done ' + format(lastDone) : 'Choose a day'}
                </Option>
                {lastDone && (
                  <DateChoice
                    label="Last done"
                    calendar
                    max={d.today}
                    value={lastDone}
                    change={setLastDone}
                    required
                  />
                )}
                <Option selected={false} pick={() => notSure(true)}>
                  Not sure
                </Option>
              </>
            )}
          </section>
        )}
        <small className="timingNote">Repeats from the day it’s done or skipped.</small>
      </>
    ) : null
  const controls =
    d.layout === 'mac' ? (
      <section className="macTiming">
        <Choice label="When?" value={way} change={choose} options={ways} />
        {body}
        {missing && <small aria-live="polite">{missing}</small>}
      </section>
    ) : d.android ? (
      <section className="personalSection androidTiming">
        <label>
          <span>When?</span>
          <span className="timingValue" aria-hidden="true">
            {reading(way, ways.find(([k]) => k === way)?.[1] || '')}
            <ChevronDown />
          </span>
          <select aria-label="When?" value={way} onChange={(e) => choose(e.target.value)}>
            {ways.map(([k, text]) => (
              <option key={k} value={k}>
                {reading(k, text)}
              </option>
            ))}
          </select>
        </label>
        {body}
      </section>
    ) : (
      <section className="personalSection">
        <h3>When?</h3>
        <div className="card timingRows">
          {ways.map(([k, label]) => (
            <div key={k} className="timingChoice">
              <Option selected={way === k} pick={() => choose(k)}>
                {reading(k, label)}
              </Option>
              {way === k && body}
            </div>
          ))}
        </div>
      </section>
    )
  return { controls, timing, last, missing }
}

function eventLine(e: AgendaItem) {
  return format(e.starts, { weekday: 'short', month: 'short', day: 'numeric' }) + ' · ' + when(e)
}
function taskLine(t: DueTodo) {
  return t.due ? format(t.due) : 'No particular day'
}

function Option({
  children,
  line,
  selected,
  pick,
}: {
  children: ReactNode
  line?: string
  selected: boolean
  pick: () => void
}) {
  return (
    <button type="button" className="timingChoiceButton" aria-pressed={selected} onClick={pick}>
      <span className="grow">
        {children}
        {line && <small>{line}</small>}
      </span>
      {selected && <Check />}
    </button>
  )
}
