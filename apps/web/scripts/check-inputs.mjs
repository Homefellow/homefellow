// Malformed browser data should never start a fresh copy in place of the
// saved device, change which person is joining or grant a capability.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { build } from 'esbuild'

await build({
  entryPoints: [
    'ui/client.ts',
    'ui/navigation.ts',
    'ui/appAccess.ts',
    'ui/backupActions.ts',
    'ui/householdActions.ts',
    'ui/additionActions.ts',
    'ui/additionDraft.ts',
    'ui/entry.ts',
    'ui/applianceCare.ts',
    'ui/equipmentCatalog.ts',
    'ui/factValues.ts',
    'ui/pageEdits.ts',
    'ui/undoActions.ts',
    'ui/contracts/edits.ts',
    'ui/questionActions.ts',
    'ui/householdRules.ts',
    'ui/listActions.ts',
    'ui/listTerms.ts',
    'ui/contactActions.ts',
    'ui/photoActions.ts',
    'ui/groupDelivery.ts',
    'ui/contactImport.ts',
    'ui/todoActions.ts',
    'ui/eventActions.ts',
    'ui/calendarSource.ts',
    'ui/hubBrowser.ts',
    'ui/ask/review.ts',
    'ui/contracts/ask.ts',
    'ui/destinations.ts',
    'ui/sheets.ts',
    'ui/inviteLink.ts',
    'ui/contracts/index.ts',
    'ui/contracts/operations.ts',
    'ui/contracts/wire.ts',
    'ui/riveras.ts',
    'ui/contracts/storage.ts',
    'ui/contracts/preferences.ts',
    'ui/contracts/inference.ts',
    'ui/contracts/limits.ts',
  ],
  bundle: true,
  outdir: '.build/inputs',
  format: 'esm',
})
{
  const { brandsFor, decodeVIN, exampleModel, extraModels, yearsFor, vehicleBody } =
    await import('../.build/inputs/equipmentCatalog.js')
  assert.deepEqual(decodeVIN('5fn yf6h5 9kb047312', 2026), {
    vin: '5FNYF6H59KB047312',
    year: 2019,
    make: 'Honda',
  })
  assert.equal(decodeVIN('1HGCM82633A004352', 2026)?.year, 2003)
  assert.equal(decodeVIN('5FNYF6H50KB047312', 2026), undefined)
  assert.equal(exampleModel('5FNYF6H59KB047312', 'Honda')?.name, 'Pilot')
  assert.equal(exampleModel('5FNYF6H59KB047312', 'Other'), undefined)
  assert.equal(exampleModel('5FNYF6H50KB047312', 'Honda'), undefined)
  assert.deepEqual(extraModels('Honda', 'Honda PILOT\nHonda Extra\nOther Model\nHonda EXTRA'), ['Extra'])
  assert.equal(yearsFor({ kind: 'car', make: 'Honda', model: 'Pilot' }, 2020)[0], 2021)
  assert.ok(brandsFor('furnace').includes('Carrier'))
  assert.deepEqual(brandsFor('constructor'), [])
  assert.equal(vehicleBody({ kind: 'constructor' }), 'other')
  console.log('PASS offline vehicle and brand choices, validated VIN, local example scope')
}
const limits = await import('../.build/inputs/contracts/limits.js')
assert.equal(limits.maxSafeInteger, Number.MAX_SAFE_INTEGER)
const storage = await import('../.build/inputs/contracts/storage.js')
const { setupDraft, joinDraft, preference } = await import('../.build/inputs/contracts/preferences.js')
const { open } = await import('../.build/inputs/client.js')
const module = await WebAssembly.compile(readFileSync('.build/core.wasm'))
const now = Date.parse('2026-12-14T18:58:00Z')
const core = await open(undefined, module, now)
core.call('start', {
  name: 'Sam',
  household: 'The Riveras',
  label: 'Phone',
  zone: 'Europe/London',
  week: 'monday',
})
const snapshot = core.snapshot()
const status = core.call('status')
const bytes = new Uint8Array(3)
assert(storage.savedHousehold({ version: 'old', image: snapshot }))
assert(storage.savedHousehold({ version: 'reset' }))
assert(!storage.savedHousehold({ image: snapshot }))
assert(!storage.savedHousehold({ version: 'old', image: snapshot, routineOnly: 1 }))
for (const broken of [
  null,
  { files: [] },
  { count: 0, files: [] },
  { count: 33, files: [] },
  { count: 1.5, files: [] },
  { count: '1', files: [] },
  { count: 1, files: Array(1) },
  { count: 1, files: [['device-0.sqlite', 3]] },
  ...[
    '.',
    '..',
    '../db',
    'device-0.files',
    'device-0.files/wrong',
    'device-1.files/' + '0'.repeat(32),
    'key\0id',
  ].map((name) => ({ count: 1, files: [[name, bytes]] })),
  { ...snapshot, files: [...snapshot.files, snapshot.files[0]] },
]) {
  assert(!storage.image(broken))
  await assert.rejects(open(broken, module, now), /left untouched/)
}
const fresh = await open(snapshot, module, now)
assert.equal(fresh.call('status').device, status.device)
const round = 'active'
assert(!storage.catchUp({ image: snapshot, at: now, module }))
assert(storage.catchUp({ round, image: snapshot, at: now, module }))
assert(!storage.catchUp({ round, image: null, at: now, module }))
assert(!storage.seed({ module, at: now, day: '2026-12-99' }))
assert(!storage.delivered({ image: snapshot, report: fresh.call('sync') }))
assert(!storage.delivered({ round, image: snapshot, report: { stopped: [{}], events: [] } }))
assert(storage.delivered({ round, image: snapshot, report: fresh.call('sync') }))
const paused = JSON.parse(readFileSync('../../crates/ffi/tests/fixtures/sync.json', 'utf8'))
const delivery = (stop) =>
  storage.delivered({
    round,
    image: snapshot,
    report: { events: paused.events, stopped: [{ index: 0, stop }] },
  })
assert(delivery(paused.stopped))
assert(delivery({ reason: 'future' }))
for (const retry_after_secs of [null, 0]) assert(delivery({ ...paused.stopped, retry_after_secs }))
for (const retry_after_secs of ['42', -1, 0.5, Number.MAX_SAFE_INTEGER + 1]) {
  assert(!delivery({ ...paused.stopped, retry_after_secs }))
}
assert(!storage.tabletPhotos([{ id: 'tablet', jpeg: bytes.buffer }]))
console.log('PASS snapshot envelope, device preservation, worker replies and tablet photo metadata')

const owner = { group: 'adult', name: 'Sam', colour: 'teal', picture: null }
const draft = {
  step: 'meet',
  name: 'The Riveras',
  members: [{ ...owner, group: 'child', name: 'Eli' }, owner],
  adding: '',
  text: '',
  noPets: false,
}
assert(setupDraft(draft))
assert(setupDraft({ ...draft, step: 'week', future: true }))
for (const invalid of [
  { step: 'unknown' },
  { members: {} },
  { members: [null] },
  { members: [{ ...owner, group: 'unknown' }] },
  {
    members: [
      { ...owner, draftId: 'one' },
      { ...owner, draftId: 'one' },
    ],
  },
  { members: [{ ...owner, draftPhoto: 'data:text/html,Sam' }] },
  { step: 'invite', members: [] },
  { calendars: { busy: 'true' } },
  { plan: { owners: { event: false } } },
])
  assert(!setupDraft({ ...draft, ...invalid }))
assert(joinDraft({ step: 'waiting', via: 'mailbox', fromBackup: false }))
assert(!joinDraft({ step: 'waiting', via: 'unknown' }))
assert(!joinDraft({ step: 'removed' }))
assert.equal(preference('active', 'unknown', null), null)
assert.equal(preference('slot:id:testing.unlocked', 'true', false), false)
assert.equal(preference('slot:id:morning', '29:00', '08:00'), '08:00')
assert.deepEqual(preference('slot:id:framePhotos', { local: [null] }, {}), {})
assert.deepEqual(preference('slot:id:household.x.y.pets', { saved: false }, {}), {})
assert.deepEqual(preference('slot:id:pins', ['lists', 1], []), [])
console.log('PASS legacy and malformed drafts, join state, scoped settings and bookmarks')

const { page, isTab } = await import('../.build/inputs/destinations.js')
const { allowedStack, appPath, dropHidden, switchTab, tabFor } =
  await import('../.build/inputs/navigation.js')
assert(!isTab('constructor') && !isTab('day') && isTab('calendar'))
for (const bad of [
  { name: 'dya' },
  { name: 'constructor' },
  { name: 'day', date: '2026-02-29' },
  { name: 'entity' },
  { name: 'list', id: 'no' },
  { name: 'askVoice', start: 'yes' },
]) {
  assert(!page.valid(bad))
  assert.throws(() => page.make(bad.name, bad))
  assert.deepEqual(allowedStack([bad], ['lists']), [])
}
const lists = appPath(page.make('list', { id: '1'.repeat(32) }))
const names = (path) => path.map((r) => r.name)
assert.deepEqual(names(lists), ['apps', 'lists', 'list'])
assert.equal(tabFor(lists), 'lists')
const stacks = new Map()
const planner = switchTab(stacks, lists, 'calendar', true)
assert.deepEqual(names(planner), ['calendar'])
assert.equal(switchTab(stacks, planner, 'lists'), lists)
const settings = page.make('settings', { section: 'appSettings' })
assert.deepEqual(allowedStack([...lists, settings], []), [lists[0], settings])
switchTab(stacks, lists, 'calendar', true)
dropHidden(stacks, [])
assert(!stacks.has('lists'))
assert.deepEqual(names(switchTab(stacks, planner, 'lists')), ['apps', 'lists'])
console.log('PASS missing and mistyped destinations, Back paths and stale app stacks')

{
  const { fieldValue, invalidAnswer } = await import('../.build/inputs/factValues.js')
  const number = { id: 'year', value_kind: 'number', label: 'Year' }
  const panels = { ...number, id: 'panel_count' }
  const yes = { id: 'lives_here', value_kind: 'yes_no', label: 'Lives here' }
  const interval = { id: 'oil_change_every', value_kind: 'length', label: 'Oil change every' }
  for (const [f, bad] of [
    [number, ['-', '2e3', '2000.0', '9007199254740992', '-9007199254740992', '0x10']],
    [panels, ['0', '-1', '1.5']],
    [yes, ['no', 'False', '1']],
    [interval, ['PM', 'P0M']],
  ]) {
    for (const text of bad) {
      assert(invalidAnswer(f, text))
      assert.throws(() => fieldValue(f, text))
    }
    assert(!invalidAnswer(f, ''))
    assert.equal(fieldValue(f, ''), null)
  }
  assert.equal(fieldValue(number, ' 2005 '), 2005)
  assert.equal(fieldValue(number, '-25'), -25)
  assert.equal(fieldValue(number, '9007199254740991'), Number.MAX_SAFE_INTEGER)
  assert.equal(fieldValue(panels, '12'), 12)
  assert.equal(fieldValue(yes, 'true'), true)
  assert.equal(fieldValue(yes, 'false'), false)
  assert.equal(fieldValue(interval, 'P3M'), 'P3M')
  console.log('PASS partial numbers and unknown choices stay drafts, clear and No remain distinct')
}

const { overlay, layer } = await import('../.build/inputs/sheets.js')
const target = '1'.repeat(32)
const fact = { id: 'kind', value_kind: 'choice', label: 'Kind' }
const vehicleChoice = { id: 'car', label: 'Car' }
assert.deepEqual(
  overlay.make('fact', { id: target, f: { ...fact, choices: [vehicleChoice] } }).f.choices,
  [vehicleChoice],
)
const visit = overlay.make('service', { id: target, work: 'oil' })
assert.equal(layer(visit, 'service').id, target)
assert.throws(() => layer(visit, 'editEvent', 'restock'))
assert.throws(() => layer(undefined, 'service'))
for (const bad of [
  { name: 'servcie' },
  { name: 'add', step: 'unknowable' },
  { name: 'add', step: 'person', trail: [] },
  { name: 'add', step: 'vehicleMore', trail: ['search', 'person', 'vehicleMore'] },
  { name: 'add', step: 'person', trail: ['animal'] },
  { name: 'add', step: 'animal', draft: { type: 'person' } },
  { name: 'add', step: 'helperWho', draft: { for: ['wrong'] } },
  { name: 'add', step: 'helperReview', draft: { existing: target } },
  { name: 'add', step: 'applianceReview', draft: { kind: 8 } },
  { name: 'add', step: 'person', draft: { fitted: {} } },
  { name: 'fact', id: target, f: { ...fact, value_kind: 'numbre' } },
  { name: 'fact', id: target, f: { ...fact, choices: [{ id: 'car' }] } },
  { name: 'fact', id: target, f: { ...fact, choices: [{ id: 9, label: 'Car' }] } },
  { name: 'fact', id: target, f: { ...fact, value: ['car'] } },
  { name: '__proto__' },
  { name: 'removeDevice', p: { device: '1' } },
  { name: 'restock', id: target },
  { name: 'service', id: target, record: { id: target } },
  { name: 'dayMenu', asList: true, selected: '2026-12-20', choose: 'a', toggleList: () => {} },
  { name: 'editTodo', todo: { id: target } },
  { name: 'editEvent', event: { id: target } },
  { name: 'taskAbout', chosen: [1], apply: () => {} },
  { name: 'reminders', reminder: { id: target, todo: target } },
  { name: 'newRecovery', version: -1, first: true },
  { name: 'chore', chore: { id: target } },
  { name: 'reward', goal: { id: target } },
  { name: 'shot', id: target },
]) {
  assert(!overlay.valid(bad))
  assert.throws(() => overlay.make(bad.name, bad))
}
console.log('PASS missing and malformed editor targets, stale layers, actions and reviewed rows')

// Run the same decoders on actual Rust replies. In particular an editor
// needs a due state, a calendar source may be missing and busy time may
// omit private details. The seeded example has real, fresh row IDs.
const { prepareRiveras } = await import('../.build/inputs/riveras.js')
const day = '2026-12-14'
const coreOfFamily = await prepareRiveras(module, now, day)
const { call } = coreOfFamily
const tasks = call('due', { today: day }).todos
assert(tasks.length)
for (const { id } of tasks) {
  const { todo } = call('todo', { todo: id, today: day })
  assert.equal(overlay.make('editTodo', { todo }).todo.id, id)
}
const { chores } = call('chores', { on: day })
assert(chores.chores.length && chores.children.some((c) => c.goal))
for (const chore of chores.chores) assert(overlay.valid({ name: 'chore', chore }))
for (const { goal } of chores.children) if (goal) assert(overlay.valid({ name: 'give', goal }))
const { agenda } = call('agenda', { from: day + 'T00:00:00.000Z', to: '2026-12-21T00:00:00.000Z' })
let local = 0
const savedEvents = call('events').events
for (const { event, occurrence } of agenda.items) {
  const view = call('event', { event, occurrence }).event
  const { source } = call('example_event', { event })
  if (source) local++
  assert.equal(overlay.make('editEvent', { event: view.item, source }).event.event, event)
  const linked = { name: 'newTodo', event, occurrence, sourceEvent: view.item }
  assert(overlay.valid(linked))
  assert(!overlay.valid({ ...linked, event: target }))
  assert(!overlay.valid({ ...linked, sourceEvent: { event } }))
  const removal = { name: 'removeEvent', event: view.item, source }
  assert(overlay.valid({ ...removal, opening: view.item }))
  assert(!overlay.valid({ ...removal, opening: { ...view.item, event: target } }))
  assert(!overlay.valid({ ...removal, opening: { id: event } }))
  const record = savedEvents.find((row) => row.id === event)
  if (record) {
    assert(overlay.valid({ ...removal, opening: record }))
    assert(!overlay.valid({ ...removal, opening: { ...record, id: target } }))
  }
}
assert(local > 0)
for (const p of call('devices').devices) assert(overlay.valid({ name: 'removeDevice', p }))
console.log(
  'PASS fresh Rivera devices, tasks, chores, rewards and calendar sources through editor checks',
)

const { list: groceries } = call('list')
const first = groceries.to_get.length
for (const bad of [
  { list: null, text: 'milk' },
  { list: [], text: 'milk' },
  { list: '', text: 'milk' },
  { list: groceries.id, text: 'milk', texts: ['tea'] },
  { texts: [null] },
  {},
])
  assert.throws(
    () => call('add_list_items', bad),
    (e) => e.code === 'bad_argument',
  )
assert.equal(call('list').list.to_get.length, first)
const newItem = call('add_list_items', { text: 'Mangoes' })
assert(call('list', { list: groceries.id }).list.to_get.some((i) => i.id === newItem.id))
call('undo', { entry: newItem.entry })
assert.equal(call('list').list.to_get.length, first)
console.log('PASS list identity, mutually exclusive entry forms and one-item undo')

const { localLink, reference } = await import('../.build/inputs/inviteLink.js')
const origin = 'https://example.org'
const link = localLink('new', target, origin)
assert.deepEqual(reference(link, origin), { slot: 'new', id: target })
for (const invalid of [
  link + ' ',
  link + '#',
  link.replace('new/', 'unknown/'),
  link.replace(origin, 'https://elsewhere.invalid'),
  link.replace('welcome', 'join'),
  link.replace(target, 'abc'),
])
  assert.equal(reference(invalid, origin), undefined)

const { accepts, returns, known } = await import('../.build/inputs/contracts/index.js')
{
  const { wire } = await import('../.build/inputs/contracts/wire.js')
  const corpus = JSON.parse(readFileSync('../../crates/ffi/tests/fixtures/exchanges.json', 'utf8'))
  let tested = 0
  for (const [op, { request, reply, badRequest, badReply }] of Object.entries(corpus)) {
    if (!known(op)) continue
    tested++
    // The native harness still accepts legacy untagged timing and its old receipt.
    // WASI has always required a tagged schedule and a saved ID.
    const modern = op !== 'set_timing'
    assert.equal(wire[op].args(request), modern, op)
    assert.equal(wire[op].reply(reply), modern, op)
    assert.equal(accepts(op, request), modern, op)
    // This fixture is a reduced Family Screen page. The personal editor
    // also requires the edit revision before enabling any controls.
    assert.equal(returns(op, reply), modern && op !== 'entity_page', op)
    assert(!wire[op].args(badRequest), op)
    assert(!wire[op].reply(badReply), op)
    assert(!accepts(op, badRequest), op)
    assert(!returns(op, badReply), op)
  }
  assert(tested >= 18)
  const { request, reply } = corpus.set_timing
  assert(accepts('set_timing', { todo: request.todo, timing: { way: 'on', due: '2024-08-30' } }))
  assert(returns('set_timing', { ...reply, id: request.todo }))
  for (const envelope of [{ ok: 1 }, { ok: false }, { error: null }, { error: 'wrong_code' }]) {
    assert(!returns('check_screen_code', { right: true, ...envelope }))
  }
  assert(!wire.open.args({ count: -1 }))
  assert(!wire.open.reply(null))
  assert(returns('check_screen_code', { right: true, future: true }))
  console.log(`PASS ${tested} shared exchange fixtures, legacy timing, projections and envelopes`)
}
{
  const { listCount, toGet, tickedOff, itemsToGet } = await import('../.build/inputs/listTerms.js')
  assert.deepEqual([0, 1, 2].map(listCount), ['0 lists', '1 list', '2 lists'])
  assert.deepEqual([0, 1, 12].map(toGet), ['Nothing to get', '1 to get', '12 to get'])
  assert.equal(tickedOff(3), '3 ticked off')
  assert.equal(itemsToGet(1), '1 item to get')
  assert.equal(itemsToGet(11), '11 items to get')
}
{
  const { listDelivery, listForm, itemDelivery } = await import('../.build/inputs/listActions.js')
  const submit = itemDelivery()
  let firstAdd
  const device = {
    write(op, args, message, refused, token) {
      assert.equal(args.list, groceries.id)
      const reply = call(op, args, 0, token)
      if (!firstAdd) {
        firstAdd = reply
        return
      }
      return reply
    },
  }
  assert.equal(submit(device, groceries.id, 'Strawberries'), undefined)
  const tick = call('tick_list_item', { item: firstAdd.id, ticked: true })
  const retry = submit(device, groceries.id, 'Strawberries')
  assert.equal(retry.entry, firstAdd.entry)
  assert.equal(retry.repeated, true)
  assert(call('list').list.ticked.some((item) => item.id === firstAdd.id))
  call('undo', { entry: tick.entry })
  call('undo', { entry: firstAdd.entry })
  const batch = submit(device, groceries.id, ['Strawberries', 'Waffle mix'])
  assert.notEqual(batch.entry, firstAdd.entry)
  call('undo', { entry: batch.entry })
  for (const form of [
    { action: 'create', name: 'Surprises' },
    { action: 'create', name: 'Surprises', private: null },
    { action: 'create', name: 'Surprises', private: 'true' },
    { action: 'create', name: 'Surprises', private: true, list: groceries.id },
    { action: 'change', name: 'Missing target' },
    { action: 'change', list: '' },
    { action: 'misspelled', name: 'Surprises', private: false },
  ]) {
    assert(!accepts('save_list', { form }))
    assert.throws(
      () => call('save_list', { form }),
      (e) => e.code === 'bad_argument',
    )
  }
  const before = call('lists').lists
  const deliver = listDelivery()
  const create = listForm(undefined, ' Birthday surprises ', 'gift', true)
  assert.deepEqual(create, { action: 'create', name: 'Birthday surprises', icon: 'gift', private: true })
  let receipt
  const send = ({ op, args }, token) => call(op, args, 0, token)
  const lost = deliver(create, (request, token) => {
    receipt = send(request, token)
  })
  assert.equal(lost, undefined)
  const added = deliver(create, send)
  assert.equal(added.id, receipt.id)
  assert.equal(added.entry, receipt.entry)
  assert.equal(added.repeated, true)
  const read = () => call('list', { list: added.id }).list
  const row = read()
  assert(row.private)
  assert.equal(listForm(row, row.name, row.icon, true), undefined)
  assert.deepEqual(listForm(row, row.name, 'box', true), {
    action: 'change',
    list: added.id,
    icon: 'box',
  })
  const change = listForm(row, 'Packing', 'bag', false)
  const next = deliver(change, send)
  assert.equal(read().private, false)
  assert.equal(read().name, 'Packing')
  call('undo', { entry: next.entry })
  assert.deepEqual(read(), row)
  call('undo', { entry: added.entry })
  assert.deepEqual(call('lists').lists, before)
  console.log('PASS private list form and lost reply, single delivery and one Undo per edit')
}
{
  const { todoDelivery } = await import('../.build/inputs/todoActions.js')
  const deliver = todoDelivery()
  const submission = { add: { title: 'Order a cake', private: true } }
  let receipt
  let first = true
  const device = {
    write(op, args, message, onRefusal, token) {
      const result = call(op, args, 0, token)
      if (first) {
        first = false
        receipt = result
        return
      }
      return result
    },
  }
  assert.equal(deliver(device, submission), undefined)
  const replay = deliver(device, submission)
  assert.equal(replay.repeated, true)
  assert.equal(replay.entry, receipt.entry)
  assert.equal(replay.id, receipt.todo)
  assert.ok(!returns('add_todo', { ...receipt, todo: tasks[0].id }))
  const sheet = call('todo', { todo: replay.id, today: day }).todo
  assert.ok(sheet.private)
  const edit = deliver(device, { sheet, change: { title: 'Bring dessert', private: false } })
  assert.equal(call('todo', { todo: replay.id, today: day }).todo.private, false)
  call('undo', { entry: edit.entry })
  assert.deepEqual(call('todo', { todo: replay.id, today: day }).todo, sheet)
  call('undo', { entry: replay.entry })
  console.log('PASS to-do editor retains one request on a lost reply and verifies the saved row')
}
{
  const { eventDelivery } = await import('../.build/inputs/eventActions.js')
  const submit = eventDelivery()
  const args = { title: 'Riveras picnic', starts: day, ends: day, all_day: true }
  const before = call('events').events
  let saved
  const device = {
    write(op, fields, message, onRefusal, token) {
      const result = call(op, fields, 0, token)
      if (saved) return result
      saved = result // Simulate a lost reply after commit.
    },
  }
  assert.equal(submit(device, args), undefined)
  const retry = submit(device, args)
  assert.equal(retry.repeated, true)
  assert.equal(retry.event, saved.event)
  assert.equal(retry.entry, saved.entry)
  assert.ok(!returns('add_event', { ...retry, entry: null }))
  assert.ok(!returns('add_event', { ...retry, write: { event: tasks[0].id } }))
  assert.ok(!accepts('add_event', { ...args, booking: { todo: tasks[0].id } }))
  assert.ok(!accepts('add_event', { ...args, booking: { todo: tasks[0].id, revision: null } }))
  call('undo', { entry: retry.entry })
  assert.deepEqual(call('events').events, before)
  console.log('PASS one event on a lost editor response and mandatory booking review')
}
{
  const { householdDelivery, chooseTown, clearTown } =
    await import('../.build/inputs/householdActions.js')
  const copy = await open(coreOfFamily.snapshot(), module, now)
  let lost
  const tokens = []
  const d = {
    write(op, args, _message, _refused, token) {
      tokens.push(token)
      const receipt = copy.call(op, args, 0, token)
      if (!lost) {
        lost = receipt
        return
      }
      return receipt
    },
  }
  const save = householdDelivery()
  const home = () => copy.call('household').household
  const before = home()
  const change = chooseTown('Chicago, IL', '41.88', '-87.63', 'c')
  assert.equal(save(d, change), undefined)
  const retry = save(d, { ...change })
  assert.equal(retry.id, 'household')
  assert(retry.entry)
  assert.equal(retry.repeated, true)
  assert.equal(retry.entry, lost.entry)
  assert(tokens[0] && tokens[0] === tokens[1])
  const town = chooseTown('Seattle, WA', '47.61', '-122.33')
  assert(!Object.hasOwn(town, 'weather_unit'))
  const next = save(d, town)
  assert.notEqual(tokens[1], tokens[2])
  assert.equal(home().weather_unit, 'c')
  const off = save(d, clearTown())
  assert.equal(home().weather_place ?? null, null)
  assert.equal(home().weather_unit, 'c')
  for (const entry of [off.entry, next.entry, retry.entry]) copy.call('undo', { entry })
  assert.deepEqual(home(), before)
  console.log('PASS one household save per editor confirmation, town preserves unit, independent Undo')
}
{
  const { matchesAnswer } = await import('../.build/inputs/contracts/operations.js')
  const {
    startingAnswers,
    changeVehicle,
    changeAnswer,
    applicableDetails,
    editPage,
    editDetail,
    pageDelivery,
    leavingPage,
  } = await import('../.build/inputs/pageEdits.js')
  const { call: run } = await open(undefined, module, now)
  run('start', {
    name: 'Sam',
    household: 'The Riveras',
    label: 'Phone',
    zone: 'America/Chicago',
    week: 'monday',
  })
  const vehicle = () =>
    run('add_entity', {
      entity: {
        name: 'The car',
        fields: { type: 'vehicle', kind: 'car', year: 2019, make: 'Honda', model: 'Civic' },
      },
    }).id
  const first = vehicle(),
    second = vehicle()
  const read = (entity = first) => run('entity_page', { entity, today: '2026-12-17' }).page
  const page = read()
  const initial = startingAnswers(page)
  assert.equal(initial.year, '2019')
  assert.equal(changeVehicle(initial, 'make', 'Honda'), initial)
  const changed = changeVehicle(initial, 'make', 'Toyota')
  assert.equal(changed.model, '')
  assert.equal(changed.year, '')
  assert.equal(initial.model, 'Civic')
  const plan = (draft, current = page) =>
    editPage(current, [], initial, {
      draft,
      name: 'The car',
      names: [{ name: 'Sam’s car' }],
      alias: ' Sam’s car ',
      moving: false,
    })
  assert(!plan({ ...changed, year: '2e3' }))
  const request = plan(changed)
  assert(accepts('edit_entity', request))
  assert.equal(request.entity, first)
  assert.equal(request.edit.revision, page.edit_revision)
  assert.deepEqual(request.edit.add_names, ['Sam’s car'])
  assert.deepEqual(request.edit.change.fields, {
    type: 'vehicle',
    make: 'Toyota',
    model: null,
    year: null,
  })
  assert.equal(plan(changed, { ...page, picture: 'chosen' }).edit.change.picture, undefined)
  const year = page.columns.find((f) => f.id === 'year')
  assert(!editDetail(page, year, '', '1999.5'))
  const pending = editDetail(page, year, '', '2008')
  const send = pageDelivery()
  const attempts = []
  const d = {
    status: run('status'),
    write(op, args, _message, _refused, token) {
      const receipt = run(op, args, 0, token)
      attempts.push({ token, receipt })
      if (attempts.length > 1) return receipt
    },
  }
  assert.equal(send(d, request, false), undefined)
  const receipt = send(d, structuredClone(request), false)
  assert(receipt.repeated)
  assert.equal(receipt.id, first)
  assert.equal(attempts[0].receipt.entry, receipt.entry)
  assert(attempts[0].token && attempts[0].token === attempts[1].token)
  assert(!matchesAnswer('edit_entity', request, { ...receipt, id: second }))
  assert(!accepts('edit_entity', { entity: first, edit: {} }))
  assert.deepEqual(leavingPage(second, page.edit_revision), {
    entity: second,
    edit: { revision: page.edit_revision, change: { fields: { type: 'person', lives_here: false } } },
  })

  assert.equal(startingAnswers(read()).make, 'Toyota')
  assert.equal(startingAnswers(read(second)).make, 'Honda')
  assert.deepEqual(
    read().other_names.map((item) => item.name),
    ['Sam’s car'],
  )
  assert.throws(
    () => run('edit_entity', pending),
    (e) => e.code === 'record_changed',
  )
  assert.equal(startingAnswers(read()).year, '')
  const undo = { entry: receipt.entry }
  const reversal = run('undo', undo)
  assert.equal(reversal.undoes, receipt.entry)
  assert.notEqual(reversal.entry, receipt.entry)
  for (const undoes of [second, undefined, reversal.entry])
    assert(!matchesAnswer('undo', undo, { ...reversal, undoes }))
  assert(!matchesAnswer('undo', undo, { ...reversal, entry: receipt.entry }))
  assert.equal(run('edit_entity', request, 0, attempts[0].token).entry, receipt.entry)
  assert.deepEqual(startingAnswers(read()), initial)
  assert.deepEqual(read().other_names, [])
  const appliance = run('add_entity', {
    entity: { name: 'Fridge', fields: { type: 'appliance', kind: 'fridge' } },
  }).id
  const fridge = read(appliance)
  const filter = fridge.typed_unfilled.find((f) => f.id === 'has_water_filter')
  const no = editDetail(fridge, filter, '', 'false')
  assert.equal(no.edit.details.has_water_filter, false)
  run('edit_entity', no)
  const updated = read(appliance)
  const saved = updated.typed.find((f) => f.id === 'has_water_filter')
  assert.equal(saved.value, false)
  const clear = editDetail(updated, saved, '', '')
  assert.equal(clear.edit.details.has_water_filter, null)
  run('edit_entity', clear)
  assert(read(appliance).typed_unfilled.some((f) => f.id === filter.id))
  const old = { installed_between: '2020/' }
  assert.deepEqual(changeAnswer(old, 'installed', '2024'), { installed: '2024', installed_between: '' })
  const model = { id: 'water_filter_model', value_kind: 'text', label: 'Water filter model' }
  assert.deepEqual(
    applicableDetails('appliance', 'fridge', [model], {}, { has_water_filter: 'false' }),
    [],
  )
  assert.deepEqual(
    applicableDetails(
      'appliance',
      'fridge',
      [model],
      { water_filter_model: 'Model 1' },
      { has_water_filter: 'false' },
    ),
    [model],
  )
  console.log(
    'PASS same-name vehicles, retained revision, clear vs No, stale draft and one Household Undo',
  )
}
{
  const { additionDelivery } = await import('../.build/inputs/additionActions.js')
  const { matchesAnswer } = await import('../.build/inputs/contracts/operations.js')
  const { call: run } = await open(undefined, module, now)
  run('start', {
    name: 'Sam',
    household: 'The Riveras',
    label: 'Phone',
    zone: 'America/Chicago',
    week: 'monday',
  })
  const fields = run('details_for', { type: 'appliance', kind: 'fridge' }).details
  assert.equal(fields.find((d) => d.id === 'has_water_filter').value_kind, 'yes_no')
  assert(!accepts('details_for', { type: 'human' }))
  assert(!accepts('add_entity', {}))
  assert.throws(
    () => run('add_entity', {}),
    (e) => e.code === 'bad_argument',
  )
  assert(!returns('add_entity', { id: '1'.repeat(32), entry: null }))
  const pet = run('add_entity', {
    entity: { name: 'Biscuit', fields: { type: 'animal', kind: 'dog' } },
  }).id
  const form = additionDelivery()
  const { startAddition, answers } = await import('../.build/inputs/additionDraft.js')
  const { newEntity, reviewAppliance } = await import('../.build/inputs/entry.js')
  const shortcut = overlay.make('add', {
    step: 'helperWho',
    trail: ['search', 'helperDoes', 'helperWho'],
    draft: { does: 'vet', for: [pet] },
  })
  const draft = startAddition(shortcut.step, '', shortcut.draft)
  assert.equal(draft.type, 'provider')
  assert.equal(answers(draft), answers({ ...draft, query: 'paws', typing: true }))
  assert.notEqual(answers(draft), answers({ ...draft, for: [] }))
  const vet = newEntity(draft, 'Blue Oak Vets')
  assert.deepEqual(vet.with.looks_after, [{ entity: pet, job: 'vet' }])
  assert(accepts('add_entity', vet))
  const adult = startAddition('person', '', { lives_here: false })
  const partial = newEntity(adult, 'Jo')
  assert.deepEqual(partial.entity.fields, { type: 'person', lives_here: false })
  const petDraft = startAddition('animal', '', { kind: 'dog', weight: '12', unknown: '3' })
  const dog = newEntity(petDraft, 'Bean', [{ id: 'weight', value_kind: 'number', label: 'Weight' }])
  assert.deepEqual(dog.with.details, { weight: 12 })
  const { applianceOptions, filterIntervals } = await import('../.build/inputs/applianceCare.js')
  const january = '2028-01-31'
  const draftId = '4'.repeat(32)
  const appliance = (values) =>
    reviewAppliance(run, startAddition('applianceReview', '', values), 'Appliance', january, draftId)
  const firstDue = (every, last) =>
    appliance({ kind: 'furnace', last, filterMonths: every }).with.todos[0].timing.first_due
  assert.equal(firstDue(1, 'thisMonth'), '2028-02-29')
  assert.equal(firstDue(2, 'oneToThree'), '2028-02-07')
  assert.equal(firstDue(5, 'threeToSix'), '2028-02-29')
  assert.equal(firstDue(4, 'thisYear'), '2028-03-31')
  assert.equal(firstDue(12, 'unknown'), '2028-02-07')
  assert.deepEqual(
    filterIntervals,
    Array.from({ length: 12 }, (_, i) => i + 1),
  )
  assert.equal(applianceOptions('location', 'solar_panels')[0], 'Roof')
  assert.equal(applianceOptions('location', 'custom')[0], 'Basement')
  assert.equal(applianceOptions('water_filter_location', 'fridge')[0], 'Inside the fridge')
  assert.deepEqual(applianceOptions('unknown', 'furnace'), [])
  assert.equal(appliance({ kind: 'furnace' }).with?.todos?.length ?? 0, 0)
  assert.equal(
    appliance({ kind: 'furnace', last: 'oneToThree' }).with.todos[0].timing.first_due,
    '2028-02-29',
  )
  assert.equal(
    appliance({ kind: 'fridge', waterFilter: 'yes', last: 'thisMonth' }).with.todos[0].timing.every,
    'P6M',
  )
  assert.equal(
    appliance({ kind: 'fridge', waterFilter: 'no', last: 'thisMonth' }).with?.todos?.length ?? 0,
    0,
  )
  const smoke = startAddition('applianceReview', '', {
    kind: 'smoke_alarm',
    battery_type: 'sealed',
    monthlyTests: true,
    last: 'lastYear',
  })
  const devices = reviewAppliance(run, smoke, 'The smoke alarms', day, draftId)
  assert.deepEqual(
    devices.with.todos.map((t) => t.title),
    ['Test the smoke alarms'],
  )
  {
    const review = appliance({ kind: 'furnace', last: 'oneToThree', filter_size: '16 × 25 × 1' })
    let wall = '2028-02-01'
    const receipts = []
    const editor = {
      status: run('status'),
      home: { display: () => ({ time_zone: 'America/Chicago' }), now: () => wall },
      write(op, args, _note, _refused, token) {
        const reply = run(op, args, 0, token)
        receipts.push(reply)
        if (receipts.length !== 1) return reply
      },
    }
    const save = () => form.save(editor, review)
    assert.throws(save, (error) => error.code === 'record_changed')
    assert.deepEqual(run('home_lists').lists.appliances, [])
    wall = january
    // Only people and animals have personal colours. The second failure
    // must roll back the first step, including the new reminder.
    assert.throws(
      () => form.save(editor, review, undefined, 'teal'),
      (error) => error.code === 'not_a',
    )
    assert.deepEqual(run('home_lists').lists.appliances, [])
    assert.equal(save(), undefined)
    const receipt = save()
    assert.equal(receipt.id, draftId)
    assert.equal(receipt.repeated, true)
    assert.deepEqual(receipts[0].entry, receipt.entry)
    assert.equal(run('home_lists').lists.appliances.length, 1)
    const page = run('entity_page', { entity: draftId, today: january }).page
    assert.equal(page.todos.length, 1)
    assert.equal(page.todos[0].due, '2028-02-29')
    assert.equal(page.todos[0].last_done, null)
    run('group', {
      actions: receipt.entry
        .slice()
        .reverse()
        .map((entry) => ['undo', { entry }]),
    })
    assert.deepEqual(run('home_lists').lists.appliances, [])
    console.log(
      'PASS reviewed appliance refuses yesterday, rolls back an invalid group, retries once and undoes the schedule',
    )
  }
  const clinic = { entity: { name: 'River Clinic', fields: { type: 'provider', does: 'vet' } } }
  const attempts = []
  let lost = true
  const device = {
    status: run('status'),
    write(op, args, _note, _refused, token) {
      const receipt = run(op, args, 0, token)
      attempts.push({ args, token, receipt })
      if (lost) {
        lost = false
        return
      }
      return receipt
    },
  }
  assert.equal(form.create(device, clinic), undefined)
  const result = form.create(device, clinic)
  assert(result.repeated)
  assert.equal(attempts[0].token, attempts[1].token)
  assert.equal(attempts[0].receipt.id, result.id)
  lost = true
  const targets = [pet, 'all']
  assert.equal(form.link(device, result.id, 'vet', targets), undefined)
  const linked = form.link(device, result.id, 'vet', targets)
  assert.equal(attempts[2].token, attempts[3].token)
  assert.equal(linked.id, result.id)
  assert.deepEqual(attempts[3].args.entities, [pet, null])
  assert(!matchesAnswer('add_uses', attempts[3].args, { ...linked, id: pet }))
  const links = () => run('entity_page', { entity: result.id, today: '2026-12-17' }).page.looks_after
  assert.equal(links().length, 2)
  run('undo', { entry: linked.entry })
  assert.equal(run('add_uses', attempts[3].args, 0, attempts[3].token).entry, linked.entry)
  assert.deepEqual(links(), [])
  console.log('PASS new provider and two links, lost receipts and replay after Undo')
}
{
  const { call: run } = await open(undefined, module, now)
  run('start', {
    name: 'Sam',
    household: 'The Riveras',
    label: 'Phone',
    zone: 'America/Chicago',
    week: 'monday',
  })
  const card = (id) => run('guided_questions', { limit: 20 }).questions.find((q) => q.id === id)
  const after = (question, answer) =>
    run('answer_question', { question: question.id, revision: question.revision, answer })
  const pets = card('pets')
  assert.equal(pets.no_action, 'none')
  run('add_entity', { entity: { name: 'Biscuit', fields: { type: 'animal', kind: 'dog' } } })
  assert.throws(
    () => after(pets, { answer: 'none' }),
    (e) => e.code === 'record_changed',
  )
  const more = card('pets')
  assert.equal(more.no_action, 'complete_list')
  const saved = after(more, { answer: more.no_action })
  assert.equal(saved.id, 'household')
  assert.equal(card('pets'), undefined)
  run('undo', { entry: saved.entry })
  assert.deepEqual(card('pets'), more)
  const vet = card('vet')
  assert.equal(vet.subjects[0].name, 'Biscuit')
  assert.equal(vet.job, 'vet')
  assert.deepEqual(vet.choices, [])
  for (const bad of [
    { revision: null },
    { revision: 'stale' },
    { no_action: 'unknown' },
    { subjects: [{ name: 'Wrong' }] },
    { subjects: [...vet.subjects, ...vet.subjects] },
    { choices: [{ ...vet.subjects[0], name: 'Another name' }] },
    { job: null },
    { answer: 'unknown' },
    { no_action: 'complete_list' },
  ])
    assert(!returns('guided_questions', { questions: [{ ...vet, ...bad }] }))
  const { matchesAnswer } = await import('../.build/inputs/contracts/operations.js')
  const sent = { question: 'vet', answer: { answer: 'provider', existing: '1'.repeat(32) } }
  assert(!matchesAnswer('answer_question', sent, { id: 'household', entry: null }))
  assert(!matchesAnswer('answer_question', sent, { id: '2'.repeat(32), entry: null }))
  assert(matchesAnswer('answer_question', sent, { id: sent.answer.existing, entry: null }))
  assert.equal(card('electricity').no_action, 'dismiss')
  assert.throws(
    () => after(card('electricity'), { answer: 'none' }),
    (e) => e.code === 'not_for_this_question',
  )
  console.log(
    'PASS reviewed household cards distinguish none, complete and Not sure and include implicit subjects',
  )
}
{
  const { questionDelivery, recipients } = await import('../.build/inputs/questionActions.js')
  const { call: run } = await open(coreOfFamily.snapshot(), module, now)
  const card = (id) => run('guided_questions', { limit: 20 }).questions.find((q) => q.id === id)
  const original = card('pediatrician')
  const chosen = original.subjects.filter((c) => c.name === 'Nora').map((c) => c.id)
  assert.equal(chosen.length, 1)
  const left = original.subjects.filter((c) => !chosen.includes(c.id))
  const remaining = recipients({ ...original, choices: [], subjects: left }, chosen)
  assert.deepEqual(remaining.choices, left)
  assert.deepEqual(remaining.selected, [])
  assert(!remaining.canSave)
  const delivery = questionDelivery()
  const writes = []
  let lost
  const device = {
    read: run,
    write(op, args, _message, _refusal, token) {
      writes.push({ args, token })
      const result = run(op, args, 0, token)
      if (!lost) {
        lost = result
        return
      }
      assert.equal(result.repeated, true)
      return result
    },
  }
  assert.equal(delivery.decline(device, card('electricity'), assert.fail), 'dismissed')
  assert.equal(writes.length, 0)
  const submit = () =>
    delivery.provider(device, original, chosen, 'River Clinic', undefined, 'River Road', assert.fail)
  assert.equal(submit(), undefined)
  const saved = submit()
  assert.deepEqual(writes[0], writes[1])
  assert(writes[0].token)
  assert.equal(writes[0].args.revision, original.revision)
  assert.deepEqual(writes[0].args.answer.for_whom, chosen)
  assert.equal(saved.entry, lost.entry)
  assert.equal(saved.id, lost.id)
  assert.equal(saved.note, 'River Clinic is Nora’s doctor.')
  assert.deepEqual(card(original.id).subjects, left)
  run('undo', { entry: saved.entry })
  assert.deepEqual(card(original.id), original)
  assert(!accepts('answer_question', { question: 'pets', answer: { answer: 'none', name: 'Biscuit' } }))
  console.log(
    'PASS confirmed subject selection, no substitution after refresh, local dismissal and one provider link after lost reply',
  )
}
{
  const { mergePeople, mergeNotice } = await import('../.build/inputs/pageEdits.js')
  const { matchesAnswer } = await import('../.build/inputs/contracts/operations.js')
  const copy = await open(coreOfFamily.snapshot(), module, now)
  const status = copy.call('status')
  const from = status.person
  const into = copy.call('add_entity', {
    entity: { name: 'Sam', fields: { type: 'person', role: 'adult' } },
  }).id
  const home = { mergeNotices: new Map() }
  const d = {
    home,
    status,
    shared: false,
    write(op, args, message) {
      assert.equal(message, false)
      return copy.call(op, args, 0, undefined, status.access_revision)
    },
  }
  const message = 'Sam is one person again.'
  const saved = mergePeople(d, from, into, message)
  const current = { ...d, status: copy.call('status') }
  assert(matchesAnswer('merge_people', { from, into }, saved))
  assert(!returns('merge_people', { ...saved, entry: null }))
  assert(returns('merge_people', { id: into, entry: saved.entry }))
  assert(!matchesAnswer('merge_people', { from, into }, { ...saved, id: from }))
  for (const merged_access of [false, null, '', 'unknown'])
    assert(!returns('merge_people', { ...saved, merged_access }))
  assert.deepEqual(mergeNotice(current), { message, entry: saved.entry })
  assert(!mergeNotice(d))
  assert(!mergeNotice({ ...current, shared: true }))
  for (const changed of [
    { person: from },
    { device: 'another' },
    { role: 'child' },
    { access_revision: 'later' },
  ])
    assert(!mergeNotice({ ...current, status: { ...current.status, ...changed } }))
  home.mergeNotices.clear()
  for (const invalid of [{ repeated: true }, { merged_access: undefined }, { entry: null }]) {
    mergePeople({ ...d, write: () => ({ ...saved, ...invalid }) }, from, into, message)
    assert(!mergeNotice(current))
  }
  console.log(
    'PASS only a fresh merge of this device’s own page can offer Undo after the person changes',
  )
}
const member = call('status')
const { devices } = call('devices')
assert(returns('devices', { devices }))
assert(!returns('devices', { devices: [{ ...devices[0], adult: 'true' }] }))
assert(!returns('status', { ...member, role: 'family' }))
for (const broken of [
  { state: 'unknown' },
  { access_revision: null },
  { can_browse: true },
  { person_needed: true },
  { person: null, person_needed: false },
]) {
  assert(!returns('status', { ...member, ...broken }))
}
assert(!returns('forget_removed', member))
assert(!returns('device_settings', { settings: { family_screen: false } }))
assert(returns('status', { ...member, future: true }))
{
  const fixture = JSON.parse(readFileSync('../../crates/ffi/tests/fixtures/backup.json', 'utf8'))
  assert(returns('backup_demo', fixture.prepared))
  assert(returns('backup_daily_demo', fixture.prepared))
  for (const key of Object.keys(fixture.prepared)) {
    const missing = { ...fixture.prepared }
    delete missing[key]
    assert(!returns('backup_demo', missing))
    assert(!returns('backup_demo', { ...fixture.prepared, [key]: null }))
  }
  assert(!returns('backup_demo', { ...fixture.prepared, gaps: 1 }))
  const { automaticBackup } = await import('../.build/inputs/backupActions.js')
  const copy = await open(coreOfFamily.snapshot(), module, now)
  const real = copy.call
  assert(!returns('backup_demo', { written: false }))
  assert(!returns('backup_daily_demo', { written: false }))
  assert(!returns('export_backup_demo', { written: true, backup: new Uint8Array(0) }))
  real('add_list_items', { text: 'Ripe pears' })
  const partial = real('export_backup_demo')
  assert.equal(partial.ready, false)
  assert.ok(partial.unconfirmed > 0)
  assert(!returns('export_backup_demo', { ...partial, ready: true }))
  assert(!returns('export_backup_demo', { ...partial, unconfirmed: '1' }))
  assert(!returns('backup_daily_demo', partial))
  assert.equal(automaticBackup(real, 0, now), false)
  assert.throws(() => real('backup_daily_demo'), /catch up/)
  assert.deepEqual(real('sync').stopped, [])
  const { backup } = real('export_backup_demo')
  const receipt = real('preview_backup_demo', { backup })
  assert.equal(receipt.size, backup.length)
  assert.equal(receipt.ready, true)
  for (const change of [{ current: false }, { maker_belongs: false }, { signed: false }, { size: 0 }])
    assert(!returns('preview_backup_demo', { ...receipt, ...change }))
  const own = real('status')
  const shared = real('device_settings').settings
  for (const change of [
    { role: 'child' },
    { state: 'removed' },
    { person: null },
    { person_needed: true },
    { access_revision: null },
    { copy_state: 'gap' },
    {},
  ]) {
    const blocked = (op) => {
      if (op === 'status') return { ...own, ...change }
      if (op === 'device_settings') return { settings: { ...shared, family_screen: true } }
      assert.fail('Ineligible device reached ' + op)
    }
    assert.equal(automaticBackup(blocked, 0, now), false)
  }
  const manual = real('recovery_info').backup
  real('backup_daily_demo')
  assert.equal(automaticBackup(real, 0, now), false)
  assert.equal(automaticBackup(real, 0, now + 20 * 3600000 - 1), false)
  assert.equal(automaticBackup(real, 0, now + 20 * 3600000), true)
  assert.equal(automaticBackup(real, 0, now - 1), true)
  assert.deepEqual(real('recovery_info').backup, manual)
  real('add_list_items', { text: 'Blueberries' })
  assert.equal(real('export_backup_demo').ready, false)
  assert.equal(real('recovery_info').backup_wanted, true)
  assert.deepEqual(real('sync').stopped, [])
  assert.equal(automaticBackup(real, 0, now), true)
  assert.equal(real('recovery_info').backup_wanted, false)
  assert.deepEqual(real('recovery_info').backup, manual)
  console.log('PASS backup eligibility, clock changes, separate local copies and checked receipts')
}
for (const [op, input] of [
  ['pair', { name: 'Phone', person: member.person, shared: true }],
  ['set_device_person', { name: 'Sam', person: member.person }],
  ['set_screen_code', { device: member.device }],
  ['forget_removed', { confirmed: false }],
  ['accept_invite_demo', { name: 'Phone', id: target, adult: true }],
  ['near_scan_demo', { id: target, matrix: 'bad' }],
  ['load_file_demo', { backup: { byteLength: 4 } }],
  ['preview_backup_demo', { backup: new Uint8Array(0) }],
  ['load_file_demo', { backup: new Uint8Array(storage.demoBackupLimit + 1) }],
  ['recover_demo', { name: 'Phone', adult: true, person: member.person, backup: 'wrong' }],
]) {
  assert(!accepts(op, input))
  assert.throws(
    () => call(op, input),
    (e) => e.code === 'bad_argument',
  )
}
assert.deepEqual(call('devices').devices, devices)
const offer = call('issue_invite_demo', { adult: true })
const scanned = call('scan_invite_demo', { matrix: offer.matrix })
assert.equal(scanned.id, offer.id)
const joined = call('accept_invite_demo', { id: offer.id, name: 'New phone' })
const resumed = await open(coreOfFamily.snapshot(), module, now)
const last = resumed.count - 1
assert.equal(resumed.call('status', {}, last).device, joined.device)
assert.equal(resumed.call('status', {}, last).person_needed, true)
resumed.call('sync')
assert.throws(() => resumed.call('accept_invite_demo', { id: offer.id, name: 'Duplicate' }))
const choice = resumed.call('set_device_person', { person: member.person }, last)
assert.equal(choice.status.person, member.person)
assert.equal(choice.status.device, joined.device)
{
  const { matchesAnswer } = await import('../.build/inputs/contracts/operations.js')
  const different = member.person === '1'.repeat(32) ? '2'.repeat(32) : '1'.repeat(32)
  assert(!returns('set_device_person', { ...choice, id: different }))
  assert(!returns('set_device_person', { ...choice, status: joined }))
  assert(!returns('set_device_person', { ...choice, status: { ...choice.status, role: 'shared' } }))
  assert(!matchesAnswer('set_device_person', { person: different }, choice))
  assert(matchesAnswer('set_device_person', { person: member.person }, choice))
  assert(matchesAnswer('set_device_person', { name: 'Sam' }, choice))
}
assert.equal(resumed.count, devices.length + 1)
console.log(
  'PASS local invite origin, malformed device inputs, interrupted join, original identity and no duplicate enrollment',
)
for (const command of ['open', 'apply_edits', 'constructor', 'add_list_itmes']) {
  assert.throws(
    () => call(command, {}),
    (e) => e.code === 'unknown_command',
  )
}
assert.equal(call('status').device, member.device)

const recurring = {
  source_id: 'choir',
  starts: day + 'T17:00',
  ends: day + 'T18:00',
  starts_at: day + 'T17:00:00.000Z',
  ends_at: day + 'T18:00:00.000Z',
  all_day: false,
  time_zone: 'Europe/London',
  repeats: 'FREQ=WEEKLY',
  title: 'Choir',
}
{
  const { localCalendars } = await import('../.build/inputs/calendarSource.js')
  const intent = {
    ...recurring,
    event: target,
    calendar: member.device,
    calendar_key: 'seed-family',
    link: 'local',
    place: null,
  }
  let pending = [{ ...intent, all_day: 'no' }]
  let file = []
  const access = 'visible'
  const steps = []
  const local = localCalendars(
    (op, args, index, token, scope) => {
      assert.equal(index, 3)
      assert.equal(access, scope)
      steps.push(op)
      if (op === 'add_event') return { write: intent }
      if (op === 'calendar_writes') return { writes: pending }
      assert.equal(op, 'event_written')
      assert.equal(file[0].source_id, args.source_id)
      return { ...args, state: 'written', source_id: 'wrong' }
    },
    () => file,
    (name, rows) => {
      assert.equal(name, 'calendar-3-seed-family.json')
      file = rows
    },
  )
  const write = () => local('add_event', {}, 3, 'same-event', access)
  assert.throws(write, /read this local calendar/)
  assert.deepEqual(file, [])
  pending = [intent]
  assert.throws(write, /match this local calendar change/)
  assert.throws(write, /match this local calendar change/)
  assert.equal(file.length, 1)
  assert.equal(file[0].title, 'Choir')
  assert.equal(steps.filter((name) => name === 'event_written').length, 2)
  console.log('PASS a malformed pending calendar write leaves the file alone and retries use one source')
}
const sample = (occurrence) => ({
  reading: {
    calendar: { key: 'example', name: 'Family' },
    from: day,
    to: day,
    from_at: day + 'T00:00:00.000Z',
    to_at: '2026-12-15T00:00:00.000Z',
    permission: true,
    finished: true,
    events: [{ ...recurring, occurrence_starts: [occurrence] }],
  },
})
assert(accepts('take_calendar_reading', sample(recurring.starts_at)))
const previous = call('events')
for (const [op, args] of [
  ['take_calendar_reading', sample(recurring.starts)],
  ['set_timing', { todo: tasks[0].id, timing: { way: 'before_event', event: 'old' } }],
  ['change_todo', { todo: tasks[0].id, change: { who: 0 } }],
  ['add_todo', { title: 'Surprise', private: null }],
  ['change_todo', { todo: tasks[0].id, change: { private: 'false' } }],
  ['change_todo', { todo: tasks[0].id, change: { done_by: false } }],
  ['change_todo', { todo: tasks[0].id, change: { keep_done: 1 } }],
  ['change_todo', { todo: tasks[0].id, change: { timing: null } }],
  ['change_todo', { todo: tasks[0].id, change: { about: null } }],
  ['change_todo', { todo: tasks[0].id, change: { revision: 'past' } }],
  ['remove_todo', { todo: tasks[0].id, revision: null }],
  ['tick', { todo: tasks[0].id, on: '2026-02-29' }],
  ['tick', { todo: tasks[0].id, on: day, reminder: null }],
  ['skip', { todo: tasks[0].id, on: day, reminder: { due: day, time_zone: 'America/Chicago' } }],
  ['set_today_board', { board: { widgets: [{ id: 'schedule', on: true, size: '3', variant: 'day' }] } }],
  ['set_shown_as', { key: 'example', shown_as: 'all' }],
  ['notification_plan', { now: day, hour: 9, minute: 0 }],
]) {
  assert.throws(
    () => call(op, args),
    (e) => e.code === 'bad_argument',
  )
}
assert.deepEqual(call('events'), previous)
assert.deepEqual(call('due', { today: day }).todos, tasks)
assert(
  !accepts('agenda', {
    from: day + 'T00:00:00.000Z',
    to: '2026-12-21T00:00:00.000Z',
    for_display: 'true',
  }),
)
assert(!returns('agenda', { agenda: { ...agenda, items: [{ ...agenda.items[0], for_whom: [false] }] } }))
const existing = coreOfFamily.snapshot()
const calendarFile = (rows) => ({
  ...existing,
  files: [...existing.files, ['calendar-0-local.json', new TextEncoder().encode(JSON.stringify(rows))]],
})
const deleted = { source_id: 'former', removed: true }
const restored = await open(calendarFile([recurring, deleted]), module, now)
assert.equal(restored.call('status').device, member.device)
for (const rows of [
  false,
  [{ ...recurring, ends_at: day }],
  [deleted, deleted],
  [{ source_id: 'x', removed: 1 }],
])
  await assert.rejects(open(calendarFile(rows), module, now), /saved calendar/)
console.log('PASS calendar instants, saved source rows, to-do timing, reminder and board input refusals')

const photo = { collection: tasks[0].id, ref_key: 'sample:golden-plate' }
const proof = new Uint8Array(readFileSync('ui/album/sunset.jpg'))
assert(accepts('add_photo_pick', { ...photo, jpeg: proof }))
assert(accepts('set_photo', { entity: member.person, jpeg: proof }))
assert(accepts('set_photo', { entity: member.person, jpeg: proof, revision: 'a'.repeat(64) }))
for (const revision of [null, 1, '', 'no comparison'])
  assert(!accepts('set_photo', { entity: member.person, jpeg: proof, revision }))
assert(!accepts('add_photo_pick', { ...photo, file: tasks[0].id, jpeg: proof }))
const savedPhotos = call('photo_collections')
{
  const { groupDelivery } = await import('../.build/inputs/groupDelivery.js')
  const send = groupDelivery()
  const device = {
    status: call('status'),
    write(op, args, message, refused, token) {
      const answer = call(op, args, 0, token)
      if (!lost) {
        lost = answer
        return
      }
      if (corrupt) return { ...answer, collection: tasks[0].id }
      return answer
    },
  }
  let lost,
    corrupt = false
  const actions = () => [
    ['add_photo_collection', { collection: { title: 'Snow day' } }],
    ['add_photo_pick', { jpeg: proof.slice() }, 'collection'],
  ]
  const listed = () => call('photo_collections').collections.filter((c) => c.title === 'Snow day')
  assert.equal(send(device, actions(), false), undefined)
  assert.equal(listed().length, 1)
  corrupt = true
  assert.throws(() => send(device, actions(), false), /read the saved changes/)
  corrupt = false
  const saved = send(device, actions(), false)
  assert.equal(saved.repeated, true)
  assert.equal(saved.collection, lost.collection)
  assert.deepEqual(saved.entry, lost.entry)
  assert.deepEqual(
    listed().map((c) => c.id),
    [lost.collection],
  )
  const undo = (added) =>
    call('group', {
      actions: added.entry
        .slice()
        .reverse()
        .map((entry) => ['undo', { entry }]),
    })
  undo(saved)
  assert.deepEqual(listed(), [])
  lost = undefined
  assert.equal(send(device, actions(), false), undefined)
  const changed = actions()
  changed[1][1].jpeg = new Uint8Array(readFileSync('ui/album/cabin.jpg'))
  const second = send(device, changed, false)
  assert.notEqual(lost.collection, second.collection)
  assert.equal(listed().length, 2)
  undo(second)
  undo(lost)
  assert.deepEqual(listed(), [])
  console.log(
    'PASS grouped save remembers a lost or mismatched receipt and distinguishes different selected photos',
  )
}
{
  const { albumDelivery, vote, removeAlbum, removePick } =
    await import('../.build/inputs/photoActions.js')
  let missing, receipt
  const device = {
    status: call('status'),
    write(op, args, message, refused, token) {
      receipt = call(op, args, 0, token)
      if (!missing) {
        missing = receipt
        return
      }
      return receipt
    },
  }
  const values = { title: 'At the park', kind: 'collection', year: null, note: null }
  const save = albumDelivery()
  assert.equal(save(device, values), undefined)
  const collection = save(device, values)
  assert.equal(collection, missing.collection)
  assert.equal(receipt.repeated, true)
  assert(!returns('add_photo_collection', { ...receipt, collection: tasks[0].id }))
  assert(!accepts('remove_photo_collection', { collection }))
  const page = () => call('photo_collection', { collection })
  const { collection: original } = page()
  const edit = albumDelivery(original)
  const changed = (error) => error.code === 'record_changed'
  const pick = { collection, ref_key: 'immich:lake', destination: original.destination }
  assert(!accepts('add_photo_pick', { ...pick, destination: null }))
  assert.throws(
    () => call('add_photo_pick', pick, 0, crypto.randomUUID()),
    (e) => e.code === 'bad_argument',
  )
  assert.deepEqual(call('sync').stopped, [])
  const added = call('add_photo_pick', pick, 1)
  assert(!returns('add_photo_pick', { ...added, pick: collection }))
  assert.deepEqual(call('sync').stopped, [])
  assert.equal(page().picks.length, 1)
  assert.throws(() => edit(device, { ...values, kind: 'frame' }), changed)
  assert.throws(() => removeAlbum(device, original), changed)
  const reviewed = page()
  assert.equal(vote(device, reviewed.picks[0]).voted, true)
  assert.equal(page().collection.revision, reviewed.collection.revision)
  call('undo', { entry: receipt.entry })
  assert.equal(page().picks[0].votes, 0)
  assert.equal(albumDelivery(reviewed.collection)(device, { ...values, kind: 'frame' }), collection)
  const group = { actions: [['add_photo_pick', { ...pick, ref_key: 'sample:sunset.jpg', jpeg: proof }]] }
  assert.throws(() => call('group', group), changed)
  assert.equal(page().picks.length, 1)
  const fresh = page().collection
  group.actions[0][1].destination = fresh.destination
  assert.throws(
    () => call('group', group),
    (error) => error.code === 'id_reused',
  )
  const approved = { actions: [...group.actions] }
  const saved = call('group', approved)
  assert.equal(saved.entry.length, 1)
  assert.equal(page().picks.length, 2)
  call('undo', { entry: saved.entry[0] })
  assert.deepEqual(call('group', approved), { ...saved, repeated: true })
  assert.equal(page().picks.length, 1)
  removePick(device, page().picks[0])
  assert.equal(page().picks.length, 0)
  removeAlbum(device, page().collection)
  console.log('PASS photo review across devices, visible destination, one proof and retry after Undo')
}
{
  const { contactDelivery } = await import('../.build/inputs/contactActions.js')
  let lost, acknowledged
  const device = {
    write(op, args, message, refused, token) {
      const receipt = call(op, args, 0, token)
      if (!lost) {
        lost = receipt
        return
      }
      acknowledged = receipt
      return receipt
    },
  }
  const add = contactDelivery()
  const values = { label: 'The Okafors', city: 'Evanston' }
  const tags = ['family', 'neighbors']
  assert.equal(add(device, values, tags), undefined)
  const id = add(device, values, tags)
  assert.equal(id, lost.contact)
  assert.equal(acknowledged.repeated, true)
  assert(!returns('add_contact', { ...lost, contact: tasks[0].id }))
  const get = () => call('contact_get', { contact: id }).contact
  const original = get()
  const edit = contactDelivery(original)
  const review = { id, before: { ...values, tags }, tags: ['Book Club'] }
  for (const broken of [null, {}, { ...review, tags: null }, { ...review, before: {} }]) {
    const args = { contact: id, change: { city: 'Chicago', review: broken } }
    assert(!accepts('change_contact', args))
    assert.throws(
      () => call('change_contact', args),
      (e) => e.code === 'bad_argument',
    )
  }
  assert.throws(
    () => edit(device, { ...values, city: 'Chicago' }, ['___']),
    (e) => e.code === 'blank',
  )
  assert.deepEqual(get(), original)
  assert.deepEqual(call('sync').stopped, [])
  call('change_contact', { contact: id, change: { street1: '77 Elm Ave' } }, 1)
  call('set_contact_tags', { contact: id, tags: ['pool', 'neighbors'] }, 1)
  assert.deepEqual(call('sync').stopped, [])
  const latest = get()
  assert.throws(
    () => edit(device, { ...values, street1: '12 Oak St' }, []),
    (e) => e.code === 'record_changed',
  )
  assert.deepEqual(get(), latest)
  lost = undefined
  const draft = { ...values, city: 'Chicago' }
  assert.equal(edit(device, draft, ['family', 'book_club']), undefined)
  assert.equal(get().street1, '77 Elm Ave')
  assert.equal(get().city, 'Chicago')
  assert.deepEqual(get().tags, ['book_club', 'pool'])
  call('undo', { entry: lost.entry })
  assert.equal(edit(device, draft, ['family', 'book_club']), id)
  assert.equal(acknowledged.repeated, true)
  assert.equal(acknowledged.entry, lost.entry)
  assert.deepEqual(get(), latest)
  call('remove_contact', { contact: id })
  console.log('PASS contact draft, merged tags, one address Undo and retry after missing replies')
}
{
  const { inspectFile, compareFile, importDelivery } = await import('../.build/inputs/contactImport.js')
  const args = { csv: 'Name,Street,ZIP\nThe Riveras,85 Birch Lane,62712\n', year: '2026' }
  const contact = { label: 'The Riveras', postal_code: '62712', street1: '20 Pine St' }
  let lost
  const device = {
    read: call,
    write(op, fields, message, refused, token) {
      assert.equal(typeof fields.revision, 'string')
      const receipt = call(op, fields, 0, token)
      if (!lost) {
        lost = receipt
        return
      }
      return receipt
    },
  }
  const review = () => inspectFile(device, args).current
  const initial = review()
  assert.equal(initial.preview.counts.new, 1)
  assert(!returns('contacts_preview_csv', { preview: { ...initial.preview, revision: undefined } }))
  assert(!accepts('contacts_import_csv', { ...args, revision: null }))
  assert(!accepts('contacts_import_csv', { ...args, revision: 'invalid' }))
  const { contact: id } = call('add_contact', { contact }, 1)
  assert.deepEqual(call('sync').stopped, [])
  const next = review()
  assert.equal(next.preview.rows[0].id, id)
  assert(compareFile(initial, next).needsReview)
  assert.throws(
    () => importDelivery()(device, initial),
    (e) => e.code === 'record_changed',
  )
  const { contact: second } = call('add_contact', { contact }, 1)
  assert.deepEqual(call('sync').stopped, [])
  const ambiguous = review()
  assert.deepEqual(ambiguous.preview.rows[0].problems, ['ambiguous_household'])
  assert(compareFile(next, ambiguous).needsReview)
  assert.throws(
    () => importDelivery()(device, next),
    (e) => e.code === 'record_changed',
  )
  const get = (contact) => call('contact_get', { contact }).contact
  for (const row of [id, second]) assert.equal(get(row).street1, contact.street1)
  call('remove_contact', { contact: second })
  const approved = review()
  const send = importDelivery()
  assert.equal(send(device, approved), undefined)
  assert.equal(lost.updated, 1)
  assert.equal(get(id).street1, '85 Birch Lane')
  call('undo', { entry: lost.entries[0] })
  const receipt = send(device, approved)
  assert(receipt.repeated)
  assert.deepEqual(receipt.entries, lost.entries)
  assert.equal(get(id).street1, contact.street1)
  call('remove_contact', { contact: id })
  console.log('PASS address file review, ambiguous matches and retry after Undo')
}
{
  const { readLibrary, clear, take } = await import('../.build/inputs/hubBrowser.js')
  const origin = { device: member.device, mode: 'example', today: day }
  const catalog = {
    albums: [{ id: 'outdoors', name: 'Out and about', asset_count: 1, feed_url: '' }],
    filters: { people: [], library_search_enabled: true },
  }
  const photo = {
    asset_id: 'plate-day',
    source_ref: 'sample',
    thumb_url: '',
    display_url: '',
    original_url: '',
  }
  const query = (filter, result) =>
    readLibrary(
      (op, input) => {
        assert.equal(op, 'hub_library_demo')
        if (input.read === 'catalog') return catalog
        return result(input)
      },
      origin,
      { ...clear, ...filter },
      take,
    )
  assert.equal(
    query({ album: 'outdoors' }, (input) => {
      assert.equal(input.album, 'outdoors')
      return { album: input.album, assets: [photo] }
    }).visibleCount,
    1,
  )
  catalog.albums.unshift({ ...catalog.albums[0], id: 'park' })
  assert.equal(
    query({ album: 'outdoors' }, (input) => {
      assert.equal(input.album, 'outdoors')
      return { album: input.album, assets: [photo] }
    }).visibleCount,
    1,
  )
  assert.throws(
    () => query({ album: 'outdoors' }, () => ({ album: 'other', assets: [photo] })),
    /album changed/,
  )
  assert.throws(() => query({ album: 'missing' }, assert.fail), /album is unavailable/)
  assert.throws(() => query({ words: 'beach' }, () => ({ page: 2, assets: [photo] })), /page changed/)
  assert(query({ words: 'a'.repeat(limits.maxHubPhotoSearchQuery + 1) }, assert.fail).tooLong)
  catalog.filters.library_search_enabled = false
  const browse = query({ words: 'beach', who: ['Jo'] }, (input) => {
    assert.equal(input.read, 'feed')
    assert(!input.filter)
    return { assets: [photo] }
  })
  assert.equal(browse.searchable, false)
  assert.equal(browse.filtering, false)
  console.log(
    'PASS library uses catalog IDs and omits unsupported searches, rejecting wrong albums and pages',
  )
}
const savedContacts = call('contacts_list')
for (const [op, args] of [
  ['add_photo_pick', { ...photo, path: 'selected.jpg' }],
  ['add_photo_pick', { ...photo, jpeg: new Uint8Array([0xff, 0xd8]) }],
  ['set_photo', { entity: member.person, jpeg: new Uint8Array(1024 * 1024 + 1) }],
  ['add_contact', { contact: { label: 'Riveras', tags: [1] } }],
  ['set_card_year', { contact: tasks[0].id, year: '2026', sent_on: '2026-02-29' }],
  ['contacts_import_csv', { csv: 'label,city', mapping: { city: true } }],
  ['contacts_export_csv', { format: 'pdf' }],
  ['hub_frame_demo', { device: member.device, mode: 'example', today: day, read: 'search', filter: {} }],
  [
    'hub_library_demo',
    { device: member.device, mode: 'example', today: day, read: 'search', filter: { people: [true] } },
  ],
]) {
  assert(!accepts(op, args))
  assert.throws(
    () => call(op, args),
    (e) => e.code === 'bad_argument',
  )
}
assert.deepEqual(call('photo_collections'), savedPhotos)
assert.deepEqual(call('contacts_list'), savedContacts)
assert(!returns('contacts_list', { contacts: [{ ...savedContacts.contacts[0], card_years: '2026' }] }))
assert(
  !returns('photo_collections', { collections: [{ ...savedPhotos.collections[0], pick_count: -1 }] }),
)
console.log(
  'PASS photo selection and file boundaries, contact dates, CSV mapping and Frame hub requests',
)
const withCards = savedContacts.contacts
  .map(({ id }) => call('contact_get', { contact: id }).contact)
  .find((c) => c.card_years.length)
assert(withCards)
assert.deepEqual(savedContacts.contacts.find((c) => c.id === withCards.id).card_years, [])
assert.equal(withCards.card_years[0].year, '2026')
console.log('PASS contact details retain yearly cards omitted by the address index')

const indexBefore = call('home_lists')
assert(returns('home_lists', indexBefore))
const { guide } = indexBefore.lists
assert(guide.areas.kitchen.visible)
assert(guide.areas.care.rows.every((id) => indexBefore.lists.providers.some((p) => p.id === id)))
const fake = '0'.repeat(32)
for (const damage of [
  (g) => {
    g.areas.kitchen.visible = 'false'
  },
  (g) => {
    g.areas.kitchen.rows = [fake]
  },
  (g) => {
    g.areas.kitchen.suggestions = [{ action: 'grant', kind: 'fridge' }]
  },
  (g) => {
    g.areas.vehicles.suggestions = [{ action: 'vehicle', kind: 'future' }]
  },
  (g) => {
    g.areas.care.suggestions = [{ action: 'provider', kind: 'dentist', subject: fake }]
  },
  (g) => {
    g.filter_units.push(fake)
  },
  (g) => {
    g.bookmark_areas[fake] = 'systems'
  },
]) {
  const changed = structuredClone(indexBefore)
  damage(changed.lists.guide)
  assert(!returns('home_lists', changed))
}
const { targetRecords, manualTargets } = await import('../.build/inputs/householdRules.js')
const groupSample = {
  animals: [{ id: 'pet' }],
  people: [{ id: 'sam' }, { id: 'jo', lives_here: false }],
  vehicles: [
    { id: 'bike', kind: 'bicycle' },
    { id: 'auto', kind: 'car' },
  ],
  appliances: [{ id: 'unit' }],
}
for (const [job, focus, whole, ids] of [
  ['doctor', null, true, ['sam', 'jo']],
  ['mechanic', null, true, ['bike', 'auto']],
  ['insurer', 'car_insurance', false, ['auto']],
  ['insurer', 'pet_insurance', false, ['pet']],
  ['insurer', 'home_insurance', true, []],
  ['insurer', null, true, ['sam', 'pet', 'bike', 'auto']],
  ['plumber', null, true, ['unit', 'sam', 'pet']],
]) {
  assert.equal(manualTargets(job, focus).whole, whole)
  assert.deepEqual(
    targetRecords(groupSample, job, focus).map((r) => r.id),
    ids,
  )
}
console.log('PASS area references, stale rows and the distinct manual coverage and provider targets')
assert(!returns('home_lists', { lists: { ...indexBefore.lists, vehicles_list: false } }))
assert(!returns('home_lists', { lists: { ...indexBefore.lists, animals_list: 'missing' } }))
const sam = member.person
const pageBefore = call('entity_page', { entity: sam, today: day }).page
{
  const { matchesAnswer } = await import('../.build/inputs/contracts/operations.js')
  const requested = { entity: sam, today: day }
  assert(matchesAnswer('entity_page', requested, { page: pageBefore }))
  assert(!matchesAnswer('entity_page', requested, { page: { ...pageBefore, id: '1'.repeat(32) } }))
  const shown = (value_kind, value) => ({
    page: {
      ...pageBefore,
      typed: [{ id: 'field', label: 'Value', value_kind, value, choices: [], value_label: null }],
    },
  })
  for (const [kind, answer] of [
    ['number', '12'],
    ['number', 12.5],
    ['yes_no', 'false'],
    ['text', true],
  ])
    assert(!returns('entity_page', shown(kind, answer)))
  for (const [kind, answer] of [
    ['number', null],
    ['number', 12],
    ['yes_no', false],
    ['text', '12'],
  ])
    assert(returns('entity_page', shown(kind, answer)))
  console.log(
    'PASS Household pages belong to the requested record and deliver the right types for their controls',
  )
}
assert(returns('set_household', { id: 'household', entry: null }))
assert(!returns('set_household', { id: sam, entry: null }))
assert(!returns('set_colour', { id: 'household', entry: null }))
const birthday = (value) => ({ entity: sam, change: { fields: { type: 'person', birthday: value } } })
assert(accepts('change_entity', birthday('--02-29')))
assert(accepts('change_entity', birthday(null)))
assert(accepts('change_entity', { entity: sam, change: { fields: { type: 'person' } } }))
for (const [op, args] of [
  ['change_entity', birthday('--02-30')],
  ['change_entity', birthday('2026')],
  ['add_entity', { entity: { name: 'Rivera', fields: { type: 'people' } } }],
  ['add_entity', { entity: { name: 'Family car', fields: { type: 'vehicle', year: '2026' } } }],
  [
    'add_entity',
    {
      entity: { name: 'Dryer', fields: { type: 'appliance' } },
      with: { todos: [{ title: 'Lint', timing: { way: 'routine' } }] },
    },
  ],
  ['edit_entity', { entity: sam, edit: { change: { name: 'Someone' } } }],
  ['edit_entity', { entity: sam, edit: { revision: pageBefore.edit_revision, add_names: [4] } }],
  ['remove_note', { note: sam }],
  ['change_note', { note: sam, revision: 'old' }],
  ['answer_question', { question: 'pets', answer: { answer: 'names', names: [null] } }],
  ['set_household_app', { app: 'lists', enabled: 0 }],
  ['set_private', { table: 'entity', row: sam, private: true }],
  ['merge_people', { from: sam }],
]) {
  assert(!accepts(op, args), op)
  assert.throws(
    () => call(op, args),
    (e) => e.code === 'bad_argument',
  )
}
assert.deepEqual(call('entity_page', { entity: sam, today: day }).page, pageBefore)
assert.deepEqual(call('home_lists'), indexBefore)
const frameIndex = Array.from({ length: coreOfFamily.count }, (_, index) =>
  call('status', {}, index),
).findIndex((s) => s.role === 'shared')
assert(frameIndex >= 0)
const frameLists = call('home_lists', {}, frameIndex).lists
assert(frameLists.people.length)
assert.equal(frameLists.guide, undefined)
assert(!returns('home_lists', { lists: { ...frameLists, guide } }))
assert.equal(frameLists.people[0].jobs, undefined)
assert.equal(frameLists.appliances.length, 0)
assert.equal(call('household', {}, frameIndex).household.address, undefined)
console.log('PASS Household row IDs, partial birthdays, list states, revisions and Frame projections')

const { runTools, chunk } = await import('../.build/inputs/contracts/inference.js')
assert(
  chunk({
    choices: [{ delta: { content: null, tool_calls: [{ index: 0, function: { arguments: '{"' } }] } }],
  }),
)
for (const delta of [
  { content: {} },
  { tool_calls: [{ index: -1 }] },
  { tool_calls: [{ index: 0, function: { name: [] } }] },
])
  assert(!chunk({ choices: [{ delta }] }))
const described = call('ask_describe', { today: day })
const toolNames = new Set(described.tools.map((t) => t.function.name))
const pears = { op: 'add_items', list: 'Groceries', items: 'Pears' }
const action = {
  type: 'function',
  id: 'one',
  function: { name: 'list_write', arguments: JSON.stringify(pears) },
}
const nextCall = (args, name = 'list_write') => ({
  type: 'function',
  id: 'two',
  function: { name, arguments: args },
})
const idle = new AbortController()
let invoked = 0
const count = () => {
  invoked++
  return { text: 'ok' }
}
for (const batch of [
  [],
  [action, ...Array(1)],
  [action, , action],
  [action, nextCall('{}', 'set_role')],
  [action, nextCall('{')],
  [action, nextCall('[]')],
  [action, nextCall('null')],
  [action, nextCall('{"fields":{"name":["nested"]}}')],
  [action, nextCall('{"items":1e1000}')],
])
  await assert.rejects(runTools(batch, toolNames, 3, idle.signal, count))
await assert.rejects(runTools([action, action], toolNames, 1, idle.signal, count))
await assert.rejects(runTools([action], toolNames, 1, AbortSignal.abort(), count))
assert.equal(invoked, 0)
const stop = new AbortController()
await assert.rejects(
  runTools([action, nextCall('{}')], toolNames, 2, stop.signal, () => {
    stop.abort()
    return count()
  }),
)
assert.equal(invoked, 1)
console.log('PASS structured model deltas, whole-batch limits, tool names and cancellation')

const chats = call('ask_chats').chats
const { chat } = call('ask_begin', { question: 'Add pears to Groceries.' })
const active = { chat, today: day }
const beforePears = call('list').list.to_get
const invoke = (name, args) => call('ask_tool', { ...active, name, arguments: args })
const response = await runTools([action], toolNames, described.max_lookups, idle.signal, invoke)
assert.equal(response.drafts, 1)
assert.equal(response.messages[0].tool_call_id, 'one')
const { line } = call('ask_answer', { chat, text: '' })
assert.equal(line.proposals.length, 1)
const [card] = line.proposals
const cardTarget = { chat, message: line.id, proposal: card.id }
{
  const { editable, editChanges } = await import('../.build/inputs/ask/review.js')
  const review = (v) => overlay.valid({ name: 'editProposal', card: v, args: cardTarget })
  const [items] = card.edit_fields
  assert.equal(items.key, 'items')
  for (const edit_fields of [
    [items, items],
    [{ ...items, kind: 'email' }],
    [{ ...items, key: 'list_id' }],
  ])
    assert(!review({ ...card, edit_fields }))
  assert(!review({ ...card, payload: { items: 'Pears' } }))
  const fields = editable(card)
  assert.equal(fields[0].initial, 'Pears')
  assert.deepEqual(editChanges(fields, { items: ' Pears ', title: 'ignored' }), {})
  assert.equal(editChanges(fields, { items: ', \n , ' }), null)
  assert.deepEqual(editChanges(fields, { items: 'Pasta, Beans\nBread  ' }), {
    items: ['Pasta', 'Beans', 'Bread'],
  })
  const empty = { ...card, op: 'create_list', payload: { items: [] } }
  assert(review(empty))
  assert.deepEqual(editChanges(editable(empty), {}), {})
  const named = editable({ ...card, payload: { items: ['Apples, green'] } })
  assert.deepEqual(editChanges(named, { items: named[0].initial }), {})
  const dates = editable({
    ...card,
    payload: { starts: '2026-12-31', notes: null },
    edit_fields: [
      { key: 'starts', label: 'Starts', kind: 'event_time' },
      { key: 'notes', label: 'Notes', kind: 'multiline' },
      { key: 'due', label: 'Due', kind: 'day' },
    ],
  })
  assert.equal(editChanges(dates, { starts: '2027-01-01 24:15' }), null)
  assert.equal(editChanges(dates, { due: '2027-02-29' }), null)
  assert.deepEqual(
    editChanges(dates, { starts: '2027-01-01 12:15', notes: '  Cake  ', list_id: 'ignored' }),
    { starts: '2027-01-01T12:15', notes: 'Cake' },
  )
  assert.equal(editChanges(editable({ ...card, edit_fields: undefined }), {}), null)
  const applied = { ...card, status: { state: 'applied', entry_id: chat, auto: false } }
  const done = { id: line.id, entry: chat, repeated: false }
  const { sameCard } = await import('../.build/inputs/contracts/ask.js')
  assert(sameCard(cardTarget, { proposal: applied, done }))
  assert(!sameCard({ ...cardTarget, proposal: 'other' }, { proposal: applied, done }))
  assert(returns('ask_confirm_proposal', { proposal: applied, done }))
  assert(!returns('ask_confirm_proposal', { proposal: applied, done: { ...done, entry: null } }))
  assert(!returns('ask_confirm_proposal', { proposal: card, done }))
  assert(!returns('ask_dismiss_proposal', { proposal: applied }))
  assert(!returns('ask_undo_proposal', { proposal: { ...card, status: { state: 'undone' } } }))
  console.log('PASS review only the advertised fields and require matching Ask change receipts')
}
assert(overlay.valid({ name: 'editProposal', card, args: cardTarget }))
assert(!overlay.valid({ name: 'editProposal', card, args: { ...cardTarget, proposal: card.id + '!' } }))
assert(
  !overlay.valid({
    name: 'editProposal',
    card: { ...card, status: { state: 'dismissed' } },
    args: cardTarget,
  }),
)
assert(
  !overlay.valid({ name: 'editProposal', card: { ...card, payload: { title: {} } }, args: cardTarget }),
)
for (const bad of [
  { edit: { op: 'remove_items' } },
  { edit: { items: [] } },
  { edit: { items: [''] } },
  { edit: { items: 'Pears' } },
  { edit: { title: 1 } },
  { edit: { title: '' } },
  { message: undefined },
  { proposal: '' },
])
  assert.throws(
    () => call('ask_confirm_proposal', { today: day, ...cardTarget, ...bad }),
    (e) => e.code === 'bad_argument',
  )
assert.deepEqual(call('list').list.to_get, beforePears)
assert.equal(call('ask_chat', { chat }).active, false)
assert.equal(call('ask_chats').chats.length, chats.length + 1)
assert.equal(
  call('ask_confirm_proposal', { today: day, ...cardTarget }).proposal.status.state,
  'applied',
)
assert.equal(call('list').list.to_get.length, beforePears.length + 1)
assert.equal(call('ask_undo_proposal', cardTarget).proposal.status.state, 'undone')
assert.deepEqual(call('list').list.to_get, beforePears)
call('ask_delete_chat', { chat })
assert.deepEqual(call('ask_chats').chats, chats)
console.log('PASS WASI Ask review identity, field restrictions, single confirmation, undo and delete')

// The browser rejects an invalid action or dependency before staging files
// or invoking the first write. Rust also validates the encoded transaction.
{
  const listAction = ['add_list', { name: 'Rivera jobs' }]
  const link = ['set_private', { table: 'list', private: true }, 'row']
  const privateList = { table: 'list', row: groceries.id, private: true }
  const beforeGroup = call('lists')
  const beforeUnsent = call('status').unsent
  for (const actions of [
    [],
    [null],
    [listAction, ...Array(1)],
    [listAction, , link],
    Array(257).fill(listAction),
    [link],
    [listAction, ['sync', {}]],
    [listAction, ['constructor', {}]],
    [listAction, ['add_list', {}]],
    [listAction, ['set_private', privateList, 'row']],
    [listAction, ['set_private', link[1], 'row', true]],
    [listAction, ['set_private', { table: 'todo', private: true }, 'row']],
    [listAction, ['set_private', link[1], 'entity']],
    [listAction, ['set_colour', { colour: 'red' }, 'entity']],
    [listAction, ['add_photo_pick', { ref_key: 'first' }, 'collection']],
    [listAction, ['tie_appointment', { todo: tasks[0].id }, 'event']],
    [
      listAction,
      ['change_list', { list: groceries.id, name: 'Unwanted', jpeg: new Uint8Array([255, 216, 255]) }],
    ],
    [listAction, ['set_photo', { path: '/tmp/picked.jpg' }, 'entity']],
    [listAction, ['undo', { entry: 'yesterday' }]],
  ]) {
    assert(!accepts('group', { actions }))
    assert.throws(
      () => call('group', { actions }),
      (e) => e.code === 'bad_argument',
    )
  }
  assert.deepEqual(call('lists'), beforeGroup)
  assert.equal(call('status').unsent, beforeUnsent)
  const grouped = { actions: [listAction, link] }
  const made = call('group', grouped)
  assert.equal(made.entry.length, 2)
  assert(call('list', { list: made.id }).list.private)
  assert.deepEqual(call('group', grouped), { ...made, repeated: true })
  call('set_household_app', { app: 'lists', enabled: false })
  assert.throws(
    () => call('group', grouped),
    (e) => e.code === 'not_there',
  )
  call('set_household_app', { app: 'lists', enabled: true })
  assert.deepEqual(call('group', grouped), { ...made, repeated: true })
  const { undoEntries } = await import('../.build/inputs/undoActions.js')
  const { checkedReceipt } = await import('../.build/inputs/contracts/edits.js')
  const entries = made.entry.slice()
  const seen = []
  const device = {
    shared: true,
    status: { role: 'shared' },
    write(op, args) {
      seen.push({ op, args })
      if (op === 'group') return call(op, args)
    },
  }
  undoEntries(device, entries)
  assert.equal(seen.length, 0)
  undoEntries(device, entries[0])
  assert.equal(seen.pop().op, 'undo_on_screen')
  device.status.role = 'grown_up'
  undoEntries(device, entries[0])
  assert.equal(seen.pop().op, 'undo')
  device.shared = false
  const reversed = undoEntries(device, entries)
  const actions = seen.pop().args.actions
  assert.deepEqual(entries, made.entry)
  assert.deepEqual(
    actions,
    entries
      .slice()
      .reverse()
      .map((entry) => ['undo', { entry }]),
  )
  assert.equal(reversed.undoes, entries.at(-1))
  assert.equal(reversed.entry.length, 2)
  assert.throws(() => checkedReceipt(actions[0], { ...reversed, undoes: entries[0] }))
  assert.throws(() => checkedReceipt(actions[0], { entry: reversed.entry }))
  const legacy = { entry: reversed.entry, repeated: true }
  assert.deepEqual(checkedReceipt(actions[0], legacy), legacy)
  assert.deepEqual(call('lists'), beforeGroup)
  console.log('PASS checked grouped action types, link targets, duplicate delivery and undo')
}

// A test-only view over the same lists. It adds no stored ID, command or privilege.
{
  const { resolveApps, installedApps, shortcutOrder } = await import('../.build/inputs/appAccess.js')
  const current = call('household').household
  assert(!accepts('set_household_app', { app: 'packing', enabled: true }))
  for (const unknown of ['packing', 'constructor', '__proto__', 'list', 'lstis']) {
    assert(!overlay.valid({ name: 'enableApp', app: unknown, clear() {} }))
    assert(!accepts('set_household_app', { app: unknown, enabled: false }))
  }
  const supported = ['lists', 'packing']
  const catalog = [...supported]
  const resolve = (enabled, local = supported, shared = false, adult = true) =>
    resolveApps(
      catalog,
      local,
      {
        apps: { ...current.apps, packing: enabled },
        app_access: { ...current.app_access, packing: current.app_access.lists },
        can_manage_apps: current.can_manage_apps,
      },
      shared,
      adult,
    )
  const off = resolve(false)
  assert.deepEqual(off.discoverable, ['packing'])
  assert.deepEqual(off.available, ['lists'])
  assert.deepEqual(resolve(true).available, ['lists', 'packing'])
  assert.deepEqual(resolve(true, ['lists']).available, ['lists'])
  assert.deepEqual(resolve(false, ['lists']).discoverable, [])
  assert.deepEqual(resolve(true, supported, true).available, [])
  assert.deepEqual(resolve(false, supported, false, false).discoverable, [])
  assert.deepEqual(resolve(false, supported, false, false).available, ['lists'])
  assert.deepEqual(resolve(true, [...supported, 'constructor']).supported, supported)
  // Opening still requires the underlying Lists operation. This installation
  // has no connected list importer. A person can add a packing item by hand.
  const packing = (model) => (model.available.includes('packing') ? call('list').list : undefined)
  assert.equal(packing(resolve(false)), undefined)
  assert.equal(packing(resolve(true, ['lists'])), undefined)
  const first = packing(resolve(true))
  const saved = call('add_list_items', { list: first.id, text: 'Sleeping bag' })
  assert.equal(packing(resolve(false)), undefined)
  assert(packing(resolve(true)).to_get.some((item) => item.id === saved.id))
  call('undo', { entry: saved.entry })
  assert.deepEqual(packing(resolve(true)).to_get, first.to_get)
  const appAccess = installedApps(current, false, true)
  assert.deepEqual(shortcutOrder({ appAccess, pref: () => ['lists', 'unknown', 'lists', 'photos'] }), [
    'lists',
    'photos',
    'chores',
    'contacts',
  ])
  const screen = installedApps(call('household', {}, 2).household, true, false)
  assert.deepEqual(screen.available, ['chores', 'lists'])
  assert(screen.frames && !screen.has('photos') && !screen.has('contacts'))
  assert(!screen.manage && !screen.discoverable.length)
  const unavailable = installedApps({ ...current, app_access: { photos: 'frame' } }, false, true)
  assert.deepEqual(unavailable.available, [])
  assert.deepEqual(unavailable.settings, [])
  assert(!unavailable.frames)
  console.log('PASS optional view registration, disabled, unsupported, pins, role and frame boundaries')
}
