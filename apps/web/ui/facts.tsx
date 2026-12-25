import {
  type Fact,
  options,
  dateWords,
  factWords,
  installationOptions,
  invalidInterval,
  invalidAnswer,
} from './factValues'
import { contactField } from './factGroups'
import { EnergyInput, energyActions } from './energy'
import { DateField, RegistrationEditor } from './homeDates'
import { useState, useLayoutEffect, useId } from 'react'
import { Minus, Plus } from 'lucide-react'
import { Choice, Field } from './formControls'
import { IconButton } from './toolbar'
import { useDevice } from './deviceContext'
import { brandsFor, makes, models } from './equipmentCatalog'

// A reveal belongs to one active view. Leaving the tab or switching to a
// different simulated device masks even an editor that stays mounted.
export function useReveal(account: boolean, identity?: unknown, initiallyOpen = false) {
  const { active } = useDevice()
  // A delayed confirmation must never reveal a newly synced value.
  const [permit, grant] = useState<{ identity: unknown } | undefined>(() =>
    initiallyOpen ? { identity } : undefined,
  )
  const set = (visible: boolean) => grant(visible ? { identity } : undefined)
  useLayoutEffect(() => {
    if (!permit) return
    const hide = () => grant(undefined)
    if (!account || !active || document.hidden || permit.identity !== identity) {
      hide()
      return
    }
    document.addEventListener('visibilitychange', hide)
    window.addEventListener('pagehide', hide)
    window.addEventListener('blur', hide)
    return () => {
      document.removeEventListener('visibilitychange', hide)
      window.removeEventListener('pagehide', hide)
      window.removeEventListener('blur', hide)
    }
  }, [account, active, identity, permit])
  return [account && active && !!permit && permit.identity === identity, set] as const
}
const intervalUnits: [string, string][] = [
  ['D', 'Days'],
  ['W', 'Weeks'],
  ['M', 'Months'],
  ['Y', 'Years'],
]
const intervalPresets: [string, string][] = [
  ['', 'Not said'],
  ['P3M', '3 months'],
  ['P6M', '6 months'],
  ['P1Y', '1 year'],
  ['custom', 'Custom'],
]

function IntervalField({
  label,
  value,
  change,
  disabled,
}: {
  label: string
  value: string
  change: (value: string) => void
  disabled: boolean
}) {
  const d = useDevice()
  const id = useId()
  const count = value.slice(1, -1)
  const unit = value.slice(-1)
  const invalid = invalidInterval(value)
  const setCount = (n: string | number) => change('P' + n + unit)
  const select = (u: string) => change('P' + count + u)
  return (
    <div className="card intervalField">
      {d.sheet?.name !== 'fact' && (
        <>
          <span>{label}</span>
          <Choice
            label="Presets"
            disabled={disabled}
            value={intervalPresets.some(([key]) => value === key) ? value : 'custom'}
            options={intervalPresets}
            change={(v) => change(v === 'custom' ? 'P1M' : v)}
          />
        </>
      )}
      {value && (
        <>
          <div className="row">
            <input
              type="number"
              inputMode="numeric"
              min={1}
              max={9999}
              step={1}
              aria-label={label}
              aria-invalid={invalid}
              aria-describedby={invalid ? id : undefined}
              value={count}
              disabled={disabled}
              onChange={(e) => setCount(e.target.value)}
            />
            <span className="line">
              <IconButton
                label="Decrease interval"
                icon={Minus}
                disabled={disabled || invalid || +count <= 1}
                onClick={() => setCount(+count - 1)}
              />
              <IconButton
                label="Increase interval"
                icon={Plus}
                disabled={disabled || invalid || +count >= 9999}
                onClick={() => setCount(+count + 1)}
              />
            </span>
          </div>
          {invalid && (
            <small className="danger" id={id}>
              Enter a whole number from 1 to 9,999.
            </small>
          )}
          {d.android ? (
            <div className="wrap">
              {intervalUnits.map(([key, name]) => (
                <button
                  type="button"
                  className="chip"
                  key={key}
                  aria-pressed={unit === key}
                  disabled={disabled}
                  onClick={() => select(key)}
                >
                  {name}
                </button>
              ))}
            </div>
          ) : (
            <Choice
              label="Unit"
              disabled={disabled}
              value={unit}
              change={select}
              options={intervalUnits}
            />
          )}
        </>
      )}
    </div>
  )
}

export function FactField({
  fact: f,
  value,
  change,
  type,
  kind,
  make,
  unlocked = false,
  disabled = false,
  onUnfinished,
}: {
  fact: Fact
  value: string
  change: (text: string) => void
  type?: string
  kind?: string
  make?: string
  unlocked?: boolean
  disabled?: boolean
  onUnfinished?: (unfinished: boolean) => void
}) {
  const d = useDevice()

  const props = { value, change, label: f.label, disabled }
  if (type === 'appliance' && energyActions[f.id])
    return <EnergyInput id={f.id} value={value} change={change} disabled={disabled} />
  if (f.value_kind === 'choice') {
    const values = options(f.choices ?? [])
    if (value && !values.some(([key]) => key === value)) values.push([value, f.value_label || value])
    if (
      d.sheet?.name === 'fact' &&
      ['coverage_type', 'medical_specialty', 'dental_specialty'].includes(f.id)
    )
      return (
        <div className="stack smallGap">
          {values.map(([key, title]) => (
            <button
              type="button"
              key={key}
              className="chip"
              aria-pressed={key === value}
              disabled={disabled}
              onClick={() => change(key)}
            >
              {key ? title : 'Not sure yet'}
            </button>
          ))}
        </div>
      )
    return <Choice {...props} options={values} />
  }
  if (f.id === 'year' && type === 'vehicle') {
    const last = Number(d.today.slice(0, 4)) + 1
    const first = d.layout === 'mac' ? 1950 : 1900
    const years = Array.from({ length: last - first + 1 }, (_, i) => String(last - i))
    if (value && !years.includes(value)) years.unshift(value)
    if (d.layout === 'mac' || d.largeType || d.sheet?.name !== 'fact')
      return <Choice {...props} options={[['', 'Not said'], ...years]} />
    return (
      <label className="stack yearWheel">
        {f.label}
        <select
          size={6}
          aria-label={f.label}
          value={value}
          disabled={disabled}
          onChange={(e) => change(e.target.value)}
        >
          {!value && <option value="">Not said</option>}
          {years.map((year) => (
            <option key={year} value={year}>
              {year}
            </option>
          ))}
        </select>
      </label>
    )
  }
  if (f.value_kind === 'length') return <IntervalField {...props} />
  if (f.value_kind === 'yes_no')
    return (
      <Choice
        {...props}
        options={[
          ['', 'Not said'],
          ['true', 'Yes'],
          ['false', 'No'],
        ]}
      />
    )
  if (f.id === 'registration_expires') return <RegistrationEditor {...props} />
  if (f.value_kind === 'day_optional' || f.value_kind === 'day_year_optional')
    return (
      <DateField
        {...props}
        summary={dateWords(value)}
        birthday={f.value_kind === 'day_year_optional'}
        renewal={f.id === 'policy_renews'}
        onUnfinished={onUnfinished}
      />
    )
  if (f.id === 'account' && f.value && !unlocked) return <span>{factWords(f)}</span>
  if (f.id === 'installed_between') {
    const choices = installationOptions(+d.today.slice(0, 4))
    if (value && !choices.some(([v]) => v === value)) choices.push([value, factWords({ ...f, value })])
    return <Choice {...props} options={choices} />
  }
  let suggestions: string[] = []
  if (f.id === 'make' && type === 'vehicle') suggestions = makes(kind ?? '', true)
  if (f.id === 'model' && type === 'vehicle')
    suggestions = models(kind ?? '', make ?? '').map((model) => model.name)
  if (f.id === 'make' && type === 'appliance') suggestions = brandsFor(kind ?? '')
  if (suggestions.length)
    return (
      <label className="field">
        {f.label}
        <input
          list={d.status.device + '-' + f.id}
          value={value}
          placeholder="Choose or type"
          onChange={(e) => change(e.target.value)}
        />
        <datalist id={d.status.device + '-' + f.id}>
          {suggestions.map((s) => (
            <option key={s} value={s} />
          ))}
        </datalist>
      </label>
    )
  // Browsers report an incomplete number input as an empty value. Keep
  // the actual text until it can be saved or deliberately cleared.
  if (f.value_kind === 'number')
    return (
      <div className="stack smallGap">
        <Field {...props} keyboard={{ inputMode: 'numeric' }} />
        {invalidAnswer(f, value) && <small className="danger">Enter a whole number.</small>}
      </div>
    )
  return <Field {...props} type={f.value_kind === 'day' ? 'date' : 'text'} {...contactField(f.id)} />
}
