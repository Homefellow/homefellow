import { layer } from './sheets'
import { useFitText } from './fitText'
import { useState, useLayoutEffect, useRef, useId } from 'react'
import { Check, ChevronRight, Users } from 'lucide-react'
import { Face } from './faces'
import { useDevice, type Entity } from './deviceContext'
import { Sheet } from './actionSheet'
import { MacPicker } from './macForms'

export function PersonalText({
  label,
  placeholder,
  hint,
  value,
  change,
  title = false,
  focus = false,
}: {
  label: string
  placeholder?: string
  hint?: string
  value: string
  change: (value: string) => void
  title?: boolean
  focus?: boolean
}) {
  const control = useFitText(value)
  const hintId = useId()
  return (
    <>
      <textarea
        ref={control}
        aria-describedby={hint ? hintId : undefined}
        rows={1}
        aria-label={label}
        className={title ? 'personalLead' : 'personalText'}
        placeholder={placeholder ?? label}
        required={title}
        autoFocus={focus}
        enterKeyHint="done"
        autoCapitalize="sentences"
        autoCorrect="off"
        value={value}
        onChange={(e) => change(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) {
            e.preventDefault()
            e.currentTarget.blur()
          }
        }}
      />
      {hint && <small id={hintId}>{hint}</small>}
    </>
  )
}

interface Picks {
  selected: string[]
  change: (ids: string[]) => void
}

function toggle(ids: string[], id: string) {
  return ids.includes(id) ? ids.filter((v) => v !== id) : [...ids, id]
}

// Match the face tiles used in personal event and to-do forms. Full names
// stay on the buttons even when a long name needs a second line.
function FaceTiles({
  people,
  selected,
  change,
  anyone = false,
}: Picks & { people: Entity[]; anyone?: boolean }) {
  const d = useDevice()
  return (
    <div className="formFaceTiles">
      {anyone && (
        <button type="button" aria-pressed={!selected[0]} onClick={() => change([])}>
          <span className="formAnyone">
            <Users />
          </span>
          <span>Anyone</span>
        </button>
      )}
      {people.map((p) => (
        <button
          type="button"
          key={p.id}
          aria-pressed={selected.includes(p.id)}
          title={p.name}
          onClick={() => change(anyone ? [p.id] : toggle(selected, p.id))}
        >
          <Face who={p} size={d.layout === 'mac' ? 40 : 48} ring={selected.includes(p.id)} />
          {selected.includes(p.id) && (
            <i>
              <Check />
            </i>
          )}
          <span>{p.name}</span>
        </button>
      ))}
    </div>
  )
}

export function EventParticipants({ selected, change }: Picks) {
  const d = useDevice()
  const people = d.family.filter((p) => !p.left)
  // Keep existing links to other household items reachable when editing.
  const existing = d.entities.filter(
    (p) => selected.includes(p.id) && !people.some((member) => member.id === p.id),
  )
  const [extras] = useState(existing)
  if (d.layout !== 'mac')
    return (
      <section className="personalSection">
        <h3>Who’s it for?</h3>
        <div className="card">
          <FaceTiles people={people.concat(extras)} selected={selected} change={change} />
        </div>
      </section>
    )
  return (
    <div className="macPair" role="group" aria-label="Who’s it for?">
      <span>Who’s it for?</span>
      <FaceTiles people={people.concat(extras)} selected={selected} change={change} />
    </div>
  )
}

export function TaskAssignee({ who, change }: { who: string; change: (id: string) => void }) {
  const d = useDevice()
  if (d.layout !== 'mac')
    return (
      <section className="personalSection">
        <h3>Who’s doing it?</h3>
        <div className="card">
          <FaceTiles
            people={d.groups.people.filter((p) => !p.left)}
            anyone
            selected={[who]}
            change={(ids) => change(ids[0] ?? '')}
          />
        </div>
      </section>
    )
  return (
    <div className="macPair" role="group" aria-label="Who’s doing it?">
      <span>Who’s doing it?</span>
      <FaceTiles
        people={d.groups.people.filter((p) => !p.left)}
        anyone
        selected={[who]}
        change={(ids) => change(ids[0] ?? '')}
      />
    </div>
  )
}

function AboutPicker({ selected, change, sheet = false }: Picks & { sheet?: boolean }) {
  const d = useDevice()
  const [picked, pick] = useState(selected)
  const other = [...d.groups.vehicles, ...d.groups.appliances, ...d.groups.providers].filter(
    (p) => !p.left,
  )
  const contents = (
    <div className={sheet ? 'aboutOptions' : 'macAboutScroll'}>
      <FaceTiles people={d.family.filter((p) => !p.left)} selected={picked} change={pick} />
      {other.map((p) => (
        <button
          key={p.id}
          type="button"
          className="row"
          aria-pressed={picked.includes(p.id)}
          onClick={() => pick(toggle(picked, p.id))}
        >
          <Face who={p} size={30} />
          <span className="grow">
            {p.name}
            {p.kind_label && <small>{p.kind_label}</small>}
          </span>
          {picked.includes(p.id) && <Check />}
        </button>
      ))}
    </div>
  )
  if (sheet)
    return (
      <Sheet title="What’s it about?" submit={() => change(picked)} label="Done">
        {contents}
      </Sheet>
    )
  return (
    <>
      <h3>What’s it about?</h3>
      {contents}
      <div className="line actionFooter">
        <button type="button" className="solid" onClick={() => change(picked)}>
          Done
        </button>
      </div>
    </>
  )
}

export function TaskAboutSheet() {
  const d = useDevice()
  const { chosen, apply } = layer(d.sheet, 'taskAbout')
  return (
    <AboutPicker
      selected={chosen}
      sheet
      change={(ids) => {
        apply(ids)
        d.close()
      }}
    />
  )
}

export function TaskAboutField({ selected, change }: Picks) {
  const d = useDevice()
  const openExample = useRef(d.layout !== 'mac' && d.sheet?.openPicker === 'about')
  useLayoutEffect(() => {
    if (!openExample.current) return
    openExample.current = false
    d.show('taskAbout', { chosen: selected, apply: change })
  }, [d, selected, change])
  const names = d.entities.filter((e) => selected.includes(e.id))
  const summary = names.length ? names.map((p) => p.name).join(', ') : 'Optional'
  const label = 'What’s it about? ' + summary
  if (d.layout !== 'mac')
    return (
      <section className="personalSection">
        <h3>What’s it about?</h3>
        <button
          type="button"
          className="card row aboutButton"
          aria-label={label}
          onClick={() => d.show('taskAbout', { chosen: selected, apply: change })}
        >
          {names.slice(0, 3).map((p) => (
            <Face who={p} key={p.id} size={28} />
          ))}
          <span className="grow">{summary}</span>
          <ChevronRight />
        </button>
      </section>
    )
  return (
    <div className="macPair macAboutField">
      <span>What’s it about?</span>
      <MacPicker
        label={label}
        title="What’s it about?"
        className="macAboutPopover"
        openOnMount={d.sheet?.openPicker === 'about'}
        side
        content={(dismiss) => (
          <AboutPicker
            selected={selected}
            change={(ids) => {
              change(ids)
              dismiss()
            }}
          />
        )}
      >
        {names.slice(0, 3).map((p) => (
          <Face who={p} key={p.id} size={22} />
        ))}
        <span className="grow">{summary}</span>
        <ChevronRight />
      </MacPicker>
    </div>
  )
}
