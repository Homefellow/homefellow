import { decode } from './decode'
import { entityType } from './contracts/records'
import {
  type Alias,
  startingAnswers,
  changeAnswer,
  changeVehicle,
  applicableDetails,
  incompleteAnswers,
  editPage,
  editDetail,
  duplicateName,
  mergePeople,
  pageDelivery,
} from './pageEdits'
import { layer } from './sheets'
import { energyActions } from './energy'
import { AppLink } from './shareActions'
import { useState, useEffect, useRef, useLayoutEffect, useId } from 'react'
import {
  Camera,
  Car,
  Users,
  Check,
  Plus,
  ChevronDown,
  ChevronUp,
  CalendarDays,
  MapPin,
  NotebookPen,
  Pencil,
  MessageSquareText,
  ListChecks,
  History,
  Phone,
  MessageCircle,
  Search,
  X,
} from 'lucide-react'
import { places } from './places'
import { Header, IconButton, Back, More } from './toolbar'
import { Sheet, Confirm } from './actionSheet'
import { Face, faceImage, faceFill } from './faces'
import { SearchBox, Field, Choice } from './formControls'
import { Row, Message } from './tableRows'
import { useDevice, type DeviceState, type Entity } from './deviceContext'
import { useMacCommands } from './pageState'
import type { Action } from './contracts/edits'
import { groupDelivery } from './groupDelivery'
import { format, inZone } from './date'
import { NoteSheet, PageNotes } from './pageNotes'
import { ComingUp } from './comingUp'
import { pendingTodo } from './todayReading'
import {
  join,
  inputValue,
  invalidAnswer,
  factWords,
  firstUpper,
  whereItIs,
  customFact,
  dateWords,
  type Fact,
} from './factValues'
import { useReveal, FactField } from './facts'
import { makes, models } from './equipmentCatalog'
import { ServiceForm, ServiceHistory, oilInterval } from './service'
import type { Supply } from './maintenance'
import { type DisplayPage, columnText, detailAddress, pageFacts, sections, isPolicy } from './factGroups'
import { linkHeading, LinkEditor, Links } from './links'
import { pageName } from './ask/subject'
import { ProviderDetails } from './providerDetails'
import { FactMenu, PageDetails } from './pageDetails'
import { applianceOptions } from './applianceCare'
import { DetailChoices, VehicleYears } from './detailChoices'
import { Supplies, Restock } from './supplies'
import { HomeQuestions } from './questions'
import { summary, Results, usePlaceSearch } from './placeSearch'
import { FamilyPortraits, HouseholdBoard, HouseholdArea } from './householdBoard'
import { usePageLayout } from './pageLayout'
import { FitPicture, type FittedPicture } from './fitPicture'
import { AllFaces, Faces, type PortraitChange } from './faceTray'

function entityPage(d: DeviceState, id: string): DisplayPage {
  const page = d.read('entity_page', { entity: id, today: d.today }).page
  return {
    ...pageFacts(page),
    free: page.free.map(customFact),
  }
}
function needsMoveSteps(d: DeviceState, p: Entity) {
  return (
    d.adult &&
    p.entity_type === 'person' &&
    p.id !== d.me?.id &&
    p.lives_here !== false &&
    d.read('devices').devices.some((device) => device.person === p.id && !device.removed_at)
  )
}
export function SearchHome() {
  const d = useDevice()
  const [query, set] = useState<string>(d.sheet?.query ?? '')
  return (
    <Sheet title="Search">
      <SearchBox focus value={query} change={set} placeholder="People, pets, events and to-dos" />
      <Results query={query} />
    </Sheet>
  )
}
function HomeContents() {
  const d = useDevice()
  const search = usePlaceSearch()
  const hasGone = !!d.groups.gone.length
  const [expanded, toggle] = useState<boolean>(!!d.route.revealGone || !d.pref('goneShownOnce', false))
  const gone = useRef<HTMLElement>(null)
  useEffect(() => {
    if (!hasGone) return
    if (!d.pref('goneShownOnce', false)) {
      toggle(true)
      d.setPref('goneShownOnce', true)
    }
    if (d.route.revealGone) {
      toggle(true)
      const frame = requestAnimationFrame(() => gone.current?.scrollIntoView({ block: 'start' }))
      return () => cancelAnimationFrame(frame)
    }
  }, [hasGone, d.route.revealGone])
  const household = d.household.name
  if (d.android && search.drawer)
    return (
      <div className="stack home householdSearch">
        {search.drawer}
        {search.results}
      </div>
    )
  const elsewhere = d.groups.people.filter((p) => p.lives_here === false)
  const open = (p: Entity) => d.push('entity', { id: p.id })
  const row = (p: Entity) => (
    <div key={p.id}>
      <Row
        title={p.name}
        note={p.left ? [p.left.why_label, dateWords(p.left.on)].filter(Boolean).join(' · ') : summary(p)}
        icon={<Face who={p} size={34} />}
        onClick={() => open(p)}
      />
    </div>
  )
  const away = elsewhere.length > 0 && (
    <section className="card">
      <h2 className="sectionTitle">Family who don’t live here</h2>
      {elsewhere.map(row)}
    </section>
  )
  return (
    <div className="stack home">
      <Header
        title={household}
        subtitle={
          d.layout === 'mac' ? 'Search by name, room or model · ⌘F' : 'Search by name, room or model'
        }
      >
        {d.layout === 'mac' ? (
          <>
            <IconButton className="pill" label="Search" icon={Search} onClick={search.toggle} />
            <button className="sun" onClick={() => d.show('add')}>
              <Plus />
              Add
            </button>
          </>
        ) : d.android && d.layout === 'tablet' && !d.largeType ? (
          <>
            <button className="searchHousehold" onClick={search.toggle}>
              Search
            </button>
            <button className="sun" onClick={() => d.show('add')}>
              Add to Household
            </button>
          </>
        ) : d.android ? (
          <>
            <IconButton label="Search Household" icon={Search} onClick={search.toggle} />
            <IconButton label="Add to Household" icon={Plus} onClick={() => d.show('add')} />
          </>
        ) : search.input ? (
          <>
            <IconButton className="pill" label="Add" icon={Plus} onClick={() => d.show('add')} />
            {search.input}
          </>
        ) : (
          <div className="pill">
            <IconButton label="Add" icon={Plus} onClick={() => d.show('add')} />
            <IconButton label="Search" icon={Search} onClick={search.toggle} />
          </div>
        )}
        {d.layout === 'phone' && (
          <button className="pill household" aria-label="Settings" onClick={() => d.push('settings')}>
            <span />
          </button>
        )}
      </Header>
      {search.drawer}
      {search.results || (
        <>
          <FamilyPortraits />
          <HouseholdBoard away={d.android && away} />
          <div className="homeGrid">
            {!d.android && away}
            {d.layout === 'phone' && (d.appAccess.has('contacts') || d.appAccess.has('photos')) && (
              <section className="card">
                {(['contacts', 'photos'] as const).filter(d.appAccess.has).map((n) => {
                  const [title, Icon] = places[n]
                  return <Row key={n} title={title} icon={<Icon />} onClick={() => d.push(n)} />
                })}
              </section>
            )}
            {hasGone && (
              <section className="card" ref={gone}>
                <button
                  className="line disclosure"
                  aria-expanded={expanded}
                  onClick={() => toggle(!expanded)}
                >
                  <h2 className="sectionTitle">No longer here</h2>
                  {expanded ? <ChevronUp /> : <ChevronDown />}
                </button>
                {expanded && d.groups.gone.map(row)}
              </section>
            )}
            <HomeQuestions />
          </div>
        </>
      )}
    </div>
  )
}
export function Home() {
  const d = useDevice()
  if (d.route.name === 'area') return <HouseholdArea />
  if (d.route.name === 'home') return <HomeContents />
  if (!d.entity(d.route.id!))
    return (
      <>
        <Back />
        <Message>This page is no longer here.</Message>
      </>
    )
  if (d.route.name === 'comingUp') {
    const p = d.entity(d.route.id!)!
    return <ComingUp p={p} page={entityPage(d, p.id)} expanded />
  }
  return <EntityPage />
}
function about(p: Entity, page: DisplayPage, today: string) {
  const values: Record<string, string> = {}
  for (const f of page.columns) if (typeof f.value === 'string') values[f.id] = f.value
  const date = values.birthday || values.born
  const hasYear = !!date && !date.startsWith('--')
  const hasDay = date?.startsWith('--') || date?.length === 10
  const age = hasYear
    ? +today.slice(0, 4) - Number(date.slice(0, 4)) - Number(today.slice(5) < date.slice(5))
    : null
  const months =
    hasYear && date.length >= 7
      ? (+today.slice(0, 4) - Number(date.slice(0, 4))) * 12 +
        (+today.slice(5, 7) - Number(date.slice(5, 7))) -
        Number(hasDay && today.slice(8) < date.slice(8))
      : null
  const years =
    age && age > 0
      ? age + ' year' + (age === 1 ? '' : 's') + ' old'
      : months != null && months >= 0
        ? months + ' month' + (months === 1 ? '' : 's') + ' old'
        : ''
  if (p.entity_type === 'person') {
    let line = ''
    if (date && !hasDay) line = 'Born in ' + dateWords(date) + '.'
    else if (date && hasDay) {
      const day = dateWords('--' + date.slice(-5))
      const current = age && p.kind !== 'child' ? age : years
      line =
        age == null || age < 0
          ? 'Birthday ' + day + '.'
          : current +
            '. Turns ' +
            (today.slice(-5) === date.slice(-5) ? age + ' today.' : age + 1 + ' on ' + day + '.')
    }
    return join(line, p.lives_here === false ? 'Doesn’t live here.' : '')
  }
  if (p.entity_type === 'animal')
    return [p.breed || p.kind_label, years].filter(Boolean).join(', ') + '.'
  if (p.entity_type === 'appliance') {
    const line = [
      values.make,
      values.model && 'model ' + values.model,
      values.location && whereItIs(values.location),
    ]
      .filter(Boolean)
      .join(', ')
    const range = page.typed.find((f: Fact) => f.id === 'installed_between')
    const installation = values.installed
      ? 'Put in ' + dateWords(values.installed) + '.'
      : range
        ? 'Estimated installation ' +
          factWords(range)
            .toLowerCase()
            .replace(/^since (\d+)$/, 'in $1 or later') +
          '.'
        : ''
    if (line || installation)
      return join(line && (values.make ? line : firstUpper(line)) + '.', installation)
    if (p.kind === 'other') return ''
  }
  return join(summary(p), values.plate ? '· Plate ' + values.plate : undefined)
}
// Keep the full accessible name on the button. If the name doesn't fit
// beside Call, Message and Add, display the short version on one line.
function PageAskLabel({ label }: { label: string }) {
  const box = useRef<HTMLSpanElement>(null)
  useLayoutEffect(() => {
    const el = box.current!
    const full = el.firstElementChild
    if (!(full instanceof HTMLElement)) return
    const measure = () => el.toggleAttribute('data-short', full.offsetWidth > el.clientWidth)
    const observer = new ResizeObserver(measure)
    observer.observe(el)
    observer.observe(full)
    measure()
    return () => observer.disconnect()
  }, [])
  return (
    <span ref={box} className="pageAskLabel" aria-hidden="true">
      <span>{label}</span>
    </span>
  )
}
function EntityPage() {
  const d = useDevice(),
    id = d.route.id!
  const p = d.entity(id)!
  const page = entityPage(d, id)
  // Children can add notes, pictures, facts and links. The page-level
  // Add menu, membership changes and destructive actions stay with adults.
  const canChange = !page.left
  const call = columnText(page, 'phone')
  const location = columnText(page, 'address')
  const parts: Supply[] =
    canChange && d.adult
      ? (page.supplies ?? []).filter((s: Supply) =>
          [...page.typed, ...page.typed_unfilled].some((f) => f.id === s.detail),
        )
      : []
  const interval = oilInterval(page)
  const fields: Fact[] = [
    ...page.columns.filter((f: Fact) => f.value != null),
    ...page.typed.filter(
      (f: Fact) =>
        f.id !== interval?.id && !parts.some((s) => s.detail === f.id || s.location_detail === f.id),
    ),
    ...page.free,
  ]
  const groups = sections(page, fields)
  const provider = page.entity_type === 'provider'
  const contactGroups = provider ? groups.filter((g) => g.key === 'Contact' || g.key === 'Policy') : []
  const details = provider ? groups.filter((g) => g.key === 'Other details') : groups
  const providerOwnsAdd = canChange && !!contactGroups.length && !details.length
  const car = p.entity_type === 'vehicle' && p.kind === 'car'
  const missingLabels: Record<string, string> = car
    ? { make: 'Choose make', model: 'Choose model', year: 'Add year' }
    : { make: 'Add brand', model: 'Add model number', location: 'Add location' }
  const firstMissing = car
    ? ['make', 'model', 'year']
    : p.entity_type !== 'appliance' || parts.some((s) => !s.item)
      ? []
      : p.kind === 'other'
        ? ['location', 'make', 'model']
        : ['make', 'model', 'location']
  const missing = firstMissing
    .map((key) => page.columns.find((f: Fact) => f.id === key && f.value == null))
    .find(Boolean)
  const energy = page.typed_unfilled.find((f: Fact) => energyActions[f.id])
  const showFact = (f: Fact) => d.show('fact', { id, f })
  const supplies = <Supplies page={page} parts={parts} edit={showFact} />
  const edit = () => d.show('editEntity', { id })
  useMacCommands((key) => {
    if (key !== 'e' || !canChange) return false
    edit()
    return true
  })
  const picture = () => d.show('picture', { id })
  const aboutLink = (label: string) =>
    d.show('localAction', { label, detail: label === 'Directions' ? location : call })
  const portrait = faceImage(d, page.picture ?? undefined)
  const art = portrait ? 'url(' + portrait + ')' : undefined
  const motor = canChange && p.entity_type === 'vehicle' && (p.kind === 'car' || p.kind === 'motorcycle')
  const lookup = canChange && (p.entity_type !== 'vehicle' || motor)
  const links = canChange || page.providers.length > 0 || page.looks_after.length > 0
  const layout = usePageLayout(lookup, links || !!fields.length)
  // A vehicle saved with only a name and kind can start with a single
  // detail. Cars and motorcycles have their own lookup and service cards.
  const offerDetails =
    canChange &&
    !lookup &&
    !page.columns.some((f: Fact) => f.id !== 'kind' && f.value != null) &&
    !page.typed.length &&
    !page.free.length &&
    !page.notes.length &&
    !page.service?.records.length &&
    !page.events.length &&
    !(d.android ? page.todos.length : page.todos.some(pendingTodo)) &&
    !page.providers.length &&
    !page.looks_after.length
  const plate = offerDetails && page.columns.find((f: Fact) => f.id === 'plate')
  const askLabel = 'Ask about ' + pageName(p)
  const actions = (
    <div className={layout.foot ? 'entityFoot line' : 'entityTools pill line'}>
      {!p.left && call && (
        <>
          <IconButton label="Call" icon={Phone} onClick={() => aboutLink('Call')} />
          <IconButton label="Message" icon={MessageCircle} onClick={() => aboutLink('Message')} />
        </>
      )}
      {!p.left && location && (
        <IconButton label="Directions" icon={MapPin} onClick={() => aboutLink('Directions')} />
      )}
      <button
        data-origin={'askAbout:' + id}
        aria-label={askLabel}
        onClick={() => d.show('askAbout', { id })}
        className={layout.foot ? 'grow' : 'icon'}
      >
        <MessageSquareText />
        {layout.foot && <PageAskLabel label={call && location ? 'Ask' : askLabel} />}
      </button>
      {canChange && d.adult && (
        <IconButton
          label="Add to page"
          origin={'pageActions:' + id}
          icon={Plus}
          onClick={() => d.show('addToPage', { id })}
        />
      )}
    </div>
  )
  return (
    <div
      className={'stack entityPage' + (page.left ? ' former' : '')}
      ref={layout.root}
      data-motor={motor || undefined}
      data-next-first={
        (canChange && !lookup && d.layout !== 'mac' && (d.android || !layout.split)) || undefined
      }
      data-split={layout.split || undefined}
      data-beside={layout.beside || undefined}
      data-independent={layout.independent || undefined}
    >
      <div className="line entityBar">
        <Back />
        <div className="grow">
          <strong className="barTitle">{p.name}</strong>
        </div>
        {!layout.foot && actions}
        {!page.left &&
          (layout.independent ? (
            <IconButton label="Edit" icon={Pencil} onClick={edit} />
          ) : (
            <button className="pill edit" onClick={edit}>
              Edit
            </button>
          ))}
        <More onClick={() => d.show('entityMore', { id })} />
      </div>
      <div className="pageBody stack">
        <div className="pageHero stack">
          <div className="pageWash" aria-hidden>
            <span
              data-portrait={!!art || undefined}
              style={{ '--pastel': faceFill(p), backgroundImage: art } as React.CSSProperties}
            />
          </div>
          <div className="profile stack">
            <button type="button" aria-label="Change picture" disabled={!canChange} onClick={picture}>
              <Face who={p} size={layout.size} />
            </button>
            <div>
              <h1>{p.name}</h1>
              <p>{about(p, page, d.today)}</p>
              {!!page.other_names.length && (
                <small>Also called {page.other_names.map((n) => n.name).join(', ')}</small>
              )}
              {offerDetails && (
                <div className="vehicleInvites wrap">
                  {plate && (
                    <button className="chip" type="button" onClick={() => showFact(plate)}>
                      <Car />
                      Plate
                    </button>
                  )}
                  <button className="chip" type="button" onClick={picture}>
                    <Camera />
                    Picture
                  </button>
                  {(d.android || d.layout === 'mac') && (
                    <button className="chip" type="button" onClick={() => d.show('links', { id })}>
                      <Users />
                      {d.android ? 'Who helps' : linkHeading(page)}
                    </button>
                  )}
                </div>
              )}
            </div>
          </div>
          {canChange && missing && (
            <button type="button" className="soft nextDetail" onClick={() => showFact(missing)}>
              <Plus />
              {missingLabels[missing.id]}
            </button>
          )}
          {canChange && energy && !d.android && d.layout !== 'mac' && (
            <button className="soft nextDetail" onClick={() => showFact(energy)}>
              <Plus />
              {energyActions[energy.id]}
            </button>
          )}
        </div>
        <div className="pageColumns">
          <div className="pageMain">
            <ProviderDetails part="Policy" page={page} groups={contactGroups} add={providerOwnsAdd} />
            {page.left && (
              <section className="card">
                <Row
                  title={d.adult ? 'Change when and why' : 'No longer here'}
                  note={[d.adult && 'No longer here', page.left.why_label, dateWords(page.left.on)]
                    .filter(Boolean)
                    .join(' · ')}
                  onClick={d.adult ? () => d.show('gone', { id }) : undefined}
                />
                {d.adult && (
                  <button
                    className="soft"
                    onClick={() => d.write('bring_back', { entity: id }, 'Back home')}
                  >
                    Bring back
                  </button>
                )}
              </section>
            )}
            {!motor && supplies}
            <ServiceHistory
              page={page}
              edit={showFact}
              feedback={d.serviceFeedback}
              open={canChange && d.adult ? (args) => d.show('service', { id, ...args }) : undefined}
            />
            {motor && supplies}
            <ComingUp p={p} page={page} />
            {(canChange || !!page.notes.length || d.layout === 'mac') && (
              <PageNotes id={id} notes={page.notes} editable={canChange} />
            )}
          </div>
          <div className="pageSide">
            <ProviderDetails part="Contact" page={page} groups={contactGroups} add={providerOwnsAdd} />
            {links && <Links page={page} />}
            <PageDetails
              page={page}
              groups={details}
              missing={!!missing}
              providerOwnsAdd={providerOwnsAdd}
              energy={d.android || d.layout === 'mac' ? energy : undefined}
            />
          </div>
        </div>
      </div>
      {layout.foot && actions}
    </div>
  )
}
function PictureEditor({ p: current, page }: { p: Entity; page: DisplayPage }) {
  const [sendGroup] = useState(groupDelivery)
  const [deliver] = useState(pageDelivery)
  const d = useDevice()
  const [p] = useState(current)
  // The ring shows the core's assigned colour even when nobody picked one.
  // Compare what the person chose against the stored column on the page they saw.
  const [reviewed] = useState(page)
  const original = columnText(reviewed, 'colour') ?? null
  const [picked, choose] = useState(original)
  const [draft, set] = useState(p)
  const [fitted, select] = useState<FittedPicture>()
  // A named preview can open the same fitter above this unsaved editor.
  const preset = useRef(d.sheet?.sample)
  useEffect(() => {
    const sample = preset.current
    if (!sample) return
    preset.current = undefined
    d.show('fitPicture', { id: p.id, sample, select })
  }, [])
  const update = (patch: PortraitChange) => {
    if ('picture' in patch) select(undefined)
    if (patch.colour) choose(patch.colour)
    set({ ...draft, ...patch })
  }
  const changed = draft.picture !== p.picture
  const save = () => {
    const entity = p.id
    const revision = reviewed.edit_revision
    if (fitted) {
      // The first step checks the revision under the group writer lock.
      const ops: Action[] = [['set_photo', { entity, revision, jpeg: fitted.jpeg }]]
      if (picked !== original) ops.push(['set_colour', { entity, colour: picked }])
      if (sendGroup(d, ops, 'Picture changed')) d.close()
      return
    }
    const edit = {
      revision,
      ...(changed && { change: { picture: draft.picture ?? null } }),
      ...(picked !== original && { colour: picked }),
    }
    if (deliver(d, { entity, edit }, 'Picture changed')) d.close()
  }
  return (
    <Sheet
      title={'A picture for ' + p.name}
      submit={save}
      disabled={page.id !== reviewed.id || (!fitted && !changed && picked === original)}
    >
      <div className="profile">
        {fitted ? (
          <img className="fittedPicture" src={fitted.url} alt="Fitted picture" />
        ) : (
          <Face who={draft} size={d.layout === 'mac' ? 96 : 112} />
        )}
      </div>
      <Faces
        heading={null}
        member={fitted ? { ...draft, picture: 'fitted' } : draft}
        automatic={{
          active: picked === null,
          choose: () => {
            choose(null)
            set({ ...draft, colour: p.colour })
          },
        }}
        update={update}
        self={p.id === d.me?.id}
        photos={{ item: p, select, pending: fitted?.url }}
      />
    </Sheet>
  )
}
function HistoryList({
  entity,
  table = 'entity',
  column = 'name',
  masked = false,
}: {
  entity: string
  table?: string
  column?: string
  masked?: boolean
}) {
  const d = useDevice()
  const source = d.read('who_set', { table, row: entity, column }).set_by
  const history = d.read('history', { table, row: entity, column }).history
  return (
    <>
      {source && (
        <small>
          Set by {source.by?.name || source.how} on {dateWords(source.on)}
        </small>
      )}
      {history.length > 0 && (
        <section className="card">
          <h2 className="sectionTitle">History</h2>
          {history.map((h) => (
            <Row
              key={h.entry}
              title={
                masked || column === 'account'
                  ? '••••'
                  : h.value == null
                    ? 'Cleared'
                    : typeof h.value === 'object'
                      ? JSON.stringify(h.value)
                      : String(h.value)
              }
              note={[
                d.entity(h.by)?.name,
                format(inZone(d.household.time_zone, new Date(h.at))),
                h.standing.replace('_', ' '),
              ]
                .filter(Boolean)
                .join(' · ')}
              icon={<Face who={d.entity(h.by)} />}
            />
          ))}
        </section>
      )}
    </>
  )
}
function renewal(p: Entity, fact: Fact, day: string) {
  const name = p.name.replace(/^The /, 'the ')
  const owner = name + (name.endsWith('s') ? "'" : "'s")
  const what = fact.label.trim().replace(/ (due|expires|until)$/i, '')
  return {
    title: 'Renew ' + owner + ' ' + what.charAt(0).toLowerCase() + what.slice(1),
    day,
    about: p.id,
  }
}
function localAuthLimit(d: DeviceState) {
  if (d.android) return 'This demo can’t check your fingerprint or screen lock.'
  if (d.layout === 'mac') return 'This demo can’t check Touch ID or your Mac password.'
  return 'Face ID isn’t available in this demo.'
}
function AccountGate({
  fact,
  unlock,
  first = false,
}: {
  fact: Fact
  unlock: () => void
  first?: boolean
}) {
  const d = useDevice()
  const note = useId()
  const saved = useId()
  const mask = (
    <span className="wrap grow" id={saved}>
      <span className="grow">{fact.label}</span>
      <span>{factWords(fact)}</span>
    </span>
  )
  return (
    <div className="stack smallGap">
      {first && d.layout !== 'mac' ? (
        <button
          type="button"
          className="row"
          aria-label="Show account"
          aria-describedby={saved + ' ' + note}
          onClick={unlock}
        >
          {mask}
        </button>
      ) : (
        <div className="wrap">
          {mask}
          <button type="button" className="soft" aria-describedby={saved + ' ' + note} onClick={unlock}>
            {first ? 'Show' : 'Unlock to continue'}
          </button>
        </div>
      )}
      <small id={note}>{localAuthLimit(d)} Use fictional numbers only.</small>
    </div>
  )
}
function OneFact({ p, page }: { p: Entity; page: DisplayPage }) {
  const d = useDevice(),
    s = d.sheet!
  const fact: Fact = s.f || { id: '', value_kind: 'text', label: 'Value' }
  const [reviewed] = useState(page)
  const [deliver] = useState(pageDelivery)
  const [typingYear, yearInput] = useState<string>()
  const isCar = p.entity_type === 'vehicle' && p.kind === 'car'
  const hasChoices =
    (isCar && ['make', 'model'].includes(fact.id)) ||
    (p.entity_type === 'appliance' &&
      (fact.id === 'make' || applianceOptions(fact.id, p.kind ?? '').length > 0))
  const savedAccount = fact.id === 'account' && fact.value != null
  const protectedValue = savedAccount || !!fact.requires_unlock
  const current = (savedAccount ? page.columns : page.free).find((f: Fact) => f.id === fact.id)?.value
  const stale = protectedValue && current !== fact.value
  const [revealed, reveal] = useReveal(protectedValue && !stale, fact.value, !!s.unlocked)
  const locked = savedAccount && !revealed
  const interval = fact.value_kind === 'length'
  const [value, edit] = useState(inputValue(fact.value) || (interval ? (d.android ? 'P1M' : 'P3M') : ''))
  const free = !s.f || fact.id.startsWith('free:')
  const [name, set] = useState(free && s.f ? fact.label : '')
  const duplicate = free && duplicateName(page, fact, name)
  const address = detailAddress(reviewed, fact.id)
  const wholeDay = fact.value_kind === 'day'
  const disabled =
    page.id !== reviewed.id || p.left || (!d.adult && ['role', 'lives_here'].includes(fact.id))
  const save = (v: string) => {
    if (stale || locked || disabled || (v.trim() && duplicate) || invalidAnswer(fact, v)) return
    if (fact.id === 'lives_here' && v === 'false' && needsMoveSteps(d, p)) {
      if (page.edit_revision !== reviewed.edit_revision) {
        d.alert('This record changed. Reopen the page before making changes.')
        return
      }
      d.close()
      d.show('movingOut', { id: p.id })
      return true
    }
    const request = editDetail(reviewed, fact, name, v)
    if (!request) return
    const result = deliver(d, request, v ? 'Detail saved' : 'Detail removed')
    if (!result) return
    if (wholeDay && v) {
      const key = p.id + '/' + fact.id
      const offered = d.pref<string[]>('dateOffers', [])
      if (!offered.includes(key)) {
        d.setPref('dateOffers', [...offered, key])
        d.alert('Detail saved', result.entry ?? undefined, undefined, renewal(p, fact, v))
      }
    }
    d.close()
    return true
  }
  const changed = value !== inputValue(fact.value)
  return (
    <Sheet
      title={s.f ? fact.label : 'Something else'}
      submit={disabled || fact.requires_unlock ? undefined : () => save(value)}
      disabled={
        stale ||
        locked ||
        typingYear != null ||
        invalidAnswer(fact, value) ||
        (free && (duplicate || !name.trim() || !value.trim())) ||
        (s.f && value === inputValue(fact.value) && (!free || name.trim() === fact.label))
      }
    >
      {free && !fact.requires_unlock && <Field label="Detail name" value={name} change={set} required />}
      {duplicate && <small className="danger">There’s already a detail with this name.</small>}
      {stale ? (
        <Message>
          This number changed on another device. Reopen the page to see the latest details.
        </Message>
      ) : locked ? (
        <AccountGate fact={fact} unlock={() => reveal(true)} />
      ) : fact.requires_unlock ? (
        <>
          <p>{revealed ? inputValue(fact.value) : factWords(fact)}</p>
          <small>This older detail can be reviewed or removed. Keep new numbers in Account.</small>
          <button
            type="button"
            className="soft"
            onClick={() =>
              revealed
                ? reveal(false)
                : d.show('localAction', { label: 'Review the saved number', reveal: () => reveal(true) })
            }
          >
            {revealed ? 'Hide number' : 'Show number'}
          </button>
        </>
      ) : disabled ? (
        <p>{factWords(fact)}</p>
      ) : isCar && fact.id === 'year' ? (
        <>
          <VehicleYears item={p} selection={value} choose={edit} onTyping={yearInput} />
          {value && <small>Selected {value}</small>}
        </>
      ) : hasChoices ? (
        <DetailChoices p={p} fact={fact} value={value} change={edit} />
      ) : (
        <FactField
          fact={fact}
          unlocked={revealed}
          value={value}
          change={edit}
          type={p.entity_type}
          kind={p.kind ?? undefined}
          make={p.make ?? undefined}
        />
      )}
      {fact.id === 'filter_size' && !disabled && d.adult && value.trim() && (
        <>
          <button
            type="button"
            className="soft"
            onClick={() => {
              if (changed) {
                if (!save(value)) return
              } else d.close()
              d.show('newTodo', {
                about: p.id,
                title: 'Change filter · ' + p.name + ' · ' + value.trim(),
              })
            }}
          >
            {changed ? 'Save and set a reminder' : 'Set a reminder'}
          </button>
          <small>
            Choose when to change this filter. Saving the size alone won’t schedule anything.
          </small>
        </>
      )}
      {wholeDay && fact.value != null && value && !disabled && (
        <button
          type="button"
          className="soft"
          onClick={() => d.show('newTodo', renewal(p, fact, value))}
        >
          Add a to-do for this
        </button>
      )}
      {s.f && fact.value != null && (
        <HistoryList
          entity={p.id}
          masked={fact.requires_unlock}
          table={address.table}
          column={address.column}
        />
      )}
      {s.f && fact.value != null && !stale && !locked && !disabled && (
        <button type="button" className="danger" onClick={() => save('')}>
          Remove
        </button>
      )}
    </Sheet>
  )
}
function Gone({ p }: { p: Entity }) {
  const d = useDevice(),
    reasons = d.read('gone_reasons', { type: decode(entityType, p.entity_type) }).choices
  const [date, change] = useState(p.left?.on || d.today)
  const [why, choose] = useState(p.left?.why || '')
  return (
    <Sheet
      title={p.left ? 'When and why' : 'No longer here'}
      label="Save"
      submit={() => {
        if (
          d.write(
            'mark_gone',
            { entity: p.id, on: date || undefined, why: why || undefined },
            p.left ? 'Changes saved' : p.name + ' moved to No longer here',
          )
        )
          p.left ? d.finish() : d.go('home', { revealGone: true })
      }}
    >
      <h2>{p.name} is no longer here</h2>
      <Field label="When?" value={date} change={change} type="date" />
      <h3>Why?</h3>
      <div className="wrap">
        {reasons.map((c) => (
          <button
            type="button"
            key={c.id}
            className="chip"
            aria-pressed={c.id === why}
            onClick={() => choose(why === c.id ? '' : c.id)}
          >
            {c.label}
          </button>
        ))}
      </div>
      <small>The page and its history stay under No longer here. You can bring it back later.</small>
    </Sheet>
  )
}
function Merge({ p }: { p: Entity }) {
  const d = useDevice()
  const [picked, pick] = useState<{ id: string; from: string; into: string }>()
  const [error, fail] = useState('')
  const others = d.groups.people.filter((e) => e.id !== p.id)
  const allowed = d.adult && p.entity_type === 'person' && !p.left && others.length > 0
  // Picking a name is an explicit decision about both identities. If the
  // other phone changes one of them, ask for that decision again.
  const other = others.find((e) => e.id === picked?.id)
  const current = picked && p.name === picked.into && other?.name === picked.from ? other : undefined
  const select = (id: string) => {
    fail('')
    const from = others.find((e) => e.id === id)
    pick(from ? { id, from: from.name, into: p.name } : undefined)
  }
  return (
    <Sheet
      title="Put two people together"
      closeLabel="Cancel"
      submit={() => {
        if (!allowed || !current) return
        if (mergePeople(d, current.id, p.id, 'Put together as ' + p.name, (e) => fail(e.message)))
          d.finish()
      }}
      disabled={!allowed || !current}
      label="Put together"
    >
      {!allowed ? (
        <Message>This action is no longer available.</Message>
      ) : (
        <>
          <p>
            Everything about the other one moves onto {p.name}
            {p.name.endsWith('s') ? '’' : '’s'} page.
          </p>
          {d.layout === 'mac' ? (
            <Choice
              label="The same person as"
              value={current?.id || ''}
              change={select}
              options={[
                ['', 'Choose someone'],
                ...others.map((e) => [e.id, e.name] as [string, string]),
              ]}
            />
          ) : (
            <div className="stack smallGap" role="group" aria-label="The same person as">
              <h3>The same person as</h3>
              <div className="card">
                {others.map((e) => (
                  <button
                    type="button"
                    className="row"
                    key={e.id}
                    aria-pressed={current?.id === e.id}
                    onClick={() => select(e.id)}
                  >
                    {d.android && <Face who={e} size={32} />}
                    <span className="grow">{e.name}</span>
                    {current?.id === e.id && <Check aria-hidden="true" />}
                  </button>
                ))}
              </div>
            </div>
          )}
          {current && (
            <small>
              {p.name} stays here. {current.name} moves to No longer here.
            </small>
          )}
          {picked && !current && (
            <Message>A person changed on another device. Check the names and choose again.</Message>
          )}
          {error && (
            <p className="danger" role="alert">
              {error}
            </p>
          )}
        </>
      )}
    </Sheet>
  )
}
function DangerZone({ p }: { p: Entity }) {
  const d = useDevice(),
    person = p.entity_type === 'person'
  const hasPhone = person && d.read('devices').devices.some((v) => v.person === p.id && !v.removed_at)
  if (!d.adult || p.left) return null
  return (
    <div className="stack">
      {person && d.groups.people.some((e) => e.id !== p.id) && (
        <Row
          title={d.layout === 'mac' ? 'Put two people together…' : 'Put two people together'}
          onClick={() => d.show('merge', { id: p.id })}
        />
      )}
      {(!person || (p.id !== d.me?.id && p.lives_here !== false)) && (
        <Row
          title={person ? 'Moving out…' : 'No longer here…'}
          onClick={() => d.show(person ? 'movingOut' : 'gone', { id: p.id })}
        />
      )}
      {!hasPhone && p.id !== d.status.person && (
        <button type="button" className="danger" onClick={() => d.show('deleteEntity', { id: p.id })}>
          Delete {p.name}…
        </button>
      )}
    </div>
  )
}
// Like VehiclePickSheet in the personal editor, offer the entire bundled
// list, plus an explicit unknown value and names that aren't in the list.
function VehiclePicker() {
  const d = useDevice()
  const { field, kind, make, current, choose } = layer(d.sheet, 'vehiclePicker')
  const [search, filter] = useState('')
  const name = search.trim()
  const query = name.toLowerCase()
  const options =
    field === 'make'
      ? kind === 'car'
        ? [...makes(kind, true)].sort()
        : makes(kind)
      : models(kind, make).map((m) => m.name)
  function pick(value: string) {
    choose(value)
    d.close()
  }
  return (
    <Sheet title={field === 'make' ? 'Make' : 'Model'} closeLabel="Cancel">
      <SearchBox
        value={search}
        change={filter}
        placeholder={options.length ? 'Search or type' : 'Type it'}
      />
      {(options.length > 0 || name) && (
        <section className="card">
          {options
            .filter((value) => value.toLowerCase().includes(query))
            .map((value) => (
              <Row
                key={value}
                title={value}
                current={current === value}
                arrow={false}
                onClick={() => pick(value)}
              >
                {current === value && <Check />}
              </Row>
            ))}
          {name && !options.some((value) => value.toLowerCase() === query) && (
            <Row title={'Use “' + name + '”'} icon={<Plus />} arrow={false} onClick={() => pick(name)} />
          )}
        </section>
      )}
      {current && (
        <section className="card">
          <Row title="Don't know" arrow={false} onClick={() => pick('')} />
        </section>
      )}
    </Sheet>
  )
}
function EditEntity({ p: current, page: latest }: { p: Entity; page: DisplayPage }) {
  // Never attach a newer revision to an older draft after another device syncs.
  const [{ p, page }] = useState(() => ({ p: current, page: latest }))
  const d = useDevice(),
    type = page.entity_type,
    id = page.id
  const [name, edit] = useState(page.name)
  const [names, aliases] = useState<Alias[]>(page.other_names)
  const [alias, set] = useState('')
  const [initial] = useState(() => startingAnswers(page))
  const [deliver] = useState(pageDelivery)
  const [draft, setDraft] = useState<Record<string, string>>(initial)
  const kind = draft.kind || draft.does || draft.role
  const currentAccount = inputValue(latest.columns.find((f: Fact) => f.id === 'account')?.value)
  const accountChanged = type === 'provider' && currentAccount !== initial.account
  const [accountOpen, unlock] = useReveal(!!initial.account && !accountChanged, initial.account)
  const [seen, remember] = useState(false)
  const unsavedNumber = initial.account !== draft.account
  const lockedEdit = unsavedNumber && !!initial.account && !accountOpen
  const policy = isPolicy(page)
  const details =
    type === 'animal' || type === 'vehicle' || type === 'appliance' || type === 'provider'
      ? d
          .read('details_for', { type, kind: kind || undefined })
          .details.map((f: Fact) => page.typed.find((v: Fact) => v.id === f.id) || f)
      : page.typed
  const facts = applicableDetails(type, kind, details, initial, draft)
  const incomplete = latest.id !== page.id || incompleteAnswers(page, facts, draft)
  function save() {
    if (lockedEdit || accountChanged || incomplete || !name.trim()) return
    // Keep other edits, but defer residence until the grown-up has
    // decided which of this person's devices should keep access.
    const moving =
      initial.lives_here !== draft.lives_here &&
      draft.lives_here === 'false' &&
      needsMoveSteps(d, current)
    if (moving && page.edit_revision !== latest.edit_revision) {
      d.alert('This record changed. Reopen the page before making changes.')
      return
    }
    const request = editPage(page, facts, initial, { draft, name, names, alias, moving })
    if (!request) return
    if (Object.keys(request.edit).length === 1 || deliver(d, request, 'Changes saved')) {
      d.close()
      if (moving) d.show('movingOut', { id })
    }
  }
  const field = (f: Fact) => {
    if (f.id === 'account' && accountChanged)
      return <Message key={f.id}>The saved number changed. Reopen the page before editing.</Message>
    if (f.id === 'account' && initial.account && !accountOpen)
      return (
        <AccountGate
          key={f.id}
          fact={f}
          first={!seen}
          unlock={() => {
            remember(true)
            unlock(true)
          }}
        />
      )
    if (
      type === 'vehicle' &&
      ['car', 'motorcycle', 'bicycle'].includes(kind) &&
      ['make', 'model'].includes(f.id)
    ) {
      const current = draft[f.id]
      return (
        <Row
          key={f.id}
          title={f.label}
          onClick={() =>
            d.show('vehiclePicker', {
              id,
              field: f.id,
              kind,
              make: draft.make,
              current,
              choose: (value: string) => setDraft((old) => changeVehicle(old, f.id, value)),
            })
          }
        >
          <span>{current || 'Add'}</span>
        </Row>
      )
    }
    return (
      <FactField
        key={f.id}
        fact={f}
        unlocked={accountOpen}
        type={type}
        value={draft[f.id] ?? ''}
        kind={kind}
        make={draft.make}
        disabled={!d.adult && ['lives_here', 'role'].includes(f.id)}
        change={(v) => setDraft((old) => changeAnswer(old, f.id, v))}
      />
    )
  }
  return (
    <Sheet
      title="Edit"
      submit={save}
      disabled={accountChanged || lockedEdit || incomplete || !name.trim()}
    >
      <button type="button" className="stack profile" onClick={() => d.show('picture', { id })}>
        <Face who={p} size={72} />
        Change picture
      </button>
      <Field label="Name" value={name} change={edit} required />
      <section className="card stack smallGap">
        <h3>Also called</h3>
        {names.map((n, i) => (
          <Row title={n.name} key={i}>
            <IconButton
              label={'Remove ' + n.name}
              icon={X}
              onClick={() => aliases(names.filter((v) => v !== n))}
            />
          </Row>
        ))}
        <div className="line">
          <input
            aria-label="Another name"
            placeholder="Another name"
            value={alias}
            onChange={(e) => set(e.target.value)}
          />
          <IconButton
            label="Add name"
            icon={Plus}
            disabled={!alias.trim()}
            onClick={() => {
              if (!names.some((n) => n.name === alias.trim()))
                aliases([...names, { name: alias.trim() }])
              set('')
            }}
          />
        </div>
      </section>
      <section className="card stack">
        <h3>{type === 'provider' ? 'How to reach them' : 'About ' + p.name.replace(/^The /, 'the ')}</h3>
        {page.columns.map(field)}
      </section>
      {facts.length > 0 && (
        <section className="card stack">
          <h3>
            {type === 'animal'
              ? 'Papers and shots'
              : policy
                ? 'Policy'
                : type === 'provider'
                  ? 'Practice and services'
                  : 'Keeping it going'}
          </h3>
          {facts.map(field)}
        </section>
      )}
      {!!page.free.length && (
        <section className="card stack">
          <h3>Other details</h3>
          {page.free.map((f: Fact) => (
            <Row key={f.id} title={f.label} note={factWords(f)} />
          ))}
          <small>Open a detail on the page to change it or see who set it.</small>
        </section>
      )}
      <Links page={latest} />
      <DangerZone p={p} />
    </Sheet>
  )
}
export function HomeSheet() {
  const d = useDevice(),
    s = d.sheet!,
    id = s.id!
  if (s.name === 'allFaces') return <AllFaces choices={s.choices} close={d.close} />
  if (s.name === 'fitPicture' && s.draftName) return <FitPicture item={{ name: s.draftName }} />
  const p = d.entity(id)
  if (!p)
    return (
      <Sheet title="Home">
        <Message>This page is no longer here.</Message>
      </Sheet>
    )
  const page = entityPage(d, id)
  const show = (
    name:
      | 'fact'
      | 'note'
      | 'newFact'
      | 'history'
      | 'editEntity'
      | 'gone'
      | 'links'
      | 'merge'
      | 'deleteEntity'
      | 'movingOut'
      | 'picture',
  ) => d.show(name, { id })
  switch (s.name) {
    case 'comingUp':
      return <ComingUp p={p} page={page} expanded />
    case 'restock':
    case 'service':
      if (!d.adult || page.left || (s.name === 'restock' ? !d.appAccess.has('lists') : !page.service))
        return (
          <Sheet title="Household">
            <Message>This action is no longer available.</Message>
          </Sheet>
        )
      return s.name === 'restock' ? <Restock /> : <ServiceForm page={page} />
    case 'editEntity':
      return <EditEntity page={page} p={p} />
    case 'vehiclePicker':
      return <VehiclePicker />
    case 'fact':
      return <OneFact p={p} page={page} />
    case 'factMenu':
      return <FactMenu page={page} />
    case 'newFact':
      return (
        <Sheet title="Add a detail">
          {sections(page, [
            ...page.columns.filter((f: Fact) => f.value == null),
            ...page.typed_unfilled,
          ]).map(({ key, heading, rows }) => (
            <section className="stack smallGap" key={key}>
              <h3>{heading}</h3>
              <div className="card">
                {rows.map((f) => (
                  <Row key={f.id} title={f.label} onClick={() => d.show('fact', { id, f })} />
                ))}
              </div>
            </section>
          ))}
          <section className="card">
            <Row title="Something else" onClick={() => show('fact')} />
          </section>
        </Sheet>
      )
    case 'picture':
      return <PictureEditor key={p.id} p={p} page={page} />
    case 'fitPicture':
      return <FitPicture item={p} />
    case 'addToPage':
      if (!d.adult || p.left)
        return (
          <Sheet title="Add">
            <Message>This action is no longer available.</Message>
          </Sheet>
        )
      return (
        <Sheet title="Add">
          <section className="card">
            <Row
              title={'To-do about ' + pageName(p)}
              icon={<ListChecks />}
              onClick={() => d.show('newTodo', { about: id })}
            />
            <Row title="Note" icon={<NotebookPen />} onClick={() => show('note')} />
            <Row title="Detail" icon={<Plus />} onClick={() => show('newFact')} />
          </section>
        </Sheet>
      )
    case 'entityMore':
      return (
        <Sheet title={p.name}>
          <section className="card">
            <Row title="History" icon={<History />} onClick={() => show('history')} />
            {d.adult && !page.left && (
              <Row
                title="Event"
                icon={<CalendarDays />}
                onClick={() => d.show('newEvent', { who: [id] })}
              />
            )}
            {!page.left && <Row title="Edit" onClick={() => show('editEntity')} />}
          </section>
          <DangerZone p={p} />
        </Sheet>
      )
    case 'history':
      return (
        <Sheet title="History">
          <h2>{p.name}</h2>
          <HistoryList entity={id} />
          <p>Tap any detail on the page to see who set it.</p>
        </Sheet>
      )
    case 'noteMenu':
    case 'note':
      return <NoteSheet id={id} editable={!page.left} />
    case 'links':
      return <LinkEditor p={p} page={page} />
    case 'merge':
      return <Merge p={p} />
    case 'movingOut':
    case 'gone':
      return <Gone p={p} />
    case 'deleteEntity':
      return (
        <Confirm
          title={'Delete ' + p.name + '?'}
          text="This removes it from every device, with its own to-dos and what links to it."
          label="Delete"
          action={() => {
            if (d.write('delete_entity', { entity: id }, p.name + ' was deleted')) d.finish()
          }}
        />
      )
    default:
      return (
        <Sheet title="Home">
          <Message>This item has changed.</Message>
        </Sheet>
      )
  }
}
export function LocalAction() {
  const d = useDevice(),
    s = layer(d.sheet, 'localAction')
  const [feedback, setFeedback] = useState('')
  async function copy() {
    try {
      if (!s.detail) return
      await navigator.clipboard.writeText(s.detail)
      setFeedback('Copied')
    } catch {
      setFeedback('Select the text above to copy it.')
    }
  }
  return (
    <Sheet title={s.label}>
      {s.reveal ? (
        <>
          <p>{localAuthLimit(d)} Reveal this fictional number?</p>
          <button
            type="button"
            className="solid"
            onClick={() => {
              s.reveal?.()
              d.close()
            }}
          >
            Reveal
          </button>
        </>
      ) : (
        <>
          <p>
            Local example only. No call, message or map request has been made. Opening another app passes
            it the details below.
          </p>
          <p style={{ userSelect: 'text', overflowWrap: 'anywhere' }}>{s.detail}</p>
          {s.detail && <AppLink action={s.label} value={s.detail} />}
          {s.detail && (
            <button className="soft" type="button" onClick={copy}>
              Copy
            </button>
          )}
          {feedback && <p role="status">{feedback}</p>}
        </>
      )}
    </Sheet>
  )
}
