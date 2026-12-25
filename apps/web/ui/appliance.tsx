import { useState } from 'react'
import { Choice, Field, Toggle } from './formControls'
import { type AdditionDraft, type DraftChange } from './additionDraft'
import { applianceOptions, filterSizes, filterMonths, filterIntervals } from './applianceCare'
import { filterFrequency, validAlarmCount } from './entry'

type Input = { v: AdditionDraft; patch: (delta: DraftChange) => void }

export function Options({
  label,
  choices,
  selected,
  choose,
}: {
  label: string
  choices: string[][]
  selected?: string
  choose: (value: string | undefined) => void
}) {
  return (
    <div className="stack smallGap" role="group" aria-label={label}>
      <h2 className="sectionTitle">{label}</h2>
      <div className="wrap">
        {choices.map(([id, text]) => (
          <button
            type="button"
            key={id}
            className="chip"
            aria-pressed={selected === id}
            onClick={() => choose(selected === id ? undefined : id)}
          >
            {text}
          </button>
        ))}
      </div>
    </div>
  )
}
function LastTime({ v, patch }: Input) {
  const batteries = v.kind === 'smoke_alarm',
    heater = v.kind === 'water_heater'
  const months = [
    ['thisMonth', 'This month'],
    ['oneToThree', '1 to 3 months ago'],
    ['threeToSix', '3 to 6 months ago'],
  ]
  const years = [
    ['thisYear', 'This year'],
    ['lastYear', 'Last year'],
  ]
  const tank = [
    ['thisYear', 'This year'],
    ['never', 'Never'],
  ]
  return (
    <Options
      label={
        batteries
          ? 'When were the batteries changed?'
          : heater
            ? 'When was the tank last flushed?'
            : 'When was the filter last changed?'
      }
      choices={[
        ...(batteries ? years : heater ? tank : months),
        ['longer', 'Longer ago'],
        ['unknown', 'Don’t know'],
      ]}
      selected={v.last}
      choose={(last) => patch({ last })}
    />
  )
}
function SmokeAlarms({ v, patch }: Input) {
  const [other, setOther] = useState(
    !!v.battery_type && !['AA', '9-volt', 'sealed'].includes(v.battery_type),
  )
  return (
    <>
      <Field
        label="How many smoke alarms?"
        value={v.alarm_count}
        type="number"
        min="1"
        max="99"
        change={(alarm_count) => patch({ alarm_count })}
      />
      {!validAlarmCount(v.alarm_count) && (
        <small className="danger">Enter a whole number from 1 to 99.</small>
      )}
      <Options
        label="What battery do they take?"
        choices={[
          ['9-volt', '9-volt'],
          ['AA', 'AA'],
          ['sealed', 'Sealed, lasts 10 years'],
          ['other', 'Other'],
          ['', 'Don’t know'],
        ]}
        selected={other ? 'other' : v.battery_type}
        choose={(choice) => {
          setOther(choice === 'other')
          patch({
            battery_type: choice === 'other' ? undefined : choice,
            ...(choice === 'sealed' ? { last: undefined } : {}),
          })
        }}
      />
      {other && (
        <Field
          label="What batteries?"
          value={v.battery_type}
          placeholder="CR123A"
          change={(battery_type) => patch({ battery_type })}
        />
      )}
      <div className="card">
        <Toggle
          label="Remind me to test the alarms monthly"
          on={!!v.monthlyTests}
          change={(monthlyTests) => patch({ monthlyTests: monthlyTests || undefined })}
        />
        {v.battery_type !== 'sealed' && (
          <Toggle
            label="Remind me to change the batteries yearly"
            on={!!v.last}
            change={(on) => patch({ last: on ? 'unknown' : undefined })}
          />
        )}
      </div>
      {v.battery_type !== 'sealed' && v.last && <LastTime v={v} patch={patch} />}
    </>
  )
}
function WaterHeater({ v, patch }: Input) {
  return (
    <>
      <Options
        label="Fuel"
        choices={[
          ['gas', 'Gas'],
          ['electric', 'Electric'],
          ['oil', 'Oil'],
          ['propane', 'Propane'],
          ['other', 'Other'],
          ['', 'Don’t know'],
        ]}
        selected={v.fuelOther != null ? 'other' : v.fuel}
        choose={(f) =>
          patch({ fuel: f === 'other' ? undefined : f, fuelOther: f === 'other' ? '' : undefined })
        }
      />
      {v.fuelOther != null && (
        <Field
          label="What fuel?"
          placeholder="Wood pellets"
          value={v.fuelOther}
          change={(fuelOther) => patch({ fuelOther })}
        />
      )}
      <Options
        label="Water heater type (optional)"
        choices={[
          ['tank', 'Tank'],
          ['tankless', 'Tankless'],
        ]}
        selected={v.water_heater_type}
        choose={(water_heater_type) => patch({ water_heater_type, last: undefined })}
      />
      {v.water_heater_type === 'tank' && (
        <>
          <div className="card">
            <Toggle
              label="Remind me to flush the tank yearly"
              on={!!v.last}
              change={(on) => patch({ last: on ? 'unknown' : undefined })}
            />
          </div>
          {v.last && <LastTime v={v} patch={patch} />}
        </>
      )}
    </>
  )
}
function Filters({ v, patch }: Input) {
  const fridge = v.kind === 'fridge'
  const [typing, type] = useState(!!v.filter_size && !filterSizes.includes(v.filter_size))
  const place = fridge ? 'water_filter_location' : 'filter_location'
  return (
    <>
      {fridge ? (
        <>
          <Options
            label="Does it have a water filter?"
            choices={[
              ['yes', 'Yes'],
              ['no', 'No'],
            ]}
            selected={v.waterFilter}
            choose={(waterFilter) =>
              patch({
                waterFilter,
                water_filter_model: undefined,
                water_filter_location: undefined,
                last: undefined,
                filterMonths: undefined,
              })
            }
          />
          {v.waterFilter === 'yes' && (
            <Field
              label="Filter code (optional)"
              value={v.water_filter_model}
              change={(water_filter_model) => patch({ water_filter_model })}
            />
          )}
        </>
      ) : (
        <>
          <small>Look for the size printed on the filter’s edge.</small>
          <Options
            label="Filter size, if you know it"
            choices={[
              ...filterSizes.map((size) => [size, size]),
              ['other', 'Another size'],
              ['', 'Don’t know'],
            ]}
            selected={typing ? 'other' : v.filter_size}
            choose={(size) => {
              type(size === 'other')
              patch({ filter_size: size === 'other' ? undefined : size })
            }}
          />
          {typing && (
            <Field
              label="Filter size"
              placeholder="16 × 24 × 2"
              value={v.filter_size}
              change={(filter_size) => patch({ filter_size })}
            />
          )}
        </>
      )}
      {(!fridge || v.waterFilter === 'yes') && (
        <>
          <Options
            label="Where is the filter?"
            choices={applianceOptions(place, v.kind).map((p) => [p, p])}
            selected={v[place]}
            choose={(location) => patch({ [place]: location })}
          />
          <Field
            label="Filter location (optional)"
            value={v[place]}
            change={(location) => patch({ [place]: location })}
          />
          <div className="card">
            <Toggle
              label="Remind me to change the filter"
              on={!!v.last}
              change={(on) => patch({ last: on ? 'unknown' : undefined })}
            />
            {v.last && (
              <Choice
                label="Repeat"
                value={String(v.filterMonths ?? filterMonths(v.kind))}
                change={(value) => patch({ filterMonths: Number(value) })}
                options={filterIntervals.map((n) => [String(n), filterFrequency(n)] as [string, string])}
              />
            )}
          </div>
          {v.last && <LastTime v={v} patch={patch} />}
        </>
      )}
    </>
  )
}
export function EquipmentQuestions(props: Input) {
  switch (props.v.kind) {
    case 'smoke_alarm':
      return <SmokeAlarms {...props} />
    case 'water_heater':
      return <WaterHeater {...props} />
    default:
      return <Filters {...props} />
  }
}
