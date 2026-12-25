import { useLayoutEffect, useRef, useState } from 'react'
import { Field } from './formControls'
import { useDevice } from './deviceContext'

// A supported browser discloses one explicitly selected contact. Ask
// only for fields shown on the provider review, never an icon or the
// visitor's whole address book.
type Property = 'name' | 'tel' | 'email' | 'address'
type Address = {
  organization?: string
  addressLine?: string[]
  city?: string
  region?: string
  postalCode?: string
  country?: string
}
type Card = {
  name?: string[]
  tel?: string[]
  email?: string[]
  address?: Address[]
}
type Picker = {
  getProperties(): Promise<string[]>
  select(properties: Property[], options: { multiple: false }): Promise<Card[]>
}
type Selected = { name: string; phone: string; email: string; address: string }
const wanted: Property[] = ['name', 'tel', 'email', 'address']
function picker() {
  if (!isSecureContext || window.top !== window) return
  const contacts = (navigator as Navigator & { contacts?: Picker }).contacts
  if (typeof contacts?.select === 'function' && typeof contacts.getProperties === 'function')
    return contacts
}

export const contactOption = () =>
  picker() ? 'Choose one or use a local example' : 'Local example with phone and address'

function fields(card: Card, properties: Property[]): Selected {
  const place = properties.includes('address') ? card.address?.[0] : undefined
  const region = [place?.region, place?.postalCode].filter(Boolean).join(' ')
  return {
    name: (properties.includes('name') && card.name?.[0]?.trim()) || place?.organization?.trim() || '',
    phone: properties.includes('tel') ? card.tel?.[0]?.trim() || '' : '',
    email: properties.includes('email') ? card.email?.[0]?.trim() || '' : '',
    address: [...(place?.addressLine ?? []), place?.city, region, place?.country]
      .map((s) => s?.trim())
      .filter(Boolean)
      .join(', '),
  }
}

export function PickContact({ use }: { use: (value: Selected) => void }) {
  const { active } = useDevice()
  const [properties, offer] = useState<Property[]>([])
  const [selected, review] = useState<Selected>()
  const [busy, wait] = useState(false)
  const [message, say] = useState('')
  const request = useRef(0)
  const heading = useRef<HTMLHeadingElement>(null)
  const button = useRef<HTMLButtonElement>(null)
  const [api] = useState(picker)
  const [typedName, setName] = useState('')
  useLayoutEffect(() => {
    const reset = () => {
      request.current++
      review(undefined)
      setName('')
      wait(false)
      say('')
    }
    reset()
    if (!active || !api) return
    let current = true
    // Resolve capabilities before the tap so select runs in its gesture.
    void Promise.resolve()
      .then(() => api.getProperties())
      .then((keys) => {
        if (current) offer(wanted.filter((key) => keys.includes(key)))
      })
      .catch(() => {
        if (current) offer([])
      })
    window.addEventListener('pagehide', reset)
    return () => {
      current = false
      request.current++
      window.removeEventListener('pagehide', reset)
    }
  }, [api, active])

  useLayoutEffect(() => {
    if (!selected) return
    heading.current?.focus({ preventScroll: true })
    heading.current?.scrollIntoView({ block: 'start' })
  }, [selected])

  if (!api || !active || !properties.length) return null
  async function choose() {
    if (!api || busy) return
    const attempt = ++request.current
    setName('')
    wait(true)
    say('')
    try {
      const cards = await api.select(properties, { multiple: false })
      if (attempt !== request.current) return
      if (!cards.length) say('No contact chosen.')
      else if (cards.length !== 1) say('Choose just one contact to review.')
      else review(fields(cards[0], properties))
    } catch (e) {
      if (attempt === request.current)
        say(
          e instanceof DOMException && e.name === 'AbortError'
            ? 'No contact chosen.'
            : 'Couldn’t open Contacts. Try a local example or type a name.',
        )
    } finally {
      if (attempt === request.current) wait(false)
    }
  }
  return (
    <section className="card stack contactReview" aria-label="Device contact">
      {selected ? (
        <>
          <h2 tabIndex={-1} ref={heading}>
            {selected.name || 'A contact without a name'}
          </h2>
          {!selected.name.trim() && <Field label="Contact name" value={typedName} change={setName} />}
          {selected.phone && <p>{selected.phone}</p>}
          {selected.email && <p>{selected.email}</p>}
          {selected.address && <p>{selected.address}</p>}
          <small>
            Check the details before adding them to this draft. You can still edit them before saving.
          </small>
          <button
            type="button"
            className="solid"
            disabled={!selected.name && !typedName.trim()}
            onClick={() => use({ ...selected, name: selected.name || typedName.trim() })}
          >
            Use this contact
          </button>
          <button
            type="button"
            className="chip"
            onClick={() => {
              review(undefined)
              setName('')
              requestAnimationFrame(() => button.current?.focus())
            }}
          >
            Discard contact
          </button>
        </>
      ) : (
        <>
          <p>Choose one fictional contact. You’ll see the details before using them.</p>
          <button type="button" ref={button} className="soft" onClick={choose} disabled={busy}>
            Choose a contact on this device
          </button>
          {message && <small role="status">{message}</small>}
        </>
      )}
    </section>
  )
}
