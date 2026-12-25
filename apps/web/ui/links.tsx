import { additionDelivery } from './additionActions'
import { useState } from 'react'
import { CheckCircle, Circle, Ellipsis, House, Plus } from 'lucide-react'
import { Face } from './faces'
import { IconButton } from './toolbar'
import { Row } from './tableRows'
import { SearchBox } from './formControls'
import { Sheet } from './actionSheet'
import { useDevice, type Entity } from './deviceContext'
import { choices, firstUpper } from './factValues'
import { type DisplayPage, isPolicy } from './factGroups'
import { areaChoices, qualifiedName } from './household'
import { pageName } from './ask/subject'
import { summary } from './placeSearch'
import { matchesRecord, offersHousehold, providerTargets, toggleSubject } from './providers'
import { NewProvider, RoleChoices, roleLabel } from './newProvider'

type Job = DisplayPage['providers'][number]
const jobsOn = (page: DisplayPage): Job[] =>
  page.entity_type === 'provider' ? page.looks_after : page.providers
// Coverage describes only explicit insurance relationships. A company doing
// another job still needs the general directory and role picker.
const covers = (page: DisplayPage) => isPolicy(page) && jobsOn(page).every((j) => j.job === 'insurer')
export function linkHeading(page: DisplayPage) {
  if (page.entity_type === 'provider') return covers(page) ? 'Who or what is covered' : 'Looks after'
  return (
    (['animal', 'person'].includes(page.entity_type) ? 'Who looks after ' : 'Who helps with ') +
    pageName(page)
  )
}
const list = new Intl.ListFormat('en-GB')
function linkDetail(other: Entity | undefined, provider: boolean, jobs: Job[], order: string[]) {
  const roles = jobs
    .filter((j) => j.job_label)
    .sort((a, b) => order.indexOf(a.job!) - order.indexOf(b.job!))
  const role = firstUpper(list.format([...new Set(roles.map((j) => j.job_label!.toLowerCase()))]))
  if (provider && jobs.every((j) => j.job === 'insurer')) return other && summary(other)
  const context = provider
    ? other && ['vehicle', 'appliance'].includes(other.entity_type ?? '') && summary(other)
    : other?.provider_focus?.label
  return [role, context].filter(Boolean).join(' · ')
}
export function Links({ page }: { page: DisplayPage }) {
  const d = useDevice()
  const [open, setOpen] = useState('')
  const provider = page.entity_type === 'provider'
  const links = jobsOn(page)
  const ids = Array.from(new Set(links.map((j) => j.other ?? 'all')))
  const helpers =
    page.left || d.android
      ? []
      : page.entity_type === 'animal' || page.entity_type === 'vehicle'
        ? areaChoices(d, page.entity_type === 'animal' ? 'pets' : 'vehicles').filter((a) =>
            a.draft?.for?.includes(page.id),
          )
        : []
  const addLabel = provider
    ? covers(page)
      ? 'Link to policy'
      : 'Link people or items'
    : helpers.length
      ? 'Add someone else'
      : 'Choose a provider'
  const order = choices(d, 'provider', 'does').map((c) => c.id)
  return (
    <section className="pageLinks stack smallGap">
      <h2 className="sectionTitle">{linkHeading(page)}</h2>
      <div className="card">
        {ids.map((id) => {
          const jobs = links.filter((j) => (j.other ?? 'all') === id)
          const other = id === 'all' ? undefined : d.entity(id)
          const label = id === 'all' ? 'The whole household' : (other?.name ?? jobs[0].other_name)
          const phone = jobs.find((j) => j.phone)?.phone
          const toggle = () => setOpen(open === id ? '' : id)
          return (
            <div className="linkedRecord" key={id}>
              <div className="line">
                <Row
                  title={label}
                  note={
                    <>
                      {linkDetail(other, provider, jobs, order)}
                      {phone && <span className="linkPhone">{phone}</span>}
                    </>
                  }
                  icon={d.largeType ? undefined : other ? <Face who={other} /> : <House />}
                  onClick={other ? () => d.push('entity', { id }) : undefined}
                  onMenu={page.left ? undefined : toggle}
                />
                {!page.left && (
                  <IconButton
                    label={'Manage links with ' + label}
                    pressed={open === id}
                    icon={Ellipsis}
                    onClick={toggle}
                  />
                )}
              </div>
              {open === id && !page.left && (
                <div className="wrap unlinkActions">
                  {jobs.map((j) => (
                    <button
                      className="danger"
                      type="button"
                      key={j.id}
                      onClick={() => {
                        if (d.write('remove_use', { row: j.id }, 'Link removed')) setOpen('')
                      }}
                    >
                      {j.job_label ? 'Remove ' + j.job_label.toLowerCase() + ' link' : 'Remove link'}
                    </button>
                  ))}
                </div>
              )}
            </div>
          )
        })}
        {!page.left && (
          <>
            {helpers.map((a) => (
              <Row
                key={a.key}
                title={'Choose ' + a.label}
                icon={<Plus />}
                arrow={false}
                onClick={() => d.show('add', { step: a.step, draft: a.draft })}
              />
            ))}
            <Row
              title={addLabel}
              icon={<Plus />}
              arrow={false}
              onClick={() => d.show('links', { id: page.id })}
            />
          </>
        )}
      </div>
    </section>
  )
}

function orderedProviders(providers: Entity[], type?: string) {
  const jobs = type === 'animal' ? ['vet', 'groomer'] : type === 'person' ? ['doctor', 'dentist'] : []
  const rank = (p: Entity) => Number(jobs.includes(p.kind ?? ''))
  return [...providers].sort((a, b) => rank(b) - rank(a))
}
type Selection = { ids: string[]; role?: string }
export function LinkEditor({ p, page }: { p: Entity; page: DisplayPage }) {
  const d = useDevice()
  const [query, search] = useState('')
  const [checked, tick] = useState<string[]>([])
  const [delivery] = useState(additionDelivery)
  const [selection, select] = useState<Selection>()
  const [all, showAll] = useState(false)
  const [adding, add] = useState(false)
  const provider = p.entity_type === 'provider'
  const policy = covers(page)
  const answer = page.typed.find((f) => f.id === 'coverage_type')?.value
  const focus = typeof answer === 'string' ? answer : ''
  const limited = policy && focus && !all
  const links = jobsOn(page)
  const { people, animals, appliances, vehicles, providers } = d.groups
  const directory = provider
    ? [...people, ...animals, ...vehicles, ...appliances]
    : orderedProviders(providers, p.entity_type)
  const eligible = limited
    ? providerTargets(d.groups, 'insurer', focus).filter((row) => !links.some((j) => j.other === row.id))
    : directory
  const matches = eligible.filter((row) => matchesRecord(row, query, summary(row)))
  const whole =
    provider && (!limited || (offersHousehold('insurer', focus) && !links.some((j) => !j.other)))
  const ids = selection?.ids ?? checked
  const role = selection ? selection.role : (p.kind ?? undefined)
  const roles = choices(d, 'provider', 'does')
  const title = roleLabel(roles, role)
  const available = (id: string) => (id === 'all' ? whole : eligible.some((row) => row.id === id))
  const missing = !!page.left || ids.some((id) => !available(id))
  const pending = ids.filter((id) => !links.some((j) => (j.other ?? 'all') === id && j.job === role))
  const disabled = missing || !pending.length || (!role && !!selection)
  const confirm = role && role !== 'other' ? 'Add as ' + title.toLowerCase() : 'Add'
  function save() {
    if (disabled) return
    if (!role) return select({ ids })
    const result = provider
      ? delivery.link(d, p.id, role, pending, 'Linked')
      : d.write('add_use', { provider: ids[0], entity: p.id, job: role }, 'Linked')
    if (result) d.close()
  }
  const warning = missing ? (
    <p role="status">A selected record is no longer available. Choose again.</p>
  ) : ids.length > 0 && !pending.length ? (
    <p role="status">Already linked as {title.toLowerCase()}.</p>
  ) : null
  const button = (text: string) => (
    <button className="solid" type="button" disabled={disabled} onClick={save}>
      {text}
    </button>
  )
  if (adding)
    return (
      <NewProvider
        initialName={query.trim()}
        cancel={() => add(false)}
        choose={(id, role) => {
          add(false)
          select({ ids: [id], role })
        }}
      />
    )
  if (selection) {
    const names = ids
      .map((id) => (id === 'all' ? 'The whole household' : d.entity(id)))
      .map((row) => (typeof row === 'string' ? row : row ? qualifiedName(row) : 'Unavailable'))
    return (
      <Sheet
        key="role"
        title="Provider role"
        back
        close={() => select(undefined)}
        bottomAction={
          <div className="linkFooter stack smallGap">
            {warning}
            {!role && <small>Tap what they do.</small>}
            {button(confirm)}
          </div>
        }
      >
        <div className="line">
          <h2 className="grow">{list.format(names)}</h2>
          <button type="button" onClick={() => d.close()}>
            Cancel
          </button>
        </div>
        <RoleChoices roles={roles} current={role} choose={(role) => select({ ids, role })} />
      </Sheet>
    )
  }
  function candidate(id: string, row?: Entity) {
    const chosen = checked.includes(id)
    const Mark = chosen ? CheckCircle : Circle
    const detail = row && summary(row)
    return (
      <button
        type="button"
        key={id}
        className="row"
        aria-pressed={provider ? chosen : undefined}
        onClick={() =>
          provider
            ? tick(toggleSubject(checked, id))
            : select({ ids: [id], role: row?.kind ?? undefined })
        }
      >
        {!d.largeType && (row ? <Face who={row} size={44} /> : <House />)}
        <span className="grow">
          {row?.name ?? 'The whole household'}
          {detail && <small>{detail}</small>}
        </span>
        {provider && <Mark aria-hidden="true" />}
      </button>
    )
  }
  const footer = provider && (
    <div className="linkFooter stack smallGap">
      {warning}
      {!ids.length && (
        <small>
          {policy ? 'Choose who or what this policy covers.' : 'Choose people, pets or items to link.'}
        </small>
      )}
      {missing && (
        <button type="button" onClick={() => tick([])}>
          Clear selection
        </button>
      )}
      {!!ids.length && !!query && (
        <button type="button" onClick={() => search('')}>
          Clear search ({ids.length} selected)
        </button>
      )}
      {button(policy ? 'Save links' : confirm)}
      {!limited && p.kind && (
        <button
          type="button"
          className="chip"
          disabled={!ids.length || missing}
          onClick={() => select({ ids, role: p.kind ?? undefined })}
        >
          Change role
        </button>
      )}
    </div>
  )
  return (
    <Sheet
      key="pick"
      title={
        policy ? 'Who or what is covered?' : provider ? 'Link people or items' : 'Choose a provider'
      }
      closeLabel="Cancel"
      bottomAction={footer}
    >
      <SearchBox
        placeholder={provider ? 'Search records' : 'Search providers'}
        value={query}
        change={search}
      />
      <section className="card linkCandidates">
        {whole && !query.trim() && candidate('all')}
        {matches.map((row) => candidate(row.id, row))}
        {!matches.length && (!whole || query.trim()) && (
          <p>
            {limited
              ? 'No other matches for this coverage.'
              : provider
                ? 'No matching records.'
                : 'No matching providers.'}
          </p>
        )}
        {limited && (
          <button type="button" onClick={() => showAll(true)}>
            Show all records
          </button>
        )}
        {!provider && <Row title="Add a new provider" icon={<Plus />} onClick={() => add(true)} />}
      </section>
    </Sheet>
  )
}
