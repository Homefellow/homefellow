import React from 'react'
import { Search, Check } from 'lucide-react'
import type { Entity } from './deviceContext'
import { Face } from './faces'

export function SearchBox({
  value,
  change,
  placeholder = 'Search',
  focus = false,
}: {
  value: string
  change: (val: string) => void
  placeholder?: string
  focus?: boolean
}) {
  return (
    <label className="search">
      <Search />
      <input
        type="search"
        aria-label={placeholder}
        value={value}
        onChange={(e) => change(e.target.value)}
        placeholder={placeholder}
        autoFocus={focus}
      />
    </label>
  )
}
export function Toggle({
  label,
  on,
  change,
  note,
  disabled = false,
}: {
  label: string
  on: boolean
  change: (v: boolean) => void
  note?: string
  disabled?: boolean
}) {
  return (
    <label className="row">
      <span className="grow">
        {label}
        {note && <small>{note}</small>}
      </span>
      <input
        role="switch"
        type="checkbox"
        checked={on}
        onChange={(e) => change(e.target.checked)}
        disabled={disabled}
      />
    </label>
  )
}
export function CheckButton({
  done,
  onClick,
  label,
  disabled = false,
}: {
  done?: boolean
  onClick: () => void
  label: string
  disabled?: boolean
}) {
  return (
    <button
      className="checkButton"
      type="button"
      role="checkbox"
      aria-label={label}
      aria-checked={!!done}
      disabled={disabled}
      onClick={onClick}
    >
      <span>{done && <Check />}</span>
    </button>
  )
}
export function Field({
  label,
  value,
  change,
  placeholder,
  type = 'text',
  required,
  min,
  max,
  focus,
  disabled,
  keyboard,
}: {
  label: string
  value?: string | number
  change: (v: string) => void
  placeholder?: string
  type?: string
  required?: boolean
  min?: string
  max?: string
  focus?: boolean
  disabled?: boolean
  keyboard?: Pick<
    React.InputHTMLAttributes<HTMLInputElement>,
    'inputMode' | 'autoComplete' | 'autoCorrect' | 'spellCheck' | 'autoCapitalize'
  >
}) {
  const props = {
    ...keyboard,
    'aria-label': label,
    placeholder,
    required,
    autoFocus: focus,
    disabled,
    value: value ?? '',
    onChange: (e: React.ChangeEvent<HTMLInputElement | HTMLTextAreaElement>) => change(e.target.value),
  }
  return (
    <label className="field">
      <span>{label}</span>
      {type === 'textarea' ? (
        <textarea {...props} />
      ) : (
        <input type={type} min={min} max={max} {...props} />
      )}
    </label>
  )
}
export function Choice({
  label,
  value,
  change,
  options,
  disabled = false,
}: {
  label: string
  value?: string | number
  change: (v: string) => void
  options: (string | [string, string])[]
  disabled?: boolean
}) {
  return (
    <label className="row">
      <span className="grow">{label}</span>
      <select
        aria-label={label}
        value={value ?? ''}
        disabled={disabled}
        onChange={(e) => change(e.target.value)}
      >
        {options.map((o) => {
          const [id, text] = typeof o === 'string' ? [o, o] : o
          return (
            <option value={id} key={id}>
              {text}
            </option>
          )
        })}
      </select>
    </label>
  )
}
export function PeoplePicker({
  selected,
  change,
  people,
  label = 'Who’s it for?',
}: {
  selected: string[]
  change: (ids: string[]) => void
  people: Pick<Entity, 'id' | 'name'>[]
  label?: string
}) {
  return (
    <div className="stack smallGap">
      <h3>{label}</h3>
      <div className="wrap">
        {people.map((person) => (
          <button
            type="button"
            key={person.id}
            className="chip"
            aria-pressed={selected.includes(person.id)}
            onClick={() =>
              change(
                selected.includes(person.id)
                  ? selected.filter((id) => id !== person.id)
                  : [...selected, person.id],
              )
            }
          >
            <Face who={person} size={22} />
            {person.name}
          </button>
        ))}
      </div>
    </div>
  )
}
