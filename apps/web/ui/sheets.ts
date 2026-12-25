import { addSheet } from './additionDraft'
import { isBuiltInApp } from './builtInApps'
import { review } from './contracts/ask'
export { proposal } from './contracts/ask'
import { member } from './contracts/session'
import { choice, valueKind, tick, goal, chore, agendaItem } from './contracts/records'
import { editableTodo, eventRecord, exampleSource, plannedNotification } from './contracts/planning'
// Sheets are local to a device. Closures and chosen files never cross a
// persisted or worker boundary. Only the foreground feature can supply them.
import * as d from './decode'
import { comingUp, destination, type Destination } from './destinations'
import { serviceSheet, supplySheet } from './maintenance'
import type { FittedPicture, PictureSource } from './fitPicture'
import type { FaceChoices } from './faceTray'
import type { Fact } from './factValues'
import type { MarkTask } from './todoRowActions'

const callable =
  <T extends (...args: never[]) => unknown>() =>
  (v: unknown): v is T =>
    typeof v === 'function'
const action = callable<() => void>()
const pick = callable<(v: string) => void>()
const file = (v: unknown): v is File => typeof File !== 'undefined' && v instanceof File
const picture = (v: unknown): v is PictureSource => d.text(v) || file(v)
const choices: d.Check<FaceChoices> = d.shape({
  current: d.optional(d.text),
  first: d.optional(d.text),
  pick,
})
const fact: d.Check<Fact> = d.shape({
  id: d.text,
  label: d.text,
  value_kind: valueKind,
  choices: d.optional(d.arrayOf(choice)),
  value: d.optional(d.value),
  value_label: d.optional(d.nullable(d.text)),
  requires_unlock: d.optional(d.flag),
})
const note = d.shape({
  id: d.rowId,
  edit_revision: d.revision,
  on: d.optional(d.nullable(d.fullDate)),
  by: d.optional(d.nullable(d.rowId)),
  private: d.flag,
  text: d.text,
})
const none = d.shape({})
const row = d.shape({ id: d.rowId })
const collection = d.shape({ collection: d.rowId })
const yes = d.optional(d.flag)
const word = d.optional(d.text)
const id = d.optional(d.rowId)
const day = d.optional(d.fullDate)
const when = d.optional(d.nullable(d.eventStart))
const device = d.shape({ id: d.nonempty })
const event = d.shape({ id: d.rowId, occurrence: when })
const item = d.shape({ id: d.rowId, itemId: d.rowId })
export const removalTarget = member
const sheets = {
  hubPhoto: d.shape({ items: d.arrayOf(d.natural), choosing: yes, added: d.optional(action) }),
  incoming: d.shape({
    app: d.optional(d.oneOf('contacts', 'photos')),
    large: yes,
    file: d.optional(file),
    imageDrop: yes,
    files: d.optional(d.arrayOf(file)),
  }),
  weather: none,
  voiceSettings: none,
  removeVoice: d.shape({ kind: d.oneOf('all', 'speak', 'listen') }),
  askVoice: none,
  forecast: d.shape({ fromSettings: yes }),
  askSettings: d.shape({ fromPage: yes, testing: yes }),
  chats: none,
  replyMenu: d.shape({ chat: d.nonempty, message: d.nonempty, hub: yes }),
  deleteChat: d.shape({ chat: d.nonempty }),
  askHelp: none,
  askAbout: d.shape({ id, fromToday: yes }),
  removeModel: d.shape({ id: d.nonempty, model: d.nonempty }),
  editProposal: review,
  picker: d.shape({ edit: yes, library: yes }),
  enableApp: d.shape({ app: isBuiltInApp, clear: action }),
  editCollection: d.shape({
    incomingFiles: d.optional(d.arrayOf(d.shape({ file }))),
    collection: id,
    kind: word,
    incoming: d.optional(d.arrayOf(d.natural)),
  }),
  sampleFiles: collection,
  photoSources: collection,
  photoFilter: collection,
  curate: d.shape({ collection: d.rowId, folder: d.optional(d.natural) }),
  addPhotos: collection,
  pickedPhotos: d.shape({ collection: d.rowId, destination: d.revision, files: d.arrayOf(file) }),
  collectionMenu: collection,
  shot: d.shape({ collection: d.rowId, id: d.rowId }),
  removeCollection: collection,
  cardKit: collection,
  editContact: d.shape({ contact: id, year: word }),
  removeContact: d.shape({ contact: d.rowId }),
  contactMenu: d.shape({ contact: d.rowId, fromIndex: yes }),
  bookMenu: d.shape({ year: d.text, contact: id, add: yes }),
  addressCopy: d.shape({ title: d.text, contact: d.rowId, share: yes, value: d.text, action: word }),
  importCsv: d.shape({ year: d.text }),
  exportCsv: d.shape({ year: d.text }),
  help: none,
  framePhotos: d.shape({ sampleCode: yes, demoPicker: yes }),
  frameNote: none,
  airFilter: d.shape({ area: word, retry: id }),
  add: addSheet,
  customize: d.shape({ device: word }),
  dayMenu: d.shape({
    asList: d.flag,
    toggleList: callable<(v: boolean) => void>(),
    selected: d.fullDate,
    choose: pick,
  }),
  dayAdd: d.shape({ day, open: d.optional(action) }),
  create: none,
  itemMenu: item,
  shareList: row,
  item,
  type: d.shape({ id }),
  addList: none,
  editList: row,
  listMore: d.shape({ id: d.rowId, shareInMenu: yes }),
  removeList: row,
  listen: d.shape({ id }),
  takeStar: d.shape({ tick: d.rowId, title: d.text, child: d.rowId, done: tick, stars: d.natural }),
  give: d.shape({ goal }),
  chore: d.shape({ chore: d.optional(chore) }),
  reward: d.shape({ goal: d.optional(goal) }),
  choreMenu: row,
  rewardMenu: d.shape({ goal }),
  plusChore: none,
  reached: d.shape({ goal, next: d.optional(d.nullable(goal)) }),
  who: row,
  event,
  eventMenu: event,
  newEvent: d.shape({
    openPicker: word,
    originalDay: day,
    day,
    confirmDiscard: yes,
    who: d.optional(d.arrayOf(d.rowId)),
    title: word,
    booking: d.optional(editableTodo),
  }),
  editEvent: d.shape({ event: agendaItem, source: d.optional(exampleSource) }),
  removeEvent: d.refine(
    d.shape({
      event: agendaItem,
      source: d.optional(exampleSource),
      opening: d.optional(d.either(agendaItem, eventRecord)),
    }),
    ({ event, opening }) =>
      !opening || (agendaItem(opening) ? opening.event : opening.id) === event.event,
  ),
  eventNote: d.shape({ event: agendaItem }),
  eventPeople: d.shape({ event: agendaItem }),
  taskAbout: d.shape({ chosen: d.arrayOf(d.rowId), apply: callable<(ids: string[]) => void>() }),
  newTodo: d.refine(
    d.shape({
      event: id,
      occurrence: when,
      sourceEvent: d.optional(agendaItem),
      before: id,
      way: word,
      interval: word,
      firstDue: day,
      openPicker: word,
      about: id,
      title: word,
      day,
    }),
    ({ event, occurrence, sourceEvent }) =>
      !sourceEvent ||
      (event === sourceEvent.event && (occurrence == null || occurrence === sourceEvent.occurrence)),
  ),
  editTodo: d.shape({ todo: editableTodo }),
  todo: row,
  todoMenu: d.shape({
    id: d.rowId,
    completed: yes,
    tick: id,
    version: word,
    mark: d.optional(callable<MarkTask>()),
    stop: yes,
  }),
  booking: d.shape({ todo: editableTodo }),
  reminders: d.shape({ offer: yes, reminder: d.optional(plannedNotification), at: word }),
  search: d.shape({ query: word }),
  moreQuestions: none,
  localAction: d.shape({ label: d.text, detail: word, reveal: d.optional(action) }),
  service: serviceSheet,
  restock: supplySheet,
  editEntity: row,
  comingUp,
  vehiclePicker: d.shape({
    id: d.rowId,
    field: d.text,
    kind: d.text,
    make: d.text,
    current: d.text,
    choose: pick,
  }),
  entityMore: row,
  fact: d.shape({ id: d.rowId, f: d.optional(fact), unlocked: yes }),
  factMenu: d.shape({ id: d.rowId, field: d.text, revision: d.revision }),
  newFact: row,
  links: row,
  addToPage: row,
  picture: d.shape({ id: d.rowId, sample: word }),
  allFaces: d.shape({ choices }),
  fitPicture: d.shape({
    id,
    draftName: word,
    sample: picture,
    select: callable<(photo: FittedPicture) => void>(),
  }),
  note: d.shape({ id: d.rowId, note: d.optional(note) }),
  noteMenu: d.shape({ id: d.rowId, note }),
  gone: row,
  merge: row,
  deleteEntity: row,
  history: row,
  pair: d.shape({ own: yes, person: id, near: yes }),
  settingsDevice: device,
  screenCode: device,
  resetLocal: d.shape({ device: d.nonempty, only: d.flag }),
  removeDevice: d.shape({ p: removalTarget, replacement: yes }),
  newRecovery: d.shape({ version: d.natural, first: d.flag }),
  recoveryWords: d.shape({ version: d.natural, mustKeep: yes }),
  recovery: none,
  devices: none,
  movingOut: d.shape({ id }),
  moveUnlock: d.shape({ id: d.rowId, guard: word, remove: d.arrayOf(d.nonempty) }),
  household: none,
  timeZone: none,
  licences: none,
  people: none,
  calendars: none,
  about: none,
  appSettings: d.shape({ library: yes }),
}
export const overlay = destination(sheets)
export type Layer = Destination<typeof sheets>
export type Show = <N extends keyof typeof sheets>(
  name: N,
  ...args: {} extends ParametersFor<N> ? [args?: ParametersFor<N>] : [args: ParametersFor<N>]
) => void
type ParametersFor<N extends keyof typeof sheets> = Omit<d.Checked<(typeof sheets)[N]>, 'name'>

// Called inside a mounted editor. Check the discriminant before using the
// arguments, including when that editor is embedded on a wide display.
export function layer<N extends Layer['name']>(value: Layer | undefined, ...names: N[]) {
  const matches = (v: Layer | undefined): v is Extract<Layer, { name: N }> =>
    !!v && names.some((name) => name === v.name)
  if (!matches(value)) throw Error('This editor is unavailable.')
  return value
}
