import type { Call, Read, Write } from '../ui/contracts'

declare const call: Call
declare const read: Read
declare const write: Write
const device = read('status').device
const pick = read('list').list.to_get[0]
write('add_list_items', { text: pick.text })
write('set_screen_code', { device, code: null })
call('sync')
call('list', {}, 1)
// @ts-expect-error misspelled operation
call('devcie_settings')
// @ts-expect-error a read cannot mutate the household
read('clear_ticked', { list: 'no' })
// @ts-expect-error a status read does not schedule sync
write('status')
// @ts-expect-error a tick must identify the item
write('tick_list_item')
// @ts-expect-error incomplete batch
write('add_list_items', { list: 'no' })
// @ts-expect-error a person can be new or existing
call('set_device_person', { name: 'Sam', person: '1' })
// @ts-expect-error clearing needs an explicit target and value
write('set_screen_code', { device })
// @ts-expect-error forgetting requires an affirmative confirmation
write('forget_removed', { confirmed: false })
// @ts-expect-error the returned projection has no household ID
read('status').household
// @ts-expect-error an action cannot claim a role in an invitation
write('accept_invite_demo', { name: 'Sam', id: 'x', adult: true })
// @ts-expect-error approval requires both the code and a match
write('near_refill_confirm_demo', { id: '1', confirmation: '1234' })
// @ts-expect-error an export is binary
call('export_backup_demo').backup.trim()

// @ts-expect-error a hub display requires a chosen photo and collection or album
read('hub_frame_demo', { read: 'display', device, mode: 'example', today: '2026-12-14' })
// @ts-expect-error a personal search is not a Frame request
read('hub_frame_demo', { read: 'search', device, mode: 'example', today: '2026-12-14' })
// @ts-expect-error a view cannot name a file inside WASI
write('set_photo', { entity: 'Sam', path: 'selected.jpg' })
// @ts-expect-error mapping names a header, or null to skip the field
write('contacts_import_csv', { csv: '', mapping: { label: false } })
// @ts-expect-error a relative task needs a target
write('set_timing', { todo: 'id', timing: { way: 'before_event', days_before: 2 } })
// @ts-expect-error personal fields cannot be supplied for a vehicle
write('add_entity', { entity: { name: 'Car', fields: { type: 'vehicle', birthday: '1998' } } })
// @ts-expect-error a reviewed note must carry its revision
write('remove_note', { note: 'id' })
// @ts-expect-error a page edit must carry its reviewed revision
write('edit_entity', { entity: 'id', edit: { change: { name: 'Riveras' } } })
// @ts-expect-error names are a list, not a joined label
write('answer_question', { question: 'pets', answer: { answer: 'names', names: 'Biscuit' } })

read('ask_describe', { today: '2026-12-14' }).tools[0].function.name
// @ts-expect-error tool arguments are structured, never text from the model
write('ask_tool', { chat: 'a', today: '2026-12-14', name: 'lists', arguments: '{}' })
// @ts-expect-error confirmation must target a proposal in a particular message
write('ask_confirm_proposal', { chat: 'a', today: '2026-12-14', proposal: 'id' })
const target = { chat: 'a', message: 'b', proposal: 'id', today: '2026-12-14' }
write('ask_confirm_proposal', { ...target, edit: { items: ['Cereal'] } })?.done.entry
// @ts-expect-error the editor cannot redirect an item to another list
write('ask_confirm_proposal', { ...target, edit: { list_id: 'other' } })
// @ts-expect-error the normalized change takes item names, not the editor's string
write('ask_confirm_proposal', { ...target, edit: { items: 'Cereal' } })
// @ts-expect-error a cancelled turn cannot be a read
read('ask_stop', { chat: 'a' })

write('group', {
  actions: [
    ['add_list', { name: 'Jobs' }],
    ['set_private', { table: 'list', private: true }, 'row'],
  ],
})
// @ts-expect-error adding an entity requires an entity payload
write('group', { actions: [['add_entity', {}]] })
// @ts-expect-error an event link cannot target a photo
write('group', { actions: [['set_photo', { jpeg: new Uint8Array() }, 'event']] })
// @ts-expect-error a sync is a distinct operation, never a form edit
write('group', { actions: [['sync', {}]] })
// @ts-expect-error a private change without a link needs an explicit row
write('group', { actions: [['set_private', { table: 'list', private: true }]] })
write('set_household_app', { app: 'lists', enabled: false })
// @ts-expect-error only known household apps can be toggled
write('set_household_app', { app: 'packing', enabled: true })

write('set_household', { change: { weather_place: null, week_starts: 'monday' } })
// @ts-expect-error household edits must include a patch
write('set_household', {})
// @ts-expect-error coordinates use coarse decimal strings
write('set_household', { change: { weather_lat: 41.88 } })
// @ts-expect-error a misspelled household field must not disappear
write('set_household', { change: { weather_units: 'c' } })

const details = read('details_for', { type: 'appliance', kind: 'fridge' }).details
const partner = write(
  'add_entity',
  { entity: { name: 'River Clinic', fields: { type: 'provider', does: 'vet' } } },
  false,
)
if (partner) write('add_uses', { provider: partner.id, entities: [null], job: 'vet' })
// @ts-expect-error the job is required even for a single link
write('add_uses', { provider: device, entities: [null] })
// @ts-expect-error kind does not select the entity type
read('details_for', { kind: 'fridge' })
// @ts-expect-error names need a typed entity
write('add_entity', { name: details[0].label })

const guided = read('guided_questions', { limit: 20 }).questions[0]
write('answer_question', {
  question: guided.id,
  revision: guided.revision,
  answer: { answer: 'provider', name: 'River Clinic', for_whom: guided.subjects.map((s) => s.id) },
})
// @ts-expect-error Not sure never answers on behalf of the household
write('answer_question', { question: guided.id, answer: { answer: 'dismiss' } })
// @ts-expect-error provider choices are row IDs
write('answer_question', { question: guided.id, answer: { answer: 'provider', for_whom: [false] } })
