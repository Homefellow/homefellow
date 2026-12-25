import type { Args } from './contracts'
import type { Refusal } from './core'
import type { DeviceReading } from './deviceReading'
import type { DeviceState } from './deviceContext'
import { saveDelivery } from './saveDelivery'
import { kindFields } from './contracts/records'
import { decode } from './decode'
import { type Fact, inputValue, invalidAnswer, fieldValue } from './factValues'
import { type DisplayPage, detailAddress } from './factGroups'
import { models, vehicleBody } from './equipmentCatalog'

// A self-merge unmounts the editor along with every other personal view.
// Hand just this new receipt to the next mount of the same device.
export function mergePeople(
  d: DeviceState,
  from: string,
  into: string,
  message: string,
  refused?: (error: Refusal) => void,
) {
  const mine = d.status.person === from
  const saved = d.write('merge_people', { from, into }, mine ? false : message, refused)
  if (
    mine &&
    !d.shared &&
    d.status.access_revision &&
    saved?.entry &&
    !saved.repeated &&
    saved.merged_access &&
    saved.merged_access !== d.status.access_revision
  ) {
    d.home.mergeNotices.set(d.status.device, {
      person: into,
      access: saved.merged_access,
      entry: saved.entry,
      message,
    })
  }
  return saved
}

export function mergeNotice({ home, status, shared }: DeviceReading) {
  const notice = home.mergeNotices.get(status.device)
  if (
    !shared &&
    status.role === 'grown_up' &&
    notice &&
    notice.access === status.access_revision &&
    notice.person === status.person
  )
    return { message: notice.message, entry: notice.entry }
}

type Edit = Args<'edit_entity'>
export type Alias = { id?: string; name: string }
type Answers = Record<string, string>

export function startingAnswers(page: DisplayPage): Answers {
  return Object.fromEntries(
    [...page.columns, ...page.typed, ...page.typed_unfilled].map((f) => [f.id, inputValue(f.value)]),
  )
}

export function changeAnswer(answers: Answers, id: string, value: string): Answers {
  if (answers[id] === value) return answers
  const next = { ...answers, [id]: value }
  if (id === 'installed' && value) next.installed_between = ''
  if (id === 'installed_between' && value) next.installed = ''
  return next
}

export function changeVehicle(answers: Answers, field: string, value: string): Answers {
  if (answers[field] === value) return answers
  // A model and year for the previous make no longer apply.
  if (field === 'make') return { ...answers, make: value, model: '', year: '' }
  if (field === 'model') return { ...answers, model: value }
  return answers
}

export function applicableDetails(
  type: DisplayPage['entity_type'],
  kind: string,
  details: Fact[],
  initial: Answers,
  draft: Answers,
) {
  return details.filter((f) => {
    // Keep earlier answers editable when a new answer changes applicability.
    if (draft[f.id] || initial[f.id]) return true
    if (kind === 'insurer' && f.id === 'roadside_phone' && draft.coverage_type)
      return ['car_insurance', 'other'].includes(draft.coverage_type)
    if (type === 'vehicle' && draft.powertrain === 'electric')
      return !['oil_grade', 'oil_change_every', 'engine_filter_model'].includes(f.id)
    if (kind === 'fridge' && draft.has_water_filter === 'false')
      return !['water_filter_model', 'water_filter_location'].includes(f.id)
    return true
  })
}

export function incompleteAnswers(page: DisplayPage, facts: Fact[], draft: Answers) {
  return [...page.columns, ...facts].some((f) => invalidAnswer(f, draft[f.id]))
}

// Use the identity and revision the household saw. A subsequent reading can
// close the editor, never replace either value on an existing draft.
export function editPage(
  page: DisplayPage,
  facts: Fact[],
  initial: Answers,
  {
    draft,
    name,
    names,
    alias,
    moving,
  }: {
    draft: Answers
    name: string
    names: Alias[]
    alias: string
    moving: boolean
  },
): Edit | undefined {
  if (!name.trim() || incompleteAnswers(page, facts, draft)) return
  const type = page.entity_type
  const kind = draft.kind || draft.does || draft.role
  const edit: Edit['edit'] = { revision: page.edit_revision }
  const fields: Record<string, unknown> = { type }
  for (const f of page.columns)
    if (initial[f.id] !== draft[f.id]) {
      if (moving && f.id === 'lives_here') continue
      if (f.id === 'colour') edit.colour = draft[f.id] || null
      else fields[f.id] = fieldValue(f, draft[f.id])
    }
  // A chosen picture belongs to the household. Only update a drawing.
  let picture: string | undefined
  if (
    type === 'vehicle' &&
    (!page.picture || page.picture.startsWith('body-')) &&
    ('make' in fields || 'model' in fields)
  ) {
    const body =
      models(kind, draft.make).find((m) => m.name === draft.model)?.body ??
      ('make' in fields ? vehicleBody({ kind }) : undefined)
    if (body && page.picture !== 'body-' + body) picture = 'body-' + body
  }
  const renamed = name.trim() !== page.name
  if (renamed || Object.keys(fields).length > 1)
    edit.change = {
      name: renamed ? name.trim() : undefined,
      fields: decode(kindFields, fields),
      picture,
    }
  for (const f of facts)
    if ((draft[f.id] || '') !== (initial[f.id] || ''))
      (edit.details ??= {})[f.id] = fieldValue(f, draft[f.id])
  const removed = page.other_names.filter((n) => !names.some((v) => v.id === n.id)).map((n) => n.id)
  const existing = names.filter((n) => n.id).map((n) => n.name)
  const added = new Set(
    [...names.filter((n) => !n.id).map((n) => n.name), alias.trim()].filter(
      (n) => n && !existing.includes(n),
    ),
  )
  if (removed.length) edit.remove_names = removed
  if (added.size) edit.add_names = [...added]

  return { entity: page.id, edit }
}

export function duplicateName(page: DisplayPage, fact: Fact, name: string) {
  return page.free.some((f) => f.id !== fact.id && f.label === name.trim())
}

export function editDetail(page: DisplayPage, fact: Fact, name: string, v: string): Edit | undefined {
  if (invalidAnswer(fact, v)) return
  const free = !fact.id || fact.id.startsWith('free:')
  const duplicate = free && duplicateName(page, fact, name)
  const edit: Edit['edit'] = { revision: page.edit_revision }
  if (free) {
    const previous = fact.id.startsWith('free:') ? fact.id.slice(5) : undefined
    if (v.trim() && (!name.trim() || duplicate || fact.requires_unlock)) return
    const key = previous && name.trim() === fact.label ? previous : name.trim()
    edit.custom = v.trim()
      ? { name: key, previous_name: previous, value: v.trim() }
      : { name: previous ?? key, value: null }
  } else if (fact.id === 'colour') edit.colour = v || null
  else if (detailAddress(page, fact.id).table === 'entity')
    edit.details = { [fact.id]: fieldValue(fact, v) }
  else
    edit.change = {
      fields: decode(kindFields, { type: page.entity_type, [fact.id]: fieldValue(fact, v) }),
    }

  return { entity: page.id, edit }
}

export function leavingPage(entity: string, revision: string): Edit {
  return { entity, edit: { revision, change: { fields: { type: 'person', lives_here: false } } } }
}

// A lost response may be requested again while this same editor is open.
// A new revision, role or any changed answer starts a different delivery.
export function pageDelivery() {
  const save = saveDelivery((input: { request: Edit; access?: string | null }) => input)
  return (d: DeviceState, request: Edit, message: string | false) =>
    save({ request, access: d.status.access_revision }, (input, token, refused) =>
      d.write(
        'edit_entity',
        input.request,
        message,
        (error) => {
          if (error.code !== 'storage') refused()
          d.alert(error.message)
        },
        token,
      ),
    )
}
