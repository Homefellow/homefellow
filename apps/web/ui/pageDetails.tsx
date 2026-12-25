import { useLayoutEffect, useRef, useState } from 'react'
import { Copy, History, Pencil, Plus } from 'lucide-react'
import { Message, Row } from './tableRows'
import { Sheet } from './actionSheet'
import { useDevice } from './deviceContext'
import { usePageState } from './pageState'
import { format } from './date'
import { energyActions } from './energy'
import { type DisplayPage, columnText, isPolicy, sections, detailAddress } from './factGroups'
import { dateWords, factWords, type Fact } from './factValues'
import { useRowMenu } from './swipe'

export function FactSource({ page, field }: { page: DisplayPage; field: string }) {
  const d = useDevice()
  const [key] = usePageState<string>('factSource', '')
  if (key !== field || d.layout !== 'mac') return null
  const source = d.read('who_set', detailAddress(page, field)).set_by
  const day = source?.on ?? undefined
  const date = day && (day.slice(0, 4) === d.today.slice(0, 4) ? format(day) : dateWords(day))
  const author = source?.by?.name
  const words =
    source?.how === 'calendar'
      ? 'From the calendar'
      : author
        ? 'Set by ' + author + (date ? ' on ' + date : '')
        : 'Nobody has said who set this.'
  return (
    <small className="factSource" role="status">
      {words}
    </small>
  )
}

export function useFactMenu(page: DisplayPage, f: Fact) {
  const d = useDevice()
  const button = useRef<HTMLButtonElement>(null)
  const menu = useRowMenu(d.canOpenMenu, () => {
    button.current?.focus({ preventScroll: true })
    d.show('factMenu', { id: page.id, field: f.id, revision: page.edit_revision })
  })
  return { ref: button, ...menu }
}

export function FactMenu({ page }: { page: DisplayPage }) {
  const d = useDevice()
  const sheet = d.sheet!
  const [, reveal] = usePageState<string>('factSource', '')
  const [manual, select] = useState(false)
  const text = useRef<HTMLTextAreaElement>(null)
  const active = useRef(true)
  useLayoutEffect(() => {
    active.current = true
    return () => {
      active.current = false
    }
  }, [])
  useLayoutEffect(() => {
    if (manual) text.current?.select()
  }, [manual])
  const fact: Fact | undefined = [...page.columns, ...page.typed, ...page.free].find(
    (f) => f.id === sheet.field,
  )
  // Resolve the displayed value again. A different revision could have
  // removed it or changed whether it is safe to offer it for copying.
  if (!fact || fact.value == null || page.edit_revision !== sheet.revision)
    return (
      <Sheet title="Detail">
        <Message>This record changed. Reopen the detail.</Message>
        <button type="button" className="soft" onClick={() => d.close()}>
          Done
        </button>
      </Sheet>
    )
  const canCopy = fact.id !== 'account' && !fact.requires_unlock
  const value = canCopy ? factWords(fact) : ''
  const change = () => d.show('fact', { id: page.id, f: fact })
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(value)
    } catch {
      if (active.current) select(true)
      return
    }
    if (active.current) {
      d.close()
      d.alert('Copied')
    }
  }
  return (
    <Sheet title={fact.label}>
      {manual && canCopy ? (
        <section className="stack manualCopy">
          <p>Copy isn’t available here. Select the text to copy it.</p>
          <textarea readOnly ref={text} aria-label={fact.label} value={value} />
          <button className="soft" onClick={() => d.close()}>
            Done
          </button>
        </section>
      ) : (
        <section className="card">
          {!page.left && <Row title="Change" icon={<Pencil />} onClick={change} />}
          {canCopy && <Row title="Copy" icon={<Copy />} onClick={copy} />}
          {d.layout === 'mac' && (
            <Row
              title="Who set this?"
              icon={<History />}
              onClick={() => {
                reveal(fact.id)
                d.close()
              }}
            />
          )}
        </section>
      )}
    </Sheet>
  )
}

function FactButton({
  page,
  f,
  wide,
  right,
  first,
}: {
  page: DisplayPage
  f: Fact
  wide: boolean
  right: boolean
  first: boolean
}) {
  const d = useDevice()
  const menu = useFactMenu(page, f)
  const value = factWords(f)
  return (
    <button
      type="button"
      {...(d.layout === 'mac' ? menu : {})}
      data-wide={wide || undefined}
      data-right={right || undefined}
      data-left={(!right && !wide) || undefined}
      data-first={first || undefined}
      data-origin={f.requires_unlock ? undefined : 'detail:' + f.id}
      onClick={() => d.show('fact', { id: page.id, f })}
    >
      <small>{f.label}</small>
      <span>
        {value}
        {d.layout === 'mac' && <FactSource page={page} field={f.id} />}
      </span>
    </button>
  )
}

export function AddDetail({ id }: { id: string }) {
  const d = useDevice()
  return (
    <Row
      className="addPageFact"
      origin={'addDetail:' + id}
      title="Add a detail"
      arrow={false}
      icon={<Plus />}
      onClick={() => d.show('newFact', { id })}
    />
  )
}

export function phonePrompt(page: DisplayPage) {
  const job = columnText(page, 'does') ?? ''
  if (['vet', 'doctor', 'dentist'].includes(job)) return 'Add clinic phone'
  return job === 'mechanic' ? 'Add shop phone' : 'Add phone'
}

// The header owns make, model and year. Insurance has a separate policy
// section and the provider's phone belongs to Contact.
function shortcut(page: DisplayPage) {
  const unfilled: Fact[] = page.typed_unfilled
  if (
    page.entity_type === 'vehicle' &&
    page.columns.some((f: Fact) => f.id === 'kind' && f.value === 'car')
  ) {
    const missing = page.columns.find((f: Fact) => f.id === 'registration_expires' && f.value == null)
    if (missing) return { label: 'Registration month', fact: missing }
    const fact = unfilled.find((f) => f.id === 'powertrain')
    if (fact) return { label: fact.label, fact }
  }
  if (
    page.entity_type === 'provider' &&
    !isPolicy(page) &&
    page.columns.some((f: Fact) => f.id === 'phone' && f.value != null)
  ) {
    const special = unfilled.find((f) => ['dental_specialty', 'medical_specialty'].includes(f.id))
    if (special) return { label: 'Choose specialty', fact: special }
    const first = unfilled[0]
    if (first) return { label: first.label, fact: first }
  }
}

export function PageDetails({
  page,
  groups,
  missing,
  energy,
  providerOwnsAdd,
}: {
  page: DisplayPage
  groups: ReturnType<typeof sections>
  missing: boolean
  energy?: Fact
  providerOwnsAdd: boolean
}) {
  const d = useDevice()
  const canChange = !page.left
  const appleTouch = d.layout !== 'mac' && !d.android
  const next = canChange && !missing && appleTouch ? shortcut(page) : undefined
  const add = canChange && !providerOwnsAdd ? <AddDetail id={page.id} /> : null
  const prompt = canChange && energy && (
    <Row
      className="addPageFact"
      title={energyActions[energy.id]}
      icon={<Plus />}
      arrow={false}
      onClick={() => d.show('fact', { id: page.id, f: energy })}
    />
  )
  if (!groups.length && !prompt && !next && !add) return null
  const singleCard = !appleTouch
  const cells = (rows: Fact[]) => {
    // A long value or label starts its own row, even when the previous
    // row has a free cell. After a full row, pairing starts again.
    let hasLeft = false
    return (
      <div className="factCells">
        {rows.map((f, i) => {
          const wide = Array.from(f.label).length > 20 || Array.from(factWords(f)).length > 16
          const right = hasLeft && !wide
          hasLeft = !wide && !right
          return (
            <FactButton
              key={f.id}
              page={page}
              f={f}
              wide={wide}
              right={right}
              first={!i || (i === 1 && right)}
            />
          )
        })}
      </div>
    )
  }
  return (
    <div className="pageDetails stack">
      {next && (
        <button
          type="button"
          className="soft nextDetail"
          onClick={() => d.show('fact', { id: page.id, f: next.fact })}
        >
          <Plus />
          {next.label}
        </button>
      )}
      {(!!groups.length || prompt || add) && (
        <div className="factGrid stack">
          {singleCard || !groups.length ? (
            <section className="stack smallGap">
              <h2 className="sectionTitle">{groups[0]?.heading || 'Details'}</h2>
              <div className="card factCard">
                {groups.map(({ key, heading, rows }, i) => (
                  <div key={key}>
                    {!!i && <h2 className="sectionTitle">{heading}</h2>}
                    {cells(rows)}
                  </div>
                ))}
                {prompt}
                {add}
              </div>
            </section>
          ) : (
            groups.map(({ key, heading, rows }, i) => (
              <section key={key} className="stack smallGap">
                <h2 className="sectionTitle">{heading}</h2>
                <div className="card factCard">
                  {cells(rows)}
                  {i === groups.length - 1 && add}
                </div>
              </section>
            ))
          )}
        </div>
      )}
    </div>
  )
}
