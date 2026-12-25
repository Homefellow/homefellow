// Generated from crates/commands/contract.json by scripts/contracts/clients.py --write.
import * as d from '../decode'
import { proof } from './selectedPhotos'
import { backupBytes } from './storage'
import { repeatProblem } from './records'
import * as w from './wireFields'

const vWebAdmission = d.shape({
  name: d.text,
  tablet: d.optional(d.flag),
  computer: d.optional(d.flag),
  id: d.rowId,
})
const vWebState = d.oneOf('member', 'removed', 'needs_invite', 'not_set_up')
const vMembershipRole = d.oneOf('grown_up', 'child', 'shared', 'node')
const vCopyState = d.oneOf('gap', 'waiting', 'filled')
const vJoiningBy = d.oneOf('mailbox', 'nearby')
const vWebStatus = d.shape({
  state: vWebState,
  role: vMembershipRole,
  device: d.rowId,
  person: d.nullable(d.rowId),
  person_needed: d.flag,
  access_revision: d.nullable(d.revision),
  can_browse: d.flag,
  unsent: d.natural,
  files_owed: d.natural,
  waiting: d.flag,
  copy_state: vCopyState,
  waiting_since: d.nullable(d.moment),
  copy_too_large: d.flag,
  copies_refused: d.natural,
  gap_before: d.nullable(d.moment),
  backup_loaded: d.optional(d.flag),
  copy_loaded: d.optional(d.flag),
  settings_saved: d.optional(d.flag),
  files_received: d.optional(d.natural),
  via: d.optional(vJoiningBy),
})
const vAcknowledgeService = d.shape({
  entity: d.rowId,
  delivery: d.text,
})
const vServiceAcknowledged = d.shape({
  acknowledged: d.flag,
})
const vNewChore = d.shape({
  title: d.text,
  icon: d.optional(d.nullable(d.text)),
  days: d.integer,
  stars: d.integer,
  for_whom: d.arrayOf(d.rowId),
})
const vAddChoreInput = d.shape({
  chore: vNewChore,
  by: d.optional(d.nullable(d.rowId)),
})
const vHouseholdKey = d.oneOf('household')
const vRowOrHome = w.anyOf(d.rowId, vHouseholdKey)
const vDone = d.shape({
  entry: d.nullable(d.rowId),
  repeated: d.optional(d.flag),
  id: vRowOrHome,
})
const vNewContact = d.shape({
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
const vAddContact = d.shape({
  contact: vNewContact,
})
const vAddedContact = d.shape({
  entry: d.nullable(d.rowId),
  repeated: d.optional(d.flag),
  id: vRowOrHome,
  contact: d.rowId,
})
const vPersonFields = d.shape({
  birthday: d.optional(d.nullable(w.partial)),
  role: d.optional(d.nullable(d.text)),
  lives_here: d.optional(d.nullable(d.flag)),
  phone: d.optional(d.nullable(d.text)),
  email: d.optional(d.nullable(d.text)),
})
const vAnimalFields = d.shape({
  kind: d.optional(d.nullable(d.text)),
  breed: d.optional(d.nullable(d.text)),
  born: d.optional(d.nullable(w.partial)),
})
const vVehicleFields = d.shape({
  kind: d.optional(d.nullable(d.text)),
  make: d.optional(d.nullable(d.text)),
  model: d.optional(d.nullable(d.text)),
  year: d.optional(d.nullable(d.integer)),
  plate: d.optional(d.nullable(d.text)),
  vin: d.optional(d.nullable(d.text)),
  registration_expires: d.optional(d.nullable(w.partial)),
})
const vApplianceFields = d.shape({
  kind: d.optional(d.nullable(d.text)),
  make: d.optional(d.nullable(d.text)),
  model: d.optional(d.nullable(d.text)),
  serial: d.optional(d.nullable(d.text)),
  location: d.optional(d.nullable(d.text)),
  installed: d.optional(d.nullable(w.partial)),
  warranty_until: d.optional(d.nullable(d.fullDate)),
})
const vProviderFields = d.shape({
  does: d.optional(d.nullable(d.text)),
  phone: d.optional(d.nullable(d.text)),
  email: d.optional(d.nullable(d.text)),
  website: d.optional(d.nullable(d.text)),
  address: d.optional(d.nullable(d.text)),
  account: d.optional(d.nullable(d.text)),
})
const vKindFields = d.variants('type', {
  person: vPersonFields,
  animal: vAnimalFields,
  vehicle: vVehicleFields,
  appliance: vApplianceFields,
  provider: vProviderFields,
})
const vNewEntity = d.shape({
  name: d.text,
  picture: d.optional(d.nullable(d.text)),
  fields: vKindFields,
})
const vCareHistory = d.oneOf(
  'this_month',
  'one_to_three',
  'three_to_six',
  'this_year',
  'last_year',
  'longer',
  'never',
  'unknown',
)
const vApplianceChoices = d.shape({
  today: d.fullDate,
  last: d.optional(d.nullable(vCareHistory)),
  filter_months: d.optional(d.nullable(d.uint)),
  monthly_tests: d.optional(d.flag),
})
const vApplianceReview = d.shape({
  choices: vApplianceChoices,
  revision: d.revision,
})
const vStoredValue = w.anyOf(d.text, d.integer, d.flag, w.nil)
const vDetailMap = d.dictionary(vStoredValue)
const vNewUse = d.shape({
  entity: d.optional(d.nullable(d.rowId)),
  job: d.text,
})
const vNoFields = d.shape({})
const vOnDay = d.shape({
  due: d.fullDate,
})
const vEventStart = w.anyOf(d.fullDate, d.wallTime)
const vBeforeEvent = d.shape({
  days_before: d.optional(d.uint),
  event: d.rowId,
  occurrence: d.optional(d.nullable(vEventStart)),
})
const vBeforeTodo = d.shape({
  days_before: d.optional(d.uint),
  todo: d.rowId,
})
const vRepeating = d.shape({
  every: d.cycle,
  first_due: d.optional(d.nullable(d.fullDate)),
})
const vTiming = d.variants('way', {
  none: vNoFields,
  on: vOnDay,
  before_event: vBeforeEvent,
  before_todo: vBeforeTodo,
  repeats: vRepeating,
})
const vNewTodo = d.shape({
  title: d.text,
  who: d.optional(d.nullable(d.rowId)),
  note: d.optional(d.nullable(d.text)),
  about: d.optional(d.arrayOf(d.rowId)),
  timing: d.optional(vTiming),
  shows_before: d.optional(d.nullable(d.cycle)),
  last_done: d.optional(d.nullable(d.fullDate)),
  private: d.optional(d.flag),
})
const vAddedWith = d.shape({
  appliance: d.optional(d.nullable(vApplianceReview)),
  id: d.optional(d.nullable(d.rowId)),
  details: d.optional(vDetailMap),
  looks_after: d.optional(d.arrayOf(vNewUse)),
  todos: d.optional(d.arrayOf(vNewTodo)),
})
const vAddEntity = d.shape({
  entity: vNewEntity,
  with: d.optional(d.nullable(vAddedWith)),
})
const vBooking = d.shape({
  todo: d.rowId,
  revision: d.revision,
})
const vEventCreation = d.shape({
  title: d.text,
  starts: vEventStart,
  ends: vEventStart,
  all_day: d.optional(d.flag),
  time_zone: d.optional(d.nullable(d.text)),
  repeats: d.optional(d.nullable(d.text)),
  place: d.optional(d.nullable(d.text)),
  code: d.optional(d.nullable(d.text)),
  for: d.optional(d.nullable(d.arrayOf(d.rowId))),
  kind: d.optional(d.nullable(d.text)),
  note: d.optional(d.nullable(d.text)),
  booking: d.optional(vBooking),
})
const vCalendarWrite = d.shape({
  event: d.rowId,
  calendar: d.rowId,
  calendar_key: w.nonempty,
  link: w.nonempty,
  title: d.nullable(d.text),
  starts: d.nullable(vEventStart),
  ends: d.nullable(vEventStart),
  all_day: d.nullable(d.flag),
  time_zone: d.nullable(d.text),
  repeats: d.nullable(d.text),
  place: d.nullable(d.text),
})
const vEventAdded = d.shape({
  event: d.rowId,
  entry: d.rowId,
  repeated: d.optional(d.flag),
  write: d.nullable(vCalendarWrite),
})
const vAddListInput = d.shape({
  name: d.text,
  icon: d.optional(d.nullable(d.text)),
  by: d.optional(d.nullable(d.rowId)),
})
const vListAdditionFields = d.shape({
  list: d.optional(d.nullable(d.rowId)),
  text: d.optional(d.nullable(d.text)),
  texts: d.optional(d.nullable(d.arrayOf(d.text))),
  by: d.optional(d.nullable(d.rowId)),
})
const vListAddition = w.select(vListAdditionFields, ['text', 'texts'], false)
const vAddNoteInput = d.shape({
  entity: d.rowId,
  on: d.fullDate,
  text: d.text,
  private: d.optional(d.flag),
})
const vAddOtherNameInput = d.shape({
  entity: d.rowId,
  name: d.text,
})
const vNewPhotoCollection = d.shape({
  title: d.text,
  kind: d.optional(d.nullable(d.text)),
  year: d.optional(d.nullable(d.text)),
  note: d.optional(d.nullable(d.text)),
  external_source: d.optional(d.nullable(d.text)),
})
const vAddPhotoCollection = d.shape({
  collection: vNewPhotoCollection,
})
const vAddedPhotoCollection = d.shape({
  entry: d.nullable(d.rowId),
  repeated: d.optional(d.flag),
  id: vRowOrHome,
  collection: d.rowId,
})
const vWebPhotoPick = d.shape({
  ref_key: d.optional(d.nullable(d.text)),
  file: d.optional(d.nullable(d.rowId)),
  caption: d.optional(d.nullable(d.text)),
  taken_on: d.optional(d.nullable(w.partial)),
  destination: d.optional(d.revision),
  collection: d.rowId,
  jpeg: d.optional(proof),
})
const vAddedPhotoPick = d.shape({
  entry: d.nullable(d.rowId),
  repeated: d.optional(d.flag),
  id: vRowOrHome,
  pick: d.rowId,
})
const vNewReward = d.shape({
  title: d.text,
  icon: d.optional(d.nullable(d.text)),
  stars: d.integer,
  child: d.optional(d.nullable(d.rowId)),
})
const vAddRewardInput = d.shape({
  reward: vNewReward,
  previous: d.optional(d.nullable(d.revision)),
  by: d.optional(d.nullable(d.rowId)),
})
const vAddedTodo = d.shape({
  entry: d.nullable(d.rowId),
  repeated: d.optional(d.flag),
  id: vRowOrHome,
  todo: d.rowId,
})
const vAddUseInput = d.shape({
  entity: d.optional(d.nullable(d.rowId)),
  provider: d.rowId,
  job: d.text,
})
const vSubject = w.anyOf(d.rowId, w.nil)
const vAddUses = d.shape({
  provider: d.rowId,
  job: d.text,
  entities: d.arrayOf(vSubject),
})
const vAgendaRequest = d.shape({
  from: d.moment,
  to: d.moment,
  include_cancelled: d.optional(d.flag),
  include_gone: d.optional(d.flag),
  for_display: d.optional(d.flag),
})
const vWhom = d.shape({
  entity: d.rowId,
  name: d.nullable(d.text),
  colour: d.nullable(d.text),
})
const vAgendaCalendar = d.shape({
  id: d.rowId,
  name: d.nullable(d.text),
  colour: d.nullable(d.text),
  whose: d.nullable(vWhom),
  busy_owner: d.nullable(vWhom),
  busy_only: d.flag,
})
const vFrequency = d.oneOf('daily', 'weekly', 'monthly', 'yearly')
const vWeekday = d.oneOf('monday', 'tuesday', 'wednesday', 'thursday', 'friday', 'saturday', 'sunday')
const vRepeatRule = d.shape({
  frequency: d.nullable(vFrequency),
  interval: d.uint,
  weekdays: d.arrayOf(vWeekday),
  position: d.nullable(d.integer),
  days_of_month: d.arrayOf(d.integer),
  months: d.arrayOf(d.uint),
  until: d.nullable(d.fullDate),
  count: d.nullable(d.uint),
  complicated: d.flag,
})
const vAgendaItem = d.shape({
  event: d.rowId,
  occurrence: d.nullable(vEventStart),
  starts_at: d.moment,
  ends_at: d.moment,
  starts: vEventStart,
  ends: vEventStart,
  all_day: d.flag,
  title: d.nullable(d.text),
  place: d.nullable(d.text),
  calendar: d.nullable(vAgendaCalendar),
  for_whom: d.arrayOf(vWhom),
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
  repeat_rule: d.nullable(vRepeatRule),
  calendar_notes: d.nullable(d.text),
  calendar_notes_cut: d.flag,
})
const vCutShort = d.oneOf('too_many_items', 'too_much_work')
const vWeekStart = d.oneOf('monday', 'sunday')
const vAgendaDetails = d.shape({
  zone: d.text,
  zone_known: d.flag,
  items: d.arrayOf(vAgendaItem),
  cut_short: d.flag,
  cut_short_because: d.arrayOf(vCutShort),
  not_worked_out: d.arrayOf(d.rowId),
  week_starts: vWeekStart,
})
const vAgenda = d.shape({
  agenda: vAgendaDetails,
})
const vSuppliedNames = d.shape({
  names: d.arrayOf(d.text),
})
const vSuppliedProvider = d.shape({
  existing: d.optional(d.nullable(d.rowId)),
  name: d.optional(d.nullable(d.text)),
  for_whom: d.optional(d.arrayOf(d.rowId)),
})
const vGuidedAnswer = d.variants('answer', {
  none: vNoFields,
  complete_list: vNoFields,
  skip: vNoFields,
  names: vSuppliedNames,
  provider: vSuppliedProvider,
})
const vAnswerQuestion = d.shape({
  question: w.nonempty,
  answer: vGuidedAnswer,
  place: d.optional(d.nullable(d.text)),
  revision: d.optional(d.nullable(d.revision)),
})
const vApplyEditsInput = d.shape({
  actions: w.actions,
})
const vGroupReceipt = d.shape({
  entry: d.optional(d.arrayOf(d.rowId)),
  id: d.optional(d.rowId),
  todo: d.optional(d.rowId),
  event: d.optional(d.rowId),
  collection: d.optional(d.rowId),
  pick: d.optional(d.rowId),
  undoes: d.optional(d.rowId),
  repeated: d.optional(d.flag),
})
const vWebAnswer = d.shape({
  chat: d.rowId,
  turn: d.optional(d.rowId),
  text: d.text,
  failed: d.optional(d.flag),
})
const vSpeaker = d.oneOf('person', 'homefellow')
const vLookupEvidence = d.shape({
  lookup: d.text,
  found: d.flag,
  asked: d.optional(d.text),
  matched: d.optional(d.text),
  name: d.optional(d.text),
  entity: d.optional(d.text),
  from: d.optional(d.text),
  to: d.optional(d.text),
  args: d.optional(d.text),
  ms: d.optional(d.natural),
  rows: d.optional(d.uint),
})
const vProposalDomain = d.oneOf('calendar', 'todo', 'list', 'home', 'contact')
const vProposalField = d.shape({
  label: d.text,
  value: d.text,
})
const vEmptyText = d.oneOf('')
const vEntryOrEmpty = w.anyOf(d.rowId, vEmptyText)
const vApplied = d.shape({
  entry_id: vEntryOrEmpty,
  auto: d.optional(d.flag),
})
const vProposalStatus = d.variants('state', {
  pending: vNoFields,
  applied: vApplied,
  dismissed: vNoFields,
  undone: vNoFields,
})
const vSingleLine = d.oneOf('text')
const vEditTitle = d.shape({
  label: w.nonempty,
  kind: vSingleLine,
})
const vMultipleLines = d.oneOf('multiline')
const vEditNotes = d.shape({
  label: w.nonempty,
  kind: vMultipleLines,
})
const vCardTime = d.oneOf('event_time')
const vEditTime = d.shape({
  label: w.nonempty,
  kind: vCardTime,
})
const vEditEnd = d.shape({
  label: w.nonempty,
  kind: vCardTime,
  last_day: d.optional(d.fullDate),
})
const vCardDay = d.oneOf('day')
const vEditDay = d.shape({
  label: w.nonempty,
  kind: vCardDay,
})
const vCardItems = d.oneOf('items')
const vEditItems = d.shape({
  label: w.nonempty,
  kind: vCardItems,
})
const vCardPhone = d.oneOf('phone')
const vEditPhone = d.shape({
  label: w.nonempty,
  kind: vCardPhone,
})
const vCardEmail = d.oneOf('email')
const vEditEmail = d.shape({
  label: w.nonempty,
  kind: vCardEmail,
})
const vCardInput = d.variants('key', {
  title: vEditTitle,
  notes: vEditNotes,
  starts: vEditTime,
  ends: vEditEnd,
  place: vEditTitle,
  due: vEditDay,
  items: vEditItems,
  name: vEditTitle,
  text: vEditNotes,
  label: vEditTitle,
  street1: vEditTitle,
  phone: vEditPhone,
  email: vEditEmail,
})
const vEditableValues = d.shape({
  title: d.optional(d.nullable(d.text)),
  notes: d.optional(d.nullable(d.text)),
  starts: d.optional(d.nullable(d.text)),
  ends: d.optional(d.nullable(d.text)),
  place: d.optional(d.nullable(d.text)),
  due: d.optional(d.nullable(d.text)),
  items: d.optional(d.nullable(d.arrayOf(d.text))),
  name: d.optional(d.nullable(d.text)),
  text: d.optional(d.nullable(d.text)),
  label: d.optional(d.nullable(d.text)),
  street1: d.optional(d.nullable(d.text)),
  phone: d.optional(d.nullable(d.text)),
  email: d.optional(d.nullable(d.text)),
})
const vProposalData = vEditableValues
const vActionProposal = d.shape({
  id: w.nonempty,
  domain: vProposalDomain,
  op: w.nonempty,
  is_additive: d.flag,
  confirm_label: d.text,
  title: d.text,
  details: d.optional(d.arrayOf(vProposalField)),
  status: vProposalStatus,
  edit_fields: d.optional(d.arrayOf(vCardInput)),
  payload: vProposalData,
})
const vEnding = d.oneOf('answered', 'stopped', 'gave_up', 'cut_off', 'timed_out')
const vChatLine = d.shape({
  id: d.rowId,
  speaker: vSpeaker,
  text: d.text,
  at: d.moment,
  looked_up: d.arrayOf(vLookupEvidence),
  proposals: d.optional(d.arrayOf(vActionProposal)),
  ending: d.nullable(vEnding),
  timings: d.optional(d.text),
})
const vAnswered = d.shape({
  line: vChatLine,
})
const vAskBeginInput = d.shape({
  question: w.nonempty,
  chat: d.optional(d.nullable(d.rowId)),
})
const vAskBeginOutput = d.shape({
  chat: d.rowId,
  turn: d.rowId,
  question: d.text,
})
const vReadChat = d.shape({
  chat: d.rowId,
})
const vWebChat = d.shape({
  lines: d.arrayOf(vChatLine),
  active: d.flag,
})
const vChatAbout = d.shape({
  entity: d.text,
  name: d.text,
})
const vChatSummary = d.shape({
  id: d.rowId,
  title: d.text,
  started_at: d.moment,
  last_at: d.moment,
  about: d.arrayOf(vChatAbout),
  days: d.flag,
  questions: d.arrayOf(d.text),
})
const vAskChatsOutput = d.shape({
  chats: d.arrayOf(vChatSummary),
})
const vReviewedEdits = d.shape({
  title: d.optional(w.nonempty),
  notes: d.optional(w.nonempty),
  starts: d.optional(w.nonempty),
  ends: d.optional(w.nonempty),
  last_day: d.optional(d.fullDate),
  place: d.optional(w.nonempty),
  due: d.optional(w.nonempty),
  items: d.optional(d.arrayOf(w.nonempty)),
  name: d.optional(w.nonempty),
  text: d.optional(w.nonempty),
  label: d.optional(w.nonempty),
  street1: d.optional(w.nonempty),
  phone: d.optional(w.nonempty),
  email: d.optional(w.nonempty),
  new_title: d.optional(w.nonempty),
})
const vReviewCard = d.shape({
  chat: d.rowId,
  message: d.rowId,
  proposal: w.nonempty,
  today: d.fullDate,
  edit: d.optional(vReviewedEdits),
})
const vSavedChange = d.shape({
  id: d.rowId,
  entry: d.nullable(d.rowId),
  repeated: d.flag,
})
const vCardSave = d.shape({
  proposal: vActionProposal,
  done: vSavedChange,
})
const vAskDescribeInput = d.shape({
  today: d.fullDate,
  computer: d.optional(d.flag),
})
const vToolType = d.oneOf('function')
const vObjectType = d.oneOf('object')
const vStringType = d.oneOf('string')
const vToolProperty = d.shape({
  type: vStringType,
  description: d.text,
})
const vToolFields = d.dictionary(vToolProperty)
const vToolParameters = d.shape({
  type: vObjectType,
  properties: vToolFields,
  required: d.arrayOf(w.nonempty),
})
const vToolFunction = d.shape({
  name: w.nonempty,
  description: d.text,
  parameters: vToolParameters,
})
const vWebTool = d.shape({
  type: vToolType,
  function: vToolFunction,
})
const vWebDescription = d.shape({
  system: d.text,
  tools: d.arrayOf(vWebTool),
  max_calls: w.positive,
  max_lookups: w.positive,
  max_per_round: w.positive,
})
const vCardTarget = d.shape({
  chat: d.rowId,
  message: d.rowId,
  proposal: w.nonempty,
})
const vCardReply = d.shape({
  proposal: vActionProposal,
})
const vChangeMode = d.oneOf('confirm_all', 'auto_add')
const vModeMap = d.dictionary(vChangeMode)
const vChangePolicy = d.shape({
  mode: d.optional(vChangeMode),
  domain_overrides: d.optional(vModeMap),
})
const vKeptPolicy = d.shape({
  policy: vChangePolicy,
})
const vAskSetPolicyInput = d.shape({
  auto: d.flag,
})
const vTurnInput = d.shape({
  chat: d.rowId,
  turn: d.optional(d.rowId),
})
const vStoppedAnswer = d.shape({
  line: d.nullable(vChatLine),
})
const vValueOrGroup = w.anyOf(vStoredValue, vDetailMap)
const vArgumentsMap = d.dictionary(vValueOrGroup)
const vWebTurn = d.shape({
  chat: d.rowId,
  turn: d.optional(d.rowId),
  name: w.nonempty,
  arguments: vArgumentsMap,
  today: d.fullDate,
})
const vToolResult = d.shape({
  text: d.text,
  lookup: d.optional(vLookupEvidence),
  draft: d.optional(d.yes),
  applied: d.optional(d.flag),
})
const vCardUndo = d.shape({
  proposal: vActionProposal,
  undoes: d.rowId,
})
const vPreparedBackup = d.shape({
  written: d.yes,
  position: d.natural,
  unconfirmed: d.natural,
  omitted: d.natural,
  gaps: d.natural,
  waiting: d.flag,
  ready: d.flag,
})
const vEntityInput = d.shape({
  entity: d.rowId,
})
const vCalendarWritesOutput = d.shape({
  writes: d.arrayOf(vCalendarWrite),
})
const vShownAs = d.oneOf('everything', 'busy_only', 'off')
const vCalendarInfo = d.shape({
  id: d.rowId,
  name: d.nullable(d.text),
  colour: d.nullable(d.text),
  whose: d.nullable(d.rowId),
  account: d.nullable(d.text),
  sent_by: d.nullable(d.rowId),
  sent_here: d.flag,
  sender_removed: d.flag,
  shown_as: d.nullable(vShownAs),
  read_from: d.nullable(d.fullDate),
  read_to: d.nullable(d.fullDate),
  read_at: d.nullable(d.moment),
  key: d.nullable(d.text),
})
const vCalendarsOutput = d.shape({
  calendars: d.arrayOf(vCalendarInfo),
})
const vChoreChange = d.shape({
  title: d.optional(d.nullable(d.text)),
  icon: d.optional(d.nullable(d.text)),
  days: d.optional(d.nullable(d.integer)),
  stars: d.optional(d.nullable(d.integer)),
  for_whom: d.optional(d.nullable(d.arrayOf(d.rowId))),
})
const vChangeChoreInput = d.shape({
  chore: d.rowId,
  change: vChoreChange,
  revision: d.optional(d.revision),
  by: d.optional(d.nullable(d.rowId)),
})
const vContactReview = d.shape({
  id: d.rowId,
  before: vNewContact,
  tags: d.arrayOf(d.text),
})
const vContactChange = d.shape({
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
  review: d.optional(vContactReview),
})
const vChangeContact = d.shape({
  contact: d.rowId,
  change: vContactChange,
})
const vEntityChange = d.shape({
  name: d.optional(d.nullable(d.text)),
  picture: d.optional(d.nullable(d.text)),
  fields: d.optional(d.nullable(vKindFields)),
})
const vChangeEntityInput = d.shape({
  entity: d.rowId,
  change: vEntityChange,
})
const vChangeListInput = d.shape({
  list: d.rowId,
  name: d.optional(d.nullable(d.text)),
  icon: d.optional(d.nullable(d.text)),
  by: d.optional(d.nullable(d.rowId)),
})
const vChangeNoteInput = d.shape({
  note: d.rowId,
  on: d.optional(d.nullable(d.fullDate)),
  text: d.optional(d.nullable(d.text)),
  revision: d.optional(d.nullable(d.revision)),
  private: d.optional(d.nullable(d.flag)),
})
const vEventTime = d.shape({
  starts: vEventStart,
  ends: vEventStart,
  all_day: d.optional(d.nullable(d.flag)),
  time_zone: d.optional(d.nullable(d.text)),
  repeats: d.optional(d.nullable(d.text)),
})
const vOwnEventChange = d.shape({
  title: d.optional(d.nullable(d.text)),
  time: d.optional(d.nullable(vEventTime)),
  place: d.optional(d.nullable(d.text)),
  repeats: d.optional(d.nullable(d.text)),
  note: d.optional(d.nullable(d.text)),
})
const vEditEvent = d.shape({
  event: d.rowId,
  revision: d.optional(d.revision),
  code: d.optional(d.nullable(d.text)),
  change: vOwnEventChange,
  for: d.optional(d.nullable(d.arrayOf(d.rowId))),
})
const vPhotoReview = d.shape({
  id: d.rowId,
  before: vNewPhotoCollection,
  revision: d.revision,
})
const vPhotoCollectionChange = d.shape({
  title: d.optional(d.nullable(d.text)),
  kind: d.optional(d.nullable(d.text)),
  year: d.optional(d.nullable(d.text)),
  note: d.optional(d.nullable(d.text)),
  external_source: d.optional(d.nullable(d.text)),
  review: d.optional(vPhotoReview),
})
const vChangePhotoCollection = d.shape({
  collection: d.rowId,
  change: vPhotoCollectionChange,
})
const vChangeRewardInput = d.shape({
  reward: d.rowId,
  revision: d.optional(d.revision),
  title: d.optional(d.nullable(d.text)),
  icon: d.optional(d.nullable(d.text)),
  stars: d.optional(d.nullable(d.integer)),
  by: d.optional(d.nullable(d.rowId)),
})
const vTodoChange = d.shape({
  title: d.optional(d.nullable(d.text)),
  who: d.optional(d.nullable(d.rowId)),
  note: d.optional(d.nullable(d.text)),
  shows_before: d.optional(d.nullable(d.cycle)),
  timing: d.optional(vTiming),
  about: d.optional(d.arrayOf(d.rowId)),
  private: d.optional(d.flag),
  revision: d.optional(d.nullable(d.revision)),
  done_by: d.optional(d.nullable(d.rowId)),
  keep_done: d.optional(d.flag),
  last_done: d.optional(d.fullDate),
})
const vChangeTodo = d.shape({
  todo: d.rowId,
  change: vTodoChange,
})
const vCheckScreenCodeInput = d.shape({
  code: d.text,
})
const vCheckScreenCodeOutput = d.shape({
  right: d.yes,
})
const vChoicesInput = d.shape({
  table: d.text,
  column: d.text,
})
const vChoice = d.shape({
  id: w.nonempty,
  label: d.text,
})
const vChoices = d.shape({
  choices: d.arrayOf(vChoice),
})
const vChoresInput = d.shape({
  on: d.fullDate,
})
const vChoreTick = d.shape({
  id: d.rowId,
  entry: d.rowId,
  at: d.moment,
  by: d.nullable(d.rowId),
  screen: d.nullable(d.text),
  device: d.nullable(d.text),
  stars: d.integer,
})
const vChoreToday = d.shape({
  edit_revision: d.revision,
  title: d.text,
  icon: d.text,
  days: d.integer,
  stars: d.integer,
  chore: d.rowId,
  done: d.nullable(vChoreTick),
})
const vRewardGoal = d.shape({
  edit_revision: d.revision,
  reward: d.rowId,
  title: d.text,
  icon: d.nullable(d.text),
  stars: d.integer,
  have: d.integer,
  reached: d.flag,
  child: d.nullable(d.rowId),
})
const vChildChores = d.shape({
  child: d.rowId,
  name: d.text,
  picture: d.nullable(d.text),
  colour: d.nullable(d.text),
  stars: d.integer,
  chores: d.arrayOf(vChoreToday),
  left: d.natural,
  goal: d.nullable(vRewardGoal),
})
const vChore = d.shape({
  edit_revision: d.revision,
  title: d.text,
  icon: d.text,
  days: d.integer,
  stars: d.integer,
  id: d.rowId,
  for_whom: d.arrayOf(d.rowId),
})
const vChoresDay = d.shape({
  on: d.fullDate,
  children: d.arrayOf(vChildChores),
  family: d.nullable(vRewardGoal),
  chores: d.arrayOf(vChore),
})
const vChoresOutput = d.shape({
  chores: vChoresDay,
})
const vClearTicked = d.shape({
  list: d.rowId,
  by: d.optional(d.nullable(d.rowId)),
})
const vContactGet = d.shape({
  contact: d.rowId,
})
const vCardYear = d.shape({
  year: d.text,
  include: d.flag,
  sent_on: d.nullable(d.fullDate),
  received_on: d.nullable(d.fullDate),
})
const vContactDetails = d.shape({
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
  card_year: d.nullable(vCardYear),
  card_years: d.arrayOf(vCardYear),
})
const vContact = d.shape({
  contact: vContactDetails,
})
const vExportFormat = d.oneOf('generic', 'shutterfly', 'minted', 'avery')
const vCsvExport = d.shape({
  format: d.optional(vExportFormat),
  tag: d.optional(d.nullable(d.text)),
  year: d.optional(d.nullable(d.text)),
  only_complete: d.optional(d.flag),
})
const vCsvExported = d.shape({
  csv: d.text,
  format: vExportFormat,
  rows: d.natural,
  left_out: d.natural,
  missing_address: d.natural,
})
const vHeaderChoice = w.anyOf(d.text, w.nil)
const vCsvMapping = d.dictionary(vHeaderChoice)
const vCsvImportFields = d.shape({
  csv: d.text,
  mapping: d.optional(d.nullable(vCsvMapping)),
  mapping_override: d.optional(d.nullable(vCsvMapping)),
  default_tag: d.optional(d.nullable(d.text)),
  year: d.optional(d.nullable(d.text)),
  restore_removed: d.optional(d.flag),
  revision: d.optional(d.revision),
})
const vCsvImport = w.select(vCsvImportFields, ['mapping', 'mapping_override'], true)
const vCsvImported = d.shape({
  entries: d.arrayOf(d.rowId),
  added: d.natural,
  updated: d.natural,
  unchanged: d.natural,
  restored: d.natural,
  previously_removed: d.natural,
  invalid: d.natural,
  repeated: d.flag,
})
const vContactsFilter = d.shape({
  query: d.optional(d.nullable(d.text)),
  tag: d.optional(d.nullable(d.text)),
  year: d.optional(d.nullable(d.text)),
  missing_address_only: d.optional(d.flag),
  include_card_year: d.optional(d.nullable(d.text)),
})
const vContacts = d.shape({
  contacts: d.arrayOf(vContactDetails),
})
const vCsvColumn = d.shape({
  column: d.natural,
  header: d.text,
  field: d.nullable(d.text),
})
const vCsvCounts = d.shape({
  new: d.natural,
  update: d.natural,
  unchanged: d.natural,
  previously_removed: d.natural,
  invalid: d.natural,
  missing_address: d.natural,
})
const vRowStatus = d.oneOf('new', 'update', 'unchanged', 'previously_removed', 'invalid')
const vTextMap = d.dictionary(d.text)
const vCsvRow = d.shape({
  row: d.natural,
  status: vRowStatus,
  id: d.nullable(d.rowId),
  label: d.nullable(d.text),
  fields: vTextMap,
  tags: d.arrayOf(d.text),
  changes: d.arrayOf(d.text),
  missing_address: d.arrayOf(d.text),
  problems: d.arrayOf(d.text),
})
const vPreviewDetails = d.shape({
  revision: d.revision,
  headers: d.arrayOf(d.text),
  columns: d.arrayOf(vCsvColumn),
  has_label: d.flag,
  counts: vCsvCounts,
  rows: d.arrayOf(vCsvRow),
})
const vCsvPreview = d.shape({
  preview: vPreviewDetails,
})
const vEntityType = d.oneOf('person', 'animal', 'vehicle', 'appliance', 'provider')
const vDetailsFor = d.shape({
  type: vEntityType,
  kind: d.optional(d.nullable(d.text)),
})
const vValueKind = d.oneOf(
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
const vDetailField = d.shape({
  id: d.text,
  label: d.text,
  value_type: d.text,
  choices: d.arrayOf(vChoice),
  value_kind: vValueKind,
})
const vDetailFields = d.shape({
  details: d.arrayOf(vDetailField),
})
const vDeviceSettingsInput = d.shape({
  device: d.optional(d.nullable(d.rowId)),
})
const vScreenEditing = d.oneOf('off', 'code', 'anyone')
const vNodeWrites = d.shape({
  lists: d.flag,
  calendars: d.flag,
  todos: d.flag,
  home: d.flag,
})
const vScreenCalendar = d.shape({
  calendar: d.rowId,
  name: d.nullable(d.text),
  colour: d.nullable(d.text),
  shared_as: d.text,
  chosen: d.nullable(d.text),
  shown_as: d.text,
})
const vDeviceType = d.oneOf('phone', 'tablet', 'computer', 'frame', 'unknown')
const vDeviceSettings = d.shape({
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
  events_edit: vScreenEditing,
  node: d.flag,
  node_writes: vNodeWrites,
  calendars: d.arrayOf(vScreenCalendar),
  device_type: d.optional(vDeviceType),
  hub_device: d.optional(d.rowId),
  hub_devices: d.optional(d.arrayOf(d.rowId)),
})
const vDeviceSettingsOutput = d.shape({
  settings: vDeviceSettings,
})
const vDeviceRow = d.shape({
  device: d.rowId,
  this_device: d.flag,
  name: d.nullable(d.text),
  person: d.nullable(d.rowId),
  adult: d.flag,
  device_type: vDeviceType,
  shared: d.flag,
  family_screen: d.flag,
  node: d.flag,
  node_writes: vNodeWrites,
  joined_at: d.natural,
  removed_at: d.nullable(d.natural),
  last_entry_at: d.nullable(d.moment),
})
const vDevicesOutput = d.shape({
  devices: d.arrayOf(vDeviceRow),
})
const vDueInput = d.shape({
  today: d.fullDate,
})
const vTaskStop = d.oneOf('event_cancelled', 'event_gone', 'occurrence_skipped', 'todo_ended')
const vDueTodo = d.shape({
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
  stopped: d.nullable(vTaskStop),
  about: d.arrayOf(d.rowId),
  about_gone: d.flag,
  private: d.flag,
})
const vDueRows = d.shape({
  todos: d.arrayOf(vDueTodo),
})
const vCustomEdit = d.shape({
  name: d.text,
  previous_name: d.optional(d.nullable(d.text)),
  value: d.optional(d.nullable(d.text)),
})
const vPageEdit = d.shape({
  revision: d.revision,
  change: d.optional(vEntityChange),
  details: d.optional(vDetailMap),
  colour: d.optional(d.nullable(d.text)),
  add_names: d.optional(d.arrayOf(d.text)),
  remove_names: d.optional(d.arrayOf(d.rowId)),
  custom: d.optional(d.nullable(vCustomEdit)),
})
const vEditEntity = d.shape({
  entity: d.rowId,
  edit: vPageEdit,
})
const vEditListItem = d.shape({
  item: d.rowId,
  text: d.text,
  by: d.optional(d.nullable(d.rowId)),
})
const vEntityPageRequest = d.shape({
  entity: d.rowId,
  today: d.fullDate,
})
const vLeft = d.shape({
  on: d.nullable(d.text),
  why: d.nullable(d.text),
  why_label: d.nullable(d.text),
})
const vShown = d.shape({
  id: d.text,
  label: d.text,
  value: d.nullable(vStoredValue),
  value_label: d.nullable(d.text),
  value_kind: vValueKind,
  choices: d.arrayOf(vChoice),
})
const vFreeDetail = d.shape({
  name: d.text,
  label: d.text,
  requires_unlock: d.optional(d.flag),
  value: d.nullable(vStoredValue),
})
const vOtherName = d.shape({
  id: d.rowId,
  name: d.text,
})
const vJob = d.shape({
  id: d.rowId,
  other: d.nullable(d.rowId),
  other_name: d.text,
  job: d.nullable(d.text),
  job_label: d.nullable(d.text),
  phone: d.optional(d.text),
})
const vNoteView = d.shape({
  id: d.rowId,
  edit_revision: d.revision,
  on: d.nullable(d.fullDate),
  text: d.text,
  by: d.nullable(d.rowId),
  private: d.flag,
})
const vServiceRecord = d.shape({
  id: d.rowId,
  edit_revision: d.revision,
  work: w.nonempty,
  work_label: d.text,
  on: d.nullable(w.partial),
  odometer: d.nullable(d.uint),
  unit: d.nullable(w.unit),
  note: d.nullable(d.text),
})
const vServiceReminder = d.shape({
  id: d.rowId,
  title: d.text,
  every: d.cycle,
  due: d.optional(d.nullable(d.fullDate)),
  earliest: d.optional(d.nullable(d.fullDate)),
})
const vServiceHistory = d.shape({
  options: d.arrayOf(vChoice),
  records: d.arrayOf(vServiceRecord),
  reminders: d.arrayOf(vServiceReminder),
})
const vHouseholdSupply = d.shape({
  detail: w.nonempty,
  label: d.text,
  location_detail: d.nullable(d.text),
  work: d.nullable(d.text),
  item: d.nullable(w.nonempty),
})
const vNextBirthday = d.shape({
  event: d.rowId,
  day: d.fullDate,
  turns: d.nullable(w.positive),
})
const vOccurrence = d.shape({
  event: d.rowId,
  title: d.nullable(d.text),
  day: d.fullDate,
  starts: vEventStart,
  ends: d.nullable(vEventStart),
  all_day: d.flag,
  time_zone: d.nullable(d.text),
  place: d.nullable(d.text),
  original_start: d.nullable(vEventStart),
  calendar_notes: d.nullable(d.text),
  colour: d.nullable(d.text),
  made_by: d.nullable(d.text),
})
const vPersonalPage = d.shape({
  edit_revision: d.revision,
  id: d.rowId,
  entity_type: vEntityType,
  name: d.text,
  picture: d.nullable(d.text),
  left: d.nullable(vLeft),
  columns: d.arrayOf(vShown),
  typed: d.arrayOf(vShown),
  typed_unfilled: d.arrayOf(vShown),
  free: d.arrayOf(vFreeDetail),
  other_names: d.arrayOf(vOtherName),
  providers: d.arrayOf(vJob),
  looks_after: d.arrayOf(vJob),
  notes: d.arrayOf(vNoteView),
  service: d.optional(vServiceHistory),
  supplies: d.arrayOf(vHouseholdSupply),
  next_birthday: d.optional(vNextBirthday),
  todos: d.arrayOf(vDueTodo),
  events: d.arrayOf(vOccurrence),
})
const vVisibleType = d.oneOf('person', 'animal')
const vScreenNote = d.closedFields(undefined, {
  id: d.rowId,
  edit_revision: d.revision,
  on: d.nullable(d.fullDate),
  text: d.text,
  by: d.nullable(d.rowId),
  private: w.no,
})
const vScreenPage = d.closedFields(undefined, {
  id: d.rowId,
  entity_type: vVisibleType,
  name: d.text,
  picture: d.nullable(d.text),
  left: d.nullable(w.nil),
  columns: w.empty,
  typed: w.empty,
  typed_unfilled: w.empty,
  free: w.empty,
  other_names: w.empty,
  providers: w.empty,
  looks_after: w.empty,
  notes: d.arrayOf(vScreenNote),
  supplies: w.empty,
  todos: w.empty,
  events: w.empty,
})
const vPageView = w.anyOf(vPersonalPage, vScreenPage)
const vEntityPage = d.shape({
  page: vPageView,
})
const vOccurrenceInput = d.shape({
  event: d.rowId,
  occurrence: d.optional(d.nullable(vEventStart)),
})
const vEventView = d.shape({
  edit_revision: d.revision,
  own_repeat: d.nullable(d.text),
  item: vAgendaItem,
  skipped: d.flag,
  own: d.flag,
  can_change: d.flag,
  added_by: d.nullable(vWhom),
  added_at: d.nullable(d.moment),
  calendar_key: d.nullable(d.text),
  source_id: d.nullable(d.text),
})
const vEventOutput = d.shape({
  event: d.nullable(vEventView),
})
const vEventTasks = d.shape({
  event: d.rowId,
  occurrence: d.optional(d.nullable(vEventStart)),
  today: d.fullDate,
})
const vTie = d.oneOf('before', 'appointment')
const vEventTodo = d.shape({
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
  stopped: d.nullable(vTaskStop),
  about: d.arrayOf(d.rowId),
  about_gone: d.flag,
  private: d.flag,
  tie: vTie,
  days_before: d.nullable(d.integer),
  occurrence: d.nullable(vEventStart),
})
const vEventTodosOutput = d.shape({
  todos: d.arrayOf(vEventTodo),
})
const vEventWrittenInput = d.shape({
  event: d.rowId,
  source_id: w.nonempty,
})
const vWritten = d.oneOf('written')
const vEventWrittenOutput = d.shape({
  event: d.rowId,
  source_id: w.nonempty,
  state: vWritten,
})
const vEventChangeKind = d.oneOf('skipped', 'moved', 'changed')
const vEventChange = d.shape({
  id: d.rowId,
  event: d.rowId,
  original_start: vEventStart,
  what: d.nullable(vEventChangeKind),
  starts: d.nullable(vEventStart),
  ends: d.nullable(vEventStart),
  title: d.nullable(d.text),
  place: d.nullable(d.text),
  calendar_notes: d.nullable(d.text),
  calendar_notes_cut: d.nullable(d.flag),
  gone: d.flag,
})
const vEventSource = d.shape({
  id: d.rowId,
  calendar: d.rowId,
  event: d.rowId,
  source_id: d.text,
  gone: d.flag,
})
const vWriteState = d.oneOf('to_write', 'written')
const vWriteIntent = d.shape({
  state: vWriteState,
  source_id: d.nullable(d.text),
})
const vEventRow = d.shape({
  id: d.rowId,
  title: d.nullable(d.text),
  kind: d.nullable(d.text),
  starts: d.nullable(vEventStart),
  ends: d.nullable(vEventStart),
  all_day: d.nullable(d.flag),
  time_zone: d.nullable(d.text),
  repeats: d.nullable(d.text),
  place: d.nullable(d.text),
  note: d.nullable(d.text),
  calendar_notes: d.nullable(d.text),
  calendar_notes_cut: d.nullable(d.flag),
  status: d.nullable(d.text),
  calendar: d.nullable(d.rowId),
  made_by: d.nullable(d.text),
  changed_at: d.nullable(d.moment),
  gone: d.flag,
  for: d.arrayOf(d.rowId),
  changes: d.arrayOf(vEventChange),
  sources: d.arrayOf(vEventSource),
  write: d.optional(vWriteIntent),
})
const vCalendarRow = d.shape({
  id: d.rowId,
  name: d.nullable(d.text),
  colour: d.nullable(d.text),
  whose: d.nullable(d.rowId),
  account: d.nullable(d.text),
  sent_by: d.nullable(d.rowId),
  shown_as: d.nullable(vShownAs),
  read_from: d.nullable(d.fullDate),
  read_to: d.nullable(d.fullDate),
  read_at: d.nullable(d.moment),
  gone: d.flag,
  key: d.nullable(d.text),
})
const vEventsOutput = d.shape({
  events: d.arrayOf(vEventRow),
  calendars: d.arrayOf(vCalendarRow),
})
const vExampleEventInput = d.shape({
  event: d.rowId,
})
const vSampleRow = d.shape({
  title: d.text,
  starts: vEventStart,
  ends: vEventStart,
  all_day: d.flag,
  time_zone: w.nonempty,
  notes: d.optional(d.nullable(d.text)),
  place: d.optional(d.nullable(d.text)),
  repeats: d.optional(d.nullable(d.text)),
  source_id: w.nonempty,
  link: d.optional(d.nullable(d.text)),
  partial: d.optional(d.flag),
  starts_at: d.moment,
  ends_at: d.moment,
})
const vExampleSource = d.shape({
  calendar: d.rowId,
  key: w.nonempty,
  name: d.text,
  row: vSampleRow,
})
const vExampleEventOutput = d.shape({
  source: d.optional(vExampleSource),
})
const vExportedBackup = d.shape({
  written: d.yes,
  position: d.natural,
  unconfirmed: d.natural,
  omitted: d.natural,
  gaps: d.natural,
  waiting: d.flag,
  ready: d.flag,
  backup: backupBytes,
})
const vFindInput = d.shape({
  query: d.text,
  limit: d.optional(w.positive),
})
const vFound = d.shape({
  id: d.rowId,
  name: d.text,
  matched: d.text,
  entity_type: vEntityType,
  kind: d.nullable(d.text),
  gone: d.flag,
  score: d.uint,
})
const vFindOutput = d.shape({
  found: d.arrayOf(vFound),
})
const vForgetRemovedInput = d.shape({
  confirmed: d.yes,
})
const vGiveReward = d.shape({
  reward: d.rowId,
  on: d.fullDate,
  revision: d.optional(d.revision),
  code: d.optional(d.nullable(d.text)),
  by: d.optional(d.nullable(d.rowId)),
})
const vGoneReasonsInput = d.shape({
  type: vEntityType,
})
const vVariantOption = d.shape({
  id: d.text,
  label: d.text,
})
const vGoneReasonsOutput = d.shape({
  choices: d.arrayOf(vVariantOption),
})
const vReadQuestions = d.shape({
  limit: d.optional(w.positive),
})
const vWhomChoice = d.shape({
  id: d.rowId,
  name: d.text,
})
const vGuidedNo = d.oneOf('none', 'complete_list', 'dismiss')
const vToAsk = d.shape({
  id: d.text,
  ask: d.text,
  answer: d.text,
  no: d.nullable(d.text),
  hint: d.nullable(d.text),
  choices: d.arrayOf(vWhomChoice),
  job: d.nullable(d.text),
  subjects: d.arrayOf(vWhomChoice),
  no_action: vGuidedNo,
  revision: d.revision,
})
const vGuidedQuestions = d.shape({
  questions: d.arrayOf(vToAsk),
})
const vHistoryInput = d.shape({
  table: d.optional(d.nullable(d.text)),
  row: vRowOrHome,
  column: d.text,
})
const vStanding = d.oneOf('winning', 'lost', 'taken_back', 'ignored', 'waiting')
const vHistoryRow = d.shape({
  entry: d.rowId,
  kind: d.text,
  by: d.nullable(d.rowId),
  device: d.rowId,
  at: d.moment,
  value: d.nullable(vStoredValue),
  standing: vStanding,
})
const vHistoryOutput = d.shape({
  history: d.arrayOf(vHistoryRow),
})
const vListState = d.oneOf('unknown', 'none', 'complete')
const vEntitySummary = d.shape({
  id: d.rowId,
  name: d.text,
  picture: d.nullable(d.text),
  kind: d.nullable(d.text),
  kind_label: d.nullable(d.text),
  entity_type: vEntityType,
  lives_here: d.nullable(d.flag),
  breed: d.nullable(d.text),
  year: d.nullable(d.integer),
  make: d.nullable(d.text),
  model: d.nullable(d.text),
  location: d.nullable(d.text),
  jobs: d.arrayOf(vJob),
  provider_focus: d.optional(vChoice),
  left: d.nullable(vLeft),
  colour: d.nullable(d.text),
})
const vItemSuggestion = d.shape({
  kind: w.nonempty,
})
const vProviderSuggestion = d.shape({
  kind: w.nonempty,
  subject: d.nullable(d.rowId),
})
const vSuggestion = d.variants('action', {
  vehicle: vItemSuggestion,
  appliance: vItemSuggestion,
  coverage: vItemSuggestion,
  provider: vProviderSuggestion,
})
const vAreaPanel = d.shape({
  visible: d.flag,
  rows: d.arrayOf(d.rowId),
  suggestions: d.arrayOf(vSuggestion),
})
const vPanelMap = d.dictionary(vAreaPanel)
const vBookmarks = d.dictionary(w.nonempty)
const vAreaGuide = d.shape({
  areas: vPanelMap,
  filter_units: d.arrayOf(d.rowId),
  bookmark_areas: vBookmarks,
})
const vPersonalLists = d.shape({
  people_list: vListState,
  animals_list: vListState,
  vehicles_list: vListState,
  people: d.arrayOf(vEntitySummary),
  animals: d.arrayOf(vEntitySummary),
  vehicles: d.arrayOf(vEntitySummary),
  appliances: d.arrayOf(vEntitySummary),
  providers: d.arrayOf(vEntitySummary),
  gone: d.arrayOf(vEntitySummary),
  guide: d.optional(vAreaGuide),
})
const vPersonOrAnimal = d.closedFields(undefined, {
  id: d.rowId,
  name: d.text,
  picture: d.nullable(d.text),
  colour: d.nullable(d.text),
  entity_type: vVisibleType,
  kind: d.nullable(d.text),
  kind_label: d.nullable(d.text),
  lives_here: d.nullable(d.flag),
})
const vScreenLists = d.closedFields(undefined, {
  people_list: vListState,
  animals_list: vListState,
  vehicles_list: vListState,
  people: d.arrayOf(vPersonOrAnimal),
  animals: d.arrayOf(vPersonOrAnimal),
  vehicles: w.empty,
  appliances: w.empty,
  providers: w.empty,
  gone: w.empty,
})
const vGroupView = w.anyOf(vPersonalLists, vScreenLists)
const vHomeListsOutput = d.shape({
  lists: vGroupView,
})
const vAppSwitches = d.dictionary(d.flag)
const vSurface = d.oneOf('personal', 'board', 'frame', 'hidden')
const vAppSurfaces = d.dictionary(vSurface)
const vPersonalHousehold = d.shape({
  name: d.nullable(d.text),
  time_zone: d.nullable(d.text),
  week_starts: d.nullable(vWeekStart),
  weather_place: d.nullable(d.text),
  weather_unit: d.nullable(d.text),
  apps: vAppSwitches,
  app_access: vAppSurfaces,
  can_manage_apps: d.flag,
  people_list: vListState,
  animals_list: vListState,
  vehicles_list: vListState,
  weather_lat: d.nullable(d.text),
  weather_lon: d.nullable(d.text),
  address: d.nullable(d.text),
  new_events_calendar: d.nullable(d.rowId),
})
const vTabletInfo = d.closedFields(undefined, {
  name: d.nullable(d.text),
  time_zone: d.nullable(d.text),
  week_starts: d.nullable(vWeekStart),
  weather_place: d.nullable(d.text),
  weather_unit: d.nullable(d.text),
  apps: vAppSwitches,
  app_access: vAppSurfaces,
  can_manage_apps: d.flag,
  people_list: vListState,
  animals_list: vListState,
  vehicles_list: vListState,
  weather_lat: d.nullable(d.text),
  weather_lon: d.nullable(d.text),
})
const vScreenInfo = d.closedFields(undefined, {
  name: d.nullable(d.text),
  time_zone: d.nullable(d.text),
  week_starts: d.nullable(vWeekStart),
  weather_place: d.nullable(d.text),
  weather_unit: d.nullable(d.text),
  apps: vAppSwitches,
  app_access: vAppSurfaces,
  can_manage_apps: d.flag,
})
const vHouseholdView = w.anyOf(vPersonalHousehold, vTabletInfo, vScreenInfo)
const vHouseholdViewReply = d.shape({
  household: d.nullable(vHouseholdView),
  apps: d.optional(vAppSwitches),
  app_access: d.optional(vAppSurfaces),
  can_manage_apps: d.optional(d.flag),
})
const vWebSource = d.oneOf('example', 'albums', 'unavailable')
const vHubTurn = d.shape({
  question: d.text,
  answer: d.text,
})
const vWebHubStart = d.shape({
  device: d.rowId,
  mode: vWebSource,
  today: d.fullDate,
  question: w.nonempty,
  history: d.arrayOf(vHubTurn),
})
const vJobTarget = d.shape({
  device: d.rowId,
  mode: vWebSource,
  today: d.fullDate,
  job_id: d.rowId,
})
const vJobLookup = d.shape({
  device: d.rowId,
  mode: vWebSource,
  today: d.fullDate,
  job_id: d.rowId,
  name: w.nonempty,
  arguments: vArgumentsMap,
})
const vJobAnswer = d.shape({
  device: d.rowId,
  mode: vWebSource,
  today: d.fullDate,
  job_id: d.rowId,
  answer: w.nonempty,
})
const vWebHubTurn = d.variants('read', {
  start: vWebHubStart,
  poll: vJobTarget,
  prepare: vJobTarget,
  lookup: vJobLookup,
  answer: vJobAnswer,
  failed: vJobTarget,
})
const vHubAskStatus = d.oneOf('running', 'done', 'failed')
const vHubAskJob = d.shape({
  job_id: d.text,
  status: vHubAskStatus,
  answer: d.optional(d.nullable(d.text)),
  tools_used: d.optional(d.arrayOf(d.text)),
  error_code: d.optional(d.nullable(d.text)),
  error: d.optional(d.nullable(d.text)),
  created_at: d.optional(d.nullable(d.text)),
  finished_at: d.optional(d.nullable(d.text)),
})
const vPreparedQuestion = d.shape({
  system: d.text,
  tools: d.arrayOf(vWebTool),
  max_calls: w.positive,
  max_lookups: w.positive,
  max_per_round: w.positive,
  question: d.text,
})
const vLookupText = d.shape({
  text: d.text,
})
const vEmptyResult = w.emptyObject
const vHubToolReply = w.anyOf(vHubAskJob, vPreparedQuestion, vLookupText, vEmptyResult)
const vHubSize = d.oneOf('thumb', 'display', 'original')
const vWebAsset = d.shape({
  device: d.rowId,
  mode: vWebSource,
  today: d.fullDate,
  key: w.nonempty,
  size: vHubSize,
  jpeg: proof,
})
const vJpegType = d.oneOf('image/jpeg')
const vPictureBytes = d.shape({
  type: vJpegType,
  jpeg: proof,
})
const vOrigin = d.shape({
  device: d.rowId,
  mode: vWebSource,
  today: d.fullDate,
})
const vFrameFeed = d.shape({
  device: d.rowId,
  mode: vWebSource,
  today: d.fullDate,
  album: w.nonempty,
})
const vFrameDisplayFields = d.shape({
  device: d.rowId,
  mode: vWebSource,
  today: d.fullDate,
  key: w.nonempty,
  jpeg: proof,
  album: d.optional(w.nonempty),
  collection: d.optional(d.rowId),
})
const vFrameDisplay = w.select(vFrameDisplayFields, ['album', 'collection'], false)
const vWebFrame = d.variants('read', {
  albums: vOrigin,
  slides: vFrameFeed,
  display: vFrameDisplay,
})
const vFrameAlbum = d.shape({
  id: w.nonempty,
  name: d.text,
})
const vFrameAlbums = d.shape({
  albums: d.arrayOf(vFrameAlbum),
})
const vFrameSlides = d.shape({
  slides: d.arrayOf(w.nonempty),
})
const vFrameReply = w.anyOf(vFrameAlbums, vFrameSlides, vPictureBytes)
const vWebFeed = d.shape({
  device: d.rowId,
  mode: vWebSource,
  today: d.fullDate,
  album: d.optional(d.text),
})
const vHubPhotoSearchQuery = d.shape({
  people: d.optional(d.arrayOf(d.text)),
  year: d.optional(d.nullable(d.text)),
  favorites: d.optional(d.flag),
  query: d.optional(d.nullable(d.text)),
  album_id: d.optional(d.nullable(d.text)),
  page: d.optional(d.nullable(d.uint)),
  limit: d.optional(d.nullable(d.uint)),
})
const vWebSearch = d.shape({
  device: d.rowId,
  mode: vWebSource,
  today: d.fullDate,
  filter: vHubPhotoSearchQuery,
})
const vWebLibrary = d.variants('read', {
  catalog: vOrigin,
  feed: vWebFeed,
  search: vWebSearch,
})
const vHubPhotoAlbum = d.shape({
  id: d.text,
  name: d.text,
  asset_count: d.natural,
  feed_url: d.text,
})
const vHubPhotoPerson = d.shape({
  id: d.text,
  name: d.text,
  entity_id: d.optional(d.nullable(d.text)),
  is_favorite: d.optional(d.flag),
})
const vHubPhotoPeopleReply = d.shape({
  people: d.arrayOf(vHubPhotoPerson),
  library_search_enabled: d.optional(d.flag),
})
const vLibraryCatalog = d.shape({
  albums: d.arrayOf(vHubPhotoAlbum),
  filters: vHubPhotoPeopleReply,
})
const vHubPhoto = d.shape({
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
const vHubPhotoSearchReply = d.shape({
  assets: d.arrayOf(vHubPhoto),
  page: d.uint,
  has_more: d.optional(d.flag),
  library_search_enabled: d.optional(d.flag),
})
const vHubPhotoFeed = d.shape({
  album: d.optional(d.nullable(d.text)),
  assets: d.arrayOf(vHubPhoto),
})
const vLibraryReply = w.anyOf(vLibraryCatalog, vHubPhotoSearchReply, vHubPhotoFeed)
const vIdentityRef = d.shape({
  id: d.rowId,
})
const vScannedInvite = d.shape({
  id: d.rowId,
  adult: d.flag,
  expires: d.natural,
})
const vIssueInviteDemoInput = d.shape({
  adult: d.flag,
})
const vWebInvite = d.shape({
  id: d.rowId,
  adult: d.flag,
  expires: d.natural,
  matrix: w.matrix,
})
const vLocalCalendar = d.shape({
  key: d.text,
  name: d.text,
  account: d.optional(d.nullable(d.text)),
})
const vLikelyCalendarMatchesInput = d.shape({
  local: d.arrayOf(vLocalCalendar),
})
const vCalendarMatch = d.shape({
  calendar: d.rowId,
  key: d.text,
  restore_from: d.optional(d.rowId),
})
const vLikelyCalendarMatchesOutput = d.shape({
  matches: d.arrayOf(vCalendarMatch),
})
const vCalendarLink = d.shape({
  calendar: d.rowId,
  key: w.nonempty,
})
const vListInput = d.shape({
  list: d.optional(d.nullable(d.rowId)),
})
const vListAdder = d.shape({
  person: d.nullable(d.rowId),
  screen: d.nullable(d.text),
  at: d.moment,
})
const vListItem = d.shape({
  id: d.rowId,
  text: d.text,
  ticked: d.flag,
  added: d.nullable(vListAdder),
})
const vListDetails = d.shape({
  id: d.rowId,
  name: d.text,
  icon: d.nullable(d.text),
  groceries: d.flag,
  made: d.flag,
  private: d.flag,
  to_get: d.arrayOf(vListItem),
  ticked: d.arrayOf(vListItem),
  chips: d.arrayOf(d.text),
  suggestions: d.arrayOf(d.text),
})
const vListOutput = d.shape({
  list: vListDetails,
})
const vListSummary = d.shape({
  id: d.rowId,
  name: d.text,
  icon: d.nullable(d.text),
  groceries: d.flag,
  made: d.flag,
  private: d.flag,
  to_get: d.natural,
  added_by: d.arrayOf(d.rowId),
})
const vListsOutput = d.shape({
  lists: d.arrayOf(vListSummary),
})
const vWebRestored = d.shape({
  added: d.natural,
})
const vWebBackupFile = d.shape({
  backup: backupBytes,
})
const vMarkGoneInput = d.shape({
  entity: d.rowId,
  on: d.optional(d.nullable(w.partial)),
  why: d.optional(d.nullable(d.text)),
})
const vMergePeople = d.shape({
  from: d.rowId,
  into: d.rowId,
})
const vPeopleMerged = d.shape({
  entry: d.nullable(d.rowId),
  repeated: d.optional(d.flag),
  id: vRowOrHome,
  merged_access: d.optional(d.revision),
})
const vWebConfirmMember = d.shape({
  name: d.text,
  tablet: d.optional(d.flag),
  computer: d.optional(d.flag),
  person: d.optional(d.rowId),
  person_later: d.optional(d.flag),
  shared: d.optional(d.flag),
  adult: d.optional(d.flag),
  own: d.optional(d.flag),
  id: d.rowId,
  confirmation: w.nonempty,
  matches: d.flag,
})
const vWebConfirmation = d.shape({
  id: d.rowId,
  confirmation: w.nonempty,
  matches: d.flag,
})
const vNearRefillStartDemoInput = d.shape({
  device: d.rowId,
  name: d.text,
})
const vWebNearby = d.shape({
  id: d.rowId,
  code: w.nonempty,
  matrix: w.matrix,
})
const vScanRequestFields = d.shape({
  id: d.rowId,
  matrix: d.optional(w.matrix),
  code: d.optional(w.nonempty),
})
const vScanRequest = w.select(vScanRequestFields, ['code', 'matrix'], false)
const vWebMatch = d.shape({
  id: d.rowId,
  name: d.text,
  sender: w.nonempty,
  receiver: w.nonempty,
})
const vNearStartDemoInput = d.shape({
  name: d.text,
})
const vNewRecoveryDemoOutput = d.shape({
  made: d.flag,
})
const vTodoInput = d.shape({
  todo: d.rowId,
})
const vWebReminderTime = d.shape({
  now: d.wallTime,
  hour: w.hour,
  minute: w.minute,
})
const vReminderReason = d.oneOf('starts_showing', 'due')
const vReminderItem = d.shape({
  id: w.nonempty,
  todo: d.rowId,
  revision: d.revision,
  repeats: d.flag,
  title: d.text,
  why: vReminderReason,
  due: d.fullDate,
  at: d.wallTime,
  time_zone: w.nonempty,
})
const vReminderPreview = d.shape({
  schedule: d.arrayOf(vReminderItem),
  cancel: d.arrayOf(w.nonempty),
})
const vWebReminderPreview = d.shape({
  plan: vReminderPreview,
})
const vOpenInput = d.shape({
  count: w.positive,
})
const vWebPair = d.shape({
  name: d.text,
  tablet: d.optional(d.flag),
  computer: d.optional(d.flag),
  person: d.optional(d.rowId),
  person_later: d.optional(d.flag),
  shared: d.optional(d.flag),
  adult: d.optional(d.flag),
  own: d.optional(d.flag),
  hub: d.optional(d.flag),
  without_copy: d.optional(d.flag),
})
const vReadPhotoCollection = d.shape({
  collection: d.rowId,
})
const vPhotoCollection = d.shape({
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
const vPhotoPick = d.shape({
  id: d.rowId,
  ref_key: d.text,
  source: d.text,
  file: d.nullable(d.rowId),
  caption: d.nullable(d.text),
  taken_on: d.nullable(w.partial),
  votes: d.natural,
  voters: d.arrayOf(d.rowId),
  added_by: d.nullable(d.rowId),
  added_at: d.nullable(d.text),
})
const vPhotoCollectionPage = d.shape({
  collection: vPhotoCollection,
  picks: d.arrayOf(vPhotoPick),
})
const vPhotoCollectionsFilter = d.shape({
  kind: d.optional(d.nullable(d.text)),
  year: d.optional(d.nullable(d.text)),
})
const vPhotoCollections = d.shape({
  collections: d.arrayOf(vPhotoCollection),
})
const vPlanAppliance = d.shape({
  entity: vNewEntity,
  with: d.optional(d.nullable(vAddedWith)),
  choices: vApplianceChoices,
})
const vCareState = d.oneOf(
  'planned',
  'off',
  'unanswered',
  'no_filter',
  'sealed',
  'no_tank',
  'unsupported',
)
const vApplianceTask = d.oneOf('air_filter', 'water_filter', 'batteries', 'alarm_test', 'flush')
const vCareReason = d.oneOf('estimate', 'unknown', 'due_soon', 'monthly_test')
const vPlannedReminder = d.shape({
  task: vApplianceTask,
  first_due: d.fullDate,
  every: d.cycle,
  reason: vCareReason,
})
const vAppliancePlan = d.shape({
  revision: d.revision,
  state: vCareState,
  tasks: d.arrayOf(vPlannedReminder),
})
const vPlanRegistration = d.shape({
  today: d.fullDate,
  expires: d.optional(d.nullable(w.partial)),
})
const vRegistrationMonth = d.shape({
  month: d.uint,
  first_year: d.uint,
})
const vRegistrationPlan = d.shape({
  due: d.nullable(d.fullDate),
  years: d.arrayOf(d.uint),
  months: d.arrayOf(vRegistrationMonth),
})
const vWebBackup = d.shape({
  position: d.optional(d.natural),
  ready: d.optional(d.nullable(d.flag)),
  at: d.moment,
  current: d.flag,
  maker_belongs: d.flag,
  signed: d.flag,
  size: d.natural,
})
const vWebRecover = d.shape({
  name: d.text,
  tablet: d.optional(d.flag),
  computer: d.optional(d.flag),
  person: d.optional(d.rowId),
  person_later: d.optional(d.flag),
  shared: d.optional(d.flag),
  adult: d.optional(d.flag),
  own: d.optional(d.flag),
  backup: d.optional(backupBytes),
})
const vRecoveryChangeSeenDemoOutput = d.shape({
  changed: d.flag,
})
const vWebCodeReason = d.shape({
  removed: d.flag,
  name: d.nullable(d.text),
})
const vWebCodeMade = d.shape({
  at: d.moment,
  by: d.nullable(d.text),
  person: d.nullable(d.text),
})
const vWebRecovery = d.shape({
  has_code: d.flag,
  backup_wanted: d.optional(d.flag),
  version: d.nullable(d.natural),
  kept: d.flag,
  pending: d.flag,
  waiting: d.flag,
  changed: d.flag,
  cause: d.nullable(vWebCodeReason),
  made: d.nullable(vWebCodeMade),
  backup: d.nullable(vWebBackup),
  daily: d.nullable(vWebBackup),
})
const vRecoveryShownDemoOutput = d.shape({
  kept: d.flag,
})
const vWebRemove = d.shape({
  device: d.rowId,
})
const vRemoveChoreInput = d.shape({
  chore: d.rowId,
  revision: d.optional(d.revision),
  by: d.optional(d.nullable(d.rowId)),
})
const vRemoveContact = d.shape({
  contact: d.rowId,
})
const vRemoveList = d.shape({
  list: d.rowId,
  by: d.optional(d.nullable(d.rowId)),
})
const vRemoveListItem = d.shape({
  item: d.rowId,
  by: d.optional(d.nullable(d.rowId)),
})
const vRemoveNoteInput = d.shape({
  note: d.rowId,
  revision: d.optional(d.nullable(d.revision)),
})
const vEventRef = d.shape({
  event: d.rowId,
  revision: d.optional(d.revision),
  code: d.optional(d.nullable(d.text)),
})
const vRemovePhotoCollection = d.shape({
  collection: d.rowId,
  revision: d.optional(d.revision),
})
const vRemovePhotoPick = d.shape({
  pick: d.rowId,
})
const vRemoveRewardInput = d.shape({
  reward: d.rowId,
  revision: d.optional(d.revision),
  by: d.optional(d.nullable(d.rowId)),
})
const vRemoveService = d.shape({
  service: d.rowId,
  revision: d.optional(d.revision),
})
const vServiceReceipt = d.shape({
  id: d.rowId,
  entry: d.nullable(d.rowId),
  repeated: d.optional(d.flag),
  edit_revision: d.optional(d.revision),
})
const vRemoveTodo = d.shape({
  todo: d.rowId,
  revision: d.optional(d.revision),
})
const vRowInput = d.shape({
  row: d.rowId,
})
const vRemovedIndexOutput = d.shape({
  lists: vPersonalLists,
})
const vRemovedPageOutput = d.shape({
  page: vPersonalPage,
})
const vRestockSupply = d.shape({
  entity: d.rowId,
  list: d.rowId,
  detail: w.nonempty,
  item: d.text,
})
const vSampleEdit = d.shape({
  title: d.text,
  starts: vEventStart,
  ends: vEventStart,
  all_day: d.flag,
  time_zone: w.nonempty,
  notes: d.optional(d.nullable(d.text)),
  place: d.optional(d.nullable(d.text)),
  repeats: d.optional(d.nullable(d.text)),
})
const vSaveExampleEventInput = d.shape({
  event: d.rowId,
  before: vExampleSource,
  remove: d.optional(d.flag),
  change: d.optional(vSampleEdit),
})
const vMatchedBy = d.oneOf('link', 'source', 'title_and_start', 'new')
const vEventMatch = d.shape({
  source_id: d.text,
  event: d.rowId,
  by: vMatchedBy,
  unknown_link: d.flag,
  foreign_link: d.flag,
})
const vSkipsWhy = d.oneOf(
  'empty_list',
  'start_not_in_pattern',
  'pattern_not_understood',
  'too_much_work',
)
const vSkipsNotJudged = d.shape({
  event: d.rowId,
  why: vSkipsWhy,
})
const vCalendarTaken = d.shape({
  calendar: d.nullable(d.rowId),
  new_calendar: d.flag,
  taken: d.flag,
  judged: d.flag,
  entries: d.arrayOf(d.rowId),
  events: d.arrayOf(vEventMatch),
  gone: d.arrayOf(d.rowId),
  repeated: d.flag,
  skips_not_judged: d.arrayOf(vSkipsNotJudged),
})
const vCreateList = d.shape({
  name: d.text,
  icon: d.optional(d.nullable(d.text)),
  private: d.flag,
})
const vUpdateList = d.shape({
  list: d.rowId,
  name: d.optional(d.nullable(d.text)),
  icon: d.optional(d.nullable(d.text)),
  private: d.optional(d.nullable(d.flag)),
})
const vListForm = d.variants('action', {
  create: vCreateList,
  change: vUpdateList,
})
const vSaveList = d.shape({
  form: vListForm,
})
const vServiceDraft = d.shape({
  id: d.optional(d.rowId),
  work: d.arrayOf(d.text),
  on: d.optional(d.nullable(w.partial)),
  odometer: d.optional(d.nullable(d.natural)),
  unit: d.optional(d.nullable(w.unit)),
  note: d.optional(d.nullable(d.text)),
  complete: d.optional(d.arrayOf(vServiceReminder)),
})
const vSaveService = d.shape({
  entity: d.rowId,
  service: vServiceDraft,
  revision: d.optional(d.revision),
  track_delivery: d.optional(d.flag),
})
const vScanInviteDemoInput = d.shape({
  matrix: w.matrix,
})
const vReviewService = d.shape({
  entity: d.rowId,
})
const vSavedVisit = d.shape({
  id: d.rowId,
  entry: d.rowId,
})
const vRecordedVisit = d.shape({
  entity: d.rowId,
  access_revision: d.revision,
  delivery: w.token,
  service: vServiceDraft,
  receipt: vSavedVisit,
})
const vSubmittedService = d.shape({
  work: d.arrayOf(d.text),
  on: d.optional(w.partial),
  odometer: d.optional(d.uint),
  unit: d.optional(d.text),
  note: d.optional(d.text),
  complete: d.arrayOf(vServiceReminder),
})
const vRefusedVisit = d.shape({
  entity: d.rowId,
  access_revision: d.revision,
  delivery: w.token,
  service: vSubmittedService,
  reason: w.nonempty,
})
const vSubmittedVisit = d.shape({
  entity: d.rowId,
  access_revision: d.revision,
  delivery: w.token,
  service: vSubmittedService,
})
const vPendingVisit = d.variants('state', {
  committed: vRecordedVisit,
  refused: vRefusedVisit,
  uncertain: vSubmittedVisit,
})
const vServiceDelivery = d.shape({
  pending: d.nullable(vPendingVisit),
})
const vSetCalendarWhoseInput = d.shape({
  calendar: d.rowId,
  whose: d.optional(d.nullable(d.rowId)),
})
const vUndoReceipt = d.shape({
  entry: d.nullable(d.rowId),
  repeated: d.optional(d.flag),
})
const vCardYearForm = d.shape({
  include: d.optional(d.nullable(d.flag)),
  sent_on: d.optional(d.nullable(d.fullDate)),
  received_on: d.optional(d.nullable(d.fullDate)),
  contact: d.rowId,
  year: d.text,
})
const vSetColourInput = d.shape({
  entity: d.rowId,
  colour: d.optional(d.nullable(d.text)),
  by: d.optional(d.nullable(d.rowId)),
})
const vSetContactTags = d.shape({
  contact: d.rowId,
  tags: d.arrayOf(d.text),
})
const vSetDetailInput = d.shape({
  entity: d.rowId,
  key: w.nonempty,
  value: d.optional(d.nullable(vStoredValue)),
})
const vPersonChoiceFields = d.shape({
  person: d.optional(d.rowId),
  name: d.optional(d.text),
  change: d.optional(d.flag),
  device_kind: d.optional(d.text),
})
const vPersonChoice = w.select(vPersonChoiceFields, ['person', 'name'], false)
const vPersonChosen = d.shape({
  entry: d.nullable(d.rowId),
  repeated: d.optional(d.flag),
  id: vRowOrHome,
  status: vWebStatus,
  existing: d.flag,
})
const vDeviceSettingsChange = d.shape({
  shared: d.optional(d.nullable(d.flag)),
  name: d.optional(d.nullable(d.text)),
  family_screen: d.optional(d.nullable(d.flag)),
  chores: d.optional(d.nullable(d.flag)),
  lists: d.optional(d.nullable(d.flag)),
  todos: d.optional(d.nullable(d.flag)),
  rests_after: d.optional(d.nullable(d.integer)),
  night_from: d.optional(d.nullable(d.integer)),
  night_to: d.optional(d.nullable(d.integer)),
  events_edit: d.optional(d.nullable(vScreenEditing)),
})
const vSetDeviceSettingsInput = d.shape({
  device: d.rowId,
  change: vDeviceSettingsChange,
  by: d.optional(d.nullable(d.rowId)),
})
const vSetEventNoteInput = d.shape({
  event: d.rowId,
  note: d.optional(d.nullable(d.text)),
  revision: d.optional(d.revision),
})
const vWebWhom = d.shape({
  event: d.rowId,
  for: d.optional(d.nullable(d.arrayOf(d.rowId))),
  revision: d.optional(d.revision),
  code: d.optional(d.text),
})
const vHouseholdChange = d.shape({
  name: d.optional(d.nullable(d.text)),
  time_zone: d.optional(d.nullable(d.text)),
  address: d.optional(d.nullable(d.text)),
  people_list: d.optional(d.nullable(d.text)),
  animals_list: d.optional(d.nullable(d.text)),
  vehicles_list: d.optional(d.nullable(d.text)),
  new_events_calendar: d.optional(d.nullable(d.rowId)),
  week_starts: d.optional(d.nullable(vWeekStart)),
  weather_place: d.optional(d.nullable(d.text)),
  weather_lat: d.optional(d.nullable(d.text)),
  weather_lon: d.optional(d.nullable(d.text)),
  weather_unit: d.optional(d.nullable(d.text)),
})
const vSetHousehold = d.shape({
  change: vHouseholdChange,
})
const vSetHouseholdAppInput = d.shape({
  app: w.nonempty,
  enabled: d.flag,
})
const vSetNewEventsCalendarInput = d.shape({
  calendar: d.optional(d.nullable(d.rowId)),
})
const vNodeSettingsChange = d.shape({
  node: d.optional(d.nullable(d.flag)),
  write_lists: d.optional(d.nullable(d.flag)),
  write_calendars: d.optional(d.nullable(d.flag)),
  write_todos: d.optional(d.nullable(d.flag)),
  write_home: d.optional(d.nullable(d.flag)),
})
const vSetNodeSettingsInput = d.shape({
  device: d.rowId,
  change: vNodeSettingsChange,
  by: d.optional(d.nullable(d.rowId)),
})
const vWebPhoto = d.shape({
  entity: d.rowId,
  jpeg: proof,
  revision: d.optional(d.revision),
})
const vPrivateTable = d.oneOf('todo', 'note', 'list')
const vSetPrivateInput = d.shape({
  table: vPrivateTable,
  row: d.rowId,
  private: d.flag,
  by: d.optional(d.nullable(d.rowId)),
})
const vSetScreenCalendarInput = d.shape({
  device: d.rowId,
  calendar: d.rowId,
  shown_as: d.optional(d.nullable(d.text)),
  by: d.optional(d.nullable(d.rowId)),
})
const vSetScreenCodeInput = d.shape({
  device: d.rowId,
  code: d.optional(d.nullable(d.text)),
  by: d.optional(d.nullable(d.rowId)),
})
const vSetShownAsInput = d.shape({
  key: d.text,
  shown_as: vShownAs,
})
const vWebTiming = d.shape({
  todo: d.rowId,
  timing: vTiming,
})
const vWidgetSize = d.oneOf('6x2', '12x1', '8x1', '6x1', '4x1', '3x1')
const vWidgetPlacement = d.shape({
  id: d.text,
  on: d.flag,
  variant: d.text,
  size: vWidgetSize,
})
const vTodayBoard = d.shape({
  preset: d.optional(d.nullable(d.text)),
  widgets: d.arrayOf(vWidgetPlacement),
})
const vSetTodayBoardInputFields = d.shape({
  device: d.optional(d.nullable(d.rowId)),
  board: d.optional(d.nullable(vTodayBoard)),
  preset: d.optional(d.nullable(d.text)),
  code: d.optional(d.nullable(d.text)),
  by: d.optional(d.nullable(d.rowId)),
})
const vSetTodayBoardInput = w.select(vSetTodayBoardInputFields, ['board', 'preset'], true)
const vSetTodoAboutInput = d.shape({
  todo: d.rowId,
  about: d.arrayOf(d.rowId),
})
const vReminder = d.shape({
  revision: d.revision,
  due: d.fullDate,
  time_zone: w.nonempty,
})
const vSkipTodo = d.shape({
  todo: d.rowId,
  on: d.fullDate,
  reminder: d.optional(vReminder),
})
const vCompletedTodo = d.shape({
  entry: d.nullable(d.rowId),
  repeated: d.optional(d.flag),
  id: vRowOrHome,
  next: vDueTodo,
  tick: d.optional(d.rowId),
})
const vWebStart = d.shape({
  name: d.text,
  tablet: d.optional(d.flag),
  computer: d.optional(d.flag),
  label: d.text,
  household: d.text,
  zone: d.text,
  week: d.text,
  setup_children: d.optional(d.flag),
})
const vWebSync = d.shape({
  after_edit: d.optional(d.flag),
})
const vSyncJoining = d.shape({
  number: d.natural,
  device: d.rowId,
  adult: d.flag,
})
const vSyncMember = d.shape({
  number: d.natural,
  device: d.rowId,
})
const vSyncNumber = d.shape({
  number: d.natural,
})
const vSyncRejected = d.shape({
  number: d.natural,
  why: d.text,
})
const vSyncRejectedBundle = d.shape({
  number: d.natural,
  device: d.rowId,
  why: d.text,
})
const vSyncGap = d.shape({
  expected: d.natural,
  got: d.natural,
})
const vSyncMissing = d.shape({
  device: d.rowId,
  in_order: d.natural,
  highest: d.natural,
})
const vSyncConflict = d.shape({
  first: d.natural,
  last: d.natural,
})
const vSyncWhy = d.shape({
  why: d.text,
})
const vSyncIgnored = d.shape({
  entry: d.rowId,
  device: d.rowId,
})
const vSyncEntry = d.shape({
  entry: d.rowId,
})
const vSyncBehind = d.shape({
  held_after: d.natural,
})
const vSyncLoaded = d.shape({
  position: d.natural,
  made_by: d.rowId,
})
const vSyncShort = d.shape({
  position: d.natural,
  last: d.natural,
})
const vSyncLimit = d.shape({
  limit: d.natural,
})
const vSyncCopyRefused = d.shape({
  why: d.text,
  count: d.natural,
})
const vSyncCarriedOn = d.shape({
  held_after: d.natural,
  missing: d.natural,
})
const vSyncClaim = d.shape({
  held_after: d.natural,
  last: d.natural,
})
const vMailboxFailure = d.shape({
  error: w.nonempty,
  message: d.optional(d.text),
  mailbox_time: d.optional(d.moment),
  current: d.optional(d.natural),
  limit: d.optional(d.natural),
  last_stored: d.optional(d.natural),
  retry_after: d.optional(d.moment),
  held_after: d.optional(d.natural),
  last: d.optional(d.natural),
  path: d.optional(d.text),
  min_version: d.optional(d.text),
  retry_after_secs: d.optional(d.natural),
})
const vSyncQueue = d.shape({
  request: w.nonempty,
  error: vMailboxFailure,
})
const vSyncAnswer = d.shape({
  device: d.rowId,
})
const vSyncOther = d.shape({
  what: d.text,
})
const vSyncNotice = d.variants('type', {
  joined: vSyncJoining,
  removed: vSyncMember,
  recovery_changed: vSyncNumber,
  this_device_removed: vSyncNumber,
  membership_rejected: vSyncRejected,
  bundle_rejected: vSyncRejectedBundle,
  gap: vSyncGap,
  missing: vSyncMissing,
  key_unreadable: vSyncNumber,
  list_mismatch: vNoFields,
  different_bundle: vSyncConflict,
  recovery_refused: vSyncWhy,
  refused_as_not_a_member: vNoFields,
  entry_ignored: vSyncIgnored,
  entry_held: vSyncEntry,
  own_entry_displaced: vSyncEntry,
  too_far_behind: vSyncBehind,
  copy_loaded: vSyncLoaded,
  short_collect: vSyncShort,
  copy_too_large: vSyncLimit,
  recovery_words_changed: vNoFields,
  backup_wanted: vNoFields,
  wake_refused: vNoFields,
  copy_refused: vSyncCopyRefused,
  carried_on: vSyncCarriedOn,
  bad_held_claim: vSyncClaim,
  queue_refused: vSyncQueue,
  copy_answered: vSyncAnswer,
  other: vSyncOther,
})
const vFailure = d.shape({
  ok: w.no,
  error: w.nonempty,
  message: d.text,
  detail: d.optional(d.nullable(w.diagnostic)),
})
const vWaitUntil = d.shape({
  until: d.moment,
})
const vMaintenanceWait = d.shape({
  retry_after_secs: d.nullable(d.natural),
})
const vSyncStop = d.variants('reason', {
  offline: vNoFields,
  no_answer: vNoFields,
  wait_until: vWaitUntil,
  removed: vNoFields,
  not_a_member: vNoFields,
  gap: vNoFields,
  more_to_do: vNoFields,
  recovery_refused: vNoFields,
  stale_requests: vNoFields,
  waiting_for_copy: vNoFields,
  upgrade_required: vNoFields,
  maintenance: vMaintenanceWait,
  household_gone: vNoFields,
  unreadable_response: vNoFields,
  other: vSyncOther,
})
const vFileDirection = d.oneOf('send', 'fetch')
const vDeviceProblem = d.shape({
  index: d.natural,
  failure: d.optional(vFailure),
  stop: d.optional(vSyncStop),
  files: d.optional(vFileDirection),
  waiting: d.optional(d.natural),
  problem: d.optional(d.nullable(d.text)),
})
const vWebSyncReport = d.shape({
  events: d.arrayOf(vSyncNotice),
  stopped: d.arrayOf(vDeviceProblem),
})
const vSyncLocalOutput = d.shape({
  events: d.arrayOf(vSyncNotice),
  stop: d.nullable(vSyncStop),
})
const vTakeBackStar = d.shape({
  tick: d.rowId,
  entry: d.optional(d.rowId),
  code: d.optional(d.nullable(d.text)),
  by: d.optional(d.nullable(d.rowId)),
})
const vTakeBackTickInput = d.shape({
  tick: d.rowId,
})
const vReadCalendar = d.shape({
  key: d.text,
  id: d.optional(d.nullable(d.text)),
  name: d.text,
  colour: d.optional(d.nullable(d.text)),
  account: d.optional(d.nullable(d.text)),
  confirmed_new: d.optional(d.flag),
})
const vReadPart = d.shape({
  pass: d.text,
  last: d.flag,
})
const vReadOccurrence = d.shape({
  original_start: vEventStart,
  skipped: d.optional(d.flag),
  starts: d.optional(d.nullable(vEventStart)),
  ends: d.optional(d.nullable(vEventStart)),
  title: d.optional(d.nullable(d.text)),
  place: d.optional(d.nullable(d.text)),
  notes: d.optional(d.nullable(d.text)),
})
const vReadEvent = d.shape({
  source_id: d.text,
  link: d.optional(d.nullable(d.text)),
  title: d.optional(d.nullable(d.text)),
  starts: vEventStart,
  ends: vEventStart,
  starts_at: d.moment,
  ends_at: d.moment,
  all_day: d.flag,
  time_zone: d.optional(d.nullable(d.text)),
  repeats: d.optional(d.nullable(d.text)),
  place: d.optional(d.nullable(d.text)),
  notes: d.optional(d.nullable(d.text)),
  cancelled: d.optional(d.flag),
  changed_at: d.optional(d.nullable(d.moment)),
  occurrences: d.optional(d.arrayOf(vReadOccurrence)),
  occurrence_starts: d.optional(d.nullable(d.arrayOf(d.moment))),
})
const vCalendarReading = d.shape({
  calendar: vReadCalendar,
  from: d.fullDate,
  to: d.fullDate,
  permission: d.flag,
  finished: d.flag,
  from_at: d.moment,
  to_at: d.moment,
  part: d.optional(d.nullable(vReadPart)),
  events: d.optional(d.arrayOf(vReadEvent)),
})
const vTakeCalendarReadingInput = d.shape({
  reading: vCalendarReading,
})
const vTakeOverCalendarInput = d.shape({
  calendar: d.rowId,
  key: d.text,
  restore_from: d.optional(d.rowId),
})
const vTickTodo = d.shape({
  todo: d.rowId,
  on: d.optional(d.nullable(d.fullDate)),
  done_by: d.optional(d.nullable(d.rowId)),
  reminder: d.optional(vReminder),
})
const vTickChore = d.shape({
  chore: d.rowId,
  child: d.rowId,
  on: d.fullDate,
  revision: d.optional(d.revision),
  by: d.optional(d.nullable(d.rowId)),
})
const vTickListItem = d.shape({
  item: d.rowId,
  ticked: d.optional(d.flag),
  by: d.optional(d.nullable(d.rowId)),
})
const vTieAppointmentInput = d.shape({
  todo: d.rowId,
  event: d.optional(d.nullable(d.rowId)),
  revision: d.optional(d.revision),
  starts: d.optional(vEventStart),
})
const vTodayInput = d.shape({
  today: d.fullDate,
  everyone: d.optional(d.flag),
})
const vTodayBoardInput = d.shape({
  device: d.optional(d.nullable(d.rowId)),
})
const vPresetSpec = d.shape({
  id: d.text,
  label: d.text,
  description: d.text,
})
const vSizeOption = d.shape({
  size: vWidgetSize,
  label: d.text,
})
const vWidgetSpec = d.shape({
  id: d.text,
  name: d.text,
  app: d.nullable(d.text),
  variants: d.arrayOf(vVariantOption),
  sizes: d.arrayOf(vSizeOption),
})
const vResolvedTodayBoard = d.shape({
  device: d.rowId,
  customized: d.flag,
  preset: d.nullable(d.text),
  widgets: d.arrayOf(vWidgetPlacement),
  presets: d.arrayOf(vPresetSpec),
  catalog: d.arrayOf(vWidgetSpec),
})
const vTodayBoardOutput = d.shape({
  board: vResolvedTodayBoard,
})
const vReadTask = d.shape({
  todo: d.rowId,
  today: d.fullDate,
  reminder: d.optional(vReminder),
})
const vTodoTick = d.shape({
  id: d.rowId,
  on: d.fullDate,
  by: d.nullable(d.rowId),
  skipped: d.flag,
})
const vTaskDetail = d.shape({
  edit_revision: d.revision,
  id: d.rowId,
  title: d.text,
  note: d.nullable(d.text),
  who: d.nullable(d.rowId),
  status: d.nullable(d.text),
  shows_before: d.nullable(d.cycle),
  private: d.flag,
  gone: d.flag,
  timing: vTiming,
  appointment: d.nullable(d.rowId),
  about: d.arrayOf(d.rowId),
  added_by: d.nullable(d.rowId),
  ticks: d.arrayOf(vTodoTick),
  due: d.nullable(vDueTodo),
})
const vTodoOutput = d.shape({
  todo: vTaskDetail,
})
const vTogglePhotoVote = d.shape({
  pick: d.rowId,
  on: d.optional(d.nullable(d.flag)),
})
const vPhotoVoted = d.shape({
  entry: d.nullable(d.rowId),
  repeated: d.optional(d.flag),
  id: vRowOrHome,
  voted: d.flag,
})
const vUndo = d.shape({
  entry: d.rowId,
})
const vUndone = d.shape({
  entry: d.rowId,
  undoes: d.rowId,
  repeated: d.optional(d.flag),
})
const vUndoOnScreen = d.shape({
  entry: d.rowId,
})
const vCalendarRef = d.shape({
  calendar: d.rowId,
})
const vWhoSetInput = d.shape({
  table: d.text,
  row: vRowOrHome,
  column: d.text,
})
const vHowSet = d.oneOf('person', 'calendar', 'rule', 'other')
const vSetBy = d.shape({
  by: d.nullable(vWhom),
  how: vHowSet,
  actor: d.nullable(d.text),
  at: d.moment,
  on: d.nullable(d.fullDate),
  entry: d.rowId,
})
const vWhoSetOutput = d.shape({
  set_by: d.nullable(vSetBy),
})

export const wire = {
  accept_invite_demo: { args: vWebAdmission, reply: vWebStatus },
  acknowledge_service: { args: vAcknowledgeService, reply: vServiceAcknowledged },
  add_chore: { args: vAddChoreInput, reply: vDone },
  add_contact: { args: vAddContact, reply: vAddedContact },
  add_entity: { args: vAddEntity, reply: vDone },
  add_event: { args: vEventCreation, reply: vEventAdded },
  add_list: { args: vAddListInput, reply: vDone },
  add_list_items: { args: vListAddition, reply: vDone },
  add_note: { args: vAddNoteInput, reply: vDone },
  add_other_name: { args: vAddOtherNameInput, reply: vDone },
  add_photo_collection: { args: vAddPhotoCollection, reply: vAddedPhotoCollection },
  add_photo_pick: { args: vWebPhotoPick, reply: vAddedPhotoPick },
  add_reward: { args: vAddRewardInput, reply: vDone },
  add_todo: { args: vNewTodo, reply: vAddedTodo },
  add_use: { args: vAddUseInput, reply: vDone },
  add_uses: { args: vAddUses, reply: vDone },
  agenda: { args: vAgendaRequest, reply: vAgenda },
  answer_question: { args: vAnswerQuestion, reply: vDone },
  group: { args: vApplyEditsInput, reply: vGroupReceipt },
  ask_answer: { args: vWebAnswer, reply: vAnswered },
  ask_begin: { args: vAskBeginInput, reply: vAskBeginOutput },
  ask_chat: { args: vReadChat, reply: vWebChat },
  ask_chats: { args: vNoFields, reply: vAskChatsOutput },
  ask_confirm_proposal: { args: vReviewCard, reply: vCardSave },
  ask_delete_chat: { args: vReadChat, reply: vNoFields },
  ask_describe: { args: vAskDescribeInput, reply: vWebDescription },
  ask_dismiss_proposal: { args: vCardTarget, reply: vCardReply },
  ask_policy: { args: vNoFields, reply: vKeptPolicy },
  ask_set_policy: { args: vAskSetPolicyInput, reply: vKeptPolicy },
  ask_stop: { args: vTurnInput, reply: vStoppedAnswer },
  ask_tool: { args: vWebTurn, reply: vToolResult },
  ask_undo_proposal: { args: vCardTarget, reply: vCardUndo },
  backup_daily_demo: { args: vNoFields, reply: vPreparedBackup },
  backup_demo: { args: vNoFields, reply: vPreparedBackup },
  bring_back: { args: vEntityInput, reply: vDone },
  calendar_writes: { args: vNoFields, reply: vCalendarWritesOutput },
  calendars: { args: vNoFields, reply: vCalendarsOutput },
  carry_on_without_copy: { args: vNoFields, reply: vWebStatus },
  change_chore: { args: vChangeChoreInput, reply: vDone },
  change_contact: { args: vChangeContact, reply: vDone },
  change_entity: { args: vChangeEntityInput, reply: vDone },
  change_list: { args: vChangeListInput, reply: vDone },
  change_note: { args: vChangeNoteInput, reply: vDone },
  change_own_event: { args: vEditEvent, reply: vDone },
  change_photo_collection: { args: vChangePhotoCollection, reply: vDone },
  change_reward: { args: vChangeRewardInput, reply: vDone },
  change_todo: { args: vChangeTodo, reply: vDone },
  check_screen_code: { args: vCheckScreenCodeInput, reply: vCheckScreenCodeOutput },
  choices: { args: vChoicesInput, reply: vChoices },
  chores: { args: vChoresInput, reply: vChoresOutput },
  clear_ticked: { args: vClearTicked, reply: vDone },
  contact_get: { args: vContactGet, reply: vContact },
  contacts_export_csv: { args: vCsvExport, reply: vCsvExported },
  contacts_import_csv: { args: vCsvImport, reply: vCsvImported },
  contacts_list: { args: vContactsFilter, reply: vContacts },
  contacts_preview_csv: { args: vCsvImport, reply: vCsvPreview },
  delete_entity: { args: vEntityInput, reply: vDone },
  details_for: { args: vDetailsFor, reply: vDetailFields },
  device_settings: { args: vDeviceSettingsInput, reply: vDeviceSettingsOutput },
  devices: { args: vNoFields, reply: vDevicesOutput },
  due: { args: vDueInput, reply: vDueRows },
  edit_entity: { args: vEditEntity, reply: vDone },
  edit_list_item: { args: vEditListItem, reply: vDone },
  entity_page: { args: vEntityPageRequest, reply: vEntityPage },
  event: { args: vOccurrenceInput, reply: vEventOutput },
  event_todos: { args: vEventTasks, reply: vEventTodosOutput },
  event_written: { args: vEventWrittenInput, reply: vEventWrittenOutput },
  events: { args: vNoFields, reply: vEventsOutput },
  example_event: { args: vExampleEventInput, reply: vExampleEventOutput },
  export_backup_demo: { args: vNoFields, reply: vExportedBackup },
  find: { args: vFindInput, reply: vFindOutput },
  forget_removed: { args: vForgetRemovedInput, reply: vWebStatus },
  give_reward: { args: vGiveReward, reply: vDone },
  gone_reasons: { args: vGoneReasonsInput, reply: vGoneReasonsOutput },
  guided_questions: { args: vReadQuestions, reply: vGuidedQuestions },
  history: { args: vHistoryInput, reply: vHistoryOutput },
  home_lists: { args: vNoFields, reply: vHomeListsOutput },
  household: { args: vNoFields, reply: vHouseholdViewReply },
  hub_ask_demo: { args: vWebHubTurn, reply: vHubToolReply },
  hub_asset_demo: { args: vWebAsset, reply: vPictureBytes },
  hub_frame_demo: { args: vWebFrame, reply: vFrameReply },
  hub_library_demo: { args: vWebLibrary, reply: vLibraryReply },
  inspect_invite_demo: { args: vIdentityRef, reply: vScannedInvite },
  issue_invite_demo: { args: vIssueInviteDemoInput, reply: vWebInvite },
  likely_calendar_matches: { args: vLikelyCalendarMatchesInput, reply: vLikelyCalendarMatchesOutput },
  link_local_calendar: { args: vCalendarLink, reply: vCalendarLink },
  list: { args: vListInput, reply: vListOutput },
  lists: { args: vNoFields, reply: vListsOutput },
  load_daily_demo: { args: vNoFields, reply: vWebRestored },
  load_demo: { args: vNoFields, reply: vWebRestored },
  load_file_demo: { args: vWebBackupFile, reply: vWebRestored },
  mark_gone: { args: vMarkGoneInput, reply: vDone },
  merge_people: { args: vMergePeople, reply: vPeopleMerged },
  near_cancel_demo: { args: vIdentityRef, reply: vNoFields },
  near_confirm_demo: { args: vWebConfirmMember, reply: vWebStatus },
  near_refill_confirm_demo: { args: vWebConfirmation, reply: vWebStatus },
  near_refill_start_demo: { args: vNearRefillStartDemoInput, reply: vWebNearby },
  near_scan_demo: { args: vScanRequest, reply: vWebMatch },
  near_start_demo: { args: vNearStartDemoInput, reply: vWebNearby },
  new_recovery_demo: { args: vNoFields, reply: vNewRecoveryDemoOutput },
  not_needed: { args: vTodoInput, reply: vDone },
  notification_plan: { args: vWebReminderTime, reply: vWebReminderPreview },
  open: { args: vOpenInput, reply: vNoFields },
  pair: { args: vWebPair, reply: vWebStatus },
  photo_collection: { args: vReadPhotoCollection, reply: vPhotoCollectionPage },
  photo_collections: { args: vPhotoCollectionsFilter, reply: vPhotoCollections },
  plan_appliance: { args: vPlanAppliance, reply: vAppliancePlan },
  plan_registration: { args: vPlanRegistration, reply: vRegistrationPlan },
  preview_backup_demo: { args: vWebBackupFile, reply: vWebBackup },
  recover_demo: { args: vWebRecover, reply: vWebStatus },
  recovery_change_seen_demo: { args: vNoFields, reply: vRecoveryChangeSeenDemoOutput },
  recovery_info: { args: vNoFields, reply: vWebRecovery },
  recovery_shown_demo: { args: vNoFields, reply: vRecoveryShownDemoOutput },
  remove: { args: vWebRemove, reply: vWebStatus },
  remove_chore: { args: vRemoveChoreInput, reply: vDone },
  remove_contact: { args: vRemoveContact, reply: vDone },
  remove_list: { args: vRemoveList, reply: vDone },
  remove_list_item: { args: vRemoveListItem, reply: vDone },
  remove_note: { args: vRemoveNoteInput, reply: vDone },
  remove_own_event: { args: vEventRef, reply: vDone },
  remove_photo_collection: { args: vRemovePhotoCollection, reply: vDone },
  remove_photo_pick: { args: vRemovePhotoPick, reply: vDone },
  remove_reward: { args: vRemoveRewardInput, reply: vDone },
  remove_service: { args: vRemoveService, reply: vServiceReceipt },
  remove_todo: { args: vRemoveTodo, reply: vDone },
  remove_use: { args: vRowInput, reply: vDone },
  removed_index: { args: vNoFields, reply: vRemovedIndexOutput },
  removed_page: { args: vEntityPageRequest, reply: vRemovedPageOutput },
  reopen: { args: vTodoInput, reply: vDone },
  restock_supply: { args: vRestockSupply, reply: vDone },
  save_example_event: { args: vSaveExampleEventInput, reply: vCalendarTaken },
  save_list: { args: vSaveList, reply: vDone },
  save_service: { args: vSaveService, reply: vServiceReceipt },
  scan_invite_demo: { args: vScanInviteDemoInput, reply: vScannedInvite },
  service_delivery: { args: vReviewService, reply: vServiceDelivery },
  set_calendar_whose: { args: vSetCalendarWhoseInput, reply: vUndoReceipt },
  set_card_year: { args: vCardYearForm, reply: vDone },
  set_colour: { args: vSetColourInput, reply: vDone },
  set_contact_tags: { args: vSetContactTags, reply: vDone },
  set_detail: { args: vSetDetailInput, reply: vDone },
  set_device_person: { args: vPersonChoice, reply: vPersonChosen },
  set_device_settings: { args: vSetDeviceSettingsInput, reply: vDone },
  set_event_note: { args: vSetEventNoteInput, reply: vDone },
  set_event_whom: { args: vWebWhom, reply: vDone },
  set_household: { args: vSetHousehold, reply: vDone },
  set_household_app: { args: vSetHouseholdAppInput, reply: vDone },
  set_new_events_calendar: { args: vSetNewEventsCalendarInput, reply: vUndoReceipt },
  set_node_settings: { args: vSetNodeSettingsInput, reply: vDone },
  set_photo: { args: vWebPhoto, reply: vDone },
  set_private: { args: vSetPrivateInput, reply: vDone },
  set_screen_calendar: { args: vSetScreenCalendarInput, reply: vDone },
  set_screen_code: { args: vSetScreenCodeInput, reply: vDone },
  set_shown_as: { args: vSetShownAsInput, reply: vUndoReceipt },
  set_timing: { args: vWebTiming, reply: vDone },
  set_today_board: { args: vSetTodayBoardInput, reply: vDone },
  set_todo_about: { args: vSetTodoAboutInput, reply: vDone },
  skip: { args: vSkipTodo, reply: vCompletedTodo },
  start: { args: vWebStart, reply: vWebStatus },
  status: { args: vNoFields, reply: vWebStatus },
  sync: { args: vWebSync, reply: vWebSyncReport },
  sync_local: { args: vNoFields, reply: vSyncLocalOutput },
  take_back_star: { args: vTakeBackStar, reply: vDone },
  take_back_tick: { args: vTakeBackTickInput, reply: vDone },
  take_calendar_reading: { args: vTakeCalendarReadingInput, reply: vCalendarTaken },
  take_over_calendar: { args: vTakeOverCalendarInput, reply: vUndoReceipt },
  tick: { args: vTickTodo, reply: vCompletedTodo },
  tick_chore: { args: vTickChore, reply: vDone },
  tick_list_item: { args: vTickListItem, reply: vDone },
  tie_appointment: { args: vTieAppointmentInput, reply: vDone },
  today: { args: vTodayInput, reply: vDueRows },
  today_board: { args: vTodayBoardInput, reply: vTodayBoardOutput },
  todo: { args: vReadTask, reply: vTodoOutput },
  toggle_photo_vote: { args: vTogglePhotoVote, reply: vPhotoVoted },
  undo: { args: vUndo, reply: vUndone },
  undo_on_screen: { args: vUndoOnScreen, reply: vDone },
  unlink_local_calendar: { args: vCalendarRef, reply: vCalendarRef },
  who_set: { args: vWhoSetInput, reply: vWhoSetOutput },
}

export type WireKey = keyof typeof wire
export type WireInput<K extends WireKey> = d.Checked<(typeof wire)[K]['args']>
export type WireReply<K extends WireKey> = d.Checked<(typeof wire)[K]['reply']>
