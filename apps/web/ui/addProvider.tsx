import { useState, useId } from 'react'
import { Check, BookUser, Map, Pencil } from 'lucide-react'
import { draftText } from './additionDraft'
import type { Helpers } from './add'
import { Choice, Field, SearchBox } from './formControls'
import { Face } from './faces'
import { Message, Row } from './tableRows'
import { useDevice, type Entity } from './deviceContext'
import { householdWide, providerHint, providerQuestion } from './entry'
import { contactField } from './factGroups'
import { itemName } from './household'
import { summary } from './placeSearch'
import { contactOption, PickContact } from './pickContact'
import {
  companySuggestions,
  emptyContact,
  matchesRecord,
  opensCompany,
  profileField,
  profileLabel,
  profiles,
  relevantProvider,
  selectProfile,
  toggleSubject,
  type providerLinks,
} from './providers'

type Props = Helpers & { links: ReturnType<typeof providerLinks> }
const list = new Intl.ListFormat('en-US')
const targetName = (p: Entity) => (p.entity_type === 'appliance' ? itemName(p) : p.name)
function typed({ go, v }: Props) {
  const name = v.name?.trim()
  if (name && !v.existing) go('helperFor', { name })
}
export function ProviderAction(h: Props) {
  const { v, links, go, step, allowed, save, label, name } = h
  const profile = !!profileField(v.does)
  const selected = links.pending.length > 0
  const primary = (title: string, action: () => void, disabled = false) => (
    <button
      type="button"
      className="solid entryNext"
      disabled={disabled}
      onClick={(e) => {
        if (e.currentTarget.form?.reportValidity()) action()
      }}
    >
      {title}
    </button>
  )
  if (
    step === 'helperWho' &&
    !v.sourceStep &&
    !v.existing &&
    (v.typingName || (profile && v.name?.trim()))
  )
    return primary('Next', () => typed(h), !v.name?.trim())
  if (step === 'helperFor') {
    if (v.existing) return primary('Link provider', save, !allowed)
    if (profile && v.name?.trim())
      return primary(
        v.does === 'insurer' && !links.focus && !selected ? 'Save company only' : 'Save',
        save,
        !allowed,
      )
    return primary(selected ? 'Next' : 'Skip', () => go('helperReview'))
  }
  if (step === 'helperReview')
    return primary('Add ' + (name.length > 26 ? 'this ' + label.toLowerCase() : name), save, !allowed)
  return null
}
function ProfilePicker({ v, patch }: Props) {
  const key = profileField(v.does)
  return (
    <Choice
      label={v.does === 'insurer' ? 'Insurance type' : 'Specialty'}
      value={draftText(v, key)}
      options={[
        ['', 'Not sure yet'],
        ...profiles[v.does].map((id): [string, string] => [id, profileLabel(id)]),
      ]}
      change={(value) =>
        patch({ ...selectProfile(v.does, value), ...(v.existing ? { ...emptyContact, name: '' } : {}) })
      }
    />
  )
}
function ProviderSubjects(h: Props) {
  const d = useDevice()
  const {
    links: { missing, focus, whole, pending, faces, jobs },
    v,
    label,
    go,
    patch,
  } = h
  const insurer = v.does === 'insurer'
  const quick = !!profileField(v.does) && !v.existing && !!v.name?.trim()
  const wide = householdWide(v.does)
  const toggle = (id: string) => patch({ for: toggleSubject(pending, id) })
  const all = whole && (
    <button
      type="button"
      className="chip"
      aria-pressed={pending.includes('all')}
      onClick={() => toggle('all')}
    >
      The whole household
    </button>
  )
  const chosen = list.format(
    pending.map((id) => (id === 'all' ? 'the whole household' : targetName(d.entity(id)!))),
  )
  const pet = v.does === 'vet' || v.does === 'groomer'
  const question = () => {
    if (pet && !d.groups.animals.length)
      return v.existing
        ? 'Add a pet in Household to link this practice.'
        : 'Save the practice now and link a pet later.'
    if (v.existing && !faces.length && !whole) return 'No one else to link yet.'
    if (insurer) {
      if (focus === 'home_insurance' || focus === 'renters_insurance')
        return 'Does this cover your household?'
      if (!faces.length && !whole)
        return focus === 'pet_insurance'
          ? 'Add a pet in Household to link this policy.'
          : 'Add a car or motorcycle in Household to link this policy.'
      return 'Who or what is covered?'
    }
    return wide ? 'Who is it for?' : 'Who do they look after?'
  }
  if (missing) return <Message>This provider is no longer available. Go back to choose another.</Message>
  return (
    <>
      <h2>{question()}</h2>
      {(!!jobs.length || chosen) && (
        <section className="card stack smallGap" aria-live="polite">
          {!!jobs.length && (
            <p>
              Already linked to{' '}
              {list.format(jobs.map((j) => (j.other ? j.other_name : 'the whole household')))}
            </p>
          )}
          {chosen && (
            <strong>
              {focus ? profileLabel(focus) : label} for {chosen}
            </strong>
          )}
        </section>
      )}
      {quick && (
        <>
          <section className="card">
            <ProfilePicker {...h} />
            <Row
              title={insurer ? 'Add policy or contact details' : 'Add contact details'}
              onClick={() => go('helperReview')}
            />
          </section>
          {!pending.length && (
            <small>
              {insurer ? 'Save now and add who’s covered later.' : 'You can choose patients later.'}
            </small>
          )}
        </>
      )}
      {wide && all}
      {!!faces.length && (
        <div className="targets providerSubjects">
          {faces.map((p) => (
            <button
              type="button"
              key={p.id}
              aria-pressed={pending.includes(p.id)}
              onClick={() => toggle(p.id)}
            >
              <Face who={p} size={61} />
              <span>{targetName(p)}</span>
              {pending.includes(p.id) && <Check />}
            </button>
          ))}
        </div>
      )}
      {!wide && all}
    </>
  )
}
const contactFields = [
  ['phone', 'Phone', 'Add a phone'],
  ['address', 'Address', 'Add an address'],
  ['website', 'Website', 'Add a website'],
  ['email', 'Email', 'Add an email'],
]
export function AddProvider(h: Props) {
  const d = useDevice()
  const numberHeading = useId()
  const { v, step, go, label, patch } = h
  const [query, set] = useState('')
  const provider = v.does
  const ownName = (value: string) =>
    patch({
      name: value,
      ...((v.source || (step === 'helperWho' && v.name?.trim())) && v.name !== value
        ? emptyContact
        : {}),
    })
  const source = step === 'helperWho' && v.sourceStep ? v.sourceStep : step
  if (source === 'maps' || source === 'contacts') {
    const rows =
      source === 'maps'
        ? [
            {
              name: 'Maple Street ' + (provider === 'vet' ? 'Animal Clinic' : label),
              phone: '(312) 555-0153',
              address: '12 Maple Street',
              website: 'maple.example',
            },
          ]
        : [
            {
              name: 'Riverbank ' + label,
              phone: '(312) 555-0167',
              address: '14 Brook Road',
              email: 'hello@riverbank.example',
            },
          ]
    const filtered = rows.filter((r) => r.name.toLowerCase().includes(query.toLowerCase()))
    return (
      <>
        {source === 'contacts' && (
          <PickContact
            use={(person) =>
              go('helperFor', { ...emptyContact, ...person, source: 'picker', sourceStep: '' })
            }
          />
        )}
        <p>
          Local {source === 'maps' ? 'business' : 'contact'} example. No account or address book is
          connected and no search leaves this browser.
        </p>
        <SearchBox placeholder="Search examples" value={query} change={set} />
        <section className="card">
          {filtered.map((person) => (
            <Row
              key={person.name}
              title={person.name}
              note={person.address}
              onClick={() =>
                go('helperFor', {
                  ...emptyContact,
                  ...person,
                  source,
                  sourceStep: '',
                })
              }
            />
          ))}
          {!filtered.length && <Message>No example matches “{query}”.</Message>}
        </section>
        <button
          type="button"
          className="chip"
          onClick={() => {
            go('helperWho', { sourceStep: '', typingName: true })
          }}
        >
          Type a name
        </button>
      </>
    )
  }
  if (step === 'helperWho') {
    const focus = draftText(v, profileField(provider))
    const profiled = !!profileField(provider)
    const typing = v.typingName || (!profiled && !!v.name && !v.existing && !v.source)
    const text = v.existing ? '' : (v.name ?? '')
    const filter = text.trim()
    const companies = provider === 'insurer' ? companySuggestions(focus, filter) : []
    const existing = d.groups.providers.filter(
      (p) =>
        relevantProvider(p, provider) &&
        matchesRecord(p, filter, summary(p)) &&
        (!focus || p.provider_focus?.id === focus || opensCompany(p, provider, focus)),
    )
    const selected = h.links.pending.length === 1 ? d.entity(h.links.pending[0])?.name : undefined
    const title = selected
      ? 'Choose ' + selected + (selected.endsWith('s') ? '’ ' : '’s ') + label.toLowerCase()
      : providerQuestion(provider, label)
    const entry = (
      <div
        className="stack smallGap providerName"
        onKeyDown={(event) => {
          if (
            event.key === 'Enter' &&
            event.target instanceof HTMLInputElement &&
            !event.nativeEvent.isComposing
          ) {
            event.preventDefault()
            typed(h)
          }
        }}
      >
        <Field
          label="Name"
          value={text}
          placeholder={provider === 'insurer' ? 'Find or enter a company' : providerHint(provider)}
          change={ownName}
          focus={!profiled}
        />
      </div>
    )
    return (
      <>
        <h2>{title}</h2>
        {!!existing.length && (
          <>
            <h3>Saved in Household</h3>
            <section className="card">
              {existing.map((p) => {
                const open = opensCompany(p, provider, focus)
                return (
                  <Row
                    key={p.id}
                    title={p.name}
                    note={open ? 'Open to add insurance type' : summary(p)}
                    icon={<Face who={p} size={44} />}
                    onClick={() =>
                      open
                        ? d.push('entity', { id: p.id })
                        : go('helperFor', {
                            ...emptyContact,
                            existing: p.id,
                            name: p.name,
                            source: 'existing',
                            typingName: false,
                            for: provider === 'insurer' ? [] : (v.for ?? []),
                          })
                    }
                  />
                )
              })}
            </section>
            <h3>{provider === 'insurer' ? 'Add a separate policy' : 'Add a new provider'}</h3>
          </>
        )}
        {profiled && (
          <>
            <section className="card stack">
              <ProfilePicker {...h} />
              {entry}
            </section>
            {!!companies.length && (
              <div className="providerCompanies">
                {companies.map((company) => (
                  <button
                    type="button"
                    key={company}
                    className="soft"
                    onClick={() =>
                      go('helperFor', {
                        ...(company === v.name && !v.existing ? {} : emptyContact),
                        name: company,
                      })
                    }
                  >
                    {company}
                  </button>
                ))}
              </div>
            )}
          </>
        )}
        <section className="card">
          <Row
            title="Choose from Contacts"
            icon={<BookUser />}
            note={contactOption()}
            onClick={() => go('contacts')}
          />
          <Row
            title="Find a business"
            icon={<Map />}
            note="Use a local example"
            onClick={() => go('maps')}
          />
          {!profiled && (
            <Row
              title="Type a name"
              icon={<Pencil />}
              onClick={() =>
                patch({ typingName: !typing, ...(typing ? { name: '', ...emptyContact } : {}) })
              }
            />
          )}
        </section>
        {!profiled && typing && entry}
      </>
    )
  }
  if (step === 'helperFor') return <ProviderSubjects {...h} />
  const accountTitle =
    provider === 'insurer' ? 'Policy or member number' : d.android ? 'Account' : 'Account number'
  const fields = d.android ? 'stack' : d.layout === 'mac' ? 'reachFields' : 'card reachFields'
  return (
    <>
      <h2>How to reach them</h2>
      <section className={fields}>
        <Field
          label="Name"
          value={v.name}
          placeholder={d.android ? undefined : 'Name'}
          change={ownName}
          {...contactField('name')}
        />
        {contactFields.map(([id, label, prompt]) => (
          <Field
            key={id}
            label={label}
            placeholder={d.android ? undefined : prompt}
            {...contactField(id)}
            value={draftText(v, id)}
            change={(value) => patch({ [id]: value })}
          />
        ))}
      </section>
      <section className="stack smallGap" aria-labelledby={d.android ? undefined : numberHeading}>
        {!d.android && <h3 id={numberHeading}>{accountTitle}</h3>}
        <div className={fields}>
          <Field
            label={d.android ? accountTitle : 'Number'}
            placeholder={d.android ? undefined : 'Optional'}
            value={v.account}
            change={(account) => patch({ account })}
            {...contactField('account')}
          />
        </div>
      </section>
      {v.source === 'picker' ? (
        <small>From the contact you chose.</small>
      ) : (
        v.source && <small>Filled in from a local example.</small>
      )}
      <small>Use fictional details only.</small>
    </>
  )
}
