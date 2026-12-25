import { useState, type ReactNode } from 'react'
import { ChevronDown, ChevronUp } from 'lucide-react'
import { useDevice } from './deviceContext'
import { format } from './date'
import type { Reply } from './contracts'

const pad = (n: number) => String(n).padStart(2, '0')
const months = Array.from({ length: 12 }, (_, i) => {
  const id = pad(i + 1),
    day = '2000-' + id + '-01'
  return { id, label: format(day, { month: 'long' }), short: format(day, { month: 'short' }) }
})
type Parts = { year: string; month: string; day: string }
function parse(value: string): Parts {
  const md = value.startsWith('--')
  return {
    year: md ? '' : value.slice(0, 4),
    month: md ? value.slice(2, 4) : value.slice(5, 7),
    day: md ? value.slice(5, 7) : value.slice(8, 10),
  }
}
// A birthday can have February 29 without a year. Don't carry a day
// that doesn't exist into the next month or invent a date when saving.
function days({ year, month }: Parts) {
  return new Date(Date.UTC(Number(year || 2000), Number(month || 1), 0)).getUTCDate()
}
function valueOf(p: Parts, birthday: boolean) {
  if (birthday) return p.month && p.day ? (p.year || '-') + '-' + p.month + '-' + p.day : ''
  return p.year ? [p.year, p.month, p.month && p.day].filter(Boolean).join('-') : ''
}
type Edit = { label: string; value: string; change: (next: string) => void }
function Part({
  label,
  value,
  change,
  children,
  disabled,
  required,
}: Edit & { children: ReactNode; disabled?: boolean; required?: boolean }) {
  return (
    <select
      aria-label={label}
      value={value}
      required={required}
      disabled={disabled}
      onChange={(e) => change(e.target.value)}
    >
      {children}
    </select>
  )
}

export function DateField({
  label,
  value,
  change,
  birthday,
  renewal = false,
  summary,
  expanded,
  onUnfinished,
}: Edit & {
  birthday: boolean
  renewal?: boolean
  summary: string
  expanded?: boolean
  onUnfinished?: (unfinished: boolean) => void
}) {
  const d = useDevice()
  const [editing, edit] = useState(!!expanded || d.sheet?.name === 'fact')
  const [parts, set] = useState(() => parse(value))
  const { month, day, year } = parts
  const through = Number(d.today.slice(0, 4))
  const years = renewal
    ? Array.from({ length: 31 }, (_, i) => String(through - 20 + i))
    : Array.from({ length: through - 1899 }, (_, i) => String(through - i))
  if (year && !years.includes(year)) years.unshift(year)
  const started = !!(year || month || day)
  const incomplete = started && !valueOf(parts, birthday)
  function update(fields: Partial<Parts>) {
    const next = { ...parts, ...fields }
    if ((!next.month && !birthday) || Number(next.day) > days(next)) next.day = ''
    set(next)
    const v = valueOf(next, birthday)
    onUnfinished?.(!v && !!(next.year || next.month || next.day))
    if (v || !(next.year || next.month || next.day)) change(v)
  }
  const open = editing || incomplete
  return (
    <div className="dateFact stack smallGap">
      <button
        type="button"
        className="dateSummary line"
        aria-expanded={open}
        onClick={(e) => {
          if (incomplete) e.currentTarget.form?.reportValidity()
          else edit(!editing)
        }}
      >
        <span className="grow">{label}</span>
        <span>{incomplete ? 'Choose' : summary || 'Choose'}</span>
        {open ? <ChevronUp /> : <ChevronDown />}
      </button>
      {open && (
        <>
          <div role="group" aria-label={label} className="dateParts">
            <Part
              label={label + ' month'}
              value={month}
              change={(month) => update({ month })}
              required={birthday && started}
            >
              <option value="" disabled={!!month && birthday}>
                {birthday ? 'Month' : 'No month'}
              </option>
              {months.map((m) => (
                <option value={m.id} key={m.id}>
                  {m.label}
                </option>
              ))}
            </Part>
            <Part
              label={label + ' day'}
              value={day}
              change={(day) => update({ day })}
              required={birthday && started}
              disabled={!birthday && !month}
            >
              <option value="">{birthday ? 'Day' : 'No day'}</option>
              {Array.from({ length: days(parts) }, (_, n) => (
                <option key={n} value={pad(n + 1)}>
                  {n + 1}
                </option>
              ))}
            </Part>
            <Part
              label={label + ' year'}
              value={year}
              change={(year) => update({ year })}
              required={!birthday && started}
            >
              <option value="" disabled={!birthday && !!year}>
                {birthday ? 'No year' : 'Year'}
              </option>
              {years.map((y) => (
                <option key={y}>{y}</option>
              ))}
            </Part>
          </div>
          {incomplete && (
            <small role="status">
              {birthday
                ? 'Choose the month and day. You can leave out the year.'
                : 'Choose a year. The month and day are optional.'}
            </small>
          )}
          {started && (
            <button
              type="button"
              className="link"
              onClick={() => update({ year: '', month: '', day: '' })}
            >
              Clear {label.toLowerCase()}
            </button>
          )}
        </>
      )}
    </div>
  )
}

type Renewal = Reply<'plan_registration'>

function renewalMonths(plan: Renewal) {
  return plan.months.map(({ month, first_year }) => ({
    ...months[month - 1],
    first: String(first_year),
  }))
}

export function RegistrationEditor({ label, value, change }: Edit) {
  const { today, read } = useDevice()
  const plan = read('plan_registration', { today, expires: value || undefined })
  const { due } = plan
  const { month, year } = parse(value)
  const choices = renewalMonths(plan)
  const y = year || today.slice(0, 4)
  const update = (m: string, next: string) => {
    if (!m) return change('')
    const option = choices.find((row) => row.id === m)
    if (option) change((next < option.first ? option.first : next) + '-' + m)
  }
  return (
    <div className="dateFact stack smallGap">
      <span>{label}</span>
      <div role="group" aria-label={label} className="dateParts registrationParts">
        <Part label={label + ' month'} value={month} change={(m) => update(m, y)}>
          <option value="">Not said</option>
          {choices.map((m) => (
            <option value={m.id} key={m.id}>
              {m.label}
            </option>
          ))}
        </Part>
        <Part label={label + ' year'} value={y} change={(next) => update(month, next)} disabled={!month}>
          {plan.years.map((n) => (
            <option key={n}>{n}</option>
          ))}
        </Part>
      </div>
      <small>
        {due
          ? 'Renewal to-do on ' + format(due, { month: 'long', day: 'numeric', year: 'numeric' }) + '.'
          : 'Choose a month to see the renewal to-do.'}
      </small>
    </div>
  )
}

export function RegistrationPicker({
  plan,
  value,
  year,
  change,
}: {
  plan: Renewal
  value: string
  year?: string
  change: (next: string, year: string) => void
}) {
  const years = plan.years.map(String)
  const choices = renewalMonths(plan)
  const month = value?.slice(5, 7)
  const y = value?.slice(0, 4) || year
  const selected = choices.find((option) => option.id === month)
  function pick(m: (typeof choices)[number]) {
    if (m.id === month) return change('', '')
    const next = y || m.first
    change(next + '-' + m.id, next)
  }
  return (
    <section className="stack smallGap registrationPicker" aria-label="Registration renews">
      <h3>Registration renews</h3>
      <div className="registrationMonths">
        {choices.map((m) => (
          <button
            type="button"
            key={m.id}
            title={m.label}
            aria-pressed={m.id === month}
            disabled={!!y && y < m.first && m.id !== month}
            onClick={() => pick(m)}
          >
            {m.short}
          </button>
        ))}
      </div>
      <div className="wrap">
        {years.map((n) => (
          <button
            type="button"
            className="chip"
            key={n}
            aria-pressed={y === n}
            onClick={() => change(selected && n >= selected.first ? n + '-' + month : '', n)}
          >
            {n}
          </button>
        ))}
        {y && (
          <button type="button" className="chip" onClick={() => change('', '')}>
            Clear
          </button>
        )}
      </div>
    </section>
  )
}
