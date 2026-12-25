import { useState } from 'react'
import { CheckCircle, Copy, Lock, MapPin, Pencil, Plus, ShoppingBasket } from 'lucide-react'
import { Field } from './formControls'
import { Row } from './tableRows'
import { Sheet } from './actionSheet'
import { useDevice } from './deviceContext'
import { arrayOf, decode, flag, optional, rowId, shape, text } from './decode'
import { history, supplySheet, type Supply } from './maintenance'
import { useMaintenance } from './useMaintenance'
import { dateWords, factWords, type Fact } from './factValues'
import type { DisplayPage } from './factGroups'

export function Supplies({
  page,
  parts,
  edit,
}: {
  page: DisplayPage
  parts: Supply[]
  edit: (f: Fact) => void
}) {
  const d = useDevice()
  const facts: Fact[] = [...page.typed, ...page.typed_unfilled]
  const service = decode(optional(history), page.service)
  const [actions, setActions] = useState<string>()
  async function copy(f: Fact) {
    try {
      await navigator.clipboard.writeText(factWords(f))
      d.alert('Copied')
    } catch {
      d.alert('Copy is unavailable here. Open the detail to select the text.')
    }
  }
  function field(f: Fact, empty: string, location = false) {
    const value = f.value != null ? factWords(f) : null
    return (
      <>
        <Row
          title={value || empty}
          note={value && f.label}
          origin={'detail:' + f.id}
          icon={location ? <MapPin /> : value ? <Pencil /> : <Plus />}
          arrow={false}
          onClick={() => edit(f)}
          onMenu={value ? () => setActions(actions === f.id ? undefined : f.id) : undefined}
        />
        {actions === f.id && value && (
          <div className="wrap">
            <button type="button" className="chip" onClick={() => edit(f)}>
              Change
            </button>
            <button type="button" className="chip" onClick={() => copy(f)}>
              <Copy />
              Copy
            </button>
            <button type="button" className="chip" onClick={() => edit(f)}>
              Who set this?
            </button>
          </div>
        )}
      </>
    )
  }
  return (
    <>
      {parts.map((s) => {
        const part = facts.find((f) => f.id === s.detail),
          place = facts.find((f) => f.id === s.location_detail)
        if (!part) return null
        const last = s.work && service?.records.find((r) => r.work === s.work)
        const shopping = s.item && d.appAccess.has('lists')
        return (
          <section className="stack smallGap pageSupply" key={s.detail}>
            <h2 className="sectionTitle">{s.label}</h2>
            <div className="card">
              {field(part, part.id === 'filter_size' ? 'Add filter size' : 'Add filter code')}
              {place && field(place, 'Add filter location', true)}
              {last && (
                <small>
                  {last.on ? 'Last changed · ' + dateWords(last.on) : 'Change recorded · Date unknown'}
                </small>
              )}
              {(shopping || s.work) && (
                <div className="wrap supplyActions">
                  {shopping && (
                    <button
                      type="button"
                      aria-label={'Add to list · ' + s.label}
                      onClick={() => d.show('restock', { id: page.id, supply: s })}
                    >
                      <ShoppingBasket />
                      Add to list
                    </button>
                  )}
                  {s.work && (
                    <button
                      type="button"
                      aria-label={'Log change · ' + s.label}
                      onClick={() => d.show('service', { id: page.id, work: s.work ?? undefined })}
                    >
                      <CheckCircle />
                      Log change
                    </button>
                  )}
                </div>
              )}
            </div>
          </section>
        )
      })}
    </>
  )
}

export function Restock() {
  const d = useDevice()
  const { id, supply } = decode(supplySheet, d.sheet)
  const submit = useMaintenance()
  const [name, set] = useState('')
  const [error, problem] = useState('')
  const lists = decode(arrayOf(shape({ id: rowId, name: text, private: flag })), d.read('lists').lists)
  const create = () => {
    if (!name.trim()) return
    if (
      d.write('add_list', { name: name.trim() }, false, () =>
        problem('Couldn’t create this list. Check the name and try again.'),
      )
    ) {
      set('')
      problem('')
    }
  }
  function send(list: { id: string; name: string }) {
    // Echo only the shortcut the family reviewed, even if a new filter has
    // arrived in the meantime. The core verifies it before using the list.
    const result = submit({ kind: 'restock', entity: id, supply, list: list.id }, false, (r) =>
      problem(
        r.code === 'out_of_range'
          ? 'This supply or Lists has changed. Close this sheet and check the item again.'
          : 'Couldn’t add the item. Choose a list and try again.',
      ),
    )
    if (result) {
      d.alert((result.entry ? 'Added to ' : 'Already on ') + list.name, result.entry ?? undefined)
      d.close()
    }
  }
  return (
    <Sheet title="Add to a list" closeLabel="Cancel">
      <h3>{supply.item}</h3>
      <section className="card">
        {lists.map((list) => (
          <Row
            title={list.name}
            note={list.private ? 'Private' : undefined}
            icon={list.private ? <Lock /> : undefined}
            key={list.id}
            onClick={() => send(list)}
          />
        ))}
        {!lists.length && <p>Create a list below, then choose it here.</p>}
      </section>
      <h3>New shared list</h3>
      <section className="card stack">
        <Field label="List name" value={name} change={set} />
        <button className="soft" type="button" disabled={!name.trim()} onClick={create}>
          Create list
        </button>
      </section>
      {error && (
        <p role="status" className="danger">
          {error}
        </p>
      )}
    </Sheet>
  )
}
