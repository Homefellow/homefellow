import { MoreModels, FindExampleModel } from './vehicleLookup'
import { showAirFilter } from './airFilter'
import { Reader } from './reader/Reader'
import { vinCharacters } from './reader/vin'
import { flushSync } from 'react-dom'
import { contactOption } from './pickContact'
import type { Reading } from './reader/types'
import { searchDetail, summary } from './placeSearch'
import { EnergyDetails } from './energy'
import { energyFields, invalidPanelCount } from './energyFields'
import { EquipmentQuestions, Options } from './appliance'
import { applianceOptions, filterMonths, needsService } from './applianceCare'
import { customDestination, ModelTiles, VehicleYears } from './detailChoices'
import { RegistrationPicker } from './homeDates'
import { offerReminders } from './reminders'
import { useEffect, useRef, useState, type ReactNode, type Ref } from 'react'
import {
  PawPrint,
  Car,
  Home,
  UserRound,
  HeartHandshake,
  ScanLine,
  BookUser,
  Phone,
  Map,
  HeartPulse,
  Stethoscope,
  Baby,
  School,
  Scissors,
  Brush,
  Flower2,
  Wifi,
  ShieldCheck,
  Flame,
  Lightbulb,
  Wind,
  Wrench,
  Plug,
  Hammer,
  WashingMachine,
  Microwave,
  Refrigerator,
  Heater,
  HandHelping,
  Droplet,
  AlarmSmoke,
  Sun,
  BatteryFull,
  Zap,
  Bath,
  AirVent,
  CookingPot,
  Shirt,
  ChevronRight,
  ChevronDown,
  type LucideIcon,
} from 'lucide-react'
import type { Reply } from './contracts'
import {
  typeFor,
  answers,
  startAddition,
  draftText,
  type AdditionDraft,
  type DraftChange,
  type AddStep,
} from './additionDraft'
import { additionDelivery } from './additionActions'
import { Sheet } from './actionSheet'
import { Row, Message } from './tableRows'
import { Field, SearchBox } from './formControls'
import { Face } from './faces'
import { layer } from './sheets'
import { useDevice } from './deviceContext'
import {
  invalidAnswer,
  choices,
  installationOptions,
  dateWords,
  type Fact,
  firstUpper,
  join,
} from './factValues'
import { applianceStep, areas, records } from './household'
import { rankedCatalog, entryFor } from './catalog'
import { AddMember, memberButton } from './memberEntry'
import { AddProvider, ProviderAction } from './addProvider'
import { providerLinks, providerMatch, profileField, profileLabel, emptyContact } from './providers'
import {
  familyWords,
  applianceKinds,
  proposedName,
  newEntity,
  familyHelp,
  houseHelp,
  bills,
  filterFrequency,
  validAlarmCount,
  reviewAppliance,
  registrationPreview,
  type Planned,
} from './entry'
import { Drawing } from './vehicles'
import { brandsFor, makes, vehicleBody, decodeVIN } from './equipmentCatalog'

const symbols: Record<string, LucideIcon> = {
  vet: PawPrint,
  groomer: Scissors,
  doctor: Stethoscope,
  dentist: HeartPulse,
  school: School,
  childcare: Baby,
  mechanic: Wrench,
  handyman: Hammer,
  electrician: Plug,
  plumber: Droplet,
  heating_and_cooling: Wind,
  cleaning: Brush,
  landscaping: Flower2,
  internet: Wifi,
  insurer: ShieldCheck,
  gas: Flame,
  water: Droplet,
  phone: Phone,
  electricity: Lightbulb,
  fridge: Refrigerator,
  furnace: Heater,
  air_filter: Wind,
  smoke_alarm: AlarmSmoke,
  solar_panels: Sun,
  home_battery: BatteryFull,
  inverter: Zap,
  oven: CookingPot,
  dryer: Shirt,
  washer: WashingMachine,
  dishwasher: Microwave,
  air_conditioner: AirVent,
  water_heater: Bath,
}
const initialRows: [AddStep, string, string, LucideIcon][] = [
  ['helperDoes', 'Someone who helps', 'A vet, a plumber, the internet', HeartHandshake],
  ['vehicleKind', 'A car or bike', 'Or a boat, a trailer', Car],
  ['applianceKind', 'Something at home', 'The furnace, the fridge, smoke alarms', Home],
  ['animal', 'A pet', '', PawPrint],
  ['person', 'Someone', 'In the family, at home or not', UserRound],
]
const labels: Record<string, string> = {
  search: 'Add',
  helperDoes: 'Someone who helps',
  vehicleKind: 'A car or bike',
  vehicleAllMakes: 'All makes',
  vehicleYear: 'Year',
  vehicleMore: 'Review',
  applianceKind: 'Something at home',
  person: 'New person',
  animal: 'New pet',
  vin: 'Read a VIN',
  applianceExample: 'The label',
  maps: 'Find a business',
  contacts: 'Choose from Contacts',
}
const clean = (v: string) => v.toLowerCase().replace(/[^a-z0-9]/g, '')
function IconTile({ kind }: { kind: string }) {
  const Icon = symbols[kind] || HandHelping
  return (
    <span className={'tileIcon shade' + (kind.length % 5)}>
      <Icon />
    </span>
  )
}
export type Helpers = {
  v: AdditionDraft
  step: AddStep
  name: string
  label: string
  patch: (v: DraftChange) => void
  go: (s: AddStep, v?: DraftChange) => void
  save: () => void
  allowed: boolean
}
export function Add() {
  const [delivery] = useState(additionDelivery)
  const [draftId] = useState(() => crypto.randomUUID().replaceAll('-', ''))
  const d = useDevice(),
    s = layer(d.sheet, 'add')
  const [path, pathTo] = useState<AddStep[]>(s.trail ?? (s.step ? [s.step] : ['search']))
  const step = path.at(-1)!
  const fromReview = step === 'vin' && path.at(-2) === 'vehicleMore'
  const [v, draft] = useState(() => startAddition(step, s.query ?? '', s.draft))
  const patch = (delta: DraftChange) => draft((current) => ({ ...current, ...delta }))
  const [original, begin] = useState(() => answers(v))
  const toSearch = path.length === 2 && path[0] === 'search'
  const [allowDuplicate, allow] = useState('')
  // A photo belongs to the current item only. Keep it out of the
  // household value sent to the core. Discarding the draft clears it.
  const [labelPhoto, remember] = useState<Reading>()
  const [serialStep, askSerial] = useState(false)
  const changed = step !== 'search' && (!!labelPhoto || answers(v) !== original)
  const type = v.type
  function go(next: AddStep, changes: DraftChange = {}) {
    const nextType = typeFor(next)
    if (nextType !== 'appliance') remember(undefined)
    if (next === 'applianceExample') askSerial(false)
    const delta = { typing: false, pending: undefined, ...changes }
    const nextDraft =
      nextType &&
      (nextType !== type ||
        (type === 'appliance' && changes.kind && changes.kind !== v.kind) ||
        (step === 'vin' && !fromReview))
        ? startAddition(next, v.query, delta)
        : { ...v, ...delta }
    if (step === 'search') begin(answers(nextDraft))
    draft(nextDraft)
    pathTo((prev) => {
      const trail = step === 'applianceExample' || step === 'vin' ? prev.slice(0, -1) : prev
      return trail.includes(next) ? trail.slice(0, trail.indexOf(next) + 1) : [...trail, next]
    })
  }
  function back() {
    if (path.length < 2) return d.close()
    if (toSearch) {
      remember(undefined)
      draft(startAddition('search', v.query))
      allow('')
    } else
      patch({
        typing: false,
        pending: undefined,
        yearDigits: undefined,
        vinInput: undefined,
        vinInputSource: undefined,
      })
    pathTo(path.slice(0, -1))
  }
  const key = v.does || v.kind
  const label =
    key === 'other'
      ? 'Something else'
      : key && type
        ? choices(d, type, type === 'provider' ? 'does' : 'kind').find((k) => k.id === key)?.label ||
          firstUpper(key.replaceAll('_', ' '))
        : ''
  const auto = proposedName(v, label)
  const simple = ['animal', 'person'].includes(step)
  const name = simple && v.name != null ? v.name.trim() : v.name?.trim() || auto
  const extra: Fact[] =
    type === 'animal' && v.kind ? d.read('details_for', { type, kind: v.kind }).details : []
  const inSentence = type === 'appliance' ? name.replace(/^The /, 'the ') : name
  const words = familyWords(name)
  const links = type === 'provider' ? providerLinks(d.groups, v) : undefined
  const matches =
    !simple && words && !v.existing
      ? d.entities.filter((p) => !p.left && p.entity_type === type && familyWords(p.name) === words)
      : []
  const found =
    simple && name
      ? d.read('find', { query: name, limit: 5 }).found.find((r) => !r.gone && r.score >= 97)
      : links
        ? providerMatch(matches, v.does, links.focus)
        : matches.find((p) => !key || p.kind === key)
  const confirmation = found && JSON.stringify([found.id, key, words, links?.focus])
  const duplicate = found && allowDuplicate !== confirmation
  useEffect(() => {
    allow('')
  }, [confirmation])
  let reviewed: ReturnType<typeof reviewAppliance> | undefined
  let reviewError: string | undefined
  if (
    type === 'appliance' &&
    v.kind &&
    validAlarmCount(v.alarm_count) &&
    !invalidPanelCount(v.panel_count)
  ) {
    try {
      reviewed = reviewAppliance(d.read, v, name, d.today, draftId)
    } catch {
      reviewError = 'Check the appliance details and review the reminders again.'
    }
  }
  const allowed =
    (type !== 'appliance' || !!reviewed) &&
    !!name &&
    !v.unfinishedDate &&
    (!simple || !extra.some((f) => invalidAnswer(f, draftText(v, f.id)))) &&
    validAlarmCount(v.alarm_count) &&
    !invalidPanelCount(v.panel_count) &&
    !(step === 'vehicleYear' && v.yearDigits != null) &&
    !v.typing &&
    !duplicate &&
    (!links || (!!v.name?.trim() && !links.missing && (!v.existing || links.pending.length > 0)))
  const title =
    step === 'vin' && d.layout === 'mac'
      ? 'Type the VIN'
      : step === 'applianceReview' && energyFields[v.kind]
        ? 'Details'
        : labels[step] || (step === 'vehicleModel' ? v.make : label) || 'Add'
  function save() {
    if (!allowed) return
    let result,
      datedTodos = false
    if (v.existing) {
      if (!links) return
      result = delivery.link(d, v.existing, v.does, links.pending)
    } else {
      const entity =
        reviewed ?? newEntity(links ? { ...v, for: links.pending } : v, name, simple ? extra : undefined)
      datedTodos = entity.with.todos.length > 0 || !!entity.entity.fields.registration_expires
      result = delivery.save(d, entity, v.fitted?.jpeg, v.colour)
    }
    if (result) {
      const id = result.id
      const note = (v.existing ? 'Linked ' : 'Added ') + inSentence
      const origin = d.route.name === 'area' ? d.route.id : s.area
      if (origin) {
        const groups = d.read('home_lists').lists
        const destinations = areas.filter((area) => records(groups, area.id).some((p) => p.id === id))
        const here = destinations.some((area) => area.id === origin)
        if (here)
          d.home.areaAddition.set(d.status.device, {
            access: d.status.access_revision,
            area: origin,
            id,
          })
        d.close()
        d.savedInArea(
          here ? note : note + ' in ' + (destinations[0]?.title ?? 'Household'),
          id,
          result.entry ?? undefined,
        )
      } else {
        d.home.recentItem.set(d.status.device, { access: d.status.access_revision, id })
        d.push('entity', { id })
        d.alert(note, result.entry ?? undefined)
      }
      if (datedTodos) offerReminders(d)
    }
  }
  function addHelper(does: string, sourceStep?: string) {
    if (v.does === does) return go('helperWho', { sourceStep })
    go('helperWho', {
      ...(v.existing ? { ...emptyContact, name: '' } : {}),
      account: '',
      coverage_type: undefined,
      medical_specialty: undefined,
      dental_specialty: undefined,
      does,
      sourceStep,
      typingName: false,
      for: !s.trail && !s.draft?.does && s.draft?.for ? s.draft.for : [],
    })
  }
  function addVehicle(kind: string) {
    const next = ['boat', 'trailer', 'other'].includes(kind) ? 'vehicleMore' : 'vehicleMake'
    go(
      next,
      kind === v.kind
        ? {}
        : {
            kind,
            make: '',
            model: '',
            year: '',
            yearDigits: undefined,
            body: '',
            name: '',
            vin: '',
            plate: '',
            registration_expires: '',
            registrationYear: '',
            registrationOpen: undefined,
            vinSource: undefined,
            fromVIN: false,
          },
    )
  }
  function addAppliance(kind: string, make?: string) {
    const oldBrand = !!v.make && brandsFor(v.kind).includes(v.make)
    const keep = !oldBrand || brandsFor(kind).includes(v.make ?? '')
    go(applianceStep(kind, make), {
      kind,
      make: make || (keep ? v.make : undefined),
      location: v.location,
      model: v.model,
      serial: v.serial,
      installed_between: v.installed_between,
    })
  }
  const chip = (value: string | undefined, where: AddStep, id = value) =>
    value ? (
      <button
        type="button"
        key={where + id}
        aria-label={value + ', change'}
        className="chip"
        onClick={() => go(energyFields[v.kind] && where === 'applianceAge' ? 'applianceReview' : where)}
      >
        {value}
      </button>
    ) : null
  const preview =
    !!type &&
    !simple &&
    !['search', 'helperDoes', 'vehicleKind', 'applianceKind', 'vin', 'maps', 'contacts'].includes(step)
  const h: Helpers = { v, step, name, label, go, save, patch, allowed }
  function board(keys: string[], table: string, action: (id: string) => void) {
    const data = choices(d, table, table === 'provider' ? 'does' : 'kind')
    return (
      <div className={'tiles ' + (table === 'vehicle' ? 'pairs' : '')}>
        {keys.map((k) => (
          <button type="button" key={k} onClick={() => action(k)}>
            {table === 'vehicle' ? <Drawing body={vehicleBody({ kind: k })} /> : <IconTile kind={k} />}
            {k === 'other'
              ? 'Something else'
              : data.find((c) => c.id === k)?.label || firstUpper(k.replaceAll('_', ' '))}
          </button>
        ))}
      </div>
    )
  }
  const button = step === 'vehicleMore' ? 'Save' : 'Save now'
  const canEarly =
    preview &&
    !v.existing &&
    (!links || (!profileField(v.does) && step === 'helperFor')) &&
    !['vehicleMore', 'helperReview', 'applianceReview', 'applianceLabel', 'applianceExample'].includes(
      step,
    )
  const review = step === 'vehicleMore'
  const equipmentNext = step === 'applianceRemind' || step === 'applianceLabel'
  const equipmentSave = step === 'applianceReview'
  const scanner = useRef<(() => void) | null>(null)
  function scanVin() {
    // Mount the preview and request permission during this tap. Navigating
    // back to this step, opening a demo link or typing never starts a camera.
    flushSync(() => go('vin'))
    scanner.current?.()
  }
  const vinActions = (
    <div className="vinActions">
      {d.layout !== 'mac' && typeof navigator.mediaDevices?.getUserMedia === 'function' && (
        <button type="button" className="soft" onClick={scanVin} disabled={!d.active}>
          {!d.android && <ScanLine />}
          Scan the VIN
        </button>
      )}
      <button type="button" className="soft" onClick={() => go('vin')}>
        {d.android || d.layout === 'mac' ? 'Type the VIN' : 'Enter a VIN'}
      </button>
    </div>
  )
  const vin = v.vinInput ?? v.vin ?? ''
  const decoded = step === 'vin' ? decodeVIN(vin, +d.today.slice(0, 4)) : undefined
  function useNumber() {
    if (!decoded) return
    // A VIN supplied at Review is only a detail. Starting with a VIN
    // opens a fresh vehicle draft with the decoded make and year.
    const vinSource = v.vinInputSource ?? v.vinSource ?? 'Typed'
    if (fromReview)
      go('vehicleMore', { vin: decoded.vin, vinInput: undefined, vinInputSource: undefined, vinSource })
    else
      go(decoded.make ? 'vehicleModel' : 'vehicleMake', {
        ...decoded,
        kind: 'car',
        fromVIN: true,
        vinSource,
      })
  }
  function labelDone() {
    go(
      path.at(-2) === 'applianceAge' && needsService.includes(v.kind)
        ? 'applianceRemind'
        : 'applianceReview',
    )
  }
  const bottomAction =
    step === 'vin' ? (
      <button type="button" className="solid entryNext" disabled={!decoded} onClick={useNumber}>
        Use this
      </button>
    ) : step === 'applianceExample' ? (
      <button
        type="button"
        className="solid entryNext"
        onClick={serialStep ? labelDone : () => askSerial(true)}
      >
        {serialStep ? 'Use these' : 'Not on the label'}
      </button>
    ) : (
      (equipmentNext || equipmentSave) && (
        <button
          type="button"
          className="solid entryNext"
          disabled={equipmentSave ? !allowed : !validAlarmCount(v.alarm_count)}
          onClick={equipmentSave ? save : () => go('applianceReview')}
        >
          {equipmentSave
            ? name.length > 24 || !name
              ? 'Add it'
              : 'Add ' + inSentence
            : step === 'applianceLabel'
              ? 'Done'
              : 'Next'}
        </button>
      )
    )
  const savedItem = duplicate && d.entity(found.id)
  const savedLine = savedItem && summary(savedItem)
  const duplicateMessage = duplicate && (
    <div className="stack smallGap duplicate">
      <p>{found.name} is already here.</p>
      {savedLine && <small>{savedLine}</small>}
      <div className="wrap">
        <button type="button" className="chip" onClick={() => d.push('entity', { id: found.id })}>
          Open {found.name}
        </button>
        <button type="button" className="chip" onClick={() => allow(confirmation!)}>
          Add another
        </button>
      </div>
    </div>
  )
  const resultList = useRef<HTMLDivElement>(null)
  const search =
    step === 'search' ? (
      <SearchBox
        focus={!d.android}
        value={v.query}
        change={(query) => patch({ query })}
        placeholder="Add a vet, a car, the fridge…"
      />
    ) : undefined
  return (
    <Sheet
      key={step}
      title={title}
      search={search}
      back={path.length > 1}
      close={back}
      closeLabel={path.length === 1 ? (simple ? 'Cancel' : 'Close') : undefined}
      discard={changed ? 'Discard changes?' : undefined}
      backWithinDraft={path.length > 1 && !toSearch}
      bottomAction={links ? <ProviderAction {...h} links={links} /> : bottomAction}
      dismiss={d.close}
      mainButton={simple}
      label={simple ? memberButton(name) : button}
      submit={
        simple
          ? save
          : search
            ? () => {
                if (v.query.trim())
                  resultList.current?.querySelector<HTMLButtonElement>('.card button.row')?.click()
              }
            : (canEarly && allowed) || review
              ? save
              : undefined
      }
      disabled={!search && !allowed}
    >
      <div className="stack entryFlow" data-step={step} ref={resultList}>
        {preview && (
          <>
            <div className="line draftTitle">
              {type === 'appliance' ? (
                <IconTile kind={key} />
              ) : (
                <Face
                  size={60}
                  who={{
                    name: name || '?',
                    picture: type === 'vehicle' ? 'body-' + vehicleBody(v) : undefined,
                  }}
                  ring={false}
                />
              )}
              <div className="grow stack smallGap">
                <h1>{name || 'What do you call it?'}</h1>
                <div className="wrap">
                  {chip(
                    links?.focus ? profileLabel(links.focus) : label,
                    type === 'provider'
                      ? 'helperDoes'
                      : type === 'vehicle'
                        ? 'vehicleKind'
                        : 'applianceKind',
                  )}
                  {chip(v.make, type === 'vehicle' ? 'vehicleMake' : 'applianceBrand')}
                  {chip(v.model, type === 'vehicle' ? 'vehicleModel' : 'applianceLabel')}
                  {chip(v.year ? String(v.year) : undefined, 'vehicleYear')}
                  {!d.android && v.vin && chip('VIN', 'vehicleMore')}
                  {chip(v.plate, 'vehicleMore')}
                  {chip(
                    v.registration_expires && 'Renews ' + dateWords(v.registration_expires),
                    'vehicleMore',
                  )}
                  {links?.pending.map((id) =>
                    chip(
                      id === 'all' ? 'The whole household' : d.entity(id)?.name || '',
                      'helperFor',
                      id,
                    ),
                  )}
                  {!v.existing &&
                    (v.phone || v.address || v.email || v.website || v.account) &&
                    chip('How to reach them', 'helperReview')}
                  {chip(
                    (v.installed_between &&
                      installationOptions(+d.today.slice(0, 4)).find(
                        ([id]) => id === v.installed_between,
                      )?.[1]) ||
                      '',
                    'applianceAge',
                  )}
                  {chip(v.location, 'applianceReview')}
                  {chip(v.filter_size && 'Filter ' + v.filter_size, 'applianceRemind')}
                  {chip(
                    v.waterFilter === 'no'
                      ? 'No water filter'
                      : v.waterFilter === 'yes'
                        ? join('Water filter', v.water_filter_model)
                        : '',
                    'applianceRemind',
                  )}
                  {chip(
                    (v.filter_location || v.water_filter_location) &&
                      'Filter in ' + (v.filter_location || v.water_filter_location),
                    'applianceRemind',
                  )}
                  {chip(
                    v.alarm_count && v.alarm_count + (+v.alarm_count === 1 ? ' alarm' : ' alarms'),
                    'applianceRemind',
                  )}
                  {chip(v.battery_type, 'applianceRemind')}
                  {chip(
                    v.last && ['fridge', 'furnace', 'air_conditioner'].includes(v.kind)
                      ? filterFrequency(v.filterMonths ?? filterMonths(v.kind))
                      : '',
                    'applianceRemind',
                  )}
                  {chip(v.fuelOther || (v.fuel && firstUpper(v.fuel)), 'applianceRemind')}
                </div>
              </div>
            </div>
            {key === 'other' &&
              !(type === 'provider' && ['helperReview', 'helperWho'].includes(step)) && (
                <Field label="Name" value={v.name} change={(name) => patch({ name })} />
              )}
          </>
        )}
        {preview && duplicateMessage}
        {preview && reviewError && <p role="alert">{reviewError}</p>}
        {step === 'search' ? (
          <AddSearch {...h} addHelper={addHelper} addVehicle={addVehicle} addAppliance={addAppliance} />
        ) : simple ? (
          <AddMember {...h} extra={extra} duplicate={duplicateMessage} />
        ) : step === 'helperDoes' ? (
          <>
            <h2>What do they do?</h2>
            {[
              ['For the family', familyHelp],
              ['For the house', houseHelp],
              ['Bills and cover', bills],
            ].map(([title, keys]) => (
              <div className="stack" key={String(title)}>
                <h3>{title}</h3>
                {board(keys as string[], 'provider', addHelper)}
              </div>
            ))}
            <button type="button" className="chip" onClick={() => addHelper('other')}>
              Something else
            </button>
          </>
        ) : step === 'vehicleKind' ? (
          <>
            <h2>What is it?</h2>
            {board(['car', 'motorcycle', 'bicycle', 'boat', 'trailer', 'other'], 'vehicle', addVehicle)}
            <small>Have a fictional VIN handy? Decode its make and model year here.</small>
            {vinActions}
          </>
        ) : step === 'applianceKind' ? (
          <>
            <h2>What is it?</h2>
            <h3>Home systems</h3>
            {board(applianceKinds.slice(0, applianceKinds.indexOf('fridge')), 'appliance', addAppliance)}
            <h3>Appliances</h3>
            {board(applianceKinds.slice(applianceKinds.indexOf('fridge')), 'appliance', addAppliance)}
          </>
        ) : type === 'provider' ? (
          <AddProvider {...h} links={links!} />
        ) : type === 'vehicle' ? (
          <AddVehicle
            {...h}
            vin={vin}
            decoded={decoded}
            fromReview={fromReview}
            vinActions={vinActions}
            scanner={scanner}
          />
        ) : step === 'applianceExample' ? (
          <LabelLines
            v={v}
            reading={labelPhoto}
            serialStep={serialStep}
            next={() => askSerial(true)}
            done={labelDone}
            patch={patch}
          />
        ) : (
          <AddAppliance
            {...h}
            tasks={reviewed?.with.todos ?? []}
            labelPhoto={labelPhoto}
            remember={remember}
          />
        )}
      </div>
    </Sheet>
  )
}
function AddSearch({
  v,
  go,
  addHelper,
  addVehicle,
  addAppliance,
}: Helpers & {
  addHelper: (id: string, source?: string) => void
  addVehicle: (id: string) => void
  addAppliance: (id: string, make?: string) => void
}) {
  const d = useDevice(),
    query = v.query.trim()
  const [, retry] = useState(0)
  if (!query)
    return (
      <section className="card addCategories">
        {initialRows.map(([step, title, note, Icon], i) => (
          <Row
            key={step}
            title={title}
            note={note}
            icon={
              <span className={'tileIcon shade' + (d.android ? [4, 5, 2, 1, 3] : [1, 5, 3, 0, 2])[i]}>
                <Icon />
              </span>
            }
            onClick={() => go(step)}
          />
        ))}
      </section>
    )
  let here: Reply<'find'>['found'] = []
  let failed = false
  try {
    here = d
      .read('find', { query, limit: 5 })
      .found.filter((p) => !p.gone)
      .slice(0, 3)
  } catch {
    failed = true
  }
  const rows = rankedCatalog(d, query).slice(0, 9 - here.length)
  const provider = rows.find((row) => row.type === 'provider' && !row.company)?.kind
  function choose(row: (typeof rows)[number]) {
    const { kind, type, make, model, body } = row
    if (type === 'filter') return showAirFilter(d, d.sheet?.area)
    if (row.customName) return go('applianceReview', { kind: 'other', name: row.customName })
    if (type === 'provider') {
      const { step, draft } = entryFor(row)
      return go(step, draft)
    }
    if (type === 'appliance') return addAppliance(kind, make)
    if (type === 'animal') return go('animal', { kind })
    if (type === 'person') return go('person')
    if (!make) return addVehicle(kind)
    go(model ? 'vehicleYear' : kind === 'bicycle' ? 'vehicleMore' : 'vehicleModel', {
      kind,
      make,
      model,
      body,
      year: '',
      yearDigits: undefined,
      vin: '',
      plate: '',
      registration_expires: '',
      registrationYear: '',
      registrationOpen: undefined,
      vinSource: undefined,
      name: '',
    })
  }
  return (
    <>
      {failed && (
        <button type="button" onClick={() => retry((n) => n + 1)}>
          Couldn’t search saved items. Try again
        </button>
      )}
      {here.length > 0 && (
        <>
          <h3>Saved</h3>
          <section className="card">
            {here.map((r) => (
              <Row
                key={r.id}
                title={r.name}
                icon={<Face who={d.entity(r.id)} />}
                note={['Already here', searchDetail(r, d.entity(r.id))].filter(Boolean).join(' · ')}
                onClick={() => d.push('entity', { id: r.id })}
              />
            ))}
          </section>
        </>
      )}
      {rows.length > 0 && (
        <>
          <h3>Add new</h3>
          <section className="card">
            {rows.map((r, i) => (
              <Row
                key={i}
                title={r.title}
                note={r.note}
                icon={
                  r.type === 'vehicle' ? (
                    <Face who={{ picture: 'body-' + vehicleBody(r) }} size={38} />
                  ) : (
                    <IconTile kind={r.kind} />
                  )
                }
                onClick={() => choose(r)}
              />
            ))}
          </section>
        </>
      )}
      {!failed && !here.length && !rows.length && (
        <Message>Nothing called “{query}” in the lists.</Message>
      )}
      {provider && (
        <>
          <h3>Or go straight to</h3>
          <section className="card">
            {['maps', 'contacts'].map((source, i) => (
              <Row
                title={i ? 'Choose one from Contacts' : 'Find a business'}
                key={source}
                note={i ? contactOption() : 'Local example only'}
                icon={i ? <BookUser /> : <Map />}
                onClick={() => addHelper(provider, source)}
              />
            ))}
          </section>
        </>
      )}
      {!rows.length && (
        <>
          <button
            type="button"
            className="soft"
            onClick={() => go('applianceReview', { kind: 'other', name: query })}
          >
            Add “{query}” at home
          </button>
          <button
            type="button"
            className="soft"
            onClick={() => go('helperFor', { does: 'other', name: firstUpper(query), for: [] })}
          >
            Add “{firstUpper(query)}” as someone who helps
          </button>
        </>
      )}
    </>
  )
}
function TypedAnswer({
  label,
  value,
  back,
  next,
  backLabel,
  patch,
}: {
  label: string
  value?: string
  back: () => void
  next: (v: string) => void
  backLabel: string
  patch: Helpers['patch']
}) {
  const [text, edit] = useState(value || '')
  return (
    <>
      <Field
        focus
        label={label}
        value={text}
        change={(pending) => {
          edit(pending)
          patch({ pending })
        }}
      />
      <button className="solid" type="button" disabled={!text.trim()} onClick={() => next(text.trim())}>
        Next
      </button>
      <button
        type="button"
        onClick={() => {
          patch({ pending: undefined, typing: false })
          back()
        }}
      >
        Back to the {backLabel}
      </button>
    </>
  )
}
function AddVehicle({
  v,
  step,
  go,
  patch,
  name,
  vin,
  decoded,
  fromReview,
  vinActions,
  scanner,
}: Helpers & {
  vin: string
  decoded: ReturnType<typeof decodeVIN>
  fromReview: boolean
  vinActions: ReactNode
  scanner: Ref<() => void>
}) {
  const d = useDevice()
  const [typing, type] = useState(false)
  const [query, set] = useState('')
  const edit = (vinInput: string, source = 'Typed') =>
    patch({
      vinInput: d.android ? vinInput.toUpperCase() : vinInput,
      vinInputSource: vinInput ? source : undefined,
    })
  const registration = v.registrationOpen ?? !!v.registration_expires
  const chooseMake = (make: string) =>
    go(
      !make || v.kind === 'bicycle' ? 'vehicleMore' : 'vehicleModel',
      make === v.make
        ? {}
        : {
            make,
            model: '',
            body: '',
            year: v.fromVIN && !v.make ? v.year : undefined,
            yearDigits: undefined,
          },
    )
  const chooseModel = (model: string, body?: string) =>
    go(model ? 'vehicleYear' : 'vehicleMore', {
      model,
      body,
      year: (v.fromVIN && v.vin) || v.model === model ? v.year : undefined,
      yearDigits: v.model === model ? v.yearDigits : undefined,
    })
  if (step === 'vin') {
    return (
      <>
        <small>
          Look on the driver’s side of the windshield or the door frame. Use a fictional VIN. This
          browser reads the number and photo locally.
        </small>
        <Field
          label="VIN"
          value={vin}
          change={edit}
          placeholder="17 letters and numbers"
          keyboard={{
            autoComplete: 'off',
            autoCapitalize: 'characters',
            autoCorrect: 'off',
            spellCheck: false,
          }}
        />
        <button type="button" className="chip" onClick={() => edit('1HGCM82633A004352', 'Example')}>
          Try an example
        </button>
        <Reader
          kind="vin"
          active={d.active}
          key={vin}
          cameraRef={scanner}
          found={({ lines }) => edit(lines[0], 'Scanned')}
        />
        {vinCharacters(vin).length >= 17 && !decoded && (
          <small className="danger" role="status">
            That doesn’t read as a VIN. Check each character.
          </small>
        )}
        {decoded && (
          <section className="card">
            <h2>{join(decoded.year, decoded.make) || 'Make unknown'}</h2>
            <p>{decoded.vin}</p>
            <small>
              {fromReview ? 'Only the VIN will change.' : 'Choose the model from the offline catalog.'}
            </small>
          </section>
        )}
      </>
    )
  }
  if (step === 'vehicleMake' || step === 'vehicleAllMakes') {
    const all = step === 'vehicleAllMakes'
    const list = makes(v.kind, all).filter((m) => clean(m).includes(clean(query)))
    return (
      <>
        <h2>What make?</h2>
        {typing ? (
          <TypedAnswer
            value={v.make}
            label="Make"
            patch={patch}
            next={chooseMake}
            backLabel="makes"
            back={() => type(false)}
          />
        ) : (
          <>
            {all && <SearchBox placeholder="Search all makes" value={query} change={set} />}
            <div className={all ? 'card' : 'tiles'}>
              {list.map((m) =>
                all ? (
                  <Row key={m} title={m} onClick={() => chooseMake(m)} />
                ) : (
                  <button type="button" key={m} onClick={() => chooseMake(m)}>
                    {m}
                  </button>
                ),
              )}
            </div>
            {all && !list.length && <Message>Not in this list. Type it below.</Message>}
            {v.kind === 'car' && !all && <Row title="All makes" onClick={() => go('vehicleAllMakes')} />}
            <div className="wrap">
              <button type="button" className="chip" onClick={() => chooseMake('')}>
                Don’t know
              </button>
              <button
                type="button"
                className="chip"
                onClick={() => {
                  type(true)
                  patch({ typing: true })
                }}
              >
                {all ? 'Type it' : 'Other'}
              </button>
            </div>
          </>
        )}
      </>
    )
  }
  if (step === 'vehicleModel')
    return (
      <>
        {v.vin && v.fromVIN && <small>From the VIN · {join(v.year, v.make)}</small>}
        <h2>
          {v.kind === 'motorcycle' ? 'What kind of ' : 'Which '}
          {v.make}?
        </h2>
        {typing ? (
          <TypedAnswer
            label="Model"
            patch={patch}
            value={v.model}
            next={(text) => chooseModel(text)}
            back={() => type(false)}
            backLabel="models"
          />
        ) : (
          <>
            {v.vin && v.fromVIN && (
              <FindExampleModel key={v.vin} vin={v.vin} make={v.make ?? ''} choose={chooseModel} />
            )}
            <ModelTiles item={v} current={v.model} choose={chooseModel} />
            <div className="wrap">
              <button type="button" className="chip" onClick={() => chooseModel('')}>
                Don’t know
              </button>
              <button
                type="button"
                className="chip"
                onClick={() => {
                  type(true)
                  patch({ typing: true })
                }}
              >
                Type it
              </button>
              {v.kind === 'car' && <MoreModels key={v.make} make={v.make ?? ''} choose={chooseModel} />}
            </div>
          </>
        )}
      </>
    )
  if (step === 'vehicleYear')
    return (
      <>
        <h2>What year?</h2>
        {v.vin && v.fromVIN && <p>From the VIN · {join(v.year, v.make)}</p>}
        <VehicleYears
          item={v}
          initial={v.yearDigits}
          onTyping={(yearDigits) => patch({ yearDigits })}
          choose={(value) => go('vehicleMore', { year: +value, yearDigits: undefined })}
        />
        <button
          type="button"
          onClick={() => go('vehicleMore', { year: undefined, yearDigits: undefined })}
        >
          Don’t know the year
        </button>
      </>
    )
  const auto = [
    ...new Set(
      [
        v.kind !== 'motorcycle' && v.model && 'The ' + v.model,
        v.make && 'The ' + v.make,
        v.kind && v.kind !== 'other' && 'The ' + v.kind,
      ].filter((value): value is string => !!value),
    ),
  ]
  const custom = typing || !auto.length || !!(v.name && !auto.includes(v.name))
  const renewal =
    v.kind !== 'bicycle' && (registration || v.registration_expires)
      ? d.read('plan_registration', { today: d.today, expires: v.registration_expires || undefined })
      : undefined
  return (
    <>
      <h2>Call it</h2>
      {!!auto.length && (
        <div className="wrap">
          {auto.map((n) => (
            <button
              type="button"
              className="chip"
              key={n}
              aria-pressed={!custom && n === name}
              onClick={() => {
                patch({ name: n })
                type(false)
              }}
            >
              {n}
            </button>
          ))}
          <button type="button" className="chip" aria-pressed={custom} onClick={() => type(true)}>
            Another name
          </button>
        </div>
      )}
      {custom && (
        <Field
          label={d.layout === 'mac' ? 'Another name' : d.android && !auto.length ? 'Name' : 'Call it'}
          keyboard={{ autoCapitalize: 'words', autoCorrect: 'off', spellCheck: false }}
          value={v.name}
          change={(name) => patch({ name })}
          placeholder="Grandpa’s truck"
        />
      )}
      {(!d.android || v.kind !== 'bicycle') && (
        <Field
          label="Plate"
          value={v.plate}
          placeholder="Optional"
          keyboard={{ autoCapitalize: 'characters', autoCorrect: 'off', spellCheck: false }}
          change={(plate) => patch({ plate: d.android ? plate.toUpperCase() : plate })}
        />
      )}
      {v.kind !== 'bicycle' && (
        <>
          <button
            className="row"
            type="button"
            aria-expanded={registration}
            onClick={() => patch({ registrationOpen: !registration })}
          >
            {registration && d.android ? 'Hide registration renewal' : 'Registration renewal (optional)'}
            {registration ? <ChevronDown /> : <ChevronRight />}
          </button>
          {registration && renewal && (
            <>
              <small>Choosing a month adds a to-do two weeks before the end of that month.</small>
              <RegistrationPicker
                plan={renewal}
                value={v.registration_expires || ''}
                year={v.registrationYear}
                change={(registration_expires, registrationYear) =>
                  patch({ registration_expires, registrationYear })
                }
              />
            </>
          )}
          {renewal && <Maintenance tasks={registrationPreview(name, renewal)} />}
        </>
      )}
      {['car', 'motorcycle', 'trailer'].includes(v.kind) && (
        <div className="stack smallGap">
          <h2>VIN</h2>
          {v.vin ? (
            <Row
              title={'•••• ' + v.vin.slice(-4)}
              note={v.vinSource ?? 'Typed'}
              onClick={() => go('vin')}
            />
          ) : (
            <>
              <small>On the windshield, driver’s side, or the door frame.</small>
              {vinActions}
            </>
          )}
        </div>
      )}
      {v.kind !== 'bicycle' && <small>Save these details and any renewal to-do together.</small>}
    </>
  )
}
function Maintenance({ tasks }: { tasks: Planned[] }) {
  return (
    <>
      {tasks.map((t) => (
        <section key={t.title} className="card stack smallGap">
          <h3>{t.title}</h3>
          <p>
            {t.timing.way === 'on'
              ? 'A to-do on ' + dateWords(t.timing.due) + ', two weeks before renewal.'
              : (t.timing.every === 'P1Y'
                  ? 'Once a year'
                  : filterFrequency(+t.timing.every.slice(1, -1))) +
                ', first on ' +
                dateWords(t.timing.first_due) +
                '.'}
          </p>
          {t.note && <small>{t.note}</small>}
        </section>
      ))}
    </>
  )
}
function AddAppliance({
  tasks,
  v,
  step,
  go,
  patch,
  name,
  labelPhoto,
  remember,
}: Helpers & { tasks: Planned[]; labelPhoto?: Reading; remember: (reading?: Reading) => void }) {
  const d = useDevice(),
    year = +d.today.slice(0, 4)
  const [typing, type] = useState(false)
  const energy = !!energyFields[v.kind]
  const stepAfterAge = needsService.includes(v.kind) ? 'applianceRemind' : 'applianceReview'
  const readLabel = (
    <>
      <small>
        Use a fictional label. Your browser reads the photo here and keeps only the numbers you choose
        when you save.
      </small>
      <Reader
        kind="label"
        key={JSON.stringify([v.model, v.serial])}
        active={d.active}
        found={(result) => {
          remember(result)
          go('applianceExample')
        }}
      />
    </>
  )
  const brand = (make: string) => go(energy ? 'applianceReview' : 'applianceAge', { make })
  const filter = ['fridge', 'furnace', 'air_conditioner'].includes(v.kind) && (
    <button type="button" className="chip" onClick={() => go('applianceRemind')}>
      {v.kind === 'fridge' ? 'Water filter' : 'Air filter'}
    </button>
  )
  const shortcuts = (
    <div className="wrap">
      <button type="button" className="chip" onClick={() => go('applianceReview')}>
        Room
      </button>
      {filter}
    </div>
  )
  const field = (key: string, label: string, placeholder?: string) => (
    <Field
      label={label}
      value={draftText(v, key)}
      placeholder={placeholder}
      change={(text) => patch({ [key]: text })}
    />
  )
  if (step === 'applianceBrand')
    return (
      <>
        <h2>What brand?</h2>
        {!typing && shortcuts}
        {typing ? (
          <TypedAnswer
            label="Brand"
            patch={patch}
            value={v.make}
            next={brand}
            back={() => type(false)}
            backLabel="brands"
          />
        ) : (
          <>
            <div className="tiles">
              {brandsFor(v.kind).map((n) => (
                <button type="button" key={n} aria-pressed={v.make === n} onClick={() => brand(n)}>
                  {n}
                </button>
              ))}
            </div>
            <div className="wrap">
              <button type="button" className="chip" onClick={() => brand('')}>
                Don’t know
              </button>
              <button
                type="button"
                className="chip"
                onClick={() => {
                  type(true)
                  patch({ typing: true })
                }}
              >
                Other
              </button>
            </div>
          </>
        )}
      </>
    )
  if (step === 'applianceAge')
    return (
      <>
        <h2>When was it installed?</h2>
        <p>A rough idea is fine. You can save without an installation date.</p>
        {shortcuts}
        <section className="card">
          {[...installationOptions(year).slice(1), ['', 'Don’t know']].map(([age, label]) => (
            <Row key={age} title={label} onClick={() => go(stepAfterAge, { installed_between: age })} />
          ))}
        </section>
        {readLabel}
      </>
    )
  if (step === 'applianceRemind')
    return (
      <>
        <EquipmentQuestions v={v} patch={patch} />
        <Maintenance tasks={tasks} />
        {(v.last || v.monthlyTests) && (
          <button
            type="button"
            onClick={() => go('applianceReview', { last: undefined, monthlyTests: undefined })}
          >
            Skip reminders
          </button>
        )}
      </>
    )
  if (step === 'applianceLabel')
    return (
      <>
        <h2>What’s on the label?</h2>
        {field('model', 'Model number')}
        {field('serial', 'Serial number')}
        {labelPhoto && (
          <button className="soft" type="button" onClick={() => go('applianceExample')}>
            Pick from the label again
          </button>
        )}
        {readLabel}
        <button
          type="button"
          className="soft"
          onClick={() => {
            remember(undefined)
            go('applianceExample')
          }}
        >
          Pick from an example label
        </button>
      </>
    )
  return (
    <>
      {v.kind === 'other' && <p>{customDestination(v.location)}</p>}
      <h2>{v.kind === 'other' ? 'Room (optional)' : 'Where is it?'}</h2>
      <div className="wrap">
        {applianceOptions('location', v.kind).map((location) => (
          <button
            key={location}
            type="button"
            className="chip"
            aria-pressed={v.location === location}
            onClick={() => patch({ location: location === v.location ? '' : location })}
          >
            {location}
          </button>
        ))}
      </div>
      {field('location', 'Location', 'Or type another place')}
      {filter}
      {v.kind === 'dryer' && (
        <Options
          label="Dryer venting (optional)"
          choices={[
            ['vented', 'Vented'],
            ['ventless', 'Ventless'],
          ]}
          selected={v.dryer_venting}
          choose={(dryer_venting) => patch({ dryer_venting })}
        />
      )}
      {energy && (
        <>
          <p>Add what you know. You can fill in the rest later.</p>
          <EnergyDetails v={v} patch={patch} />
          <Options
            label="How long ago was it installed?"
            choices={installationOptions(year)}
            selected={v.installed_between}
            choose={(installed_between) => patch({ installed_between })}
          />
        </>
      )}
      <Row
        title="Add the label"
        note={join(v.model, v.serial) || 'Model and serial number'}
        onClick={() => go('applianceLabel')}
      />
      {v.kind !== 'other' && field('name', 'Call it', name)}
      <Maintenance tasks={tasks} />
    </>
  )
}

// Strip label prefixes only from the line the person chose. See LabelReading.value.
function labelValue(line: string) {
  const prefix =
    /^(?:MODEL(?: NUMBER| NO\.?)?|MOD\.|M\/N|SERIAL(?: NUMBER| NO\.?)?|S\/N|SER\.)[ :#.\-]*/i
  return prefix.test(line) ? line.replace(prefix, '').replace(/[ :#.\-]+$/, '') || line : line
}

function LabelLines({
  v,
  patch,
  reading,
  serialStep,
  next,
  done,
}: Pick<Helpers, 'v' | 'patch'> & {
  reading?: Reading
  serialStep: boolean
  next: () => void
  done: () => void
}) {
  const { model, serial } = v
  const lines = reading?.lines ?? [
    'CARRIER CORPORATION',
    'INDIANAPOLIS, IN 46231',
    'MODEL 59SC5A080S17--14',
    'SERIAL 2419A61234',
    'INPUT 80,000 BTU/HR',
    'MFD 05/2019',
  ]
  return (
    <>
      {reading ? (
        <img className="readLabel" src={reading.photo} alt="The photo of the label" />
      ) : (
        <>
          <div className="sampleLabel" aria-hidden="true">
            {lines.join('\n')}
          </div>
          <small>Example label from a fictional furnace. The camera stays off.</small>
        </>
      )}
      <h2>{serialStep ? 'And the serial number?' : 'Which line is the model number?'}</h2>
      {!lines.length && (
        <small>
          No words could be read on this photo. Go back to try again or enter the numbers by hand.
        </small>
      )}
      <section className="card labelLines">
        {lines.map((line, i) => {
          const value = labelValue(line)
          return (
            <Row
              key={i}
              title={line}
              arrow={false}
              note={value === model ? 'Model number' : value === serial ? 'Serial' : undefined}
              onClick={() => {
                if (!serialStep) {
                  patch({ model: value, serial: value === serial ? '' : serial })
                  next()
                } else if (model !== value) patch({ serial: value })
              }}
            />
          )
        })}
      </section>
      {serialStep && (
        <button type="button" onClick={done}>
          Skip
        </button>
      )}
    </>
  )
}
