// Generated from crates/core by scripts/contracts/clients.py --write.
import * as d from '../decode'

export const unit = d.oneOf('km', 'mi')
export const listState = d.oneOf('unknown', 'none', 'complete')

// Compiled recurrence diagnostics
const vNoFields = d.shape({})
const vRulePart = d.shape({
  part: d.text,
})
const vPatternProblem = d.variants('problem', {
  unreadable: vNoFields,
  no_frequency: vNoFields,
  not_supported: vRulePart,
  bad_value: vRulePart,
  count_and_until: vNoFields,
})
const vUnreadablePattern = d.shape({
  problem: vPatternProblem,
})
const vRepeatProblem = d.variants('why', {
  pattern_not_understood: vUnreadablePattern,
  too_much_work: vNoFields,
  too_many: vNoFields,
})
export const repeatProblem = vRepeatProblem

// labels.rs
export const choice = d.shape({
  id: d.nonempty,
  label: d.text,
})

// due.rs
export const weekStarts = d.oneOf('sunday', 'monday')
export const stopped = d.oneOf('event_cancelled', 'event_gone', 'occurrence_skipped', 'todo_ended')
export const dueTodo = d.shape({
  id: d.rowId,
  title: d.text,
  who: d.nullable(d.rowId),
  due: d.nullable(d.fullDate),
  target: d.flag,
  week_of: d.nullable(d.fullDate),
  shows_from: d.nullable(d.fullDate),
  showing: d.flag,
  overdue: d.flag,
  done: d.flag,
  repeats: d.flag,
  last_done: d.nullable(d.fullDate),
  repeats_every: d.nullable(d.cycle),
  open: d.flag,
  stopped: d.nullable(stopped),
  about: d.arrayOf(d.rowId),
  about_gone: d.flag,
  private: d.flag,
})
export const occurrence = d.shape({
  event: d.rowId,
  title: d.nullable(d.text),
  day: d.fullDate,
  starts: d.eventStart,
  ends: d.nullable(d.eventStart),
  all_day: d.flag,
  time_zone: d.nullable(d.text),
  place: d.nullable(d.text),
  original_start: d.nullable(d.eventStart),
  calendar_notes: d.nullable(d.text),
  colour: d.nullable(d.text),
  made_by: d.nullable(d.text),
})

// limits.rs
export const nodeWrites = d.shape({
  lists: d.flag,
  calendars: d.flag,
  todos: d.flag,
  home: d.flag,
})

// family_screen.rs
export const deviceType = d.oneOf('phone', 'tablet', 'computer', 'frame', 'unknown')
export const screenCalendar = d.shape({
  calendar: d.rowId,
  name: d.nullable(d.text),
  colour: d.nullable(d.text),
  shared_as: d.text,
  chosen: d.nullable(d.text),
  shown_as: d.text,
})
export const deviceSettings = d.shape({
  device: d.rowId,
  shared: d.flag,
  name: d.text,
  family_screen: d.flag,
  chores: d.flag,
  lists: d.flag,
  todos: d.flag,
  rests_after: d.integer,
  night_from: d.integer,
  night_to: d.integer,
  code_set: d.flag,
  events_edit: d.text,
  node: d.flag,
  node_writes: nodeWrites,
  calendars: d.arrayOf(screenCalendar),
})
export const nodeSettingsChange = d.shape({
  node: d.optional(d.nullable(d.flag)),
  write_lists: d.optional(d.nullable(d.flag)),
  write_calendars: d.optional(d.nullable(d.flag)),
  write_todos: d.optional(d.nullable(d.flag)),
  write_home: d.optional(d.nullable(d.flag)),
})
export const deviceSettingsChange = d.shape({
  shared: d.optional(d.nullable(d.flag)),
  name: d.optional(d.nullable(d.text)),
  family_screen: d.optional(d.nullable(d.flag)),
  chores: d.optional(d.nullable(d.flag)),
  lists: d.optional(d.nullable(d.flag)),
  todos: d.optional(d.nullable(d.flag)),
  rests_after: d.optional(d.nullable(d.integer)),
  night_from: d.optional(d.nullable(d.integer)),
  night_to: d.optional(d.nullable(d.integer)),
  events_edit: d.optional(d.nullable(d.text)),
})

// family_lists.rs
export const listForm = d.variants('action', {
  create: d.closedFields('action', { name: d.text, icon: d.optional(d.text), private: d.flag }),
  change: d.closedFields('action', {
    list: d.rowId,
    name: d.optional(d.text),
    icon: d.optional(d.text),
    private: d.optional(d.flag),
  }),
})
export const adder = d.shape({
  person: d.nullable(d.rowId),
  screen: d.nullable(d.text),
  at: d.moment,
})
export const item = d.shape({
  id: d.rowId,
  text: d.text,
  ticked: d.flag,
  added: d.nullable(adder),
})
export const listView = d.shape({
  id: d.rowId,
  name: d.text,
  icon: d.nullable(d.text),
  groceries: d.flag,
  made: d.flag,
  private: d.flag,
  to_get: d.arrayOf(item),
  ticked: d.arrayOf(item),
  chips: d.arrayOf(d.text),
  suggestions: d.arrayOf(d.text),
})
export const listSummary = d.shape({
  id: d.rowId,
  name: d.text,
  icon: d.nullable(d.text),
  groceries: d.flag,
  made: d.flag,
  private: d.flag,
  to_get: d.natural,
  added_by: d.arrayOf(d.rowId),
})

// chores.rs
export const newChore = d.shape({
  title: d.text,
  icon: d.optional(d.nullable(d.text)),
  days: d.integer,
  stars: d.integer,
  for_whom: d.arrayOf(d.rowId),
})
export const choreChange = d.shape({
  title: d.optional(d.nullable(d.text)),
  icon: d.optional(d.nullable(d.text)),
  days: d.optional(d.nullable(d.integer)),
  stars: d.optional(d.nullable(d.integer)),
  for_whom: d.optional(d.nullable(d.arrayOf(d.rowId))),
})
export const newReward = d.shape({
  title: d.text,
  icon: d.optional(d.nullable(d.text)),
  stars: d.integer,
  child: d.optional(d.nullable(d.rowId)),
})
export const tick = d.shape({
  id: d.rowId,
  entry: d.rowId,
  at: d.moment,
  by: d.nullable(d.rowId),
  screen: d.nullable(d.text),
  device: d.nullable(d.text),
  stars: d.integer,
})
export const goal = d.shape({
  edit_revision: d.revision,
  reward: d.rowId,
  title: d.text,
  icon: d.nullable(d.text),
  stars: d.integer,
  have: d.integer,
  reached: d.flag,
  child: d.nullable(d.rowId),
})
export const chore = d.shape({
  edit_revision: d.revision,
  id: d.rowId,
  title: d.text,
  icon: d.text,
  days: d.integer,
  stars: d.integer,
  for_whom: d.arrayOf(d.rowId),
})
export const choreToday = d.shape({
  edit_revision: d.revision,
  chore: d.rowId,
  title: d.text,
  icon: d.text,
  stars: d.integer,
  days: d.integer,
  done: d.nullable(tick),
})
export const childChores = d.shape({
  child: d.rowId,
  name: d.text,
  picture: d.nullable(d.text),
  colour: d.nullable(d.text),
  stars: d.integer,
  chores: d.arrayOf(choreToday),
  left: d.natural,
  goal: d.nullable(goal),
})
export const choresDay = d.shape({
  on: d.fullDate,
  children: d.arrayOf(childChores),
  family: d.nullable(goal),
  chores: d.arrayOf(chore),
})

// repeats.rs
export const frequency = d.oneOf('daily', 'weekly', 'monthly', 'yearly')

// repeats/rule.rs
export const weekday = d.oneOf(
  'monday',
  'tuesday',
  'wednesday',
  'thursday',
  'friday',
  'saturday',
  'sunday',
)
export const repeatRule = d.shape({
  frequency: d.nullable(frequency),
  interval: d.uint,
  weekdays: d.arrayOf(weekday),
  position: d.nullable(d.integer),
  days_of_month: d.arrayOf(d.integer),
  months: d.arrayOf(d.uint),
  until: d.nullable(d.fullDate),
  count: d.nullable(d.uint),
  complicated: d.flag,
})

// agenda.rs
export const whom = d.shape({
  entity: d.rowId,
  name: d.nullable(d.text),
  colour: d.nullable(d.text),
})
export const agendaCalendar = d.shape({
  id: d.rowId,
  name: d.nullable(d.text),
  colour: d.nullable(d.text),
  whose: d.nullable(whom),
  busy_owner: d.nullable(whom),
  busy_only: d.flag,
})
export const agendaItem = d.shape({
  event: d.rowId,
  occurrence: d.nullable(d.eventStart),
  starts_at: d.moment,
  ends_at: d.moment,
  starts: d.eventStart,
  ends: d.eventStart,
  all_day: d.flag,
  title: d.nullable(d.text),
  place: d.nullable(d.text),
  calendar: d.nullable(agendaCalendar),
  for_whom: d.arrayOf(whom),
  for_whom_from_calendar: d.flag,
  note: d.nullable(d.text),
  kind: d.nullable(d.text),
  status: d.nullable(d.text),
  gone: d.flag,
  made_by: d.nullable(d.text),
  repeats: d.flag,
  moved: d.flag,
  repeat_problem: d.nullable(repeatProblem),
  zone_not_known: d.nullable(d.text),
  repeat_rule: d.nullable(repeatRule),
  calendar_notes: d.nullable(d.text),
  calendar_notes_cut: d.flag,
})
export const cutShort = d.oneOf('too_many_items', 'too_much_work')
export const agenda = d.shape({
  zone: d.text,
  zone_known: d.flag,
  items: d.arrayOf(agendaItem),
  cut_short: d.flag,
  cut_short_because: d.arrayOf(cutShort),
  not_worked_out: d.arrayOf(d.rowId),
  week_starts: weekStarts,
})

// event_view.rs
export const eventView = d.shape({
  edit_revision: d.revision,
  own_repeat: d.nullable(d.text),
  item: agendaItem,
  skipped: d.flag,
  own: d.flag,
  can_change: d.flag,
  added_by: d.nullable(whom),
  added_at: d.nullable(d.moment),
  calendar_key: d.nullable(d.text),
  source_id: d.nullable(d.text),
})
export const tie = d.oneOf('before', 'appointment')
export const eventTodo = d.both(
  dueTodo,
  d.shape({
    tie: tie,
    days_before: d.nullable(d.integer),
    occurrence: d.nullable(d.eventStart),
  }),
)

// sending.rs
export const shownAs = d.oneOf('everything', 'busy_only', 'off')
export const localCalendar = d.shape({
  key: d.text,
  name: d.text,
  account: d.optional(d.nullable(d.text)),
})
export const calendarMatch = d.shape({
  calendar: d.rowId,
  key: d.text,
  restore_from: d.optional(d.text),
})
export const calendarInfo = d.shape({
  id: d.rowId,
  name: d.nullable(d.text),
  colour: d.nullable(d.text),
  whose: d.nullable(d.rowId),
  account: d.nullable(d.text),
  sent_by: d.nullable(d.text),
  sent_here: d.flag,
  sender_removed: d.flag,
  shown_as: d.nullable(shownAs),
  read_from: d.nullable(d.text),
  read_to: d.nullable(d.text),
  read_at: d.nullable(d.text),
  key: d.nullable(d.text),
})

// calendar/mod.rs
export const matchedBy = d.oneOf('link', 'source', 'title_and_start', 'new')
export const eventMatch = d.shape({
  source_id: d.text,
  event: d.rowId,
  by: matchedBy,
  unknown_link: d.flag,
  foreign_link: d.flag,
})
export const skipsWhy = d.oneOf(
  'empty_list',
  'start_not_in_pattern',
  'pattern_not_understood',
  'too_much_work',
)
export const skipsNotJudged = d.shape({
  event: d.rowId,
  why: skipsWhy,
})
export const readCalendar = d.shape({
  key: d.text,
  id: d.optional(d.nullable(d.text)),
  name: d.text,
  colour: d.optional(d.nullable(d.text)),
  account: d.optional(d.nullable(d.text)),
  confirmed_new: d.optional(d.flag),
})
export const readOccurrence = d.shape({
  original_start: d.eventStart,
  skipped: d.optional(d.flag),
  starts: d.optional(d.nullable(d.eventStart)),
  ends: d.optional(d.nullable(d.eventStart)),
  title: d.optional(d.nullable(d.text)),
  place: d.optional(d.nullable(d.text)),
  notes: d.optional(d.nullable(d.text)),
})
export const readEvent = d.shape({
  source_id: d.text,
  link: d.optional(d.nullable(d.text)),
  title: d.optional(d.nullable(d.text)),
  starts: d.eventStart,
  ends: d.eventStart,
  starts_at: d.moment,
  ends_at: d.moment,
  all_day: d.flag,
  time_zone: d.optional(d.nullable(d.text)),
  repeats: d.optional(d.nullable(d.text)),
  place: d.optional(d.nullable(d.text)),
  notes: d.optional(d.nullable(d.text)),
  cancelled: d.optional(d.flag),
  changed_at: d.optional(d.nullable(d.moment)),
  occurrences: d.optional(d.arrayOf(readOccurrence)),
  occurrence_starts: d.optional(d.nullable(d.arrayOf(d.moment))),
})
export const readPart = d.shape({
  pass: d.text,
  last: d.flag,
})
export const calendarReading = d.shape({
  calendar: readCalendar,
  from: d.fullDate,
  to: d.fullDate,
  permission: d.flag,
  finished: d.flag,
  from_at: d.moment,
  to_at: d.moment,
  part: d.optional(d.nullable(readPart)),
  events: d.optional(d.arrayOf(readEvent)),
})

// events.rs
export const ownEventChange = d.shape({
  title: d.optional(d.nullable(d.text)),
  time: d.optional(d.eventTime),
  place: d.optional(d.nullable(d.text)),
  repeats: d.optional(d.nullable(d.text)),
  note: d.optional(d.nullable(d.text)),
})

// todos.rs
export const timing = d.variants('way', {
  none: d.shape({}),
  on: d.shape({ due: d.fullDate }),
  before_event: d.shape({
    event: d.rowId,
    occurrence: d.optional(d.nullable(d.eventStart)),
    days_before: d.optional(d.uint),
  }),
  before_todo: d.shape({ todo: d.rowId, days_before: d.optional(d.uint) }),
  repeats: d.shape({ every: d.cycle, first_due: d.optional(d.nullable(d.fullDate)) }),
})
export const newTodo = d.shape({
  title: d.text,
  who: d.optional(d.nullable(d.rowId)),
  note: d.optional(d.nullable(d.text)),
  about: d.optional(d.arrayOf(d.rowId)),
  timing: d.optional(timing),
  shows_before: d.optional(d.nullable(d.cycle)),
  last_done: d.optional(d.nullable(d.fullDate)),
  private: d.optional(d.flag),
})
export const todoChange = d.shape({
  title: d.optional(d.nullable(d.text)),
  who: d.optional(d.nullable(d.rowId)),
  note: d.optional(d.nullable(d.text)),
  shows_before: d.optional(d.nullable(d.cycle)),
  timing: d.optional(timing),
  about: d.optional(d.arrayOf(d.rowId)),
  private: d.optional(d.flag),
  revision: d.optional(d.revision),
  done_by: d.optional(d.nullable(d.rowId)),
  keep_done: d.optional(d.flag),
  last_done: d.optional(d.fullDate),
})

// notify.rs
export const why = d.oneOf('starts_showing', 'due')
export const reminder = d.shape({
  revision: d.revision,
  due: d.fullDate,
  time_zone: d.text,
})
export const notification = d.shape({
  id: d.text,
  todo: d.rowId,
  revision: d.optional(d.revision),
  repeats: d.flag,
  title: d.text,
  why: why,
  due: d.fullDate,
  at: d.wallTime,
  time_zone: d.text,
})
export const notifyPlan = d.shape({
  schedule: d.arrayOf(notification),
  cancel: d.arrayOf(d.text),
})

// today_board.rs
export const widgetSize = d.oneOf('6x2', '12x1', '8x1', '6x1', '4x1', '3x1')
export const widgetPlacement = d.shape({
  id: d.text,
  on: d.flag,
  variant: d.text,
  size: widgetSize,
})
export const todayBoard = d.shape({
  preset: d.optional(d.text),
  widgets: d.arrayOf(widgetPlacement),
})
export const variantOption = d.shape({
  id: d.text,
  label: d.text,
})
export const sizeOption = d.shape({
  size: widgetSize,
  label: d.text,
})
export const widgetSpec = d.shape({
  id: d.text,
  name: d.text,
  app: d.nullable(d.text),
  variants: d.arrayOf(variantOption),
  sizes: d.arrayOf(sizeOption),
})
export const presetSpec = d.shape({
  id: d.text,
  label: d.text,
  description: d.text,
})
export const resolvedTodayBoard = d.shape({
  device: d.rowId,
  customized: d.flag,
  preset: d.nullable(d.text),
  widgets: d.arrayOf(widgetPlacement),
  presets: d.arrayOf(presetSpec),
  catalog: d.arrayOf(widgetSpec),
})

// contacts.rs
export const newContact = d.shape({
  label: d.text,
  greeting: d.optional(d.nullable(d.text)),
  members: d.optional(d.nullable(d.text)),
  person: d.optional(d.nullable(d.rowId)),
  street1: d.optional(d.nullable(d.text)),
  street2: d.optional(d.nullable(d.text)),
  city: d.optional(d.nullable(d.text)),
  region: d.optional(d.nullable(d.text)),
  postal_code: d.optional(d.nullable(d.text)),
  country: d.optional(d.nullable(d.text)),
  phone: d.optional(d.nullable(d.text)),
  email: d.optional(d.nullable(d.text)),
  notes: d.optional(d.nullable(d.text)),
  verified_on: d.optional(d.nullable(d.fullDate)),
  tags: d.optional(d.arrayOf(d.text)),
})
export const contactReview = d.shape({
  id: d.rowId,
  before: newContact,
  tags: d.arrayOf(d.text),
})
export const contactChange = d.shape({
  label: d.optional(d.nullable(d.text)),
  greeting: d.optional(d.nullable(d.text)),
  members: d.optional(d.nullable(d.text)),
  person: d.optional(d.nullable(d.rowId)),
  street1: d.optional(d.nullable(d.text)),
  street2: d.optional(d.nullable(d.text)),
  city: d.optional(d.nullable(d.text)),
  region: d.optional(d.nullable(d.text)),
  postal_code: d.optional(d.nullable(d.text)),
  country: d.optional(d.nullable(d.text)),
  phone: d.optional(d.nullable(d.text)),
  email: d.optional(d.nullable(d.text)),
  notes: d.optional(d.nullable(d.text)),
  verified_on: d.optional(d.nullable(d.fullDate)),
  review: d.optional(contactReview),
})
export const cardYearChange = d.shape({
  include: d.optional(d.nullable(d.flag)),
  sent_on: d.optional(d.nullable(d.fullDate)),
  received_on: d.optional(d.nullable(d.fullDate)),
})
export const contactsFilter = d.shape({
  query: d.optional(d.nullable(d.text)),
  tag: d.optional(d.nullable(d.text)),
  year: d.optional(d.nullable(d.text)),
  missing_address_only: d.optional(d.flag),
  include_card_year: d.optional(d.nullable(d.text)),
})
export const cardYear = d.shape({
  year: d.text,
  include: d.flag,
  sent_on: d.nullable(d.fullDate),
  received_on: d.nullable(d.fullDate),
})
export const contact = d.shape({
  id: d.rowId,
  label: d.text,
  greeting: d.nullable(d.text),
  members: d.nullable(d.text),
  person: d.nullable(d.rowId),
  street1: d.nullable(d.text),
  street2: d.nullable(d.text),
  city: d.nullable(d.text),
  region: d.nullable(d.text),
  postal_code: d.nullable(d.text),
  country: d.nullable(d.text),
  phone: d.nullable(d.text),
  email: d.nullable(d.text),
  notes: d.nullable(d.text),
  verified_on: d.nullable(d.fullDate),
  tags: d.arrayOf(d.text),
  missing_address: d.arrayOf(d.text),
  card_year: d.nullable(cardYear),
  card_years: d.arrayOf(cardYear),
})

// contacts_csv.rs
export const csvImport = d.shape({
  csv: d.text,
  mapping: d.optional(d.nullable(d.dictionary(d.nullable(d.text)))),
  default_tag: d.optional(d.nullable(d.text)),
  year: d.optional(d.nullable(d.text)),
  restore_removed: d.optional(d.flag),
  revision: d.optional(d.revision),
})
export const rowStatus = d.oneOf('new', 'update', 'unchanged', 'previously_removed', 'invalid')
export const csvColumn = d.shape({
  column: d.natural,
  header: d.text,
  field: d.nullable(d.text),
})
export const csvRow = d.shape({
  row: d.natural,
  status: rowStatus,
  id: d.nullable(d.rowId),
  label: d.nullable(d.text),
  fields: d.dictionary(d.text),
  tags: d.arrayOf(d.text),
  changes: d.arrayOf(d.text),
  missing_address: d.arrayOf(d.text),
  problems: d.arrayOf(d.text),
})
export const csvCounts = d.shape({
  new: d.natural,
  update: d.natural,
  unchanged: d.natural,
  previously_removed: d.natural,
  invalid: d.natural,
  missing_address: d.natural,
})
export const csvPreview = d.shape({
  revision: d.revision,
  headers: d.arrayOf(d.text),
  columns: d.arrayOf(csvColumn),
  has_label: d.flag,
  counts: csvCounts,
  rows: d.arrayOf(csvRow),
})
export const csvImported = d.shape({
  entries: d.arrayOf(d.rowId),
  added: d.natural,
  updated: d.natural,
  unchanged: d.natural,
  restored: d.natural,
  previously_removed: d.natural,
  invalid: d.natural,
  repeated: d.flag,
})
export const exportFormat = d.oneOf('generic', 'shutterfly', 'minted', 'avery')
export const csvExport = d.shape({
  format: d.optional(exportFormat),
  tag: d.optional(d.nullable(d.text)),
  year: d.optional(d.nullable(d.text)),
  only_complete: d.optional(d.flag),
})
export const csvExported = d.shape({
  csv: d.text,
  format: exportFormat,
  rows: d.natural,
  left_out: d.natural,
  missing_address: d.natural,
})

// photos.rs
export const newPhotoCollection = d.shape({
  title: d.text,
  kind: d.optional(d.nullable(d.text)),
  year: d.optional(d.nullable(d.text)),
  note: d.optional(d.nullable(d.text)),
  external_source: d.optional(d.nullable(d.text)),
})
export const photoReview = d.shape({
  id: d.rowId,
  before: newPhotoCollection,
  revision: d.revision,
})
export const photoCollectionChange = d.shape({
  title: d.optional(d.nullable(d.text)),
  kind: d.optional(d.nullable(d.text)),
  year: d.optional(d.nullable(d.text)),
  note: d.optional(d.nullable(d.text)),
  external_source: d.optional(d.nullable(d.text)),
  review: d.optional(photoReview),
})
export const photoCollectionsFilter = d.shape({
  kind: d.optional(d.nullable(d.text)),
  year: d.optional(d.nullable(d.text)),
})
export const newPhotoPick = d.shape({
  ref_key: d.optional(d.nullable(d.text)),
  file: d.optional(d.nullable(d.rowId)),
  caption: d.optional(d.nullable(d.text)),
  taken_on: d.optional(d.nullable(d.partial)),
  destination: d.optional(d.revision),
})
export const photoCollection = d.shape({
  id: d.rowId,
  title: d.text,
  kind: d.text,
  year: d.nullable(d.text),
  note: d.nullable(d.text),
  external_source: d.nullable(d.text),
  pick_count: d.natural,
  vote_count: d.natural,
  cover: d.nullable(d.rowId),
  destination: d.revision,
  revision: d.revision,
})
export const photoPick = d.shape({
  id: d.rowId,
  ref_key: d.text,
  source: d.text,
  file: d.nullable(d.rowId),
  caption: d.nullable(d.text),
  taken_on: d.nullable(d.partial),
  votes: d.natural,
  voters: d.arrayOf(d.rowId),
  added_by: d.nullable(d.rowId),
  added_at: d.nullable(d.text),
})
export const photoCollectionPage = d.shape({
  collection: photoCollection,
  picks: d.arrayOf(photoPick),
})

// device/hub.rs
export const hubPhotoAlbum = d.shape({
  id: d.text,
  name: d.text,
  asset_count: d.natural,
  feed_url: d.text,
})
export const hubPhoto = d.shape({
  asset_id: d.text,
  source_ref: d.text,
  taken_at: d.optional(d.nullable(d.text)),
  width: d.optional(d.nullable(d.uint)),
  height: d.optional(d.nullable(d.uint)),
  entity_ids: d.optional(d.arrayOf(d.text)),
  album_ids: d.optional(d.arrayOf(d.text)),
  is_favorite: d.optional(d.flag),
  thumb_url: d.text,
  display_url: d.text,
  original_url: d.text,
})
export const hubPhotoFeed = d.shape({
  album: d.optional(d.nullable(d.text)),
  assets: d.arrayOf(hubPhoto),
})
export const hubPhotoPerson = d.shape({
  id: d.text,
  name: d.text,
  entity_id: d.optional(d.nullable(d.text)),
  is_favorite: d.optional(d.flag),
})
export const hubPhotoPeopleReply = d.shape({
  people: d.arrayOf(hubPhotoPerson),
  library_search_enabled: d.optional(d.flag),
})
export const hubPhotoSearchQuery = d.shape({
  people: d.optional(d.arrayOf(d.text)),
  year: d.optional(d.nullable(d.text)),
  favorites: d.optional(d.flag),
  query: d.optional(d.nullable(d.text)),
  album_id: d.optional(d.nullable(d.text)),
  page: d.optional(d.nullable(d.uint)),
  limit: d.optional(d.nullable(d.uint)),
})
export const hubPhotoSearchReply = d.shape({
  assets: d.arrayOf(hubPhoto),
  page: d.uint,
  has_more: d.optional(d.flag),
  library_search_enabled: d.optional(d.flag),
})
export const hubAskStatus = d.oneOf('running', 'done', 'failed')
export const hubAskJob = d.shape({
  job_id: d.text,
  status: hubAskStatus,
  answer: d.optional(d.nullable(d.text)),
  tools_used: d.optional(d.arrayOf(d.text)),
  error_code: d.optional(d.nullable(d.text)),
  error: d.optional(d.nullable(d.text)),
  created_at: d.optional(d.nullable(d.text)),
  finished_at: d.optional(d.nullable(d.text)),
})

// ask/setting.rs
export const askChangesMode = d.oneOf('confirm_all', 'auto_add')
export const askChangesPolicy = d.shape({
  mode: d.optional(askChangesMode),
  domain_overrides: d.optional(d.dictionary(askChangesMode)),
})

// ask/proposals.rs
export const proposalDomain = d.oneOf('calendar', 'todo', 'list', 'home', 'contact')
export const proposalStatus = d.variants('state', {
  pending: d.shape({}),
  applied: d.shape({ entry_id: d.either(d.rowId, d.oneOf('')), auto: d.optional(d.flag) }),
  dismissed: d.shape({}),
  undone: d.shape({}),
})
export const proposalField = d.shape({
  label: d.text,
  value: d.text,
})
export const proposalInputKey = d.oneOf(
  'title',
  'notes',
  'ends',
  'starts',
  'place',
  'due',
  'items',
  'name',
  'text',
  'label',
  'street1',
  'phone',
  'email',
)
export const proposalInput = d.variants('key', {
  title: d.shape({ label: d.nonempty, kind: d.oneOf('text') }),
  notes: d.shape({ label: d.nonempty, kind: d.oneOf('multiline') }),
  ends: d.shape({ label: d.nonempty, kind: d.oneOf('event_time'), last_day: d.optional(d.fullDate) }),
  starts: d.shape({ label: d.nonempty, kind: d.oneOf('event_time') }),
  place: d.shape({ label: d.nonempty, kind: d.oneOf('text') }),
  due: d.shape({ label: d.nonempty, kind: d.oneOf('day') }),
  items: d.shape({ label: d.nonempty, kind: d.oneOf('items') }),
  name: d.shape({ label: d.nonempty, kind: d.oneOf('text') }),
  text: d.shape({ label: d.nonempty, kind: d.oneOf('multiline') }),
  label: d.shape({ label: d.nonempty, kind: d.oneOf('text') }),
  street1: d.shape({ label: d.nonempty, kind: d.oneOf('text') }),
  phone: d.shape({ label: d.nonempty, kind: d.oneOf('phone') }),
  email: d.shape({ label: d.nonempty, kind: d.oneOf('email') }),
})
export const actionProposal = d.shape({
  id: d.nonempty,
  domain: proposalDomain,
  op: d.nonempty,
  is_additive: d.flag,
  confirm_label: d.text,
  title: d.text,
  details: d.optional(d.arrayOf(proposalField)),
  payload: d.object,
  status: proposalStatus,
  edit_fields: d.optional(d.arrayOf(proposalInput)),
})

// ask/chat.rs
export const speaker = d.oneOf('person', 'homefellow')
export const ending = d.oneOf('answered', 'stopped', 'gave_up', 'cut_off', 'timed_out')
export const lookedUp = d.shape({
  lookup: d.text,
  asked: d.optional(d.text),
  matched: d.optional(d.text),
  entity: d.optional(d.text),
  name: d.optional(d.text),
  from: d.optional(d.text),
  to: d.optional(d.text),
  found: d.flag,
  args: d.optional(d.text),
  ms: d.optional(d.natural),
  rows: d.optional(d.uint),
})
export const chatLine = d.shape({
  id: d.rowId,
  speaker: speaker,
  text: d.text,
  at: d.moment,
  looked_up: d.arrayOf(lookedUp),
  proposals: d.optional(d.arrayOf(actionProposal)),
  ending: d.nullable(ending),
  timings: d.optional(d.text),
})
export const chatAbout = d.shape({
  entity: d.text,
  name: d.text,
})
export const chatSummary = d.shape({
  id: d.rowId,
  title: d.text,
  started_at: d.text,
  last_at: d.text,
  about: d.arrayOf(chatAbout),
  days: d.flag,
  questions: d.arrayOf(d.text),
})

// home/appliance.rs
export const careHistory = d.oneOf(
  'this_month',
  'one_to_three',
  'three_to_six',
  'this_year',
  'last_year',
  'longer',
  'never',
  'unknown',
)
export const applianceChoices = d.shape({
  today: d.fullDate,
  last: d.optional(d.nullable(careHistory)),
  filter_months: d.optional(d.nullable(d.uint)),
  monthly_tests: d.optional(d.flag),
})
export const applianceReview = d.shape({
  choices: applianceChoices,
  revision: d.revision,
})

// home/types.rs
export const entityType = d.oneOf('person', 'animal', 'vehicle', 'appliance', 'provider')
export const valueKind = d.oneOf(
  'text',
  'number',
  'yes_no',
  'day',
  'day_year_optional',
  'day_optional',
  'any_date',
  'moment',
  'length',
  'choice',
  'row',
)
export const household = d.shape({
  name: d.nullable(d.text),
  time_zone: d.nullable(d.text),
  address: d.nullable(d.text),
  people_list: listState,
  animals_list: listState,
  vehicles_list: listState,
  new_events_calendar: d.nullable(d.rowId),
  week_starts: d.nullable(d.text),
  weather_place: d.nullable(d.text),
  weather_lat: d.nullable(d.text),
  weather_lon: d.nullable(d.text),
  weather_unit: d.nullable(d.text),
  apps: d.dictionary(d.flag),
})
export const householdChange = d.shape({
  name: d.optional(d.nullable(d.text)),
  time_zone: d.optional(d.nullable(d.text)),
  address: d.optional(d.nullable(d.text)),
  people_list: d.optional(d.nullable(d.text)),
  animals_list: d.optional(d.nullable(d.text)),
  vehicles_list: d.optional(d.nullable(d.text)),
  new_events_calendar: d.optional(d.nullable(d.rowId)),
  week_starts: d.optional(d.nullable(d.text)),
  weather_place: d.optional(d.nullable(d.text)),
  weather_lat: d.optional(d.nullable(d.text)),
  weather_lon: d.optional(d.nullable(d.text)),
  weather_unit: d.optional(d.nullable(d.text)),
})
export const kindFields = d.variants('type', {
  person: d.shape({
    birthday: d.optional(d.nullable(d.birthday)),
    role: d.optional(d.nullable(d.text)),
    lives_here: d.optional(d.nullable(d.flag)),
    phone: d.optional(d.nullable(d.text)),
    email: d.optional(d.nullable(d.text)),
  }),
  animal: d.shape({
    kind: d.optional(d.nullable(d.text)),
    breed: d.optional(d.nullable(d.text)),
    born: d.optional(d.nullable(d.partial)),
  }),
  vehicle: d.shape({
    kind: d.optional(d.nullable(d.text)),
    make: d.optional(d.nullable(d.text)),
    model: d.optional(d.nullable(d.text)),
    year: d.optional(d.nullable(d.integer)),
    plate: d.optional(d.nullable(d.text)),
    vin: d.optional(d.nullable(d.text)),
    registration_expires: d.optional(d.nullable(d.partial)),
  }),
  appliance: d.shape({
    kind: d.optional(d.nullable(d.text)),
    make: d.optional(d.nullable(d.text)),
    model: d.optional(d.nullable(d.text)),
    serial: d.optional(d.nullable(d.text)),
    location: d.optional(d.nullable(d.text)),
    installed: d.optional(d.nullable(d.partial)),
    warranty_until: d.optional(d.nullable(d.fullDate)),
  }),
  provider: d.shape({
    does: d.optional(d.nullable(d.text)),
    phone: d.optional(d.nullable(d.text)),
    email: d.optional(d.nullable(d.text)),
    website: d.optional(d.nullable(d.text)),
    address: d.optional(d.nullable(d.text)),
    account: d.optional(d.nullable(d.text)),
  }),
})
export const newEntity = d.shape({
  name: d.text,
  picture: d.optional(d.nullable(d.text)),
  fields: kindFields,
})
export const newUse = d.shape({
  entity: d.optional(d.nullable(d.rowId)),
  job: d.text,
})
export const addedWith = d.shape({
  details: d.optional(d.dictionary(d.value)),
  looks_after: d.optional(d.arrayOf(newUse)),
  todos: d.optional(d.arrayOf(newTodo)),
  appliance: d.optional(applianceReview),
  id: d.optional(d.nullable(d.rowId)),
})
export const entityChange = d.shape({
  name: d.optional(d.nullable(d.text)),
  picture: d.optional(d.nullable(d.text)),
  fields: d.optional(d.nullable(kindFields)),
})
export const customEdit = d.shape({
  name: d.text,
  previous_name: d.optional(d.nullable(d.text)),
  value: d.optional(d.nullable(d.text)),
})
export const pageEdit = d.shape({
  revision: d.revision,
  change: d.optional(entityChange),
  details: d.optional(d.dictionary(d.value)),
  colour: d.optional(d.nullable(d.text)),
  add_names: d.optional(d.arrayOf(d.text)),
  remove_names: d.optional(d.arrayOf(d.rowId)),
  custom: d.optional(d.nullable(customEdit)),
})

// search.rs
export const found = d.shape({
  id: d.rowId,
  name: d.text,
  matched: d.text,
  entity_type: entityType,
  kind: d.nullable(d.text),
  gone: d.flag,
  score: d.uint,
})

// questions.rs
export const whomChoice = d.shape({
  id: d.rowId,
  name: d.text,
})
export const guidedNo = d.oneOf('none', 'complete_list', 'dismiss')
export const toAsk = d.shape({
  id: d.text,
  ask: d.text,
  answer: d.text,
  no: d.nullable(d.text),
  hint: d.nullable(d.text),
  choices: d.arrayOf(whomChoice),
  job: d.nullable(d.text),
  subjects: d.arrayOf(whomChoice),
  no_action: guidedNo,
  revision: d.revision,
})
export const guidedAnswer = d.variants('answer', {
  none: d.closedFields('answer', {}),
  complete_list: d.closedFields('answer', {}),
  skip: d.closedFields('answer', {}),
  names: d.closedFields('answer', { names: d.arrayOf(d.text) }),
  provider: d.closedFields('answer', {
    existing: d.optional(d.nullable(d.rowId)),
    name: d.optional(d.nullable(d.text)),
    for_whom: d.optional(d.arrayOf(d.rowId)),
  }),
})

// who_set.rs
export const setHow = d.oneOf('person', 'calendar', 'rule', 'other')
export const setBy = d.shape({
  by: d.nullable(whom),
  how: setHow,
  actor: d.nullable(d.text),
  at: d.moment,
  on: d.nullable(d.fullDate),
  entry: d.rowId,
})

// home/service.rs
export const serviceReminder = d.shape({
  id: d.rowId,
  title: d.text,
  every: d.cycle,
  due: d.nullable(d.fullDate),
  earliest: d.nullable(d.fullDate),
})
export const serviceDraft = d.refine(
  d.shape({
    id: d.optional(d.rowId),
    work: d.arrayOf(d.nonempty),
    on: d.optional(d.partial),
    odometer: d.optional(d.uint),
    unit: d.optional(unit),
    note: d.optional(d.text),
    complete: d.optional(d.arrayOf(serviceReminder)),
  }),
  (v) => (v.odometer === undefined) === (v.unit === undefined),
)
export const serviceRecord = d.refine(
  d.shape({
    id: d.rowId,
    edit_revision: d.revision,
    work: d.nonempty,
    work_label: d.text,
    on: d.nullable(d.partial),
    odometer: d.nullable(d.uint),
    unit: d.nullable(unit),
    note: d.nullable(d.text),
  }),
  (v) => (v.odometer === null) === (v.unit === null),
)
export const serviceHistory = d.shape({
  options: d.arrayOf(choice),
  records: d.arrayOf(serviceRecord),
  reminders: d.arrayOf(serviceReminder),
})

// home/supplies.rs
export const householdSupply = d.shape({
  detail: d.nonempty,
  label: d.text,
  location_detail: d.nullable(d.text),
  work: d.nullable(d.text),
  item: d.nullable(d.nonempty),
})

// birthdays.rs
export const nextBirthday = d.refine(
  d.shape({
    event: d.rowId,
    day: d.fullDate,
    turns: d.nullable(d.uint),
  }),
  (v) => v.turns === null || (v.turns > 0 && v.turns <= 9999),
)

// home/views.rs
export const shown = d.refine(
  d.shape({
    id: d.text,
    label: d.text,
    value: d.value,
    value_label: d.nullable(d.text),
    value_kind: valueKind,
    choices: d.arrayOf(choice),
  }),
  (v) => {
    if (v.value === null) return true
    if (v.value_kind === 'number') return d.integer(v.value)
    if (v.value_kind === 'yes_no') return d.flag(v.value)
    return d.text(v.value)
  },
)
export const freeDetail = d.shape({
  name: d.text,
  label: d.text,
  requires_unlock: d.optional(d.flag),
  value: d.value,
})
export const otherName = d.shape({
  id: d.rowId,
  name: d.text,
})
export const job = d.shape({
  id: d.rowId,
  other: d.nullable(d.rowId),
  other_name: d.text,
  job: d.nullable(d.text),
  job_label: d.nullable(d.text),
  phone: d.optional(d.text),
})
export const noteView = d.shape({
  id: d.rowId,
  edit_revision: d.revision,
  on: d.nullable(d.fullDate),
  text: d.text,
  by: d.nullable(d.rowId),
  private: d.flag,
})
export const left = d.shape({
  on: d.nullable(d.text),
  why: d.nullable(d.text),
  why_label: d.nullable(d.text),
})
export const entityPage = d.refine(
  d.shape({
    edit_revision: d.revision,
    id: d.rowId,
    entity_type: entityType,
    name: d.text,
    picture: d.nullable(d.text),
    left: d.nullable(left),
    columns: d.arrayOf(shown),
    typed: d.arrayOf(shown),
    typed_unfilled: d.arrayOf(shown),
    free: d.arrayOf(freeDetail),
    other_names: d.arrayOf(otherName),
    providers: d.arrayOf(job),
    looks_after: d.arrayOf(job),
    notes: d.arrayOf(noteView),
    service: d.optional(serviceHistory),
    supplies: d.arrayOf(householdSupply),
    next_birthday: d.optional(nextBirthday),
    todos: d.arrayOf(dueTodo),
    events: d.arrayOf(occurrence),
  }),
  (v) => !v.next_birthday || v.entity_type === 'person',
)
export const entitySummary = d.shape({
  id: d.rowId,
  name: d.text,
  picture: d.nullable(d.text),
  kind: d.nullable(d.text),
  kind_label: d.nullable(d.text),
  entity_type: entityType,
  lives_here: d.nullable(d.flag),
  breed: d.nullable(d.text),
  year: d.nullable(d.integer),
  make: d.nullable(d.text),
  model: d.nullable(d.text),
  location: d.nullable(d.text),
  jobs: d.arrayOf(job),
  provider_focus: d.optional(choice),
  left: d.nullable(left),
  colour: d.nullable(d.text),
})
export const homeLists = d.shape({
  people: d.arrayOf(entitySummary),
  animals: d.arrayOf(entitySummary),
  vehicles: d.arrayOf(entitySummary),
  appliances: d.arrayOf(entitySummary),
  providers: d.arrayOf(entitySummary),
  people_list: listState,
  animals_list: listState,
  vehicles_list: listState,
  gone: d.arrayOf(entitySummary),
})
export const detailField = d.shape({
  id: d.text,
  label: d.text,
  value_type: d.text,
  choices: d.arrayOf(choice),
  value_kind: valueKind,
})
