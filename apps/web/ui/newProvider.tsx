import { additionDelivery } from './additionActions'
import { useState } from 'react'
import { ChevronDown } from 'lucide-react'
import { Field } from './formControls'
import { Sheet } from './actionSheet'
import { useDevice } from './deviceContext'
import type { Reply } from './contracts'
import { invalidAnswer, choices, type Fact } from './factValues'
import { FactField } from './facts'
import { newEntity } from './entry'

export const roleLabel = (roles: Reply<'choices'>['choices'], id?: string) =>
  id === 'other' ? 'Something else' : (roles.find((r) => r.id === id)?.label ?? 'Provider')
export function RoleChoices({
  roles,
  current,
  choose,
}: {
  roles: Reply<'choices'>['choices']
  current?: string
  choose: (role: string) => void
}) {
  return (
    <div className="wrap roleChoices">
      {roles.map((r) => (
        <button
          key={r.id}
          type="button"
          className="chip"
          aria-pressed={current === r.id}
          onClick={() => choose(r.id)}
        >
          {roleLabel(roles, r.id)}
        </button>
      ))}
    </div>
  )
}
// A provider entered from the relationship picker gets a page first. The
// following role confirmation creates the link, independently undoable.
export function NewProvider({
  initialName,
  cancel,
  choose,
}: {
  initialName: string
  cancel: () => void
  choose: (id: string, role?: string) => void
}) {
  const d = useDevice()
  const [delivery] = useState(additionDelivery)
  const [name, setName] = useState(initialName)
  const [role, setRole] = useState('')
  const [values, set] = useState<Record<string, string>>({})
  const [extra, expand] = useState(false)
  const [accepted, allow] = useState('')
  const text = name.trim()
  const match = text
    ? d
        .read('find', { query: text, limit: 5 })
        .found.find((r) => !r.gone && r.score >= 97 && r.entity_type === 'provider')
    : undefined
  const duplicate = match && match.id !== accepted
  const changed = text !== initialName || !!role || Object.values(values).some(Boolean)
  const fields: Fact[] = role
    ? d
        .read('details_for', { type: 'provider', kind: role })
        .details.filter(
          (f: Fact) =>
            f.id !== 'roadside_phone' ||
            !values.coverage_type ||
            ['car_insurance', 'other'].includes(values.coverage_type),
        )
    : []
  const roles = choices(d, 'provider', 'does')
  const change = (id: string) => (value: string) => set((old) => ({ ...old, [id]: value }))
  const incomplete = fields.some((f) => invalidAnswer(f, values[f.id]))
  const add = () => {
    if (!text || duplicate || incomplete) return
    const entity = newEntity({ ...values, type: 'provider', does: role, for: [] }, text, fields)
    const result = delivery.create(d, entity)
    if (result) choose(result.id, role || undefined)
  }
  return (
    <Sheet
      title="New provider"
      close={cancel}
      closeLabel="Cancel"
      discard={changed ? 'Discard changes?' : undefined}
      mainButton
      label={text && text.length < 26 ? 'Add ' + text : 'Add provider'}
      submit={add}
      disabled={!text || !!duplicate || incomplete}
    >
      <Field
        label="Name"
        value={name}
        change={(value) => {
          setName(value)
          allow('')
        }}
        required
        focus
        placeholder="Name of person or company"
      />
      {duplicate && (
        <div className="stack smallGap duplicate">
          <p>{match.name} is already here.</p>
          <div className="wrap">
            <button
              type="button"
              className="chip"
              onClick={() => choose(match.id, match.kind ?? undefined)}
            >
              Open {match.name}
            </button>
            <button type="button" className="chip" onClick={() => allow(match.id)}>
              Add another
            </button>
          </div>
        </div>
      )}
      <small>Add their page now. Choose the role on the next step to link it.</small>
      <h3>What they do</h3>
      <RoleChoices roles={roles} current={role} choose={(r) => setRole(role === r ? '' : r)} />
      <button
        type="button"
        className="line disclosure"
        aria-expanded={extra}
        onClick={(e) => {
          if (!extra || e.currentTarget.form?.reportValidity()) expand(!extra)
        }}
      >
        More about {text || 'them'} <ChevronDown />
      </button>
      {extra && (
        <div className="card stack">
          {[
            ['phone', 'Phone'],
            ['email', 'Email'],
            ['website', 'Website'],
            ['address', 'Address'],
            ['account', role === 'insurer' ? 'Policy or member number' : 'Account'],
          ].map(([id, label]) => (
            <Field
              key={id}
              label={label}
              value={values[id]}
              type={id === 'email' ? 'email' : 'text'}
              change={change(id)}
            />
          ))}
          {fields.map((f) => (
            <FactField
              type="provider"
              kind={role}
              key={f.id}
              fact={f}
              value={values[f.id] || ''}
              change={change(f.id)}
            />
          ))}
          <small>Use fictional details only.</small>
        </div>
      )}
    </Sheet>
  )
}
