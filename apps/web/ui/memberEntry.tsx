import { useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { ChevronRight, ChevronDown } from 'lucide-react'
import { Toggle } from './formControls'
import { useDevice } from './deviceContext'
import { choices, type Fact } from './factValues'
import { FactField } from './facts'
import { proposedName } from './entry'
import { draftText, type AdditionDraft, type DraftChange } from './additionDraft'
import { Faces } from './faceTray'

const familyTitles: Record<string, string> = { adult: 'A grown-up', child: 'A child' }
export function memberButton(name: string) {
  return !name ? 'Add' : Array.from(name).length > 16 ? 'Add it' : 'Add ' + name.replace(/^The /, 'the ')
}
function Name({
  person,
  value,
  change,
}: {
  person: boolean
  value: string
  change: (value: string) => void
}) {
  const ref = useRef<HTMLTextAreaElement>(null)
  useLayoutEffect(() => {
    const input = ref.current
    if (!input) return
    input.style.height = 'auto'
    input.style.height = input.scrollHeight + 2 + 'px'
  }, [value])
  return (
    <textarea
      ref={ref}
      rows={1}
      className="memberName"
      aria-label="Name"
      autoComplete="off"
      autoCorrect="off"
      autoCapitalize="words"
      autoFocus
      placeholder={person ? 'Gran' : 'Biscuit'}
      value={value}
      onChange={(e) => change(e.target.value.replace(/[\r\n]+/g, ' '))}
      onKeyDown={(e) => {
        if (e.key === 'Enter' && !e.nativeEvent.isComposing) {
          e.preventDefault()
          e.currentTarget.form?.requestSubmit()
        }
      }}
    />
  )
}

export function AddMember({
  v,
  name,
  patch,
  extra,
  duplicate,
}: {
  v: AdditionDraft
  name: string
  patch: (changes: DraftChange) => void
  extra: Fact[]
  duplicate: ReactNode
}) {
  const d = useDevice()
  const person = v.type === 'person'
  const [more, expand] = useState(!!v.showMore)
  const key = person ? 'role' : 'kind'
  const options = choices(d, v.type, key).filter((choice) => !person || familyTitles[choice.id])
  const autoName = (kind: string) =>
    proposedName({ type: v.type, kind }, options.find((c) => c.id === kind)?.label || '')
  function pick(id: string) {
    const kind = v[key] === id ? '' : id
    if (person) return patch({ role: kind })
    const useKind = !name || name === autoName(v.kind)
    patch({ kind, name: useKind ? undefined : v.name })
  }
  const field = (fact: Fact) => (
    <FactField
      key={fact.id}
      fact={fact}
      type={v.type}
      kind={v.kind}
      value={draftText(v, fact.id)}
      change={(value) => patch({ [fact.id]: value })}
      onUnfinished={(unfinished) => patch({ unfinishedDate: unfinished || undefined })}
    />
  )
  const about =
    name && Array.from(name).length <= 16 ? name.replace(/^The /, 'the ') : person ? 'them' : 'it'
  return (
    <>
      <Name value={v.name ?? name} person={person} change={(name) => patch({ name })} />
      {duplicate}
      {!name && (
        <small>{person ? 'Type their name to add them.' : 'Type a name, or tap what it is.'}</small>
      )}
      <h3>What kind</h3>
      <div className="wrap memberKinds">
        {options.map((c) => (
          <button
            type="button"
            className="chip"
            aria-pressed={v[key] === c.id}
            key={c.id}
            onClick={() => pick(c.id)}
          >
            {person ? familyTitles[c.id] : c.id === 'other' ? 'Something else' : c.label}
          </button>
        ))}
      </div>
      {person && (
        <Toggle label="Lives here" on={v.lives_here} change={(lives_here) => patch({ lives_here })} />
      )}
      <Faces
        member={{ ...v, name, picture: v.fitted ? 'fitted' : v.picture }}
        oneRow
        photos={{
          pending: v.fitted?.url,
          item: { name: name || (person ? 'Gran' : 'Biscuit') },
          select: (fitted) => patch({ fitted, picture: undefined }),
        }}
        update={(change) => patch('picture' in change ? { ...change, fitted: undefined } : change)}
      />
      {v.fitted && <img className="fittedPicture" src={v.fitted.url} alt="Fitted picture" />}
      <button
        type="button"
        className="disclosure"
        aria-expanded={more}
        onClick={(event) => {
          if (!more || event.currentTarget.form?.reportValidity()) expand(!more)
        }}
      >
        More about {about}
        {more ? <ChevronDown /> : <ChevronRight />}
      </button>
      {more && (
        <section className="card stack">
          {person ? (
            <>
              {field({ id: 'birthday', label: 'Birthday', value_kind: 'day_year_optional' })}
              {field({ id: 'phone', label: 'Phone', value_kind: 'text' })}
              {field({ id: 'email', label: 'Email', value_kind: 'text' })}
            </>
          ) : (
            <>
              {field({ id: 'breed', label: 'Breed', value_kind: 'text' })}
              {field({ id: 'born', label: 'Born', value_kind: 'day_optional' })}
            </>
          )}
          {extra.map(field)}
        </section>
      )}
    </>
  )
}
