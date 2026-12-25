// Exercise the browser ABI and the actual mailbox without a model. This
// drives structured tools directly, never simulating model text or inference.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { build } from 'esbuild'
import { wasi } from '@bjorn3/browser_wasi_shim'
await build({
  entryPoints: ['ui/core.ts', 'ui/riveras.ts', 'ui/untagged.ts', 'ui/sqliteFiles.ts', 'ui/ask/speed.ts'],
  bundle: true,
  outdir: '.build/check',
  format: 'esm',
})
const { open, Refusal } = await import('../.build/check/core.js')
const { prepareRiveras } = await import('../.build/check/riveras.js')
const { untaggedCalendar } = await import('../.build/check/untagged.js')
const { DatabaseDirectory, restoreFiles } = await import('../.build/check/sqliteFiles.js')
{
  const bytes = Uint8Array.of(10, 20, 30, 40)
  const keep = restoreFiles('copy')(bytes)
  const take = restoreFiles('take')
  const part = take(bytes.subarray(1, 3))
  const owned = take(bytes)
  const duplicate = take(bytes)
  assert.equal(owned.data.buffer, bytes.buffer)
  assert.deepEqual(part.data, Uint8Array.of(20, 30))
  assert.equal(part.data.buffer.byteLength, 2)
  owned.data.fill(0)
  for (const independent of [keep, duplicate])
    assert.deepEqual(independent.data, Uint8Array.of(10, 20, 30, 40))
  assert.deepEqual(part.data, Uint8Array.of(20, 30))
  console.log(
    'PASS owned WASI file transfer, isolation of snapshots, repeated buffers and partial views',
  )
}
{
  const files = new DatabaseDirectory('/tmp', new Map())
  const handle = (flags = 0, fdFlags = 0) => {
    const { ret, fd_obj } = files.path_open(0, 'sample.sqlite', flags, 0n, 0n, fdFlags)
    assert.equal(ret, wasi.ERRNO_SUCCESS)
    return fd_obj
  }
  const a = handle(wasi.OFLAGS_CREAT)
  const b = handle()
  const page = new Uint8Array(4096).fill(127)
  const allocations = new Set()
  for (let i = 0; i < 64; i++) {
    assert.equal(a.fd_write(page).nwritten, page.byteLength)
    allocations.add(a.file.data.buffer)
  }
  assert.ok(allocations.size < 16)
  assert.equal(b.fd_filestat_get().filestat.size, 64n * 4096n)
  assert.equal(b.fd_pread(128, 64n * 4096n - 1n).data.length, 1)
  assert.equal(b.fd_filestat_set_size(2n), 0)
  assert.equal(a.fd_filestat_get().filestat.size, 2n)
  assert.equal(b.fd_pwrite(Uint8Array.of(3), 5n).nwritten, 1)
  assert.equal(b.fd_tell().offset, 0n)
  assert.deepEqual([...a.file.data], [127, 127, 0, 0, 0, 3])
  const c = handle(0, wasi.FDFLAGS_APPEND)
  assert.equal(c.fd_tell().offset, 6n)
  assert.equal(c.fd_write(Uint8Array.of(4)).ret, 0)
  assert.equal(b.fd_allocate(6n, 3n), 0)
  assert.equal(b.fd_allocate(0n, 1n), 0)
  assert.deepEqual([...b.fd_read(20).data], [127, 127, 0, 0, 0, 3, 4, 0, 0])
  assert.equal(c.fd_pwrite(page, 1n << 40n).ret, wasi.ERRNO_FBIG)
  assert.equal(c.fd_filestat_set_size(-1n), wasi.ERRNO_INVAL)
  assert.equal(handle(wasi.OFLAGS_TRUNC).file.size, 0n)
  assert.equal(b.fd_allocate(0n, 2n), 0)
  assert.deepEqual([...a.file.data], [0, 0])
  console.log(
    'PASS WASI database page growth, readback, shared file handles, append, truncate and zero extension',
  )
}
const module = await WebAssembly.compile(readFileSync('.build/core.wasm'))
const today = '2026-12-14',
  now = Date.parse(today + 'T18:58:00Z')
{
  const { sample } = await import('../.build/check/ask/speed.js')
  const one = await sample(today, module)
  const { chat } = one('ask_begin', { question: "What's on tomorrow?" })
  const look = (name, args) => one('ask_tool', { chat, today, name, arguments: args }).text
  assert.match(look('entity_page', { name: 'Biscuit' }), /Paws & Claws/)
  assert.match(look('search', { words: 'dentist' }), /Eli dentist cleaning/)
  assert.match(look('whats_on', { when: 'tomorrow' }), /Nora swim practice/)
  one('ask_stop', { chat })
  const two = await sample(today, module)
  assert.notEqual(one('status').device, two('status').device)
  assert.equal(two('ask_chats').chats.length, 0)
  const { id } = two('add_entity', {
    entity: { name: 'Pepper', fields: { type: 'animal', kind: 'dog' } },
  })
  const turn = two('ask_begin', { question: "Who is Pepper's vet?" })
  const { text, lookup } = two('ask_tool', {
    chat: turn.chat,
    today,
    name: 'entity_page',
    arguments: { name: 'Pepper' },
  })
  assert.equal(lookup.entity, id)
  assert.ok(lookup.found)
  const { result } = JSON.parse(text)
  assert.equal(result.providers, undefined)
  assert.equal(result.provider_links, 'No provider is linked to this record.')
  two('ask_stop', { chat: turn.chat })
  console.log(
    'PASS isolated samples distinguish provider links, preserve lookup targets and keep chats separate',
  )
}
for (const type of ['phone', 'tablet', 'computer']) {
  const bare = await open(undefined, module, now)
  const start = {
    name: 'Sam',
    household: 'The Riveras',
    label: 'Sam’s ' + type,
    zone: 'Europe/London',
    week: 'monday',
  }
  if (type === 'computer')
    assert.throws(
      () => bare.call('start', { ...start, tablet: true, computer: true }),
      /Choose one device type/,
    )
  bare.call('start', { ...start, tablet: type === 'tablet', computer: type === 'computer' })
  const saved = await open(bare.snapshot(), module, now)
  assert.equal(saved.call('devices').devices[0].device_type, type)
  assert.throws(
    () => saved.call('start', { ...start, tablet: type !== 'tablet' }),
    (e) => e instanceof Refusal && e.code === 'already_set_up',
  )
  assert.equal(
    saved.call('devices').devices[0].device_type,
    type,
    'a refused setup must leave this device alone',
  )
  const household = saved.call('household').household
  assert.equal(household.week_starts, 'monday')
  assert.equal(household.apps.lists, false)
  assert.equal(household.apps.chores, false)
}
{
  const { call } = await open(undefined, module, now)
  call('start', {
    name: 'Sam',
    household: 'The Riveras',
    label: 'Phone',
    zone: 'Europe/London',
    week: 'monday',
    setup_children: true,
  })
  const story = JSON.parse(readFileSync('../../tools/harness/stars.json', 'utf8'))
  assert.deepEqual([story.earned, story.after_spending, story.after_merge], [3, 0, 0])
  const person = () =>
    call('add_entity', { entity: { name: story.child, fields: { type: 'person', role: 'child' } } }).id
  const [from, into, next] = [person(), person(), person()]
  const { id: chore } = call('add_chore', {
    chore: { title: story.chore, days: 127, stars: story.earned, for_whom: [from] },
  })
  const { id: reward } = call('add_reward', {
    reward: { title: story.reward, stars: story.earned, child: from },
  })
  const chart = () => call('chores', { on: story.date }).chores
  const row = (id) => chart().children.find((c) => c.child === id)
  const earned = call('tick_chore', { chore, child: from, on: story.date })
  const review = { reward, on: story.date, revision: row(from).goal.edit_revision }
  assert.equal(row(from).stars, story.earned)
  call('give_reward', review)
  assert.equal(row(from).stars, story.after_spending)
  const moved = call('merge_people', { from, into }, 0, 'merge-nora')
  const retry = call('merge_people', { from, into }, 0, 'merge-nora')
  assert.equal(retry.entry, moved.entry)
  assert.equal(row(into).stars, story.after_merge)
  assert.equal(row(into).chores[0].done.entry, moved.entry)
  assert.throws(
    () => call('give_reward', review),
    (e) => e.code === story.stale_approval,
  )
  call('undo', { entry: earned.entry })
  const before = chart()
  assert.throws(
    () => call('merge_people', { from: into, into: next }),
    (e) =>
      e instanceof Refusal &&
      e.code === 'chore_origin_unknown' &&
      e.message.includes('review the chore chart'),
  )
  assert.deepEqual(chart(), before)
  console.log('PASS moving spent stars preserves the reset and refuses an unverified second move')
}
for (const hasChildren of [false, true]) {
  const core = await open(undefined, module, now)
  const start = {
    name: 'Sam',
    household: 'The Riveras',
    label: 'Phone',
    zone: 'Europe/London',
    week: 'monday',
  }
  for (const invalid of [null, 'false', 1]) {
    assert.throws(() => core.call('start', { ...start, setup_children: invalid }))
  }
  core.call('start', { ...start, setup_children: hasChildren })
  const { apps, app_access, can_manage_apps } = core.call('household').household
  assert.equal(can_manage_apps, true)
  assert.deepEqual(app_access, {
    lists: 'personal',
    chores: 'personal',
    photos: 'personal',
    contacts: 'personal',
  })
  assert.deepEqual(apps, { lists: true, chores: hasChildren, photos: false, contacts: false })
  assert.throws(
    () => core.call('add_list_items', {}),
    (error) => error instanceof Refusal && error.code === 'bad_argument',
  )
  const first = core.call('add_list_items', { text: 'Apples' }, 0, 'first-apples')
  const again = () => core.call('add_list_items', { text: 'Apples' }, 0, 'already-there')
  const list = core.call('list').list.id
  const clear = () => core.call('clear_ticked', { list }, 0, 'clear-when-empty')
  assert.notEqual(first.id, list)
  assert.equal(core.call('add_list_items', { text: 'Apples' }, 0, 'first-apples').id, first.id)
  assert.equal(again().entry, null)
  assert.equal(clear().entry, null)
  const bought = core.call('tick_list_item', { item: first.id, ticked: true })
  assert.equal(again().entry, null)
  assert.equal(clear().entry, null)
  assert.equal(core.call('list').list.ticked[0].id, first.id)
  core.call('undo', { entry: bought.entry })
  const before = core.call('list').list.to_get
  core.call('set_household_app', { app: 'lists', enabled: false })
  const saved = await open(core.snapshot(), module, now)
  assert.equal(saved.call('household').household.apps.lists, false)
  for (const run of [
    () => saved.call('lists'),
    () => saved.call('list'),
    () => saved.call('add_list_items', { text: 'Bread' }),
  ]) {
    assert.throws(run, (error) => error instanceof Refusal && error.code === 'not_there')
  }
  saved.call('set_household_app', { app: 'lists', enabled: true })
  assert.deepEqual(saved.call('list').list.to_get, before)
}
console.log('PASS only an explicit first roster chooses apps and turning one off survives reload')
console.log('PASS first device retains its declared type and week start after reload')
{
  const { call } = await open(undefined, module, now)
  call('start', {
    name: 'Sam',
    household: 'The Riveras',
    label: 'Phone',
    zone: 'Europe/London',
    week: 'monday',
  })
  for (const room of ['Kitchen', 'Garage']) {
    call('add_entity', {
      entity: { name: room + ' fridge', fields: { type: 'appliance', kind: 'fridge', location: room } },
    })
  }
  call('ask_set_policy', { auto: true })
  const { chat } = call('ask_begin', { question: 'Leave a note on the fridge.' })
  const tool = (name, args) => call('ask_tool', { chat, today, name, arguments: args })
  const note = { op: 'add_note', name: 'Garage fridge', text: 'Check on Friday' }
  tool('entity_page', { name: 'fridge' })
  const guess = tool('home_write', note)
  assert.match(guess.text, /Several pages matched/)
  assert.ok(!guess.draft && !guess.applied)
  const response = call('ask_answer', { chat, text: 'Which fridge?' })
  assert.equal(response.line.proposals?.length ?? 0, 0)
  // The next turn may propose the clarified page, but still needs a review.
  call('ask_begin', { chat, question: 'The garage fridge.' })
  const clarified = tool('home_write', note)
  assert.ok(clarified.draft && !clarified.applied)
  const { line } = call('ask_answer', { chat, text: '' })
  assert.equal(line.proposals[0].status.state, 'pending')
  call('ask_confirm_proposal', { chat, today, message: line.id, proposal: line.proposals[0].id })
  console.log(
    'PASS Ask waits for clarification on tied records and reviews similar targets before changing them',
  )
}
{
  const { call } = await prepareRiveras(module, now, today)
  const events = () => call('events').events
  const event = events().find((e) => e.title === 'Dentist').id
  const unrelated = () => events().filter((e) => e.id !== event)
  const original = unrelated()
  const example = (index = 0) => call('example_event', { event }, index).source
  const before = example()
  const change = { ...before.row, title: 'Dental visit', notes: 'Bring a spare case.' }
  const save = (index = 0) => call('save_example_event', { event, before, change }, index)
  for (const i of [1, 2, 3]) {
    assert.equal(example(i), undefined)
    assert.throws(() => save(i), /calendar changed/)
  }
  call('set_event_note', { event, note: 'Our own note' })
  const result = save()
  assert.ok(result.taken && result.judged && result.entries.length)
  assert.equal(result.gone.length, 0)
  assert.deepEqual(unrelated(), original)
  assert.throws(() => save(), /calendar changed/)
  call('sync')
  const delivered = call('event', { event }, 1).event.item
  assert.equal(delivered.note, 'Our own note')
  assert.equal(delivered.calendar_notes, change.notes)
  assert.equal(delivered.title, change.title)
  assert.equal(delivered.for_whom[0].name, 'Eli')
  const updated = example()
  const busy = call('set_shown_as', { key: before.key, shown_as: 'busy_only' })
  assert.ok(busy.entry)
  const visibility = () => call('calendars').calendars.find((c) => c.key === before.key).shown_as
  assert.equal(visibility(), 'busy_only')
  assert.throws(
    () => call('set_shown_as', { key: before.key, shown_as: 'unknown' }),
    (error) => error.operation === 'set_shown_as' && error.code === 'bad_argument',
  )
  assert.equal(visibility(), 'busy_only')
  assert.equal(call('set_shown_as', { key: 'not-yet-read', shown_as: 'off' }).entry, null)
  assert.equal(example(), undefined)
  assert.throws(
    () => call('save_example_event', { event, before: updated, remove: true }),
    /calendar changed/,
  )
  call('sync')
  assert.equal(call('event', { event }, 1).event.item.title, null)
  const { device: sender, person } = call('status')
  const replacement = call('pair', { name: 'New phone', person, adult: true }).device
  call('sync')
  const previous = call('calendars').calendars.find((c) => c.key === before.key)
  const key = 'example-replacement'
  const local = [{ name: previous.name, account: previous.account, key }]
  const match = (i) => call('likely_calendar_matches', { local }, i).matches[0]
  assert.equal(match(4).restore_from, sender)
  assert.equal(match(1).restore_from, undefined)
  const resume = { key, calendar: previous.id, restore_from: sender }
  assert.throws(
    () => call('take_over_calendar', resume, 1),
    (e) => e.code === 'record_changed',
  )
  call('take_over_calendar', resume, 4)
  call('sync')
  const shared = call('calendars', {}, 1).calendars.find((c) => c.id === previous.id)
  assert.equal(shared.sent_by, replacement)
  assert.equal(shared.shown_as, 'busy_only')
  assert.equal(call('event', { event }, 1).event.item.title, null)
  console.log('PASS only the same person can resume an example sender and busy-only stays private')
  console.log(
    'PASS example edits take one calendar reading, preserve annotations and reject stale or hidden sources',
  )
}
{
  const { call } = await prepareRiveras(module, now, today)
  const original = call('home_lists').lists.appliances.find((item) => item.kind === 'furnace')
  const twin = call('add_entity', {
    entity: {
      name: original.name,
      fields: {
        type: 'appliance',
        kind: 'furnace',
        make: 'Trane',
        location: 'Attic',
        serial: 'SAMPLE-ATTIC',
      },
    },
    with: { details: { filter_size: 'ATTIC-10' } },
  })
  const sync = () => call('sync', { after_edit: true })
  const page = (entity, i = 0) => call('entity_page', { entity, today }, i).page
  const size = (entity, i) => page(entity, i).typed.find((f) => f.id === 'filter_size').value
  const before = page(original.id)
  const name = 'Trane furnace (Attic)'
  const { chat } = call('ask_begin', { question: 'Which furnace filters are there?' })
  const tool = (name, args) => call('ask_tool', { name, chat, today, arguments: args })
  const ambiguous = tool('entity_page', { name: 'furnace' })
  assert.ok(!ambiguous.lookup.found && !ambiguous.lookup.entity)
  assert.deepEqual(
    JSON.parse(ambiguous.text)
      .result.choices.map((c) => c.location)
      .sort(),
    ['Attic', 'basement'],
  )
  assert.doesNotMatch(ambiguous.text, /SAMPLE-ATTIC|ATTIC-10|16 × 25/)
  call('ask_answer', { chat, text: '' })
  const question = 'About ' + name + ': Change the filter size to ATTIC-11.'
  call('ask_begin', { chat, question })
  const read = tool('entity_page', { name })
  assert.equal(read.lookup.entity, twin.id)
  assert.equal(JSON.parse(read.text).result.details['Filter size'], 'ATTIC-10')
  const draft = tool('home_write', { op: 'set_detail', name, key: 'Filter size', value: 'ATTIC-11' })
  assert.ok(draft.draft && !draft.applied)
  const { line } = call('ask_answer', { chat, text: '' })
  const [proposal] = line.proposals
  assert.equal(proposal.title, 'The furnace (Attic): Filter size')
  assert.equal(proposal.payload.entity_id, twin.id)
  assert.equal(size(twin.id), 'ATTIC-10')
  const key = { chat, today, message: line.id, proposal: proposal.id }
  call('ask_confirm_proposal', key)
  sync()
  assert.equal(size(twin.id, 1), 'ATTIC-11')
  assert.equal(size(original.id, 1), '16 × 25 × 1')
  assert.deepEqual(page(original.id).typed, before.typed)
  call('ask_undo_proposal', key)
  sync()
  assert.equal(size(twin.id, 1), 'ATTIC-10')
  assert.deepEqual(page(original.id).columns, before.columns)
  assert.equal(call('ask_chat', { chat }).lines.at(-2).text, question)
  console.log(
    'PASS Ask distinguishes two furnaces, protects ambiguous results and confirms, syncs and undoes just the attic change',
  )
}
{
  const { call } = await prepareRiveras(module, now, today, undefined, untaggedCalendar)
  // These events have no structured links to the people in their titles.
  // Inspect the model's tools directly on the other adult's copy.
  const lookup = (name, args) => {
    const { chat } = call('ask_begin', { question: 'Check the household.' }, 1)
    const result = call('ask_tool', { chat, today, name, arguments: args }, 1)
    call('ask_stop', { chat }, 1)
    return JSON.parse(result.text).result
  }
  const cat = lookup('entity_page', { name: 'Mango' })
  assert.deepEqual(cat.providers, ['Dr Okafor (vet)'])
  assert.match(JSON.stringify(lookup('entity_page', { name: 'Dr Okafor' })), /555-0188/)
  const alias = lookup('entity_page', { name: 'Greenline' })
  assert.equal(alias.name, 'Greenline Yard Co')
  assert.equal(alias.events[0].title, 'Greenline leaf cleanup')
  assert.equal(alias.todos[0].title, 'Pay Greenline')
  const note = lookup('search', { words: 'sealants' })
  assert.equal(note.events[0].title, 'Nora dentist cleaning')
  assert.equal(note.events[0].day, '2026-12-23')
  assert.equal(note.events[0].note, 'Bring insurance card. Ask about sealants.')
  assert.equal(note.todos[0].title, 'Call Bright Smiles about sealants')
  assert.equal(lookup('search', { words: 'NoraEli' }).events[0].day, '2027-01-02')
  for (const i of [0, 1, 2, 3]) {
    const items = call('due', { today }, i).todos
    assert.equal(items.find((t) => t.title === 'Order the cake').due, '2026-12-24')
    assert.equal(items.find((t) => t.title === "Buy Nora's present").due, '2026-12-25')
  }
  console.log('PASS untagged calendar, note and alias lookups on Jo, two party tasks on all four copies')
}
{
  const { call } = await prepareRiveras(module, now, today)
  const { vehicles, appliances, animals } = call('home_lists').lists
  const car = vehicles.find((row) => row.name === 'The Honda')
  const pet = animals.find((row) => row.name === 'Biscuit')
  const furnace = appliances.find((row) => row.name === 'The furnace')
  const page = (row, i = 0) => call('entity_page', { today, entity: row.id }, i).page
  const lookup = (row, i = 1) => {
    const { chat } = call('ask_begin', { question: 'Check the latest work.' }, i)
    const r = call('ask_tool', { today, chat, name: 'entity_page', arguments: { name: row.name } }, i)
    call('ask_stop', { chat }, i)
    return JSON.parse(r.text).result
  }
  const denied = (op, args, i, code) =>
    assert.throws(
      () => call(op, args, i),
      (e) => e.code === code,
    )
  const visit = {
    entity: car.id,
    service: {
      work: ['oil_change', 'tire_rotation'],
      on: '2025-07',
      odometer: 41400,
      unit: 'km',
      note: 'Fictional workshop memo',
    },
  }
  call('save_service', visit)
  call('save_service', {
    entity: car.id,
    service: { work: ['oil_change'], odometer: 23110, unit: 'mi' },
  })
  const [task] = page(pet).service.reminders
  const groom = { entity: pet.id, service: { work: ['grooming'], on: today, complete: [task] } }
  const change = call('save_service', groom)
  assert.equal(page(pet).service.reminders[0].due, '2027-02-08')
  call('sync', { after_edit: true })
  const maintenance = lookup(car).recent_maintenance
  assert.equal(maintenance.length, 2)
  assert.deepEqual(
    maintenance.find((job) => job.work === 'Oil change'),
    { work: 'Oil change', on: '2025-07', odometer: 41400, unit: 'km', also_undated: true },
  )
  assert.doesNotMatch(JSON.stringify(maintenance), /Fictional workshop memo/)
  assert.equal(lookup(pet).recent_care[0].work, 'Grooming')
  assert.equal(page(car, 1).service.records.length, 3)
  denied('entity_page', { entity: car.id, today }, 2, 'not_on_a_screen')
  denied('save_service', visit, 2, 'not_on_a_screen')
  denied('save_service', groom, 1, 'out_of_range')
  assert.equal(page(pet, 1).service.records.length, 1)
  call('undo', { entry: change.entry })
  call('sync', { after_edit: true })
  assert.deepEqual(page(pet, 1).service.reminders[0], task)
  assert.equal(page(pet, 1).service.records.length, 0)
  assert.equal(page(pet, 3).service.reminders.length, 0)
  denied('save_service', groom, 3, 'childs_device')
  const part = page(furnace).supplies[0]
  const supply = {
    entity: furnace.id,
    detail: part.detail,
    item: part.item,
    list: call('lists').lists.find((l) => l.private).id,
  }
  assert.equal(page(furnace, 3).supplies.length, 0)
  denied('restock_supply', supply, 2, 'not_on_a_screen')
  denied('restock_supply', supply, 3, 'childs_device')
  denied('restock_supply', { ...supply, item: 'An old size' }, 0, 'out_of_range')
  const restock = call('restock_supply', supply)
  assert.ok(restock.entry)
  assert.ok(!call('restock_supply', supply).entry)
  call('sync', { after_edit: true })
  assert.equal(
    call('list', { list: supply.list }, 1).list.to_get.filter((r) => r.text === part.item).length,
    1,
  )
  denied('list', { list: supply.list }, 2, 'not_there')
  assert.equal(page(furnace).service.records.length, 0)
  // Exercise the tool itself. No scripted model reply or language routing.
  const { chat } = call('ask_begin', { question: 'Change the Honda oil interval to eight weeks.' })
  const draft = call('ask_tool', {
    today,
    chat,
    name: 'home_write',
    arguments: { op: 'set_detail', name: car.name, key: 'Oil change every', value: 'Every 8 weeks' },
  })
  assert.ok(draft.draft && !draft.applied)
  const { line } = call('ask_answer', { chat, text: '' })
  assert.ok(line.proposals[0].details.some((f) => f.value === 'Every 8 weeks'))
  const key = { chat, today, message: line.id, proposal: line.proposals[0].id }
  const interval = (i) => page(car, i).typed.find((f) => f.id === 'oil_change_every')?.value
  assert.equal(interval(0), undefined)
  call('ask_confirm_proposal', key)
  call('sync', { after_edit: true })
  assert.equal(interval(1), 'P8W')
  assert.equal(page(car, 1).service.records.length, 3)
  call('ask_undo_proposal', key)
  call('sync', { after_edit: true })
  assert.equal(interval(1), undefined)
  assert.deepEqual(lookup(car).recent_maintenance, maintenance)
  console.log(
    'PASS Household history, linked visit Undo, private supplies, Ask recent work and reviewed interval on both adults',
  )
}
{
  const { call } = await prepareRiveras(module, now, today)
  const name = 'The panels'
  const { id: entity } = call('add_entity', {
    entity: { name, fields: { type: 'appliance', kind: 'solar_panels', make: 'JA Solar' } },
    with: { details: { panel_count: 24, system_size: '7,25' } },
  })
  const sync = () => call('sync', { after_edit: true })
  const page = (i) => call('entity_page', { entity, today }, i).page
  const panels = (i) => page(i).typed.find((f) => f.id === 'panel_count').value
  const proposal = () => {
    const { chat } = call('ask_begin', { question: 'Save the panel count.' })
    const draft = call('ask_tool', {
      today,
      chat,
      name: 'home_write',
      arguments: { op: 'set_detail', name, key: 'Number of panels', value: '30' },
    })
    assert.ok(draft.draft && !draft.applied)
    const { line } = call('ask_answer', { chat, text: '' })
    assert.ok(line.proposals[0].details.some((d) => d.label === 'Number of panels' && d.value === '30'))
    return { today, chat, message: line.id, proposal: line.proposals[0].id }
  }
  sync()
  const { chat } = call('ask_begin', { question: 'Check the installation.' }, 1)
  const read = call('ask_tool', { today, chat, name: 'entity_page', arguments: { name } }, 1)
  call('ask_stop', { chat }, 1)
  const { details } = JSON.parse(read.text).result
  assert.equal(details['Number of panels'], 24)
  assert.equal(details['System size (kW)'], '7,25')
  assert.equal(details['Monitoring app'], undefined)
  const key = proposal()
  assert.equal(panels(0), 24)
  call('ask_confirm_proposal', key)
  sync()
  assert.equal(panels(1), 30)
  call('ask_undo_proposal', key)
  sync()
  assert.equal(panels(1), 24)
  const outdated = proposal()
  call(
    'edit_entity',
    { entity, edit: { revision: page(1).edit_revision, details: { panel_count: 28 } } },
    1,
  )
  sync()
  assert.throws(() => call('ask_confirm_proposal', outdated), /record changed/)
  assert.equal(panels(0), 28)
  assert.equal(page(0).typed.find((f) => f.id === 'system_size').value, '7,25')
  assert.equal(page(0).todos.length, 0)
  console.log('PASS Solar quantities stay typed in Ask with reviewed, undone and stale number changes')
}
{
  // As on a personal device, Ask may show claims and coverage, but must
  // neither receive the account identifier nor display it on a draft card.
  const { call } = await prepareRiveras(module, now, today)
  const name = 'Harbor Mutual'
  const car = call('home_lists').lists.vehicles.find((row) => row.name === 'The Honda')
  const { id: entity } = call('add_entity', {
    entity: { name, fields: { type: 'provider', does: 'insurer', account: 'RIV-4471' } },
    with: {
      details: { coverage_type: 'car_insurance', claims_phone: '555-0102', policy_renews: '2027-04' },
      looks_after: [{ entity: car.id, job: 'insurer' }],
    },
  })
  const sync = () => call('sync', { after_edit: true })
  sync()
  const page = (i) => call('entity_page', { entity, today }, i).page
  const account = (i) => page(i).columns.find((f) => f.id === 'account').value
  assert.throws(
    () => page(2),
    (e) => e.code === 'not_on_a_screen',
  )
  for (const i of [0, 1, 3]) {
    const { chat } = call('ask_begin', { question: 'Which policy covers the Honda?' }, i)
    const read = call('ask_tool', { today, chat, name: 'entity_page', arguments: { name } }, i)
    call('ask_stop', { chat }, i)
    assert.doesNotMatch(read.text, /4471/)
    const { details, looks_after } = JSON.parse(read.text).result
    assert.equal(details.Account, '••••')
    assert.equal(details['Claims number'], '555-0102')
    assert.equal(details['Next renewal'], '2027-04')
    assert.equal(details['Insurance type'], 'Car insurance')
    assert.deepEqual(looks_after, ['The Honda (insurer)'])
    assert.doesNotMatch(JSON.stringify(call('find', { query: 'RIV-4471', limit: 5 }, i)), /4471/)
  }
  const { chat } = call('ask_begin', { question: 'Update the policy number.' })
  const draft = call('ask_tool', {
    today,
    chat,
    name: 'home_write',
    arguments: { op: 'update_entity', name, fields_json: JSON.stringify({ account: 'RIV-7591' }) },
  })
  assert.ok(draft.draft && !draft.applied)
  assert.doesNotMatch(draft.text, /4471|7591/)
  const { line } = call('ask_answer', { chat, text: '' })
  const [proposal] = line.proposals
  assert.equal(proposal.is_additive, false)
  assert.equal(proposal.title, 'Harbor Mutual (Car insurance, The Honda)')
  assert.ok(proposal.details.every((d) => d.value === '••••'))
  const key = { today, chat, message: line.id, proposal: proposal.id }
  assert.equal(account(0), 'RIV-4471')
  call('ask_confirm_proposal', key)
  sync()
  assert.equal(account(1), 'RIV-7591')
  assert.equal(page(1).looks_after[0].other, car.id)
  assert.equal(page(1).typed.find((f) => f.id === 'claims_phone').value, '555-0102')
  call('ask_undo_proposal', key)
  sync()
  assert.equal(account(1), 'RIV-4471')
  assert.equal(page(0).typed.find((f) => f.id === 'policy_renews').value, '2027-04')
  console.log(
    'PASS Ask policy coverage, protected read and replacement card, refusal on Kitchen, confirmed change and Undo on Jo',
  )
}
const fresh = await prepareRiveras(module, now, today)
const snapshot = fresh.snapshot()
{
  for (const [index, code] of [
    [0, 'damaged_store'],
    [1, 'schema_too_new'],
    [2, 'damaged_keys'],
    [3, 'damaged_store'],
  ]) {
    const bad = structuredClone(snapshot)
    const bytes = new Map(bad.files).get('device-' + index + '.sqlite')
    if (code === 'damaged_store') bytes[0] = 0
    else if (code === 'damaged_keys')
      bad.files.find(([name]) => name === 'key-' + index + '-identity')[1] = new Uint8Array(1)
    else new DataView(bytes.buffer, bytes.byteOffset).setInt32(60, 99999)
    const device = code === 'schema_too_new' ? null : fresh.call('status', {}, index).device
    await assert.rejects(
      open(bad, module, now),
      (e) =>
        e instanceof Refusal &&
        e.operation === 'open' &&
        e.code === code &&
        e.detail?.device_index === index &&
        e.detail.device === device &&
        Object.keys(e.detail).length === 2,
    )
  }
  const mail = structuredClone(snapshot)
  new Map(mail.files).get('mail.sqlite')[0] = 0
  await assert.rejects(
    open(mail, module, now),
    (e) => e.code === 'storage' && e.detail?.device_index === undefined,
  )
  console.log(
    'PASS only a failed local copy identifies a reset target, with storage and update errors distinct',
  )
}
const inviteActions = [
  'issue_invite_demo',
  'inspect_invite_demo',
  'scan_invite_demo',
  'accept_invite_demo',
]
{
  let clock = now
  const issuer = await open(snapshot, module, () => clock)
  const make = (adult, i = 0) => issuer.call('issue_invite_demo', { adult }, i)
  const child = make(false)
  const adult = make(true, 1)
  assert.deepEqual(Object.keys(child).sort(), ['adult', 'expires', 'id', 'matrix'])
  assert.match(child.id, /^[a-f0-9]{32}$/)
  assert.match(child.matrix, /^[01]{1089}$/)
  assert.notEqual(child.id, adult.id)
  assert.notEqual(child.matrix, adult.matrix)
  assert.equal(child.expires, now + 86400000)
  const accept = { id: child.id, name: 'New phone' }
  for (const i of [2, 3])
    for (const op of inviteActions)
      assert.throws(() => issuer.call(op, { ...accept, matrix: child.matrix }, i), Refusal)
  const expired = await open(issuer.snapshot(), module, child.expires)
  assert.throws(() => expired.call('accept_invite_demo', accept), /used or has run out/)
  assert.throws(() => expired.call('inspect_invite_demo', accept), /used or has run out/)
  assert.equal(expired.count, 4)
  clock += 15 * 60000
  const receiver = await open(issuer.snapshot(), module, () => clock)
  const check = receiver.call('scan_invite_demo', { matrix: child.matrix })
  assert.deepEqual(check, { id: child.id, adult: false, expires: child.expires })
  assert.deepEqual(receiver.call('inspect_invite_demo', accept), check)
  assert.throws(() => receiver.call('scan_invite_demo', { matrix: 'not a code' }), /isn’t a Homefellow/)
  assert.throws(
    () => receiver.call('inspect_invite_demo', { id: 'not an invite' }),
    /isn’t a Homefellow/,
  )
  for (const fields of [
    { adult: true },
    { person: issuer.call('status').person },
    { shared: true },
    { hub: true },
  ])
    assert.throws(() => receiver.call('accept_invite_demo', { ...accept, ...fields }), Refusal)
  assert.equal(receiver.count, 4)
  const newChild = receiver.call('accept_invite_demo', accept)
  assert.equal(newChild.role, 'child')
  assert.ok(newChild.person_needed)
  assert.deepEqual(receiver.call('sync').stopped, [])
  const resumed = await open(receiver.snapshot(), module, clock)
  assert.throws(() => resumed.call('accept_invite_demo', accept), /used or has run out/)
  assert.throws(() => resumed.call('scan_invite_demo', { matrix: child.matrix }), /used or has run out/)
  assert.equal(resumed.count, 5)
  assert.throws(() => resumed.call('set_device_person', { name: 'Sam' }, 4), Refusal)
  resumed.call('set_device_person', { name: 'Nora', device_kind: 'phone' }, 4)
  const joined = resumed.call('accept_invite_demo', { id: adult.id, name: 'New tablet', tablet: true })
  assert.equal(joined.role, 'grown_up')
  assert.ok(joined.person_needed)
  resumed.call('set_device_person', { name: 'Jo', device_kind: 'tablet' }, 5)
  assert.deepEqual(resumed.call('sync').stopped, [])
  const members = resumed.call('devices').devices
  assert.equal(
    members.find((d) => d.device === joined.device).person,
    issuer.call('status', {}, 1).person,
  )
  assert.equal(members.find((d) => d.device === newChild.device).adult, false)
  const afterRemove = await open(issuer.snapshot(), module, clock)
  afterRemove.call('remove', { device: issuer.call('status', {}, 1).device })
  afterRemove.call('sync')
  assert.throws(
    () => afterRemove.call('accept_invite_demo', { id: adult.id, name: 'New phone' }),
    /used or has run out/,
  )
  assert.equal(afterRemove.count, 4)
  console.log(
    'PASS invitations survive reload, bind roles until a later identity choice, reject reuse and expire in a day or when the issuer leaves',
  )
}
const nearActions = [
  'near_start_demo',
  'near_scan_demo',
  'near_confirm_demo',
  'near_cancel_demo',
  'near_refill_start_demo',
  'near_refill_confirm_demo',
]
{
  let clock = now
  const demo = await open(snapshot, module, () => clock)
  const request = (i = 0) => demo.call('near_start_demo', { name: 'New phone' }, i)
  const start = (i = 0) => {
    const { id, matrix } = request(i)
    assert.match(matrix, /^[01]{1089}$/)
    return demo.call('near_scan_demo', { id, matrix }, i)
  }
  const accept = (candidate, extra = {}, i = 0) =>
    demo.call(
      'near_confirm_demo',
      {
        id: candidate.id,
        name: 'Sam’s phone',
        confirmation: candidate.receiver,
        matches: true,
        person: demo.call('status').person,
        adult: true,
        ...extra,
      },
      i,
    )
  for (const i of [2, 3])
    for (const op of nearActions) assert.throws(() => demo.call(op, { name: 'New phone' }, i), Refusal)
  const { id, code } = request()
  assert.throws(() => demo.call('near_scan_demo', { id, code: 'wrong' }), /pairing code/)
  const one = demo.call('near_scan_demo', { id, code })
  assert.throws(() => demo.call('near_scan_demo', { id, code }), /pairing has ended/)
  assert.deepEqual(Object.keys(one).sort(), ['id', 'name', 'receiver', 'sender'])
  assert.match(one.sender, /^[0-9]{3} [0-9]{3}$/)
  assert.equal(one.sender, one.receiver)
  assert(!demo.snapshot().files.some(([name]) => /^(device-|key-|journal-)4[.\-]/.test(name)))
  const two = start()
  assert.throws(() => accept(one), /pairing has ended/)
  assert.throws(() => accept(two, {}, 1), /pairing has ended/)
  demo.call('near_cancel_demo', { id: two.id })
  assert.throws(() => accept(two), /pairing has ended/)
  const three = start()
  assert.throws(() => accept(three, { matches: false }), /numbers didn’t match/)
  assert.throws(() => accept(three), /pairing has ended/)
  const four = start()
  clock += 11 * 60000
  assert.throws(() => accept(four), /pairing has ended/)
  const child = demo.call('status', {}, 3).person
  assert.throws(() => accept(start(), { person: child, adult: true }), /whose device/)
  assert.equal(demo.count, 4)
  const picture = readFileSync('../../assets/faces/person-04.jpg')
  demo.call('set_photo', { entity: child, jpeg: picture })
  const joining = start()
  const result = accept(joining, { name: 'Travel tablet', person: child, adult: false, tablet: true })
  assert(result.copy_loaded)
  assert(result.files_received > 0)
  assert.equal(result.person, child)
  assert.equal(result.role, 'child')
  assert.equal(result.person_needed, false)
  assert.equal(result.state, 'member')
  assert.equal(demo.count, 5)
  assert.throws(() => accept(joining), /pairing has ended/)
  const other = demo.call('home_lists', {}, 4).lists.people.find((p) => p.id === child)
  assert.equal(demo.picture(4, other.picture), 'data:image/jpeg;base64,' + picture.toString('base64'))
  const family = accept(start(), {
    name: 'The family room screen',
    adult: false,
    shared: true,
    person: undefined,
  })
  assert.equal(family.role, 'shared')
  assert(!family.person_needed)
  const later = accept(start(), {
    name: 'New phone',
    adult: true,
    person: undefined,
    person_later: true,
  })
  assert(later.person_needed)
  assert.deepEqual(demo.call('sync').stopped, [])
  const saved = demo.snapshot()
  assert(!saved.files.some(([name]) => name.endsWith('.near') || name.endsWith('.nearcopy')))
  const returned = await open(saved, module, clock)
  assert.equal(returned.count, 7)
  assert.equal(returned.call('status', {}, 4).person, child)
  assert.equal(returned.call('status', {}, 5).role, 'shared')
  assert.throws(() => returned.call('devices', {}, 5), Refusal)
  assert(returned.call('status', {}, 6).person_needed)
  assert.equal(returned.call('devices').devices.find((d) => d.device === family.device).shared, true)
  console.log(
    'PASS side by side checks both codes, cancel, expiry, stale guesses, roles, sealed household copy, owed photos, shared and unclaimed joins',
  )
}
const recoveryActions = [
  'recovery_info',
  'new_recovery_demo',
  'recovery_change_seen_demo',
  'recovery_shown_demo',
  'backup_demo',
  'backup_daily_demo',
  'preview_backup_demo',
  'export_backup_demo',
  'load_file_demo',
  'load_daily_demo',
  'load_demo',
]
{
  const source = await open(snapshot, module, now)
  const state = source.call('recovery_info')
  assert.ok(state.has_code && state.kept && !state.pending && !state.changed && !state.waiting)
  assert.equal('words' in state, false)
  for (const i of [2, 3])
    for (const op of recoveryActions) assert.throws(() => source.call(op, {}, i), Refusal)
  source.call('backup_demo')
  assert.ok(source.call('recovery_info').backup.current)
  source.call('backup_daily_demo')
  const { backup } = source.call('export_backup_demo')
  assert.ok(backup instanceof Uint8Array)
  assert.ok(backup.byteLength > 1000)
  assert.ok(!Buffer.from(backup).includes('Biscuit'))
  assert.ok(source.call('preview_backup_demo', { backup }, 1).signed)
  for (const i of [2, 3]) {
    assert.throws(() => source.call('load_file_demo', { backup }, i), Refusal)
    assert.throws(
      () =>
        source.call('recover_demo', { adult: true, backup, person_later: true, name: 'New phone' }, i),
      Refusal,
    )
  }
  const otherDevice = await open(source.snapshot(), module, now)
  const corrupt = backup.slice()
  corrupt[0] ^= 1
  for (const file of [corrupt, backup.slice(5), Uint8Array.of(1, 2, 3)]) {
    assert.throws(
      () => otherDevice.call('preview_backup_demo', { backup: file }),
      /unchanged demo backup/,
    )
    assert.throws(() => otherDevice.call('load_file_demo', { backup: file }), /unchanged demo backup/)
    assert.throws(
      () =>
        otherDevice.call('recover_demo', {
          adult: true,
          backup: file,
          person_later: true,
          name: 'New phone',
        }),
      /unchanged demo backup/,
    )
    assert.equal(otherDevice.count, 4)
  }
  assert.ok(!otherDevice.snapshot().files.some(([name]) => name === 'selected.hfbackup'))
  assert.equal(otherDevice.call('load_file_demo', { backup }, 1).added, 0)
  assert.equal(otherDevice.call('load_daily_demo').added, 0)
  assert.throws(
    () => otherDevice.call('recover_demo', { person_later: true, name: 'New phone' }),
    /grown-up/,
  )
  assert.throws(
    () => otherDevice.call('recover_demo', { adult: false, person_later: true, name: 'New phone' }),
    /grown-up/,
  )
  assert.equal(otherDevice.count, 4)
  const recovered = otherDevice.call('recover_demo', {
    adult: true,
    person_later: true,
    name: 'New phone',
    backup,
  })
  assert.equal(recovered.backup_loaded, true)
  assert.equal(otherDevice.count, 5)
  assert.ok(!otherDevice.snapshot().files.some(([name]) => name === 'selected.hfbackup'))
  console.log(
    'PASS signed demo backup export and recovery attachment, refusals before enrollment, and a separate automatic copy',
  )
  assert.deepEqual(source.call('new_recovery_demo'), { made: true })
  assert.deepEqual(source.call('sync').stopped, [])
  const restored = await open(source.snapshot(), module, now)
  const current = (i = 0) => restored.call('recovery_info', {}, i)
  // These calls all share a clock tick. Versions must still invalidate a stale prompt.
  assert.ok(current().version > state.version)
  assert.ok(current().waiting && current().changed)
  assert.equal(current().backup.current, false)
  assert.equal(current().daily.current, false)
  assert.throws(() => restored.call('load_file_demo', { backup }), /previous recovery code/)
  assert.throws(() => restored.call('preview_backup_demo', { backup }), /previous recovery code/)
  restored.call('backup_daily_demo')
  assert.ok(current().daily.current)
  assert.equal(current().backup.current, false)
  assert.throws(() => restored.call('load_demo'), Refusal)
  const other = current(1)
  assert.ok(other.changed && !other.waiting && other.kept)
  assert.equal(other.cause.removed, false)
  assert.match(other.cause.name, /Sam/)
  assert.deepEqual(restored.call('recovery_change_seen_demo', {}, 1), { changed: false })
  assert.ok(current().waiting && current().changed)
  restored.call('recovery_shown_demo')
  assert.ok(!current().waiting && !current().changed && current().kept)
  restored.call('backup_demo')
  assert.ok(current(1).backup.current)
  const joined = restored.call(
    'recover_demo',
    { adult: true, person_later: true, name: 'Recovered phone' },
    1,
  )
  assert.equal(joined.person_needed, true)
  for (const op of recoveryActions) assert.throws(() => restored.call(op, {}, 4), Refusal)
  console.log(
    'PASS recovery replacement, stale backups, independent acknowledgment, role checks and recovery on another grown-up’s phone',
  )
}
{
  // This portrait must travel as an encrypted file. A second device cannot
  // resolve the hash to a picture before receiving its own copy.
  const first = await open(snapshot, module, now)
  const pet = (core, i) => core.call('home_lists', {}, i).lists.animals.find((p) => p.name === 'Biscuit')
  const { id: entity, picture: original } = pet(first, 0)
  const jpeg = readFileSync('../../assets/faces/animal-01.jpg')
  assert.throws(
    () => first.call('set_photo', { entity, path: '/tmp/key-1-identity' }),
    /Choose a sample/,
  )
  assert.throws(() => first.call('add_photo_pick', { path: '/tmp/device-1.sqlite' }), /Choose a sample/)
  assert.throws(
    () => first.call('set_photo', { entity, jpeg }, 2),
    (e) => e.code === 'not_on_a_screen',
  )
  assert.throws(() => first.call('set_photo', { entity, jpeg: Uint8Array.of(0, 1) }), /Choose a sample/)
  const revision = first.call('entity_page', { entity, today }, 1).page.edit_revision
  const { entry } = first.call('set_photo', { entity, jpeg, revision }, 1)
  assert.throws(
    () => first.call('set_photo', { entity, jpeg, revision }, 1),
    (e) => e.code === 'record_changed',
  )
  const id = pet(first, 1).picture
  assert.match(id, /^[a-f0-9]{32}$/)
  const url = 'data:image/jpeg;base64,' + jpeg.toString('base64')
  assert.equal(first.picture(1, id), url)
  assert.equal(first.picture(2, id), undefined)
  assert.equal(pet(first, 0).picture, original)
  assert.ok(!first.snapshot().files.some(([name]) => name === 'picked.jpg'))
  const home = await open(first.snapshot(), module, now)
  assert.equal(home.picture(1, id), url)
  assert.equal(home.picture(0, id), undefined)
  assert.deepEqual(home.call('sync').stopped, [])
  for (const i of [0, 1, 2, 3]) {
    assert.equal(pet(home, i).picture, id)
    assert.equal(home.picture(i, id), url)
  }
  const stored = new Map(home.snapshot().files)
  assert.ok(!Buffer.from(stored.get('mail.sqlite')).includes(jpeg.subarray(500, 800)))
  home.call('undo', { entry }, 1)
  assert.deepEqual(home.call('sync').stopped, [])
  for (const i of [0, 1, 2, 3]) assert.equal(pet(home, i).picture, original)
  console.log(
    'PASS a portrait waits offline, follows the encrypted file path to three other copies across reload, respects the frame and supports Undo',
  )
}
{
  const home = await open(snapshot, module, now)
  const jpeg = readFileSync('ui/album/sunset.jpg')
  const { collection } = home.call('add_photo_collection', {
    collection: { title: 'Winter weekend', kind: 'collection' },
  })
  const selection = { collection, jpeg, ref_key: 'sample:golden-plate', caption: 'Golden hour' }
  const { pick } = home.call('add_photo_pick', selection)
  assert.deepEqual(home.call('sync').stopped, [])
  const picks = (core, i) => core.call('photo_collection', { collection }, i).picks
  const [{ file }] = picks(home, 1)
  assert.match(file, /^[a-f0-9]{32}$/)
  assert.equal(home.call('add_photo_pick', selection, 1).pick, pick)
  assert.equal(picks(home, 1).length, 1)
  assert.throws(
    () => picks(home, 2),
    (e) => e.code === 'not_on_a_screen',
  )
  // No device has bytes left to copy directly. Only the sealed mailbox
  // object can rehydrate a checked JPEG for each member.
  const image = home.snapshot()
  image.files = image.files.filter(([key]) => !key.includes('.files/'))
  const empty = await open(image, module, now)
  assert.equal(empty.picture(1, file), undefined)
  assert.deepEqual(empty.call('sync').stopped, [])
  const url = 'data:image/jpeg;base64,' + jpeg.toString('base64')
  for (const i of [0, 1, 2, 3]) assert.equal(empty.picture(i, file), url)
  const { entry } = empty.call('remove_photo_pick', { pick }, 0)
  assert.deepEqual(empty.call('sync').stopped, [])
  assert.equal(picks(empty, 1).length, 0)
  for (const i of [0, 1, 2, 3]) assert.equal(empty.picture(i, file), undefined)
  empty.call('undo', { entry })
  assert.deepEqual(empty.call('sync').stopped, [])
  assert.equal(picks(empty, 1)[0].id, pick)
  for (const i of [0, 1, 2, 3]) assert.equal(empty.picture(i, file), url)
  console.log(
    'PASS collection proofs rehydrate from mailbox alone, deduplicate, stay out of the frame projection, release bytes on removal and return on Undo',
  )
  const offline = await open(snapshot, module, now)
  const frame = offline.call('photo_collections', { kind: 'frame' }).collections[0].id
  const chosen = offline.call('add_photo_pick', { ...selection, collection: frame })
  const removed = offline.call('remove_photo_pick', { pick: chosen.pick })
  const back = await open(offline.snapshot(), module, now)
  assert.deepEqual(back.call('sync').stopped, [])
  assert.equal(back.picture(0, file), undefined)
  back.call('undo', { entry: removed.entry })
  assert.deepEqual(back.call('sync').stopped, [])
  assert.equal(back.picture(2, file), url)
  assert.ok(back.call('photo_collection', { collection: frame }, 2).picks.some((p) => p.file === file))
  console.log(
    'PASS adding then removing a frame photo while offline leaves no stuck transfer and Undo fetches its bytes',
  )
}
const files = new Map(snapshot.files)
const secret = (i) => files.get('key-' + i + '-identity')
for (let i = 0; i < 4; i++) {
  assert.ok(files.get('device-' + i + '.sqlite')?.length)
  assert.ok(secret(i)?.length)
  for (let j = 0; j < i; j++) assert.notDeepEqual(secret(i), secret(j))
}
const repeat = await prepareRiveras(module, now, today)
assert.notDeepEqual(secret(0), new Map(repeat.snapshot().files).get('key-0-identity'))
function examples({ call }) {
  const albums = call('photo_collections').collections.map(({ id }) =>
    call('photo_collection', { collection: id }).picks.map((p) => p.ref_key),
  )
  const items = call('lists').lists.map(({ id }) =>
    call('list', { list: id }).list.to_get.map((i) => i.text),
  )
  return { albums, items }
}
assert.deepEqual(examples(repeat), examples(fresh))
console.log(
  'PASS equal photo and list ordering with distinct keys in two independent Riveras households',
)
// Verify the seed before any explicit refresh can mask a late delivery.
const parent = fresh.call('status', {}, 1).person
for (const i of [0, 1, 2, 3]) {
  const at = (op, args) => fresh.call(op, args, i)
  assert.equal(at('status').unsent, 0)
  const groceries = at('list').list.to_get
  assert.equal(groceries.length, 9)
  assert.equal(groceries.find((row) => row.text === 'Apples').added.person, parent)
  const albums = at('photo_collections').collections
  if (i === 2)
    assert.deepEqual(
      albums.map((album) => album.kind),
      ['frame'],
    )
  else assert.equal(albums.find((album) => album.kind === 'holiday_card').vote_count, 8)
}
console.log(
  'PASS all four copies open with complete groceries, Jo’s contributions and correct photo visibility',
)
{
  const { call } = await open(snapshot, module, now)
  const chart = (i = 0) => call('chores', { on: today }, i).chores
  const kid = chart().children.find((c) => c.name === 'Eli').child
  const row = (i = 0) => chart(i).children.find((c) => c.child === kid)
  const { id: chore } = call('add_chore', {
    chore: { title: 'Water the herbs', days: 127, stars: 2, for_whom: [kid] },
  })
  const job = (i = 0) => row(i).chores.find((c) => c.chore === chore)
  const stale = job().edit_revision
  call('change_chore', { chore, revision: stale, change: { stars: 3 } })
  assert.deepEqual(call('sync').stopped, [])
  const tap = { chore, child: kid, on: today, revision: job(2).edit_revision }
  assert.throws(
    () => call('tick_chore', { ...tap, revision: stale }, 2),
    (e) => e.code === 'record_changed',
  )
  const first = call('tick_chore', { ...tap, by: kid }, 2)
  assert.deepEqual(call('sync').stopped, [])
  assert.equal(job(1).done.by, kid)
  assert.equal(job(1).done.stars, 3)
  const take = { tick: first.id, entry: first.entry }
  const removed = call('take_back_star', take, 1, 'take-herbs')
  assert.equal(call('take_back_star', take, 1, 'take-herbs').entry, removed.entry)
  const current = call('tick_chore', tap, 1, 'water-herbs')
  assert.equal(first.id, current.id)
  assert.notEqual(first.entry, current.entry)
  assert.equal(call('tick_chore', tap, 1, 'water-herbs').entry, current.entry)
  assert.throws(
    () => call('take_back_star', take, 1),
    (e) => e.code === 'record_changed',
  )
  assert.deepEqual(call('sync').stopped, [])
  const goal = row().goal
  assert.ok(goal.reached)
  const give = { reward: goal.reward, on: today, revision: goal.edit_revision }
  const gifted = call('give_reward', give, 1, 'movie')
  assert.equal(call('give_reward', give, 1, 'movie').entry, gifted.entry)
  assert.deepEqual(call('sync').stopped, [])
  assert.equal(row().stars, 0)
  assert.throws(
    () => call('give_reward', give),
    (e) => e.code === 'record_changed',
  )
  call('undo', { entry: gifted.entry }, 1)
  assert.deepEqual(call('sync').stopped, [])
  assert.deepEqual(row(2).goal, goal)
  console.log(
    'PASS a screen tick keeps its child, a retick keeps its entry and another adult can undo just the reward',
  )
}
{
  const home = await open(snapshot, module, now)
  const { call } = home
  const create = { title: 'Surprise cake', private: true, timing: { way: 'on', due: today } }
  const added = call('add_todo', create, 0, 'private-task')
  const { todo } = added
  assert.equal(call('add_todo', create, 0, 'private-task').entry, added.entry)
  const read = (i = 0) => call('todo', { todo, today }, i).todo
  const kitchen = () => call('today', { today, everyone: true }, 2).todos.find((t) => t.id === todo)
  assert.deepEqual(call('sync').stopped, [])
  assert.ok(read(1).private)
  assert.equal(kitchen(), undefined)
  const before = read()
  const person = call('status', {}, 1).person
  call('tick', { todo, on: today }, 1)
  assert.deepEqual(call('sync').stopped, [])
  const stale = { revision: before.edit_revision, title: 'Cake', private: false }
  assert.throws(
    () => call('change_todo', { todo, change: stale }),
    (e) => e.code === 'record_changed',
  )
  assert.throws(
    () => call('remove_todo', { todo, revision: before.edit_revision }),
    (e) => e.code === 'record_changed',
  )
  const ticked = read()
  assert.ok(ticked.private)
  const change = {
    ...stale,
    revision: ticked.edit_revision,
    about: [person],
    timing: { way: 'on', due: '2026-12-20' },
    keep_done: true,
  }
  const { entry } = call('change_todo', { todo, change }, 0, 'checked-task')
  assert.equal(call('change_todo', { todo, change }, 0, 'checked-task').entry, entry)
  assert.deepEqual(call('sync').stopped, [])
  const reviewed = read(1)
  assert.equal(reviewed.title, 'Cake')
  assert.deepEqual(reviewed.about, [person])
  assert.ok(!reviewed.private && reviewed.due.done)
  assert.equal(reviewed.ticks.length, 1)
  assert.equal(reviewed.ticks[0].by, person)
  assert.equal(reviewed.ticks[0].on, today)
  call('undo', { entry })
  assert.deepEqual(call('sync').stopped, [])
  assert.deepEqual(read(), ticked)
  assert.ok(read(1).private)
  assert.equal(kitchen(), undefined)
  console.log(
    'PASS private from first delivery, stale after a tick, retimed with original credit and restored by a single Undo',
  )
}
{
  const { call } = await open(snapshot, module, now)
  const { todo } = call('add_todo', { title: 'Return the books' })
  const read = (i = 0) => call('todo', { todo, today }, i).todo
  const sam = call('status').person
  call('tick', { todo, on: '2026-12-11' })
  assert.deepEqual(call('sync').stopped, [])
  const first = read()
  call('tick', { todo, on: '2026-12-12' }, 1)
  assert.deepEqual(call('sync').stopped, [])
  const both = read()
  assert.equal(both.ticks.length, 2)
  assert.throws(
    () => call('change_todo', { todo, change: { revision: first.edit_revision, done_by: null } }),
    (e) => e.code === 'record_changed',
  )
  for (const done_by of [sam, null]) {
    const input = { todo, change: { revision: both.edit_revision, done_by } }
    const token = done_by ? 'credit' : 'reopen'
    const { entry } = call('change_todo', input, 0, token)
    assert.equal(call('change_todo', input, 0, token).entry, entry)
    assert.deepEqual(call('sync').stopped, [])
    const corrected = read(1)
    assert.equal(corrected.due.done, !!done_by)
    assert.equal(corrected.ticks.length, done_by ? 1 : 0)
    if (done_by) {
      assert.equal(corrected.ticks[0].by, sam)
      assert.equal(corrected.ticks[0].on, '2026-12-12')
    }
    call('undo', { entry })
    assert.deepEqual(call('sync').stopped, [])
    assert.deepEqual(read(1), both)
  }
  console.log('PASS correction of two completed ticks with one delivery, one undo and a second reader')
}
const second = await open(snapshot, module, now)
const { call } = second
assert.deepEqual(call('sync').stopped, [])
// Temporarily detach the simulated mailbox without disconnecting the
// devices. A failed delivery must preserve the edit for the next sync.
const detached = (snapshot) => snapshot.files.filter(([key]) => !key.startsWith('mail.sqlite'))
const offline = await open({ count: snapshot.count, files: detached(snapshot) }, module, now)
offline.call('add_list_items', { text: 'Tea bags' })
const failed = offline.call('sync', { after_edit: true })
assert.deepEqual(
  failed.stopped.map((r) => r.index),
  [0, 1, 2, 3],
)
assert.equal(failed.stopped[0].failure.detail.error, 'unknown_household')
assert.ok(offline.call('status').unsent > 0)
const resumed = await open(
  {
    count: snapshot.count,
    files: [
      ...detached(offline.snapshot()),
      ...snapshot.files.filter(([key]) => key.startsWith('mail.sqlite')),
    ],
  },
  module,
  now,
)
assert.deepEqual(resumed.call('sync').stopped, [])
assert.equal(resumed.call('status').unsent, 0)
assert.ok(resumed.call('list', {}, 2).list.to_get.some((r) => r.text === 'Tea bags'))
console.log('PASS interrupted delivery leaves a local edit pending and resumes without loss')
const roles = [0, 1, 2, 3].map((i) => call('status', {}, i).role)
assert.deepEqual(roles, ['grown_up', 'grown_up', 'shared', 'child'])
const board = call('household', {}, 2).household
assert.equal(board.can_manage_apps, false)
assert.deepEqual(board.app_access, {
  lists: 'board',
  chores: 'board',
  photos: 'frame',
  contacts: 'hidden',
})
assert.equal(call('household', {}, 3).household.can_manage_apps, false)
const refuse = (op, args, i, code) =>
  assert.throws(
    () => call(op, args, i),
    (err) => err instanceof Refusal && (!code || code === err.code),
  )
const list = (i) => call('list', {}, i).list.to_get.map((x) => x.text)
const gift = call('lists').lists.find((l) => l.private).id
assert.ok(gift)
assert.ok(!call('lists', {}, 2).lists.some((l) => l.id === gift))
refuse('list', { list: gift }, 2)
refuse('add_list_items', { list: gift, text: 'Balloons' }, 2)
refuse('contacts_list', {}, 2, 'not_on_a_screen')
refuse('find', { query: 'Biscuit' }, 2, 'not_on_a_screen')
refuse('ask_chats', {}, 2, 'not_on_a_screen')
refuse('ask_describe', { today }, 2, 'not_on_a_screen')
refuse('ask_describe', { today, computer: true }, 2, 'not_on_a_screen')
refuse('history', {}, 2, 'not_on_a_screen')
refuse('set_household_app', { app: 'lists', enabled: false }, 3)
const originalZone = call('household').household.time_zone
for (const change of [
  { time_zone: 'America/Phoenix' },
  { week_starts: 'monday', animals_list: 'complete' },
  { name: 'Rivera home' },
  { address: null },
  { weather_place: null, weather_lat: null, weather_lon: null },
  { weather_unit: 'c' },
]) {
  refuse('set_household', { change }, 3, 'childs_device')
  assert.equal(call('household', {}, 3).household.time_zone, originalZone)
}
refuse('set_household', { change: { time_zone: 'America/Phoenix' } }, 2, 'not_on_a_screen')
refuse('set_new_events_calendar', { calendar: null }, 2, 'not_on_a_screen')
{
  const before = call('household', {}, 3).household
  const answer = before.vehicles_list === 'complete' ? 'unknown' : 'complete'
  refuse('set_household', { change: { vehicles_list: answer, name: 'Changed' } }, 3, 'childs_device')
  assert.deepEqual(call('household', {}, 3).household, before)
  const token = 'eli-vehicles'
  const choose = () => call('set_household', { change: { vehicles_list: answer } }, 3, token)
  const choice = choose()
  assert.equal(call('household', {}, 3).household.vehicles_list, answer)
  assert.throws(
    () => call('set_household', { change: { vehicles_list: answer, name: 'Changed' } }, 3, token),
    (error) => error instanceof Refusal && error.code === 'childs_device',
  )
  call('undo', { entry: choice.entry }, 3)
  const retry = choose()
  assert.equal(retry.repeated, true)
  assert.equal(retry.entry, choice.entry)
  assert.deepEqual(call('household', {}, 3).household, before)
}
refuse('set_household', { change: { time_zone: 'Unknown/Nowhere' } })
assert.equal(call('household').household.time_zone, originalZone)
const holiday = call('photo_collections', { kind: 'holiday_card' }).collections[0].id
const album = call('photo_collections', { kind: 'frame' }).collections[0].id
function checkFramePhotos(index) {
  assert.deepEqual(
    call('photo_collections', {}, index).collections.map((row) => row.id),
    [album],
  )
  assert.deepEqual(call('photo_collections', { kind: 'holiday_card' }, index).collections, [])
  assert.equal(call('photo_collection', { collection: album }, index).collection.id, album)
  refuse('photo_collection', { collection: holiday }, index, 'not_on_a_screen')
  refuse(
    'add_photo_pick',
    { collection: album, ref_key: 'sample:plate-midday' },
    index,
    'not_on_a_screen',
  )
}
checkFramePhotos(2)
call('set_household_app', { app: 'photos', enabled: false })
call('sync')
refuse('photo_collections', {}, 2, 'not_on_a_screen')
refuse('photo_collection', { collection: album }, 2, 'not_on_a_screen')
call('set_household_app', { app: 'photos', enabled: true })
call('sync')
checkFramePhotos(2)
const screen = call('status', {}, 2).device
refuse('device_settings', { device: call('status').device }, 2, 'not_on_a_screen')
call('set_device_settings', { device: screen, change: { lists: false, chores: false, todos: false } })
call('sync')
for (const op of ['list', 'lists', 'chores', 'due', 'tick']) refuse(op, { today }, 2, 'not_on_a_screen')
call('set_device_settings', { device: screen, change: { lists: true, chores: true, todos: true } })
call('sync')
console.log('PASS distinct keys and stores, role checks, private records and remote screen visibility')

// Race both phones, and resume through the normal after-edit path. The
// second sender must reach earlier devices during the same sync request.
const one = 'Rivera pantry oats'
const two = 'Rivera oat biscuits'
call('add_list_items', { text: one }, 0)
call('add_list_items', { text: two }, 1)
assert.ok(!list(0).includes(two))
assert.ok(!list(1).includes(one))
call('sync', { after_edit: true }, 0)
for (const i of [0, 1, 2, 3]) {
  assert.ok(list(i).includes(one))
  assert.ok(list(i).includes(two))
}
const mailbox = new Map(second.snapshot().files).get('mail.sqlite')
assert.ok(mailbox?.length)
assert.equal(Buffer.from(mailbox).indexOf(one), -1)
assert.equal(Buffer.from(mailbox).indexOf(two), -1)
const item = call('list', {}, 2).list.to_get.find((row) => row.text === one)
call('tick_list_item', { item: item.id, ticked: true }, 2)
call('sync', { after_edit: true }, 2)
for (const i of [0, 1, 2, 3]) assert.ok(!list(i).includes(one))
console.log('PASS concurrent edits converge on all four copies, list text absent from mailbox file')

const descriptions = [0, 1, 3].map((i) => call('ask_describe', { today }, i))
const names = descriptions[0].tools.map((x) => x.function.name)
assert.deepEqual(names, [
  'entity_page',
  'whats_on',
  'todos',
  'last_done',
  'lists',
  'search',
  'address_book',
  'history',
  'calendar_write',
  'todo_write',
  'list_write',
  'home_write',
  'contact_write',
])
const listTool = descriptions[0].tools.find((x) => x.function.name === 'list_write').function
assert.deepEqual(listTool.parameters.required, ['op'])
assert.equal(listTool.parameters.properties.items.type, 'string')
assert.notEqual(descriptions[0].system, descriptions[1].system)
const computer = call('ask_describe', { today, computer: true })
assert.notEqual(computer.system, descriptions[0].system)
assert.match(computer.system, /talking with Sam/)
assert.deepEqual(computer.tools, descriptions[0].tools)
assert.notEqual(descriptions[0].system, call('ask_describe', { today: '2026-12-15' }).system)
const chat = call('ask_begin', { question: 'Add pears to Groceries.' }).chat
const invoke = (name, args) => call('ask_tool', { chat, today, name, arguments: args })
const petLookup = invoke('entity_page', { name: 'Biscuit' })
assert.match(petLookup.text, /Cocker spaniel/)
assert.equal(petLookup.lookup.name, 'Biscuit')
assert.ok(petLookup.lookup.entity && petLookup.lookup.found)
const proposal = invoke('list_write', { op: 'add_items', list: 'Groceries', items: 'Pears' })
assert.ok(proposal.draft && !proposal.applied)
assert.ok(!invoke('list_write', { op: 'add_items', list: 'Groceries', items: 'Pears' }).draft)
const { line } = call('ask_answer', { chat, text: '' })
assert.equal(line.proposals.length, 1)
assert.equal(line.looked_up[0].entity, petLookup.lookup.entity)
assert.equal(call('ask_chats').chats.find((c) => c.id === chat).about[0].name, 'Biscuit')
assert.equal(call('ask_chats', {}, 1).chats.length, 0)
const args = { today, chat, message: line.id, proposal: line.proposals[0].id }
refuse('ask_confirm_proposal', { ...args, edit: { op: 'remove_items' } }, 0)
{
  call('set_household_app', { app: 'lists', enabled: false }, 1)
  call('sync')
  refuse('ask_confirm_proposal', args, 0, 'record_changed')
  const { chat } = call('ask_begin', { question: 'Check the biscuits.' })
  const tool = (name, data) => call('ask_tool', { chat, today, name, arguments: data })
  assert.ok(!tool('search', { words: 'biscuits' }).text.includes(two))
  assert.ok(!tool('lists', { list: 'Groceries' }).text.includes(two))
  assert.ok(!tool('list_write', { op: 'add_items', list: 'Groceries', items: 'Bread' }).draft)
  call('ask_stop', { chat })
  call('set_household_app', { app: 'lists', enabled: true }, 1)
  call('sync')
  assert.ok(list(0).includes(two))
  console.log('PASS Ask hides a disabled app and refuses a pending draft after sync')
}
assert.ok(!list(0).includes('Pears'))
call('ask_confirm_proposal', args)
refuse('ask_confirm_proposal', args, 0, 'ask_proposal_already_handled')
call('sync')
assert.equal(list(2).filter((x) => x === 'Pears').length, 1)
call('ask_undo_proposal', args)
call('sync')
assert.ok(!list(1).includes('Pears'))
assert.ok(!list(2).includes('Pears'))
console.log(
  'PASS 13 tools, current speaker and day, private chat, proposal validation, single confirmation and Undo',
)

{
  const packing = call('add_list', { name: 'Trip supplies' }).id
  call('sync')
  const { chat } = call('ask_begin', { question: 'Add a scarf to Trip supplies' })
  const draft = call('ask_tool', {
    chat,
    today,
    name: 'list_write',
    arguments: { op: 'add_items', list: 'Trip supplies', items: 'Scarf' },
  })
  assert.ok(draft.draft && !draft.applied)
  const { line } = call('ask_answer', { chat, text: '' })
  const target = { today, chat, message: line.id, proposal: line.proposals[0].id }
  assert.equal(line.proposals[0].payload.list_id, packing)
  call('change_list', { list: packing, name: 'Camping supplies' }, 1)
  call('sync')
  refuse('ask_confirm_proposal', target, 0, 'record_changed')
  assert.deepEqual(call('list', { list: packing }).list.to_get, [])
  assert.equal(call('ask_dismiss_proposal', target).proposal.status.state, 'dismissed')
  console.log('PASS a renamed list needs another review after sync')
}

{
  const { call } = await open(snapshot, module, now)
  const title = 'Pack the red float'
  const { todo } = call('add_todo', { title, timing: { way: 'none' } })
  const read = (i = 0) => call('todo', { todo, today }, i).todo
  const review = (op) => {
    const { chat } = call('ask_begin', { question: 'Check the packing task.' })
    const result = call('ask_tool', {
      today,
      chat,
      name: 'todo_write',
      arguments: { op, title, notes: 'Before lunch' },
    })
    assert.ok(result.draft && !result.applied)
    const { line } = call('ask_answer', { chat, text: 'Check the task.' })
    const proposal = line.proposals[0]
    return { proposal, key: { today, chat, message: line.id, proposal: proposal.id } }
  }
  const { key, proposal } = review('update')
  assert.deepEqual(
    proposal.edit_fields.map((field) => field.key),
    ['title', 'due', 'notes'],
  )
  const edit = { title: 'Pack both floats', notes: 'Before breakfast', due: today }
  assert.throws(
    () => call('ask_confirm_proposal', { ...key, edit: { due: '2026-02-30' } }),
    (error) => error instanceof Refusal && error.code === 'bad_argument',
  )
  assert.equal(read().title, title)
  const applied = call('ask_confirm_proposal', { ...key, edit })
  assert.equal(applied.done.entry, applied.proposal.status.entry_id)
  assert.deepEqual(applied.proposal.edit_fields, [])
  call('sync')
  assert.equal(read(1).title, edit.title)
  assert.equal(read(1).note, edit.notes)
  call('ask_undo_proposal', key)
  call('sync')
  assert.equal(read(1).title, title)
  assert.ok(!read(1).note)
  const remove = review('remove')
  assert.deepEqual(remove.proposal.edit_fields, [])
  call('change_todo', { todo, change: { note: 'Already packed', revision: read(1).edit_revision } }, 1)
  call('sync')
  assert.throws(
    () => call('ask_confirm_proposal', remove.key),
    (error) => error instanceof Refusal && error.code === 'record_changed',
  )
  assert.equal(read().note, 'Already packed')
  call('ask_dismiss_proposal', remove.key)
  console.log('PASS Ask task edits sync and undo together and a correction survives an older card')
}

// Exercise each descriptor against the real tables. Keep these separate
// from the model test so failures isolate the schema or write boundary.
const lookups = [
  ['whats_on', { when: 'today' }, (r) => r.events.some((e) => e.title === 'Dentist')],
  ['todos', { about: 'Biscuit' }, (r) => r.todos.some((t) => t.title === 'Book Biscuit’s grooming')],
  [
    'last_done',
    { what: 'Biscuit groomer' },
    (r) => r.todo === 'Take Biscuit to the groomer' && r.by === 'Sam' && r.last_done === '2026-10-24',
  ],
  ['lists', { list: 'Groceries' }, (r) => r.items.includes('Bananas')],
  ['search', { words: 'Biscuit' }, (r) => r.events.some((e) => e.title === 'Biscuit’s grooming')],
  ['address_book', { query: 'Miller' }, (r) => r.households.some((h) => h.name === 'The Miller Family')],
  [
    'history',
    { name: 'Biscuit', field: 'breed' },
    (r) => r.changes.some((c) => c.value === 'Cocker spaniel' && c.who === 'Sam'),
  ],
]
for (const [name, args, test] of lookups) {
  const { chat } = call('ask_begin', { question: 'Check household records.' })
  const { text } = call('ask_tool', { chat, today, name, arguments: args })
  assert.ok(test(JSON.parse(text).result), name)
  call('ask_stop', { chat })
}
const changes = [
  [
    'calendar_write',
    {
      op: 'add',
      title: 'Boat club',
      starts: today + 'T14:00',
      ends: today + 'T15:00',
      place: 'Lakefront',
      who: 'Eli',
    },
    (i) => call('events', {}, i).events.some((e) => !e.gone && e.title === 'Boat club'),
  ],
  [
    'todo_write',
    { op: 'add', title: 'Pack the oars', who: 'Sam', due: 'today' },
    (i) => call('due', { today }, i).todos.some((t) => t.title === 'Pack the oars' && t.open),
  ],
  [
    'home_write',
    { op: 'add_entity', name: 'Mittens', entity_type: 'animal', role: 'cat' },
    (i) => call('home_lists', {}, i).lists.animals.some((a) => a.name === 'Mittens'),
  ],
  [
    'contact_write',
    { op: 'add', label: 'The Green Family', city: 'Chicago', street1: '12 Lake Lane' },
    (i) => call('contacts_list', {}, i).contacts.some((c) => c.label === 'The Green Family'),
  ],
]
for (const [name, params, found] of changes) {
  const { chat } = call('ask_begin', { question: 'Check an addition.' })
  const r = call('ask_tool', { chat, today, name, arguments: params })
  assert.ok(r.draft && !r.applied, name)
  const { line } = call('ask_answer', { chat, text: '' })
  const args = { today, chat, message: line.id, proposal: line.proposals[0].id }
  assert.ok(!found(0) && !found(1), name + ' applied before confirmation')
  call('ask_confirm_proposal', args)
  assert.ok(found(0) && !found(1), name + ' should be local until sync')
  call('sync', { after_edit: true })
  assert.ok(found(1), name + ' failed to converge')
  call('ask_undo_proposal', args)
  call('sync', { after_edit: true })
  assert.ok(!found(0) && !found(1), name + ' failed to undo')
}
console.log(
  'PASS all eight lookups returned real values and all five kinds of write confirmed, synced and undone',
)
call('ask_set_policy', { auto: true })
const automatic = call('ask_begin', { question: 'Check a new list item.' }).chat
const result = call('ask_tool', {
  chat: automatic,
  name: 'list_write',
  arguments: { op: 'add_items', items: 'Watermelon' },
  today,
})
assert.ok(result.applied && list(0).includes('Watermelon'))
const receipt = call('ask_answer', { chat: automatic, text: '' }).line
call('ask_undo_proposal', {
  chat: automatic,
  message: receipt.id,
  proposal: receipt.proposals[0].id,
  today,
})
assert.ok(!list(0).includes('Watermelon'))
const guarded = call('ask_begin', { question: 'Check removal policy.' }).chat
const removal = call('ask_tool', {
  chat: guarded,
  name: 'list_write',
  arguments: { op: 'remove_items', list: 'Groceries', items: 'Bananas' },
  today,
})
assert.ok(removal.draft && !removal.applied && list(0).includes('Bananas'))
const draft = call('ask_answer', { chat: guarded, text: '' }).line
call('ask_dismiss_proposal', {
  chat: guarded,
  message: draft.id,
  proposal: draft.proposals[0].id,
  today,
})
assert.ok(list(0).includes('Bananas'))
assert.equal(call('ask_policy', {}, 1).policy.mode, 'confirm_all')
call('ask_set_policy', { auto: false })
console.log('PASS auto-add is local, undoable and still gates destructive changes')

const person = call('status').person
const device = call('pair', { name: 'Sam’s tablet', person, adult: true, tablet: true }).device
call('sync')
const hiddenGift = call('list', { list: gift }, 4).list.to_get[0]
const notePage = { entity: call('home_lists', {}, 4).lists.animals[0].id, today }
const firstNote = call('entity_page', notePage, 4).page.notes[0]
const noteTarget = { note: firstNote.id, revision: firstNote.edit_revision }
const hiddenTask = call('add_todo', { title: 'Wrap presents' }, 4).todo
const protectedEntry = call('set_private', { table: 'todo', row: hiddenTask, private: true }, 4).entry
call('sync')
const question = 'Add lemons to Groceries.'
const pending = call('ask_begin', { question }, 4).chat
call(
  'ask_tool',
  { chat: pending, name: 'list_write', arguments: { op: 'add_items', items: 'Lemons' }, today },
  4,
)
const personalAccess = call('status', {}, 4).access_revision
assert.match(personalAccess, /^[0-9a-f]{64}$/)
call('set_device_settings', { device, change: { family_screen: true } })
call('sync')
const wallAccess = call('status', {}, 4).access_revision
assert.notEqual(wallAccess, personalAccess)
const staleListAction = (access) =>
  assert.throws(
    () => call('add_list_items', { text: 'Stale' }, 4, undefined, access),
    (e) => e.code === 'record_changed',
  )
staleListAction(personalAccess)
assert.throws(
  () =>
    call('group', { actions: [['add_todo', { title: 'Stale edit' }]] }, 4, 'old-layout', personalAccess),
  (e) => e.code === 'record_changed',
)
for (const op of [
  'ask_chat',
  ...inviteActions,
  ...nearActions,
  ...recoveryActions,
  'devices',
  'contacts_list',
  'history',
  'ask_begin',
  'ask_tool',
  'ask_answer',
])
  refuse(op, { chat: pending, question }, 4, 'not_on_a_screen')
refuse('set_device_settings', { device: screen, change: { family_screen: false } }, 4, 'not_on_a_screen')
checkFramePhotos(4)
const frameGroups = call('home_lists', {}, 4).lists
for (const key of ['vehicles', 'appliances', 'providers', 'gone']) assert.deepEqual(frameGroups[key], [])
for (const row of [...frameGroups.people, ...frameGroups.animals])
  assert.deepEqual(
    Object.keys(row).filter(
      (k) =>
        !['id', 'name', 'picture', 'colour', 'entity_type', 'kind', 'kind_label', 'lives_here'].includes(
          k,
        ),
    ),
    [],
  )
refuse('entity_page', { entity: person, today }, 4, 'not_on_a_screen')
refuse('set_household_app', { app: 'lists', enabled: false }, 4, 'not_on_a_screen')
assert.ok(!call('lists', {}, 4).lists.some((l) => l.id === gift))
refuse('list', { list: gift }, 4)
for (const screenIndex of [2, 4]) {
  refuse('entity_page', notePage, screenIndex, 'not_on_a_screen')
  refuse(
    'add_note',
    { entity: notePage.entity, on: today, text: 'Groomed' },
    screenIndex,
    'not_on_a_screen',
  )
  refuse('change_note', { ...noteTarget, private: true }, screenIndex, 'not_on_a_screen')
  refuse('remove_note', noteTarget, screenIndex, 'not_on_a_screen')
  refuse('add_list_items', { list: gift, text: 'Surprise picnic' }, screenIndex, 'not_on_a_screen')
  refuse('tick_list_item', { item: hiddenGift.id, ticked: true }, screenIndex, 'not_on_a_screen')
  refuse('tick', { todo: hiddenTask, on: today, done_by: person }, screenIndex, 'not_on_a_screen')
  const op = screenIndex === 2 ? 'undo_on_screen' : 'undo'
  refuse(op, { entry: protectedEntry }, screenIndex, 'too_late_to_undo')
  const { entry } = call('add_list_items', { text: 'Pear jam' }, screenIndex)
  assert.ok(list(screenIndex).includes('Pear jam'))
  call(op, { entry }, screenIndex)
  assert.ok(!list(screenIndex).includes('Pear jam'))
  refuse(op, { entry }, screenIndex, 'too_late_to_undo')
  const add = () => call('add_list_items', { text: 'Plum jam' }, screenIndex, 'plum-jar')
  const saved = add()
  assert.ok(saved.entry)
  assert.equal(add().entry, saved.entry)
  call(op, { entry: saved.entry }, screenIndex)
  assert.ok(!list(screenIndex).includes('Plum jam'))
  assert.equal(add().repeated, true)
  assert.ok(!list(screenIndex).includes('Plum jam'))
  refuse(op, { entry: saved.entry }, screenIndex, 'too_late_to_undo')
}
const recalled = call('add_list_items', { text: 'Apricot jam' }, 4).entry
call('set_device_settings', { device, change: { lists: false, chores: false, todos: false } })
call('sync')
refuse('undo', { entry: recalled }, 4, 'not_on_a_screen')
assert.deepEqual(call('entity_page', notePage).page.notes[0], firstNote)
for (const op of ['list', 'lists', 'chores', 'due', 'tick']) refuse(op, { today }, 4, 'not_on_a_screen')
call('set_device_settings', { device, change: { family_screen: false } }, 4, undefined, wallAccess)
staleListAction(personalAccess)
staleListAction(wallAccess)
assert.ok(!list(4).includes('Stale'))
assert.ok(call('lists', {}, 4).lists.some((l) => l.id === gift))
assert.ok(!call('list', { list: gift }, 4).list.to_get.some((row) => row.text === 'Surprise picnic'))
assert.ok(call('list', { list: gift }, 4).list.to_get.some((row) => row.id === hiddenGift.id))
assert.ok(list(4).includes('Apricot jam'))
const untouched = call('todo', { todo: hiddenTask, today }, 4).todo
assert.ok(untouched.private)
assert.equal(untouched.ticks.length, 0)
console.log(
  'PASS household and personal screens refuse private writes, preserve permitted Undo and recheck access after sync',
)
assert.ok(call('home_lists', {}, 4).lists.vehicles.length)
assert.equal(call('photo_collection', { collection: holiday }, 4).collection.id, holiday)
console.log('PASS a shared display and a personal tablet in Family Screen mode read frame photos only')
const stopped = call('ask_chat', { chat: pending }, 4)
assert.ok(!stopped.active)
assert.equal(stopped.lines.at(-1).ending, 'stopped')
assert.ok(!stopped.lines.at(-1).proposals?.length)
assert.ok(!list(4).includes('Lemons'))
// Both changes can arrive in one sync. The role and person look unchanged,
// but the old worker must be unable to finish or block the next question.
call('sync')
const stale = call('ask_begin', { question }, 4)
const beforeRound = call('status', {}, 4).access_revision
for (const family_screen of [true, false])
  call('set_device_settings', { device, change: { family_screen } })
call('sync')
assert.notEqual(call('status', {}, 4).access_revision, beforeRound)
assert.throws(() => call('ask_answer', { chat: stale.chat, text: 'Late answer' }, 4), Refusal)
assert.equal(call('ask_chat', { chat: stale.chat }, 4).lines.at(-1).ending, 'stopped')
console.log('PASS a switch away and back in one sync interrupts a pending Ask turn')
const next = call('ask_begin', { question }, 4)
call('ask_stop', { chat: next.chat }, 4)
call('remove', { device })
call('sync')
assert.equal(call('status', {}, 4).state, 'removed')
refuse('ask_chats', {}, 4, 'device_removed')
console.log(
  'PASS interrupt a pending proposal on a remote screen transition, resume personal Ask, block removed device',
)

// A removed phone keeps a static, read-only Home. An actual shared device
// and a personal tablet last configured as a display never get this view.
const oldHome = call('removed_index', {}, 4).lists
const pet = oldHome.animals.find((p) => p.name === 'Biscuit')
assert.ok(call('status', {}, 4).can_browse && pet)
const oldPage = () => call('removed_page', { entity: pet.id, today }, 4).page
const frozen = oldPage()
refuse('home_lists', {}, 4, 'device_removed')
refuse('add_list_items', { text: 'Oranges' }, 4, 'device_removed')
refuse('forget_removed', { confirmed: false }, 4, 'device_removed')
refuse('forget_removed', { confirmed: true }, 0)
call('add_note', { entity: pet.id, on: today, text: 'After removal.' })
call('sync')
assert.deepEqual(oldPage(), frozen)
const wallDevice = call('pair', { name: 'Tablet', person, adult: true, tablet: true }).device
call('sync')
call('set_device_settings', { device: wallDevice, change: { family_screen: true } })
call('sync')
for (const [index, id] of [
  [5, wallDevice],
  [2, screen],
]) {
  call('remove', { device: id })
  call('sync')
  assert.equal(call('status', {}, index).state, 'removed')
  assert.equal(call('status', {}, index).can_browse, false)
  refuse('removed_index', {}, index, 'device_removed')
  refuse('removed_page', { entity: pet.id, today }, index, 'device_removed')
}
assert.equal(call('forget_removed', { confirmed: true }, 4).state, 'not_set_up')
const erased = second.snapshot()
assert.ok(!erased.files.some(([name]) => /^key-4-|^calendar-4-/.test(name)))
assert.ok(
  !erased.files.some(
    ([name, data]) => /^(device|journal)-4\.sqlite$/.test(name) && Buffer.from(data).includes('Biscuit'),
  ),
)
const reopened = await open(erased, module, now)
assert.equal(reopened.call('status', {}, 4).state, 'not_set_up')
assert.ok(reopened.call('home_lists', {}, 0).lists.animals.some((p) => p.id === pet.id))
refuse('removed_index', {}, 4, 'device_removed')
console.log(
  'PASS read-only removed phone, no display access, guarded forget removes local records and keys',
)

// A restored copy has SQLite data but no device keys. Neither a sync nor
// the read-only route for a removed device may reveal its old records.
const restored = await open(
  { ...snapshot, files: snapshot.files.filter(([name]) => !name.startsWith('key-1-')) },
  module,
  now,
)
for (const cycle of [0, 1]) {
  if (cycle) restored.call('sync')
  const state = restored.call('status', {}, 1)
  assert.equal(state.state, 'needs_invite')
  assert.equal(state.can_browse, false)
  for (const op of [
    'home_lists',
    'removed_index',
    'removed_page',
    'ask_chats',
    'add_list_items',
    'forget_removed',
  ]) {
    assert.throws(() => restored.call(op, { entity: pet.id, today, text: 'Oats' }, 1), Refusal)
  }
}
assert.equal(restored.call('forget_removed', { confirmed: true }, 1).state, 'not_set_up')
assert.ok(restored.call('home_lists', {}, 0).lists.animals.some((p) => p.name === 'Biscuit'))
console.log('PASS restored database stays locked without its keys until the example device is cleared')

// A valid invitation with no attached copy, after the mailbox's normal
// grace period. Keep the joining keys across a reload, without a name or
// a half-populated roster. The other phones send the answer through sync.
{
  const later = now + 4 * 86400000
  const queued = await open(snapshot, module, later)
  const invitation = { name: 'New phone', adult: true, person_later: true, without_copy: true }
  const joined = queued.call('pair', invitation)
  assert.equal(joined.waiting, true)
  const pending = await open(queued.snapshot(), module, later)
  const next = (op, args) => pending.call(op, args, 4)
  assert.equal(next('status').device, joined.device)
  assert.equal(next('status').waiting, true)
  assert.equal(next('home_lists').lists.people.length, 0)
  assert.throws(
    () => next('set_device_person', { name: 'Sam', device_kind: 'phone' }),
    (e) => e instanceof Refusal && e.code === 'no_person',
  )
  const report = next('sync')
  assert.equal(report.stopped.length, 0)
  assert.ok(report.events.some((e) => e.type === 'copy_answered' && e.device === joined.device))
  assert.ok(report.events.some((e) => e.type === 'copy_loaded'))
  assert.equal(next('status').waiting, false)
  const roster = next('home_lists').lists.people
  assert.equal(roster.length, 4)
  assert.equal(
    next('set_device_person', { name: 'Sam', device_kind: 'phone' }).id,
    roster.find((p) => p.name === 'Sam').id,
  )
  assert.equal(next('list').list.to_get.length, 9)
}
console.log('PASS expired deliveries, waiting across reload, encrypted copy answer and existing roster')
// After carrying on, an unclaimed device still needs a person. It
// cannot use the recovery key or infer a match against an empty roster.
for (const adult of [true, false]) {
  const later = now + 4 * 86400000
  const added = await open(snapshot, module, later)
  const member = added.call('pair', { name: 'New phone', adult, person_later: true, without_copy: true })
  assert(member.waiting)
  const first = await open(added.snapshot(), module, later + 61000)
  const carry = first.call('carry_on_without_copy', {}, 4)
  assert.equal(carry.copy_state, 'gap')
  assert.equal(carry.person_needed, true)
  const home = await open(first.snapshot(), module, later + 62000)
  const q = (op, args) => home.call(op, args, 4)
  assert.equal(q('status').device, member.device)
  assert.deepEqual(q('household'), { household: null })
  for (const op of ['recovery_info', 'load_demo', 'new_recovery_demo', 'list', 'add_list_items']) {
    assert.throws(() => q(op, { text: 'Not yet' }), Refusal)
  }
  const name = adult ? 'Sam' : 'Eli'
  const { id } = q('set_device_person', { name, device_kind: 'phone' })
  assert.equal(q('status').person, id)
  assert.equal(q('household').household, null)
  assert.equal(q('household').apps.lists, false)
  if (adult) {
    q('set_household_app', { app: 'lists', enabled: true })
    assert.equal(q('household').apps.lists, true)
  } else assert.throws(() => q('recovery_info'), Refusal)
  q('sync')
  assert.equal(q('status').copy_state, 'filled')
  const named = () => q('home_lists').lists.people.filter((p) => p.name === name)
  assert.equal(named().length, 2)
  const into = named().find((p) => p.id !== id).id
  const merge = () => q('merge_people', { from: id, into })
  if (adult) {
    const before = q('status').access_revision
    const saved = merge()
    assert.equal(saved.merged_access, q('status').access_revision)
    assert.notEqual(saved.merged_access, before)
    assert.equal(q('status').person, into)
    assert.equal(named().length, 1)
    home.call('undo', { entry: saved.entry }, 4, undefined, saved.merged_access)
    assert.equal(named().length, 2)
    assert.notEqual(q('status').access_revision, before)
    assert.throws(
      () => home.call('merge_people', { from: id, into }, 4, undefined, before),
      (e) => e instanceof Refusal && e.code === 'record_changed',
    )
    assert.equal(named().length, 2)
  } else {
    assert.throws(merge, (e) => e instanceof Refusal && e.code === 'childs_device')
    assert.equal(named().length, 2)
  }
  assert.equal(q('status').person, id)
  assert.equal(q('status').device, member.device)
}
console.log(
  'PASS carrying on without a roster persists the gap, separates recovery rights and preserves duplicate people until approval',
)

// An existing member can ask for a copy nearby. The code never serves as
// an admission, a reassignment or a means to gain a role.
{
  const seed = await open(snapshot, module, now)
  seed.call('add_list_items', { text: 'Ripe pears' })
  assert.equal(seed.call('sync_local').stop, null)
  const child = seed.call('status', {}, 3).person
  const picture = readFileSync('../../assets/faces/person-04.jpg')
  seed.call('set_photo', { entity: child, jpeg: picture })
  let clock = now + 32 * 86400000
  const demo = await open(seed.snapshot(), module, () => clock)
  const jo = (op, args) => demo.call(op, args, 1)
  jo('add_list_items', { text: 'Zucchini' })
  assert.equal(jo('sync_local').stop.reason, 'waiting_for_copy')
  const { person, device, role } = jo('status')
  const before = demo.snapshot()
  const keys = (image) => image.files.filter(([name]) => name.startsWith('key-1-'))
  assert(keys(before).length > 0)
  const request = () => demo.call('near_refill_start_demo', { device, name: 'Jo’s phone' })
  const compare = (offer = request()) =>
    demo.call('near_scan_demo', { id: offer.id, matrix: offer.matrix })
  const confirm = (pair, op = 'near_refill_confirm_demo') =>
    demo.call(op, { id: pair.id, confirmation: pair.receiver, matches: true })
  for (const i of [0, 2, 3]) {
    const other = demo.call('status', {}, i).device
    assert.throws(
      () => demo.call('near_refill_start_demo', { device: other, name: 'Not waiting' }),
      Refusal,
    )
  }
  const expired = compare()
  clock += 11 * 60000
  assert.throws(() => confirm(expired), /pairing has ended/)
  assert.throws(() => confirm(compare(), 'near_confirm_demo'), /pairing has ended/)
  const fresh = demo.call('near_start_demo', { name: 'New phone' })
  assert.throws(() => confirm(compare(fresh)), /pairing has ended/)
  const canceled = compare()
  demo.call('near_cancel_demo', { id: canceled.id })
  assert.throws(() => confirm(canceled), /pairing has ended/)
  assert.equal(jo('status').waiting, true)
  const pair = compare()
  const result = confirm(pair)
  assert.equal(result.via, 'nearby')
  assert(result.copy_loaded && result.files_received > 0)
  assert.throws(() => confirm(pair), /pairing has ended/)
  assert.throws(request, /still waiting/)
  const after = demo.snapshot()
  assert.deepEqual(keys(after), keys(before))
  assert(!after.files.some(([name]) => name.endsWith('.nearcopy')))
  const restored = await open(after, module, clock)
  const restoredJo = (op) => restored.call(op, {}, 1)
  assert.equal(restored.count, 4)
  assert.equal(restoredJo('status').device, device)
  assert.equal(restoredJo('status').role, role)
  assert.equal(restoredJo('status').person, person)
  assert.equal(restoredJo('status').copy_state, 'filled')
  const portrait = restoredJo('home_lists').lists.people.find((p) => p.id === child).picture
  assert.equal(restored.picture(1, portrait), 'data:image/jpeg;base64,' + picture.toString('base64'))
  for (const item of ['Ripe pears', 'Zucchini']) {
    assert.equal(restoredJo('list').list.to_get.filter((r) => r.text === item).length, 1)
  }
  restored.call('sync')
  assert(restored.call('list').list.to_get.some((r) => r.text === 'Zucchini'))
}
console.log(
  'PASS nearby refill keeps keys, photos and pending changes, rejects stale and crossed confirmations',
)

// A stale or offline writer cannot replace the only complete local demo file.
{
  const lab = await open(snapshot, module, now)
  lab.call('add_list_items', { text: 'Ripe pears' })
  lab.call('sync_local')
  lab.call('backup_demo')
  lab.call('backup_daily_demo')
  const before = lab.snapshot()
  const files = (image) =>
    image.files.filter(([name]) => ['daily.hfbackup', 'demo.hfbackup'].includes(name))
  assert.equal(files(before).length, 2)
  assert.throws(() => lab.call('backup_daily_demo', {}, 1), /catch up/)
  lab.call('sync_local', {}, 1)
  lab.call('add_list_items', { text: 'Blueberries' }, 1)
  assert.throws(() => lab.call('backup_demo', {}, 1), /catch up/)
  const partial = lab.call('export_backup_demo', {}, 1)
  assert.equal(partial.ready, false)
  assert.equal(partial.unconfirmed, 1)
  assert.deepEqual(files(lab.snapshot()), files(before))
  assert(!lab.snapshot().files.some(([name]) => name === 'prepared.hfbackup'))
  const restarted = await open(lab.snapshot(), module, now)
  assert.equal(restarted.call('preview_backup_demo', { backup: partial.backup }).ready, false)
  restarted.call('sync_local', {}, 1)
  assert.equal(restarted.call('backup_daily_demo', {}, 1).ready, true)
  assert.equal(restarted.call('load_daily_demo').added, 1)
  assert.ok(restarted.call('list').list.to_get.some((r) => r.text === 'Blueberries'))
  const legacy = restarted.snapshot()
  legacy.files = legacy.files.filter(([name]) => !name.endsWith('.coverage'))
  for (const row of legacy.files) if (row[0].startsWith('export-')) row[1] = new Uint8Array()
  const prior = await open(legacy, module, now)
  assert.equal(prior.call('recovery_info').daily.ready, null)
  assert.equal(prior.call('preview_backup_demo', { backup: partial.backup }).ready, null)
  assert.equal(prior.call('load_daily_demo').added, 0)
  console.log(
    'PASS partial backup warning, protected verified local generations and legacy unknown receipt',
  )
}

// Jo was away past the retention window. Test both ways to fill the
// recorded gap across restarts, including a new local change while offline.
{
  const clock = now + 32 * 86400000
  const start = await open(snapshot, module, now)
  start.call('add_list_items', { text: 'Ripe pears' })
  assert.equal(start.call('sync_local').stop, null)
  start.call('backup_demo')
  const behind = await open(start.snapshot(), module, clock)
  const jo = (op) => behind.call(op, {}, 1)
  const person = jo('status').person
  assert.equal(jo('sync_local').stop.reason, 'waiting_for_copy')
  assert.equal(Date.parse(jo('status').waiting_since), clock)
  assert.ok(!jo('list').list.to_get.some((r) => r.text === 'Ripe pears'))
  const waiting = behind.snapshot()
  for (const i of [0, 2, 3]) assert.throws(() => behind.call('carry_on_without_copy', {}, i), Refusal)
  const restored = await open(waiting, module, clock + 65000)
  assert.equal(restored.call('load_demo', {}, 1).added, 1)
  assert.equal(restored.call('status', {}, 1).copy_state, 'filled')
  assert.equal(restored.call('status', {}, 1).person, person)
  assert.ok(restored.call('list', {}, 1).list.to_get.some((r) => r.text === 'Ripe pears'))
  const carried = await open(waiting, module, clock + 65000)
  assert.equal(carried.call('carry_on_without_copy', {}, 1).copy_state, 'gap')
  carried.call('add_list_items', { text: 'Bread rolls' }, 1)
  carried.call('sync_local', {}, 1)
  const later = await open(carried.snapshot(), module, clock + 70000)
  const status = () => later.call('status', {}, 1)
  assert.equal(status().copy_state, 'gap')
  assert.ok(status().gap_before)
  const report = later.call('sync', {}, 1)
  assert.deepEqual(report.stopped, [])
  assert.ok(report.events.some((e) => e.type === 'copy_loaded'))
  assert.equal(status().copy_state, 'filled')
  assert.equal(status().person, person)
  for (const i of [0, 1, 2]) {
    const items = later.call('list', {}, i).list.to_get
    for (const text of ['Ripe pears', 'Bread rolls'])
      assert.equal(items.filter((r) => r.text === text).length, 1)
  }
}
console.log(
  'PASS older member carries on with a gap, restores a backup or receives a copy and keeps local changes',
)
// A local invitation or a recovery admits the device first. Keep the same
// keys if the tab closes before the owner says who they are.
for (const [command, adult] of [
  ['pair', true],
  ['pair', false],
  ['recover_demo', true],
]) {
  const before = await open(snapshot, module, now)
  const joined = before.call(command, { person_later: true, adult, name: 'New tablet', tablet: true })
  assert.equal(joined.person_needed, true)
  before.call('sync')
  const pending = await open(before.snapshot(), module, now)
  const next = (op, args) => pending.call(op, args, 4)
  assert.equal(next('status').device, joined.device)
  assert.equal(next('status').person_needed, true)
  assert.equal(next('status').role, adult ? 'grown_up' : 'child')
  const list = next('home_lists').lists
  assert.equal(list.people.length, 4)
  assert.equal(list.vehicles.length, 0)
  for (const op of ['ask_chats', 'lists', 'events', 'add_list_items', 'add_entity']) {
    assert.throws(
      () => next(op, {}),
      (e) => e instanceof Refusal && e.code === 'no_person',
    )
  }
  assert.throws(
    () => next('set_device_person', { name: adult ? 'Eli' : 'Sam' }),
    (e) => e instanceof Refusal && e.code === 'not_a',
  )
  const first = next('set_device_person', { name: adult ? 'Jo' : 'Nora', device_kind: 'tablet' })
  assert.equal(first.existing, true)
  assert.equal(next('status').person_needed, false)
  assert.equal(first.id, list.people.find((p) => p.name === (adult ? 'Jo' : 'Nora')).id)
  assert.equal(
    next('devices').devices.find((d) => d.this_device).name,
    (adult ? 'Jo' : 'Nora') + "'s tablet",
  )
  const other = {
    person: list.people.find((p) => p.name === (adult ? 'Sam' : 'Eli')).id,
    device_kind: 'tablet',
  }
  assert.throws(
    () => next('set_device_person', other),
    (e) => e instanceof Refusal && e.code === 'person_already_set',
  )
  next('set_device_person', { ...other, change: true })
  pending.call('sync')
  assert.equal(
    pending.call('devices').devices.find((d) => d.device === joined.device).person,
    other.person,
  )
  assert.equal(pending.call('home_lists').lists.people.length, 4)
}
console.log(
  'PASS deferred identity after reload, unclaimed permissions, no duplicate names, role checks and corrected device owner',
)

// The optional home hub never impersonates a person. This extra simulated
// member uses the core's node role, permissions and encrypted sync.
{
  const family = await open(snapshot, module, now)
  const join = { hub: true, name: 'Home hub' }
  for (const invalid of [{ adult: true }, { shared: true }, { tablet: true }]) {
    assert.throws(() => family.call('pair', { ...join, ...invalid }), Refusal)
  }
  for (const i of [2, 3]) assert.throws(() => family.call('pair', join, i), Refusal)
  const { device } = family.call('pair', join)
  family.call('sync')
  const hub = await open(family.snapshot(), module, now)
  const status = hub.call('status', {}, 4)
  assert.equal(status.role, 'node')
  assert.equal(status.person, null)
  assert.equal(status.person_needed, false)
  const options = (i) => hub.call('devices', {}, i).devices.find((d) => d.device === device)
  assert.equal(options(1).node, true)
  const kitchen = () => hub.call('device_settings', {}, 2).settings
  assert.equal(kitchen().hub_device, device)
  const origin = { device, mode: 'example', today: '2026-12-14' }
  const library = (read, options = {}, i = 0) =>
    hub.call('hub_library_demo', { ...origin, read, ...options }, i)
  const catalog = library('catalog')
  assert.deepEqual(
    catalog.albums.map((a) => a.asset_count),
    [3, 5, 3],
  )
  assert.equal(catalog.filters.people.length, 5)
  assert.equal(library('catalog', { mode: 'albums' }).filters.library_search_enabled, false)
  assert.deepEqual(library('catalog', { mode: 'albums' }).filters.people, [])
  assert.equal(library('feed', { album: '2' }, 1).assets.length, 5)
  const filter = { people: ['Jo', 'Eli'], limit: 1 }
  const page = library('search', { filter }, 3)
  assert.equal(page.has_more, true)
  assert.equal(page.assets[0].source_ref, 'immich:golden-plate')
  assert.equal(library('search', { filter: { ...filter, page: 2 } }).assets[0].asset_id, 'hero-plate')
  assert.equal(
    library('search', { filter: { year: '2025', query: 'campfire' } }).assets[0].asset_id,
    'plate-night',
  )
  assert.throws(() => library('search', { filter: { query: 'x'.repeat(121) } }), Refusal)
  assert.throws(() => library('feed', { mode: 'unavailable' }), Refusal)
  assert.throws(() => library('catalog', { device: hub.call('status').device }), Refusal)
  const jpeg = new Uint8Array(readFileSync('ui/album/sunset.jpg'))
  const asset = (key = 'golden-plate', size = 'display', i = 0) =>
    hub.call('hub_asset_demo', { ...origin, key, size, jpeg }, i)
  assert.deepEqual(asset().jpeg, jpeg)
  assert.deepEqual(asset('golden-plate', 'original', 1).jpeg, jpeg)
  assert.throws(() => asset('unknown'), Refusal)
  for (const i of [2, 4]) {
    assert.throws(() => library('catalog', {}, i), Refusal)
    assert.throws(() => asset('golden-plate', 'display', i), Refusal)
  }
  {
    const copy = await open(hub.snapshot(), module, now)
    const frame = (read, options = {}, i = 2) =>
      copy.call('hub_frame_demo', { ...origin, read, ...options }, i)
    assert.deepEqual(frame('albums').albums, [
      { id: '1', name: 'Out and about' },
      { id: '2', name: 'Family' },
      { id: '3', name: 'Evenings' },
    ])
    assert.deepEqual(frame('slides', { album: '3' }), {
      slides: ['golden-plate', 'ending-night', 'plate-night'],
    })
    const picture = { key: 'golden-plate', jpeg }
    const selected = { ...picture, album: '3' }
    assert.deepEqual(frame('display', selected).jpeg, jpeg)
    for (const i of [0, 1, 3, 4]) assert.throws(() => frame('albums', {}, i), Refusal)
    for (const read of ['people', 'search', 'original', 'catalog', 'feed', 'poll'])
      assert.throws(() => frame(read, selected), Refusal)
    for (const album of ['', '1', '37'])
      assert.throws(() => frame('display', { ...picture, album }), Refusal)
    assert.throws(() => frame('display', { ...selected, size: 'original' }), Refusal)
    assert.throws(() => frame('display', { ...selected, mode: 'unavailable' }), Refusal)
    const { collection } = copy.call('add_photo_collection', {
      collection: { kind: 'frame', title: 'Hallway' },
    })
    copy.call('add_photo_pick', { collection, ref_key: 'immich:golden-plate' })
    assert.deepEqual(copy.call('sync').stopped, [])
    assert.deepEqual(frame('display', { ...picture, collection }).jpeg, jpeg)
    assert.throws(() => frame('display', { ...picture, collection, key: 'plate-night' }), Refusal)
    copy.call('change_photo_collection', { collection, change: { kind: 'collection' } })
    assert.deepEqual(copy.call('sync').stopped, [])
    assert.throws(() => frame('display', { ...picture, collection }), Refusal)
    copy.call('set_household_app', { app: 'photos', enabled: false })
    assert.deepEqual(copy.call('sync').stopped, [])
    assert.throws(() => frame('display', selected), Refusal)
    assert.ok(!copy.snapshot().files.some(([name]) => name.startsWith('library-')))
    console.log(
      'PASS a screen can open signed album slides and current frame picks without personal searches, library labels, originals or revoked pictures',
    )
  }
  hub.call('set_household_app', { app: 'photos', enabled: false })
  assert.throws(() => library('feed'), Refusal)
  // Ask uses the hub's copy and the asking device's identity. Check both
  // signed requests and the worker's separate read-only tool boundary.
  const ask = (read, data, i = 0) => hub.call('hub_ask_demo', { ...origin, read, ...data }, i)
  const question = 'What breed is Biscuit?'
  const history = Array.from({ length: 9 }, (_, i) => ({ question: 'Q' + i, answer: 'A' + i }))
  const start = { question, history }
  assert.throws(() => ask('start', { ...start, question: '  ' }), Refusal)
  assert.throws(() => ask('start', { ...start, question: 'a'.repeat(2001) }), Refusal)
  assert.throws(() => ask('start', { ...start, mode: 'unavailable' }), Refusal)
  for (const i of [2, 4]) assert.throws(() => ask('start', start, i), Refusal)
  const { job_id, status: pending } = ask('start', start)
  assert.equal(pending, 'running')
  assert.ok(job_id)
  const job = { job_id }
  const model = ask('prepare', { ...job, today: '2026-12-21' })
  assert.match(model.system, /talking with Sam/)
  assert.match(model.system, /December 14, 2026/)
  assert.match(model.question, /Q8\nA: A8/)
  assert.ok(!model.question.includes('Q2') && model.question.endsWith(question))
  const tools = model.tools.map((item) => item.function.name)
  assert.ok(tools.includes('entity_page') && !tools.some((t) => t.includes('write')))
  const biscuit = { ...job, name: 'entity_page', arguments: { name: 'Biscuit' } }
  for (const i of [1, 2, 3, 4]) {
    for (const op of ['prepare', 'lookup', 'failed', 'answer', 'poll']) {
      assert.throws(() => ask(op, { ...biscuit, answer: 'unrelated' }, i), Refusal)
    }
  }
  assert.throws(() => ask('lookup', { ...biscuit, name: 'home_write' }), Refusal)
  assert.throws(() => ask('poll', { ...job, mode: 'unavailable' }), Refusal)
  assert.equal(ask('poll', job).status, 'running')
  for (let i = 0; i < model.max_lookups; i++) {
    const record = JSON.parse(ask('lookup', biscuit).text)
    assert.equal(record.result.details.Breed, 'Cocker spaniel')
  }
  assert.throws(() => ask('lookup', biscuit), Refusal)
  const answer = 'Cocker spaniel.'
  ask('answer', { ...job, answer })
  const done = ask('poll', job)
  assert.equal(done.status, 'done')
  assert.equal(done.answer, answer)
  assert.deepEqual(done.tools_used, ['entity_page'])
  assert.ok(done.finished_at && !('question' in done))
  assert.throws(() => ask('answer', { ...job, answer: 'rewritten' }), Refusal)
  assert.throws(() => ask('poll', job, 1), Refusal)
  assert.ok(!hub.call('ask_chats').chats.some((c) => c.title === question))
  const child = ask('start', { question, history: [{ question: 'Q', answer: '💡'.repeat(2200) }] }, 3)
  assert.notEqual(child.job_id, job_id)
  ask('failed', child, 3)
  assert.equal(ask('poll', child, 3).status, 'failed')
  // Merely knowing the old job ID must not recover its tools, question or answer
  // from a device that left and returned to the personal layout.
  const tablet = hub.call('pair', {
    name: 'Sam’s tablet',
    person: hub.call('status').person,
    adult: true,
    tablet: true,
  })
  hub.call('sync')
  const stale = ask('start', start, 5)
  const finished = ask('start', start, 5)
  ask('answer', { ...finished, answer: 'Earlier answer' }, 5)
  assert.equal(ask('poll', finished, 5).answer, 'Earlier answer')
  for (const family_screen of [true, false])
    hub.call('set_device_settings', { device: tablet.device, change: { family_screen } })
  hub.call('sync')
  for (const op of ['prepare', 'lookup', 'failed', 'answer', 'poll'])
    assert.throws(() => ask(op, { ...biscuit, ...stale, answer: 'Late' }, 5), Refusal)
  assert.throws(() => ask('poll', finished, 5), Refusal)
  const renewed = ask('start', start, 5)
  ask('failed', renewed, 5)
  assert.equal(ask('poll', renewed, 5).status, 'failed')
  console.log('PASS old hub Ask jobs expire with access even when the same person returns')
  const waiting = Array.from({ length: 4 }, () => ask('start', start, 1))
  assert.throws(() => ask('start', start, 1), Refusal)
  for (const request of waiting) ask('failed', request, 1)
  console.log(
    'PASS sealed hub Ask jobs, read-only node lookups, history, owner isolation, limits and failure',
  )
  hub.call('set_household_app', { app: 'photos', enabled: true })
  assert.ok(!hub.snapshot().files.some(([name]) => name.startsWith('library-')))
  console.log(
    'PASS signed photo catalog, filtered pages, sealed display and original, device boundaries, offline and file cleanup',
  )
  const none = { lists: false, calendars: false, todos: false, home: false }
  assert.deepEqual(kitchen().node_writes, none)
  assert.throws(() => hub.call('device_settings', { device }, 2), Refusal)
  assert.throws(() => hub.call('devices', {}, 2), Refusal)
  assert.deepEqual(options(1).node_writes, { lists: false, calendars: false, todos: false, home: false })
  const change = (i, write_lists) =>
    hub.call('set_node_settings', { device, change: { write_lists } }, i)
  const groceries = (text) => hub.call('add_list_items', { text }, 4)
  assert.throws(() => groceries('Rice'), Refusal)
  for (const i of [2, 3, 4]) assert.throws(() => change(i, true), Refusal)
  for (const command of [
    'ask_chats',
    'photo_collections',
    'home_lists',
    'devices',
    'set_device_person',
  ]) {
    assert.throws(() => hub.call(command, {}, 4), Refusal)
  }
  change(0, true)
  hub.call('sync')
  assert.equal(options(1).node_writes.lists, true)
  assert.deepEqual(kitchen().node_writes, none)
  const sent = groceries('Rice')
  hub.call('sync', {}, 4)
  for (const i of [0, 1, 2, 3]) {
    const row = hub.call('list', {}, i).list.to_get.filter((t) => t.id === sent.id)
    assert.deepEqual(
      row.map((t) => t.text),
      ['Rice'],
    )
    assert.equal(row[0].added.person, null)
  }
  change(1, false)
  hub.call('sync', {}, 1)
  assert.throws(() => groceries('Flour'), Refusal)
  hub.call('remove', { device })
  hub.call('sync')
  assert.equal(hub.call('status', {}, 4).state, 'removed')
  assert.equal(kitchen().hub_device, undefined)
  assert.throws(() => ask('poll', job), Refusal)
  assert.throws(() => ask('start', start), Refusal)
  assert.throws(() => library('feed'), Refusal)
  assert.throws(() => asset(), Refusal)
  assert.throws(
    () => groceries('Flour'),
    (e) => e.code === 'device_removed',
  )
  console.log(
    'PASS optional home hub, no person, explicit permission, encrypted list delivery, revocation and removal',
  )
}

// The same signed-in device can move between a child’s personal copy and
// the whole household’s projection. Neither the UI nor a reload grants it
// private reads while it is shared.
{
  const sample = await open(snapshot, module, now)
  const device = sample.call('status', {}, 2).device
  const assign = (core, shared, by = 0) =>
    core.call('set_device_settings', { device, change: { shared } }, by)
  assert.throws(() => assign(sample, false, 2), Refusal)
  assert.throws(() => assign(sample, false, 3), Refusal)
  for (const i of [0, 1, 3]) {
    const other = sample.call('status', {}, i).device
    assert.throws(
      () => sample.call('set_device_settings', { device: other, change: { shared: true } }),
      Refusal,
    )
  }
  assign(sample, false)
  sample.call('sync')
  assert.equal(sample.call('status', {}, 2).person_needed, true)
  assert.throws(() => sample.call('ask_chats', {}, 2), Refusal)
  const person = sample.call('home_lists').lists.people.find((p) => p.name === 'Nora').id
  sample.call('set_device_person', { person, device_kind: 'frame' }, 2)
  sample.call('sync')
  assert.equal(sample.call('status', {}, 2).person, person)
  const privateList = (c) => c.call('lists', {}, 2).lists.some((list) => list.name === 'Birthday gifts')
  assert.equal(privateList(sample), true)
  assign(sample, true)
  sample.call('sync')
  const restored = await open(sample.snapshot(), module, now)
  assert.equal(restored.call('status', {}, 2).role, 'shared')
  assert.throws(() => restored.call('ask_chats', {}, 2), Refusal)
  assert.throws(
    () => restored.call('set_device_settings', { device, change: { family_screen: false } }, 2),
    Refusal,
  )
  assert.equal(privateList(restored), false)
  assign(restored, false, 1)
  restored.call('sync')
  assert.equal(restored.call('status', {}, 2).role, 'child')
  assert.equal(restored.call('status', {}, 2).person, person)
  assert.equal(privateList(restored), true)
  console.log(
    'PASS change a shared frame to personal use, choose a child, restrict private reads after sharing and restore ownership',
  )
}

{
  const { call } = await open(snapshot, module, now)
  const legacy = call('add_todo', { title: 'Water the plants' }).todo
  assert.ok(call('tick', { todo: legacy }).tick)
  const { todo } = call('add_todo', {
    title: 'Clean the fish tank',
    timing: { way: 'repeats', every: 'P2W' },
    last_done: '2026-12-02',
  })
  const plan = call('notification_plan', { now: today + 'T07:00', hour: 8, minute: 0 }).plan
  const { revision, due, time_zone, repeats } = plan.schedule.find((n) => n.todo === todo)
  assert.equal(repeats, true)
  const reminder = { revision, due, time_zone }
  assert.equal(call('todo', { todo, today, reminder }).todo.edit_revision, revision)
  const tap = { todo, on: today, reminder }
  assert.deepEqual(call('sync').stopped, [])
  const { entry } = call('tick', tap, 0, 'first-reminder')
  assert.equal(call('tick', tap, 0, 'first-reminder').entry, entry)
  assert.deepEqual(call('sync').stopped, [])
  for (const op of ['tick', 'skip']) {
    assert.throws(
      () => call(op, tap, 1),
      (e) => e.code === 'record_changed',
    )
  }
  call('undo', { entry })
  assert.deepEqual(call('sync').stopped, [])
  assert.equal(call('todo', { todo, today, reminder }, 1).todo.edit_revision, revision)
  console.log('PASS one reminder delivery, stale actions after sync and exact Undo')
}
