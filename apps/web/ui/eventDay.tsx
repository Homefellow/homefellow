import { useId, useLayoutEffect, useRef, useState, type KeyboardEvent } from 'react'
import { MacPicker } from './macForms'
import { ChevronLeft, ChevronRight, ChevronsUpDown, X } from 'lucide-react'
import { Field } from './formControls'
import { IconButton } from './toolbar'
import { useDevice } from './deviceContext'
import { dayName, format, month, plus, week } from './date'

type Selection = { day: string; change: (day: string) => void }
const shortDate = (v: string) => format(v, { weekday: 'short' }) + ' ' + Number(v.slice(-2))

// The four dates stay a single row. Another day expands the month in
// place without obscuring the rest of the form or dropping its values.
export function EventDay({ day, change }: Selection) {
  const d = useDevice()
  const taps = [0, 1, 2, 3].map((n) => plus(d.today, n))
  const [custom, expand] = useState(d.sheet?.openPicker === 'day' || !taps.includes(day))
  const mac = d.layout === 'mac'
  const id = useId()
  const choices = useRef<HTMLDivElement>(null)
  // A direct link and a restored draft should show the chosen shortcut
  // even on a narrow phone. Only move the date strip, not the editor.
  useLayoutEffect(() => {
    if (d.layout !== 'phone') return
    const strip = choices.current?.parentElement
    const active = strip?.querySelector<HTMLButtonElement>('button[aria-pressed=true]')
    if (strip && active) {
      const left = active.offsetLeft
      if (left < strip.scrollLeft) strip.scrollLeft = left
      else if (left + active.offsetWidth > strip.scrollLeft + strip.clientWidth)
        strip.scrollLeft = left + active.offsetWidth - strip.clientWidth
    }
  }, [day, custom, d.layout, d.width])
  function choose(v: string) {
    change(v)
    expand(!taps.includes(v))
    if (custom && taps.includes(v))
      requestAnimationFrame(() =>
        choices.current?.querySelector<HTMLButtonElement>('button[aria-pressed=true]')?.focus(),
      )
  }
  return (
    <div className="stack smallGap">
      <h3>Day</h3>
      <div className={mac ? 'stack smallGap' : 'card eventDay'}>
        <div className="line dayTaps" role="group" aria-label="Day">
          <div ref={choices} className="line dayChoices">
            {taps.map((v, i) => (
              <button
                type="button"
                key={v}
                className="chip"
                aria-label={i < 2 ? undefined : shortDate(v)}
                aria-pressed={!custom && day === v}
                onClick={() => choose(v)}
              >
                {i < 2 ? (
                  dayName(v, d.today)
                ) : (
                  <span>
                    {format(v, { weekday: 'short' })}
                    <span className="dayNumber">{' ' + Number(v.slice(-2))}</span>
                  </span>
                )}
              </button>
            ))}
          </div>
          <button
            className="chip otherDate"
            type="button"
            aria-label="Another day"
            aria-description={
              custom && day && !mac
                ? format(day, { weekday: 'long', month: 'long', day: 'numeric', year: 'numeric' })
                : undefined
            }
            title="Another day"
            aria-expanded={custom}
            aria-controls={custom ? id : undefined}
            aria-pressed={custom || !taps.includes(day)}
            onClick={() => expand(true)}
          >
            <span>{!mac && day && !taps.includes(day) ? shortDate(day) : 'Another day'}</span>
          </button>
        </div>
        {custom &&
          (mac ? (
            <div id={id}>
              <DateChoice label="Day" hideLabel value={day} change={choose} required />
            </div>
          ) : (
            <DateGrid id={id} day={day} change={choose} />
          ))}
      </div>
    </div>
  )
}

type Range = { min?: string; max?: string }
type DateControl = Range & {
  label: string
  value: string
  change: (day: string) => void
  required?: boolean
  hideLabel?: boolean
  calendar?: boolean
}

export function DateChoice({ hideLabel, calendar, ...props }: DateControl) {
  const d = useDevice()
  if (d.layout !== 'mac') {
    if (calendar)
      return (
        <DateGrid
          day={props.value}
          min={props.min}
          max={props.max}
          change={props.change}
          input={props.label}
        />
      )
    return <Field type="date" {...props} />
  }
  return (
    <div className="field">
      {!hideLabel && <span>{props.label}</span>}
      <MacDayField {...props} />
    </div>
  )
}

function MacDayField({ label, value, change, min, max, required }: DateControl) {
  const d = useDevice()
  const words = value ? format(value, { weekday: 'long', month: 'long', day: 'numeric' }) : 'No end date'
  return (
    <div className="line macDateField">
      <MacPicker
        label={label + ': ' + words + (value ? ', ' + value.slice(0, 4) : '')}
        title={'Choose ' + label.toLowerCase()}
        value={value}
        className="macDayPopover"
        openOnMount={d.sheet?.openPicker === 'day' && label === 'Day'}
        content={(dismiss) => (
          <DateGrid
            day={value}
            min={min}
            max={max}
            popup={label}
            change={(next) => {
              dismiss()
              change(next)
            }}
          />
        )}
      >
        {words}
        <ChevronsUpDown />
      </MacPicker>
      {!required && value && (
        <IconButton label={'Clear ' + label.toLowerCase()} icon={X} onClick={() => change('')} />
      )}
    </div>
  )
}

function DateGrid({
  id,
  day,
  change,
  min = '0001-02-01',
  max = '9999-11-30',
  popup,
  input,
}: Selection & Range & { id?: string; popup?: string; input?: string }) {
  const d = useDevice()
  const monday = d.household.week_starts === 'monday'
  const clamp = (v: string) => (v < min ? min : v > max ? max : v)
  const [cursor, setCursor] = useState(clamp(day || d.today))
  const focus = useRef(!!popup)
  const grid = useRef<HTMLDivElement>(null)
  const first = month(cursor, 0)
  const start = week(first, monday)
  const limit = month(cursor, 1)
  const days = Array.from({ length: 42 }, (_, i) => plus(start, i))
  const rows = days[28] >= limit ? 4 : days[35] >= limit ? 5 : 6
  function page(n: number) {
    const last = plus(month(first, n + 1), -1)
    return month(first, n).slice(0, 8) + (cursor.slice(-2) > last.slice(-2) ? last : cursor).slice(-2)
  }
  function move(next: string) {
    if (next.length !== 10 || next < '0001-02-01' || next > '9999-11-30') return
    setCursor(clamp(next))
  }
  function pick(next: string) {
    if (next) move(next)
    change(next)
  }
  useLayoutEffect(() => {
    if (focus.current) {
      grid.current
        ?.querySelector<HTMLButtonElement>('button[tabindex="0"]')
        ?.focus({ preventScroll: !!popup })
      focus.current = false
    }
  }, [cursor])
  function keys(e: KeyboardEvent<HTMLDivElement>) {
    if (e.altKey || e.ctrlKey || e.metaKey) return
    const shift: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7 }
    let next
    if (e.key in shift) next = plus(cursor, shift[e.key])
    else if (e.key === 'PageUp' || e.key === 'PageDown')
      next = page((e.key === 'PageUp' ? -1 : 1) * (e.shiftKey ? 12 : 1))
    else if (e.key === 'Home' || e.key === 'End')
      next = plus(week(cursor, monday), e.key === 'Home' ? 0 : 6)
    else return
    e.preventDefault()
    e.stopPropagation()
    if (clamp(next) !== cursor) {
      focus.current = true
      move(next)
    }
  }
  return (
    <div id={id} className="eventDates stack smallGap">
      <div className="line">
        <strong className="grow" aria-live="polite">
          {format(cursor, { month: 'long', year: 'numeric' })}
        </strong>
        <IconButton
          label="Previous month"
          icon={ChevronLeft}
          disabled={first <= min}
          onClick={() => move(page(-1))}
        />
        <IconButton
          label="Next month"
          icon={ChevronRight}
          disabled={limit > max}
          onClick={() => move(page(1))}
        />
      </div>
      <div
        ref={grid}
        className="dateGrid"
        role="group"
        aria-label={popup || input ? (popup || input) + ' calendar' : 'Choose event date'}
        onKeyDown={keys}
      >
        {days.slice(0, 7).map((v) => (
          <small key={'w' + v} aria-hidden="true">
            {format(v, { weekday: 'narrow' })}
          </small>
        ))}
        {days.slice(0, rows * 7).map((v) => (
          <button
            key={v}
            type="button"
            className={v < first || v >= limit ? 'outside' : ''}
            aria-label={format(v, { weekday: 'long', month: 'long', day: 'numeric', year: 'numeric' })}
            aria-current={v === d.today ? 'date' : undefined}
            aria-pressed={v === day}
            disabled={v < min || v > max}
            tabIndex={cursor === v ? 0 : -1}
            onClick={() => pick(v)}
          >
            {Number(v.slice(-2))}
          </button>
        ))}
      </div>
      {!popup && (
        <Field
          label={input ?? 'Date'}
          min={input ? min : undefined}
          max={input ? max : undefined}
          type="date"
          value={day}
          change={pick}
          required
        />
      )}
    </div>
  )
}
