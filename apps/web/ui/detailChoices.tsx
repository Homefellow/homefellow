import { useId, useState } from 'react'
import { applianceOptions } from './applianceCare'
import { Field } from './formControls'
import { useDevice, type Entity } from './deviceContext'
import { Drawing } from './vehicles'
import { makes, models, yearsFor, brandsFor } from './equipmentCatalog'
import type { Fact } from './factValues'

type VehicleDraft = {
  kind?: string | null
  make?: string | null
  model?: string | null
  year?: number | string | null
}

export function VehicleYears({
  item,
  selection,
  choose,
  initial = '',
  onTyping,
}: {
  item: VehicleDraft
  selection?: string
  choose: (value: string) => void
  initial?: string
  onTyping?: (digits?: string) => void
}) {
  const d = useDevice()
  const [all, expand] = useState(false)
  const [typing, type] = useState(!!initial)
  const [digits, set] = useState(initial)
  const valid = /^[1-9]\d{3}$/.test(digits)
  const years = yearsFor(item, +d.today.slice(0, 4))
  // A saved or decoded year can be absent from this particular catalog.
  const choices = [...new Set([Number(item.year), ...years].filter(Boolean))]
  const update = (v: string) => {
    set(v)
    onTyping?.(v)
  }
  return (
    <div className="entryFlow stack smallGap" role="group" aria-label="Model year">
      {typing ? (
        <>
          <Field label="Four-digit year" value={digits} change={update} focus />
          {digits && !valid && <small>Enter a four-digit year.</small>}
          <div className="wrap">
            <button
              className="solid"
              type="button"
              disabled={!valid}
              onClick={() => {
                choose(digits)
                onTyping?.()
                set('')
                type(false)
              }}
            >
              Use year
            </button>
            <button
              className="soft"
              type="button"
              onClick={() => {
                type(false)
                set('')
                onTyping?.()
              }}
            >
              Back to years
            </button>
          </div>
        </>
      ) : (
        <>
          <div className="tiles">
            {choices.slice(0, all ? undefined : 12).map((year) => (
              <button
                type="button"
                key={year}
                aria-pressed={String(year) === String(selection ?? item.year)}
                onClick={() => choose(String(year))}
              >
                {year}
              </button>
            ))}
          </div>
          <div className="wrap">
            {choices.length > 12 && !all && (
              <button type="button" className="chip" onClick={() => expand(true)}>
                Earlier years
              </button>
            )}
            <button
              type="button"
              className="chip"
              onClick={() => {
                type(true)
                onTyping?.(digits)
              }}
            >
              Type a year
            </button>
          </div>
        </>
      )}
    </div>
  )
}
export function ModelTiles({
  item,
  choose,
  current,
}: {
  item: VehicleDraft
  choose: (name: string, body: string) => void
  current?: string
}) {
  const [filter, set] = useState('')
  const d = useDevice()
  const list = models(item.kind ?? '', item.make ?? '')
  const yearHint = useId()
  const thisYear = +d.today.slice(0, 4)
  const selectedYear = Number(item.year)
  type Model = (typeof list)[number]
  const matches = (m: Model) =>
    !selectedYear || m.years.some(([a, b]) => selectedYear >= a && selectedYear <= b)
  const recent = (m: Model) => (m.years.at(-1)?.[1] ?? 0) >= thisYear - 1
  const choices = list.filter((m) => m.name.toLowerCase().includes(filter.trim().toLowerCase()))
  if (list.length > 10 || selectedYear)
    choices.sort(
      (a, b) =>
        Number(b.name === item.model) - Number(a.name === item.model) ||
        Number(matches(b)) - Number(matches(a)) ||
        Number(recent(b)) - Number(recent(a)) ||
        (recent(a) ? a.years[0][0] - b.years[0][0] : 0) ||
        a.name.localeCompare(b.name),
    )
  return (
    <>
      {list.length > 10 && <Field label="Find a model" value={filter} change={set} />}
      <div className="tiles pairs">
        {choices.map((m, i) => {
          const until = m.years.at(-1)?.[1]
          const hint = until && until < thisYear ? yearHint + '-' + i : undefined
          return (
            <button
              key={m.name}
              type="button"
              aria-describedby={hint}
              aria-pressed={m.name === current}
              onClick={() => choose(m.name, m.body)}
            >
              <Drawing body={m.body} />
              {m.name}
              {hint && (
                <small id={hint} aria-hidden>
                  Until {until}
                </small>
              )}
            </button>
          )
        })}
      </div>
      {!choices.length && <small>No match. You can type a model below.</small>}
    </>
  )
}

export function customDestination(location = '') {
  return location.trim().toLowerCase() === 'kitchen'
    ? 'Find it in Kitchen and Home systems.'
    : 'Find it in Home systems. Choose Kitchen to also see it there.'
}
export function DetailChoices({
  p,
  fact,
  value,
  change,
}: {
  p: Entity
  fact: Fact
  value: string
  change: (v: string) => void
}) {
  const d = useDevice()
  const car = p.entity_type === 'vehicle' && p.kind === 'car'
  const appliance = p.entity_type === 'appliance'
  const brand = fact.id === 'make'
  const options = brand
    ? car
      ? makes('car')
      : brandsFor(p.kind ?? '')
    : applianceOptions(fact.id, p.kind ?? '')
  const model = car && fact.id === 'model'
  const known = model && models('car', p.make ?? '').some((m) => m.name === value)
  const mismatch =
    known && p.year && !yearsFor({ ...p, model: value }, +d.today.slice(0, 4)).includes(p.year)
  return (
    <div className="entryFlow stack">
      {model && (
        <>
          <ModelTiles item={p} current={value} choose={change} />
          {mismatch && (
            <small>Our list doesn’t include {p.year} for this model. Your saved year will stay.</small>
          )}
        </>
      )}
      {appliance && !brand && (
        <>
          <h3>{p.name}</h3>
          {fact.id !== 'location' && (
            <small>{[p.make, p.model, p.location].filter(Boolean).join(' · ')}</small>
          )}
          {fact.id === 'filter_size' ? (
            <p>Match the size printed on the edge of the filter, or type it below.</p>
          ) : fact.id !== 'location' ? (
            <p>Where do you find the filter?</p>
          ) : (
            p.kind === 'other' && <p>{customDestination(value)}</p>
          )}
        </>
      )}
      {!!options.length && (
        <div className={brand ? 'tiles' : 'wrap'}>
          {options.map((label) => (
            <button
              key={label}
              type="button"
              className={brand ? '' : 'chip'}
              aria-pressed={value.toLowerCase() === label.toLowerCase()}
              onClick={() => change(label)}
            >
              {label}
            </button>
          ))}
        </div>
      )}
      {car && brand && p.model && value !== p.make && (
        <small>The model will stay {p.model}. You can change it separately.</small>
      )}
      <Field
        label={fact.label}
        placeholder={fact.id === 'filter_size' ? 'Another size' : 'Choose or type'}
        value={value}
        change={change}
      />
    </div>
  )
}
