// The core picks the inputs for a particular action. Preserve the original
// data (including punctuation in item names) when a control didn't change.
import { arrayOf, decode, eventStart, fullDate, text, type Checked } from '../decode'
import type { CardEdit, proposal } from '../contracts/ask'
import type { proposalInput } from '../contracts/records'

type Input = Checked<typeof proposalInput>
export type DraftValues = Partial<Record<Input['key'], string>>

function control(kind: Input['kind']) {
  switch (kind) {
    case 'items':
      return { type: 'textarea', placeholder: 'Separate items with commas or new lines' }
    case 'multiline':
      return { type: 'textarea' }
    case 'event_time':
      return { type: 'text', placeholder: 'YYYY-MM-DD or YYYY-MM-DDTHH:MM' }
    case 'day':
      return { type: 'date' }
    case 'phone':
      return { type: 'tel' }
    case 'email':
      return { type: 'email' }
    case 'text':
      return { type: 'text' }
  }
}

export function editable(card: Checked<typeof proposal>) {
  if (card.status.state !== 'pending') return []
  return (card.edit_fields ?? []).map((field) => {
    const value = (field.key === 'ends' ? field.last_day : undefined) ?? card.payload[field.key]
    const initial =
      field.kind === 'items' ? decode(arrayOf(text), value).join(', ') : decode(text, value ?? '')
    return { ...field, ...control(field.kind), initial }
  })
}

export function editChanges(fields: ReturnType<typeof editable>, values: DraftValues): CardEdit | null {
  if (!fields.length) return null
  const edit: CardEdit = {}
  for (const { key, kind, initial } of fields) {
    const value = values[key]?.trim()
    if (value === undefined || value === initial) continue
    if (!value) return null
    if (key === 'items') {
      edit.items = value
        .split(/[,\n]/)
        .map((s) => s.trim())
        .filter(Boolean)
      if (!edit.items.length) return null
    } else if (kind === 'event_time') {
      const time = value.replace(' ', 'T')
      if (!eventStart(time)) return null
      if (key === 'ends' && fullDate(time)) edit.last_day = time
      else edit[key] = time
    } else {
      if (kind === 'day' && !fullDate(value)) return null
      edit[key] = value
    }
  }
  return edit
}
