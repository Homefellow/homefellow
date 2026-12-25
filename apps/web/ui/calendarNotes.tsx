import { useDevice } from './deviceContext'

// Calendar descriptions are plain text. Only recognized addresses and
// numbers get controls, never HTML, custom schemes, previews or requests.
const actions =
  /(?:https?:\/\/|www\.)[^\s<>"']+|[\w.%+-]+@[\w.-]+\.[a-z]{2,}|(?:\+?\d{1,3}[-. ]?)?(?:\(\d{3}\)\s*|\d{3}[-. ]?)?\d{3}[-. ]\d{4}\b/gi

export function CalendarNotes({ text, cut, shared }: { text: string; cut: boolean; shared: boolean }) {
  const d = useDevice()
  const pieces = []
  let start = 0
  if (!shared)
    for (const part of text.matchAll(actions)) {
      const value = part[0].replace(/[.,!?:;)\]]+$/, '')
      const label = /^(?:https?:\/\/|www\.)/i.test(value)
        ? 'Open link'
        : value.includes('@')
          ? 'Email'
          : 'Call'
      pieces.push(text.slice(start, part.index))
      pieces.push(
        <button
          className="noteAction"
          key={part.index}
          type="button"
          onClick={() => d.show('localAction', { label, detail: value })}
        >
          {value}
        </button>,
      )
      start = part.index + value.length
    }
  return (
    <div className="calendarNote">
      <h2 className="sectionTitle">From the calendar</h2>
      <p>
        {pieces}
        {text.slice(start)}
        {cut && '…'}
      </p>
      {cut && <small>The rest is in the source calendar.</small>}
    </div>
  )
}
