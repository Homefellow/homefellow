import { useId, useRef, useState } from 'react'
import { Lock, LockOpen, Plus, Trash2 } from 'lucide-react'
import { Face } from './faces'
import { Field, Toggle } from './formControls'
import { Message, Row } from './tableRows'
import { Sheet } from './actionSheet'
import { useDevice } from './deviceContext'
import { format, plus } from './date'
import { dateWords } from './factValues'
import { useRowMenu } from './swipe'

type Note = {
  id: string
  on?: string | null
  by?: string | null
  private: boolean
  text: string
  edit_revision: string
}

function PageNote({ id, note, editable }: { id: string; note: Note; editable: boolean }) {
  const d = useDevice()
  const header = useId()
  const button = useRef<HTMLButtonElement>(null)
  const menu = useRowMenu(editable && d.canOpenMenu, () => {
    // A long press in WebKit doesn't focus the button. Keep the anchor
    // and focus target for dismissal even if this note moves during sync.
    button.current?.focus({ preventScroll: true })
    d.show('noteMenu', { id, note })
  })
  const who = note.by && d.entity(note.by)
  const date =
    note.on && (note.on.slice(0, 4) === d.today.slice(0, 4) ? format(note.on) : dateWords(note.on))
  const head = [date, who && who.name].filter(Boolean).join(', ')
  return (
    <button
      type="button"
      ref={button}
      {...menu}
      aria-describedby={head || note.private ? header : undefined}
      className="row pageNote"
      disabled={!editable}
      onClick={() => d.show('note', { id, note })}
    >
      {(head || note.private) && (
        <small id={header} aria-hidden>
          {who && <Face who={who} size={20} ring={false} />}
          {head && <span>{head}</span>}
          {note.private && (
            <span className="notePrivacy">
              <Lock aria-hidden />
              Private
            </span>
          )}
        </small>
      )}
      <span>{note.text}</span>
    </button>
  )
}

export function PageNotes({ id, notes, editable }: { id: string; notes: Note[]; editable: boolean }) {
  const d = useDevice()
  return (
    <section className="pageNotes stack smallGap">
      <h2 className="sectionTitle">Notes</h2>
      <div className="card">
        {notes.map((note) => (
          <PageNote key={note.id} id={id} note={note} editable={editable} />
        ))}
        {editable ? (
          <Row title="Add a note" icon={<Plus />} arrow={false} onClick={() => d.show('note', { id })} />
        ) : (
          !notes.length && <Row title="No notes yet." />
        )}
      </div>
    </section>
  )
}

export function NoteSheet({ id, editable }: { id: string; editable: boolean }) {
  const d = useDevice(),
    sheet = d.sheet!
  // Hold the revision the user acted on. This also guards one-step
  // changes and removals against edits made while the menu is open.
  const note: Note | undefined = sheet.note
  const [on, set] = useState(note?.on || d.today)
  const [text, edit] = useState(note?.text || '')
  const [hidden, hide] = useState(!!note?.private)
  const latest = plus(d.today, 366)
  const target = note && { note: note.id, revision: note.edit_revision }
  const remove = () => {
    if (target && d.write('remove_note', target, 'Removed')) d.close()
  }
  if (!editable)
    return (
      <Sheet title="Note">
        <Message>This page is no longer active.</Message>
      </Sheet>
    )
  if (sheet.name === 'noteMenu' && note && target) {
    return (
      <Sheet title="Note">
        <section className="card">
          <Row
            title={note.private ? 'Show on family screens' : 'Keep off family screens'}
            icon={note.private ? <LockOpen /> : <Lock />}
            onClick={() => {
              if (d.write('change_note', { ...target, private: !note.private }, 'Saved')) d.close()
            }}
          />
          <Row title="Remove" className="danger" icon={<Trash2 />} onClick={remove} />
        </section>
      </Sheet>
    )
  }
  const save = () => {
    const values = { on, text: text.trim(), private: hidden }
    const result = target
      ? d.write('change_note', { ...target, ...values }, 'Saved')
      : d.write('add_note', { entity: id, ...values }, 'Added')
    if (result) d.close()
  }
  return (
    <Sheet
      title={note ? 'Note' : 'New note'}
      label="Save"
      submit={save}
      disabled={!text.trim() || !on || on > latest}
    >
      <Field
        label="Note"
        value={text}
        change={edit}
        type="textarea"
        focus
        required
        placeholder="Groomed. Asked for a shorter cut next time."
      />
      <Field label="Date" type="date" value={on} change={set} max={latest} required />
      {on > latest && <small>Choose a date no later than {dateWords(latest)}.</small>}
      <Toggle label="Private" note="Never shown on a family screen." on={hidden} change={hide} />
      {note && (
        <button type="button" className="danger" onClick={remove}>
          Remove
        </button>
      )}
    </Sheet>
  )
}
