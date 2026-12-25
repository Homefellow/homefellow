import { draftText, type AdditionDraft, type DraftChange } from './additionDraft'

import { energyFields, invalidPanelCount } from './energyFields'

const quantity = (values: string[], unit = '') => values.map((value) => [value, value + unit])
const labels: Record<string, string> = {
  panel_count: 'Number of panels',
  system_size: 'System size (kW)',
  inverter_type: 'Inverter type',
  storage_capacity: 'Capacity (kWh)',
  monitoring_app: 'Monitoring app',
}
const options: Record<string, string[][]> = {
  panel_count: quantity(['12', '16', '20', '24', '32']),
  system_size: quantity(['4', '6', '8', '10'], ' kW'),
  storage_capacity: quantity(['5', '10', '13.5', '15'], ' kWh'),
  inverter_type: [
    ['string', 'String'],
    ['microinverter', 'Microinverter'],
    ['hybrid', 'Hybrid'],
    ['other', 'Other'],
  ],
}
export const energyActions: Record<string, string> = {
  panel_count: 'Add panel count',
  system_size: 'Add system size (kW)',
  inverter_type: 'Choose inverter type',
  storage_capacity: 'Add capacity (kWh)',
  monitoring_app: 'Add monitoring app',
}

export function EnergyInput({
  id,
  value = '',
  change,
  disabled,
}: {
  id: string
  value?: string
  change: (answer: string) => void
  disabled?: boolean
}) {
  const label = labels[id]
  const invalid = id === 'panel_count' && invalidPanelCount(value)
  const mode = id === 'panel_count' ? 'numeric' : id === 'monitoring_app' ? 'text' : 'decimal'
  return (
    <div className="stack smallGap" role="group" aria-label={label + ' choices'}>
      <h3>{label}</h3>
      {options[id] && (
        <div className="wrap">
          {options[id].map(([v, text]) => (
            <button
              className="chip"
              type="button"
              key={v}
              disabled={disabled}
              aria-pressed={value === v}
              onClick={() => change(value === v ? '' : v)}
            >
              {text}
            </button>
          ))}
        </div>
      )}
      {id !== 'inverter_type' && (
        <input
          aria-label={label}
          value={value}
          inputMode={mode}
          aria-invalid={invalid || undefined}
          disabled={disabled}
          onChange={(e) => change(e.target.value)}
        />
      )}
      {invalid && (
        <small className="danger" role="alert">
          Enter a whole number of panels greater than zero.
        </small>
      )}
    </div>
  )
}

export function EnergyDetails({ v, patch }: { v: AdditionDraft; patch: (data: DraftChange) => void }) {
  return (
    <div className="card stack">
      {energyFields[v.kind].map((id) => (
        <EnergyInput
          key={id}
          id={id}
          value={draftText(v, id)}
          change={(value) => patch({ [id]: value })}
        />
      ))}
    </div>
  )
}
