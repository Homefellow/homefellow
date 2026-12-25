// Exercise normal device stores, including a reload between duplicate requests.
// Keep the captured examples and the test driver out of the visitor bundle.
import assert from 'node:assert/strict'
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { DatabaseSync } from 'node:sqlite'
import { build } from 'esbuild'

globalThis.location = { search: '?scene=home&preview=1' }
globalThis.addEventListener = () => {}
await build({
  entryPoints: [
    'ui/core.ts',
    'ui/riveras.ts',
    'ui/store.ts',
    'ui/maintenance.ts',
    'ui/contracts/index.ts',
    'ui/contracts/operations.ts',
  ],
  bundle: true,
  outdir: '.build/maintenance',
  format: 'esm',
})
const { open, Refusal } = await import('../.build/maintenance/core.js')
const { prepareRiveras } = await import('../.build/maintenance/riveras.js')
const { Household, FailedCopy } = await import('../.build/maintenance/store.js')
{
  const wait = (seconds) => new Refusal('code_wait', '', 'check_screen_code', { seconds }).waitSeconds
  assert.equal(wait(22), 22)
  for (const value of [0, -5, '12', false, undefined]) assert.equal(wait(value), 60)
  const index = (i, device, code = 'damaged_store') =>
    new FailedCopy('riveras', 'v', 3, new Refusal(code, '', 'open', { device_index: i, device })).index
  for (const code of ['keys', 'storage', 'schema_too_new', 'unknown'])
    assert.equal(index(0, null, code), undefined)
  assert.equal(index(1, null, 'damaged_keys'), 1)
  assert.equal(index(0, null), 0)
  assert.equal(index(1, '1'.repeat(32)), 1)
  for (const i of [3, -1, 1.5, '1', false]) assert.equal(index(i, null), undefined)
  assert.equal(index(1, ['device']), undefined)
  console.log('PASS a malformed failure detail cannot select a reset target or change the wait time')
}
const module = await WebAssembly.compile(readFileSync('.build/core.wasm'))
const examples = JSON.parse(readFileSync('../../crates/ffi/tests/fixtures/maintenance.json', 'utf8'))
const { maintenanceRequest, maintenanceDelivery, maintenancePage, serviceSheet, saved } =
  await import('../.build/maintenance/maintenance.js')
{
  const { old, change, removal, result } = examples['04']
  const { request, before, after } = examples['05']
  const { purchase, old: supply } = examples['06']
  const json = (action) => JSON.parse(JSON.stringify(maintenanceRequest(action)))
  assert.deepEqual(json({ kind: 'remove', record: old }), { op: 'remove_service', args: removal })
  const { on, work, note } = change.service
  assert.deepEqual(
    json({ kind: 'correct', entity: change.entity, record: old, draft: { on, work, note } }),
    { op: 'save_service', args: change },
  )
  const visit = {
    kind: 'log',
    entity: request.entity,
    draft: { work: request.service.work, on: request.service.on, reading: { odometer: 0, unit: 'mi' } },
    complete: request.service.complete,
  }
  assert.deepEqual(json(visit), { op: 'save_service', args: request })
  maintenanceDelivery(true)(visit, (command) => {
    assert.deepEqual(JSON.parse(JSON.stringify(command)), {
      op: 'save_service',
      args: { ...request, track_delivery: true },
    })
  })
  assert.deepEqual(json({ kind: 'restock', entity: purchase.entity, list: purchase.list, supply }), {
    op: 'restock_supply',
    args: purchase,
  })
  const valid = (service) => maintenancePage({ page: { supplies: [supply], service } })
  assert(valid(before) && valid(after) && saved(result))
  assert(!saved({ id: old.id }) && !saved({ ...result, entry: 12 }))
  for (const edit_revision of [null, undefined, '', 'fake', false]) {
    const record = { ...old, edit_revision }
    assert(!serviceSheet({ name: 'service', id: request.entity, record }))
    assert(!valid({ ...after, records: [record] }))
    assert.throws(() => json({ kind: 'remove', record }))
    assert.throws(() =>
      json({ kind: 'correct', entity: change.entity, record, draft: { on, work, note } }),
    )
  }
  assert(!valid({ ...after, reminders: [{ ...after.reminders[0], due: 4 }] }))
  assert(!valid({ ...after, records: [{ ...old, unit: null }] }))
  assert.throws(() => json({ ...visit, draft: { ...visit.draft, id: old.id } }))
  assert.throws(() => json({ ...visit, draft: { ...visit.draft, reading: { odometer: 0 } } }))
  const deliver = maintenanceDelivery()
  const tokens = []
  const send = (reply) => (_, token) => {
    tokens.push(token)
    return reply
  }
  assert.throws(() => deliver(visit, send({ id: result.id })))
  assert.equal(deliver(visit, send(undefined)), undefined)
  assert.deepEqual(deliver(visit, send(result)), result)
  assert.equal(new Set(tokens).size, 1)
  deliver(visit, (_, token, refuse) => {
    tokens.push(token)
    refuse()
  })
  deliver(visit, send(undefined))
  deliver({ ...visit, complete: [] }, send(result))
  assert.equal(new Set(tokens).size, 4)
  console.log('PASS typed deliveries, malformed nested visits, required revisions and uncertain replies')
}
// The optional first argument is a retained WASI build. Start a V1 form
// there so the upgraded copy has no actor binding in the journal yet.
const originalModule = process.argv[2]
  ? await WebAssembly.compile(readFileSync(process.argv[2]))
  : module
const today = '2026-12-14',
  now = Date.parse(today + 'T18:58:00Z')
let core = await prepareRiveras(module, now, today)
const { vehicles, appliances } = core.call('home_lists').lists
const entity = vehicles.find((v) => v.name === 'The Honda').id
const heater = appliances.find((v) => v.name === 'The furnace').id
const history = (index = 0) => core.call('entity_page', { entity, today }, index).page.service
const refused = (code) => (e) => e.code === code

{
  const device = new Household('riveras', await open(core.snapshot(), module, now))
  const plan = (expires) => device.read(0, 'plan_registration', { today, expires })
  assert.equal(plan().due, null)
  assert.equal(plan('2028').due, null)
  assert.equal(plan('2028-02').due, '2028-02-15')
  assert.equal(plan('2028-02-02').due, '2028-01-19')
  const old = plan('2021-03')
  assert.deepEqual(old.years, [2021, 2026, 2027, 2028, 2029])
  assert.deepEqual(old.months[2], { month: 3, first_year: 2027 })
  assert.deepEqual(old.months[11], { month: 12, first_year: 2026 })
  assert.equal(old.due, '2021-03-17')
  console.log('PASS vehicle renewal precision and dates for an older registration')
}

{
  const cases = JSON.parse(readFileSync('../../crates/ffi/tests/fixtures/appliance.json', 'utf8'))
  assert.equal(cases.length, 15)
  const device = new Household('riveras', await open(core.snapshot(), module, now))
  const before = device.read(0, 'home_lists').lists.appliances
  for (const { kind, details, choices, state, tasks } of cases) {
    const entity = { name: 'Hall', fields: { type: 'appliance', kind } }
    const plan = device.read(0, 'plan_appliance', { entity, with: { details }, choices })
    assert.equal(plan.state, state)
    assert.deepEqual(plan.tasks, tasks)
    assert.match(plan.revision, /^[a-f0-9]{64}$/)
  }
  assert.deepEqual(device.read(0, 'home_lists').lists.appliances, before)
  console.log('PASS 15 independent appliance plans with no writes')
}

{
  const first = await prepareRiveras(originalModule, now, today)
  const actions = [
    ['add_list', { name: 'Rivera packing' }],
    ['set_private', { table: 'list', private: true }, 'row'],
  ]
  const saved = first.call('group', { actions }, 0, 'packing')
  const same = await open(first.snapshot(), module, now)
  const retry = same.call('group', { actions }, 0, 'packing')
  assert.equal(retry.id, saved.id)
  assert.deepEqual(retry.entry, saved.entry)
  assert.equal(retry.repeated, true)
  const switched = await open(first.snapshot(), module, now)
  const other = switched.call('status', {}, 1).person
  switched.call('set_device_person', { person: other, change: true })
  assert.throws(() => switched.call('group', { actions }, 0, 'packing'), refused('id_reused'))
  console.log('PASS the original person owns a V1 grouped receipt across restart and upgrade')
}

{
  const { returns, known, accepts } = await import('../.build/maintenance/contracts/index.js')
  const { wire } = examples
  const { matchesAnswer } = await import('../.build/maintenance/contracts/operations.js')
  for (const input of [wire.present, wire.unchanged, examples['05'].result, examples['05'].replay]) {
    assert(saved(input) && returns('save_service', input))
  }
  for (const key of ['missingEntry', 'badId', 'badRevision', 'badFlag'])
    assert(!returns('save_service', wire[key]), key)
  assert(!accepts('save_service', wire.unknownUnit))
  assert(!matchesAnswer('remove_service', examples['04'].removal, wire.present))
  assert(!matchesAnswer('save_service', examples['04'].change, wire.present))
  assert.equal(new Refusal(wire.denied.error, '', 'save_service').reason, 'childs_device')
  assert.equal(new Refusal(wire.stale.error, '', 'save_service').reason, 'record_changed')
  assert.deepEqual(new Refusal(wire.unknown.error, '', 'save_service').reason, {
    unknown: 'newer_reason',
  })
  console.log('PASS generated visit receipts, prior projections, target identity and future refusals')
  assert(!known('remove_servcie') && !known('constructor') && known('remove_service'))
  const { page } = core.call('entity_page', { entity, today })
  const check = (patch) => returns('entity_page', { page: { ...page, ...patch } })
  assert(check({ future: true }))
  for (const malformed of [
    { id: 'unknown' },
    { edit_revision: entity },
    { notes: undefined },
    { notes: [{ text: 'Untrusted' }] },
    { events: [{}] },
    { entity_type: 'unknown' },
    { todos: false },
    { columns: [{ ...page.columns[0], value_kind: 'unsafe' }] },
    { service: null },
    { supplies: [{}] },
  ])
    assert(!check(malformed))
  const { change, removal } = examples['04']
  assert(accepts('save_service', change))
  assert(accepts('remove_service', removal))
  assert(accepts('entity_page', { entity, today: '2024-02-29' }))
  for (const [op, args] of [
    ['entity_page', { entity, today: '2025-02-29' }],
    ['save_service', { entity, service: change.service }],
    ['save_service', { entity, service: { work: ['oil_change'], odometer: 0 } }],
    ['remove_service', { service: entity }],
    ['remove_service', { service: entity, revision: false }],
  ]) {
    assert(!accepts(op, args))
    assert.throws(() => core.call(op, args), refused('bad_argument'))
  }
  assert.deepEqual(core.call('entity_page', { entity, today }).page, page)
  console.log('PASS validated V1 Household page and rejected malformed commands before saving')
}

{
  const { before, request, after } = examples['05']
  for (const { title, every, due } of before.reminders) {
    core.call('add_todo', { title, about: [entity], timing: { way: 'repeats', every, first_due: due } })
  }
  const original = history()
  const reminder = original.reminders.find((task) => task.title === request.service.complete[0].title)
  const service = { ...request.service, complete: [reminder] }
  for (const bad of ['a b', '', 'a'.repeat(65), 42]) {
    assert.throws(
      () => core.call('save_service', { entity, service }, 0, bad),
      refused('bad_command_id'),
    )
  }
  assert.throws(() => core.call('save_service', { entity, service }, -1), refused('bad_argument'))
  assert.throws(() => core.call('entity_page', { entity, today }, 0, 'visit'), refused('bad_argument'))
  assert.deepEqual(history(), original)
  {
    const fresh = await open(core.snapshot(), module, now)
    const tracked = { entity, service, track_delivery: true }
    const { access_revision: access } = fresh.call('status')
    const saved = fresh.call('save_service', tracked, 0, 'visit-once', access)
    // Change the actual local journal, then remount this device through WASI.
    const folder = mkdtempSync(join(tmpdir(), 'riveras-visit-'))
    try {
      const image = fresh.snapshot()
      const journal = image.files.find(([name]) => name === 'journal-0.sqlite')
      const path = join(folder, 'journal.sqlite')
      writeFileSync(path, journal[1])
      const receipt = { id: saved.id, entry: saved.entry }
      for (const patch of [
        { repeated: 'false' },
        { repeated: null },
        { entry: undefined },
        { entry: null },
        { entry: 'invalid' },
        { entry: entity },
        { id: 'invalid' },
        { id: entity },
        { edit_revision: 'invalid' },
        '{',
        {},
        { repeated: false },
        { repeated: true },
      ]) {
        const db = new DatabaseSync(path)
        try {
          const reply = typeof patch === 'string' ? patch : JSON.stringify({ ...receipt, ...patch })
          assert.equal(
            db.prepare("UPDATE command SET reply=? WHERE id='visit-once'").run(reply).changes,
            1,
          )
        } finally {
          db.close()
        }
        journal[1] = new Uint8Array(readFileSync(path))
        const device = await open(image, module, now)
        const deliver = () => device.call('save_service', tracked, 0, 'visit-once', access)
        if (
          typeof patch === 'object' &&
          (!Object.keys(patch).length || typeof patch.repeated === 'boolean')
        ) {
          assert.deepEqual(deliver(), { ...receipt, repeated: true })
        } else {
          assert.throws(deliver, refused('storage'))
        }
        assert.deepEqual(device.call('service_delivery', { entity }).pending.receipt, receipt)
        assert.equal(
          device.call('entity_page', { entity, today }).page.service.records.length,
          after.records.length,
        )
      }
      console.log('PASS malformed visit receipts stay unacknowledged and recover via the original token')
    } finally {
      rmSync(folder, { recursive: true, force: true })
    }
    const reopened = await open(fresh.snapshot(), module, now)
    const read = (index = 0) => reopened.call('service_delivery', { entity }, index).pending
    const pending = read()
    assert.deepEqual(pending.receipt, { id: saved.id, entry: saved.entry })
    assert.equal(pending.access_revision, access)
    assert.equal(pending.state, 'committed')
    assert.equal(read(1), null)
    assert.throws(() => reopened.call('save_service', tracked, 0, 'another'), refused('record_changed'))
    assert.throws(
      () => reopened.call('acknowledge_service', { entity, delivery: 'another' }),
      refused('record_changed'),
    )
    const replay = reopened.call(
      'save_service',
      { ...tracked, service: pending.service },
      0,
      pending.delivery,
      access,
    )
    assert.equal(replay.entry, saved.entry)
    assert.equal(replay.id, saved.id)
    reopened.call('acknowledge_service', { entity, delivery: pending.delivery }, 0, undefined, access)
    assert.equal(read(), null)
    const visit = (index) => reopened.call('entity_page', { entity, today }, index).page.service
    reopened.call('sync')
    assert.equal(visit(1).records.length, after.records.length)
    assert.deepEqual(visit(1).reminders, visit(0).reminders)
    reopened.call('undo', { entry: pending.receipt.entry })
    reopened.call('sync')
    assert.deepEqual(visit(1), original)
    assert.notEqual(reopened.call('save_service', tracked, 0, 'another').entry, saved.entry)
    const { returns } = await import('../.build/maintenance/contracts/index.js')
    assert(!returns('service_delivery', {}))
    assert(!returns('service_delivery', { pending: { ...pending, state: 'future' } }))
    assert(!returns('service_delivery', { pending: { ...pending, receipt: { id: saved.id } } }))
    console.log(
      'PASS recover the saved visit on its original copy, resolve once, Undo and start another',
    )
  }
  const deliver = maintenanceDelivery()
  const action = {
    kind: 'log',
    entity,
    draft: {
      on: service.on,
      work: service.work,
      reading: { odometer: service.odometer, unit: service.unit },
    },
    complete: [reminder],
  }
  let token, saved
  deliver(action, ({ op, args }, id) => {
    token = id
    saved = core.call(op, args, 0, id)
    // Lose the reply after the core committed.
  })
  assert(saved.id && saved.entry)
  core = await open(core.snapshot(), module, now)
  const retry = deliver(action, ({ op, args }, id) => core.call(op, args, 0, id))
  assert.deepEqual(retry, { ...saved, repeated: true })
  assert.deepEqual(core.call('save_service', { service, entity }, 0, token), retry)
  assert.throws(
    () => core.call('save_service', { entity, service: { ...service, odometer: 1 } }, 0, token),
    refused('id_reused'),
  )
  assert.throws(
    () => core.call('save_service', { entity, service }, 2, token),
    refused('not_on_a_screen'),
  )
  const switched = await open(core.snapshot(), module, now)
  const sam = switched.call('status').person
  const jo = switched.call('status', {}, 1).person
  for (const person of [jo, sam]) {
    switched.call('set_device_person', { person, change: true })
    const current = switched.call('status').access_revision
    assert.throws(
      () => switched.call('save_service', { entity, service }, 0, token, current),
      refused('id_reused'),
    )
  }
  core.call('sync')
  const visible = history(1)
  assert.equal(visible.records.length, after.records.length)
  for (const { work, on, odometer, unit } of after.records) {
    const row = visible.records.find((r) => r.work === work)
    assert.deepEqual([row.on, row.odometer, row.unit], [on, odometer, unit])
  }
  for (const { title, due, earliest } of after.reminders) {
    const task = visible.reminders.find((r) => r.title === title)
    assert.deepEqual([task.due, task.earliest], [due, earliest])
  }
  core.call('undo', { entry: saved.entry })
  core.call('sync')
  assert.deepEqual(history(1), original)
  console.log('PASS visit replay after reload, token collision, selected task, zero miles and Undo')
}

{
  const form = await open(core.snapshot(), module, now)
  const send = form.call
  form.call = (op, ...args) => {
    if (op === 'sync') throw Error('Offline')
    return send(op, ...args)
  }
  const device = new Household('riveras', form)
  const name = 'Rivera weekend bag'
  const copies = (copy, index) => copy.read(index, 'lists').lists.filter((l) => l.name === name)
  const saved = device.write(0, 'add_list', { name })
  assert(saved.entry)
  assert.match(device.syncError, /interrupted/)
  assert.equal(device.write(0, 'sync'), undefined)
  assert.equal(copies(device, 0).length, 1)
  assert.equal(copies(device, 1).length, 0)
  const restored = new Household('riveras', await open(form.snapshot(), module, now))
  for (let round = 0; round < 2; round++) {
    const report = restored.write(0, 'sync')
    assert.deepEqual(report.stopped, [])
    assert.equal(restored.syncError, '')
    assert.equal(copies(restored, 1).length, 1)
    assert.equal(copies(restored, 1)[0].id, saved.id)
  }
  console.log(
    'PASS interrupted sync preserves the local receipt and retries one saved list after reload',
  )
}

const home = new Household('riveras', core)
{
  const { old, change, staleRemoval } = examples['04']
  const { work, on, odometer, unit, note } = old
  const saved = home.write(0, 'save_service', {
    entity,
    service: { work: [work], on, odometer, unit, note },
  })
  const reviewed = history(1).records[0]
  const revision = reviewed.edit_revision
  assert.equal(reviewed.id, saved.id)
  home.write(1, 'save_service', { entity, revision, service: { ...change.service, id: saved.id } })
  assert.throws(
    () => home.write(0, 'remove_service', { service: saved.id, revision }),
    refused(staleRemoval.error),
  )
  const row = history().records[0]
  assert.deepEqual(row, { ...examples['04'].new, id: saved.id, edit_revision: row.edit_revision })
  assert.notEqual(row.edit_revision, revision)
  console.log('PASS a correction clears the old reading and prevents a stale removal')
}
{
  const { purchase, refused: error } = examples['06']
  const list = home.read(0, 'list').list.id
  const order = { ...purchase, entity: heater, list }
  const existing = history()
  const original = core.call('list', { list }).list.to_get
  home.write(1, 'set_detail', { entity: heater, key: 'filter_size', value: '16x20x1' })
  assert.throws(
    () =>
      home.write(0, 'group', {
        actions: [
          ['save_service', { entity, service: { work: ['brakes'], on: '2024', note: 'Temporary' } }],
          ['restock_supply', order],
        ],
      }),
    refused(error.error),
  )
  assert.deepEqual(history(), existing)
  assert.deepEqual(core.call('list', { list }).list.to_get, original)
  home.write(0, 'sync')
  core = await open(core.snapshot(), module, now)
  for (const i of [0, 1]) {
    assert.deepEqual(history(i), existing)
    assert.deepEqual(core.call('list', { list }, i).list.to_get, original)
  }
  const checked = { ...order, item: examples['06'].new.item }
  const added = core.call('restock_supply', checked, 0, 'filter')
  assert(added.entry)
  assert.deepEqual(core.call('restock_supply', checked, 0, 'filter'), { ...added, repeated: true })
  assert.equal(core.call('restock_supply', checked, 0, 'filter-two').entry, null)
  console.log(
    'PASS a refused restock rolls back the whole form before sync and reload, then retries once',
  )
}

{
  // The second step of a form can be refused even after the first would
  // have saved. A compensating Undo can itself fail, or leave entries to send.
  const form = await open(core.snapshot(), module, now)
  const call = form.call
  const pending = () => call('status').unsent
  const start = pending()
  let attempts = 0
  form.call = (op, ...args) => {
    if (op === 'undo') {
      attempts++
      throw Error('Interrupted compensation')
    }
    return call(op, ...args)
  }
  const device = new Household('riveras', form)
  const add = ['add_list', { name: 'Rivera supplies' }]
  const bad = ['set_private', { table: 'list', row: examples['04'].old.id, private: true }]
  const good = ['set_private', { table: 'list', private: true }, 'row']
  const actions = [add, good]
  const attempt = (steps, token, index = 0) => device.write(index, 'group', { actions: steps }, token)
  assert.throws(() => attempt([add, bad], 'old'), refused('not_there'))
  assert.throws(() => attempt([add, ['sync', {}]], 'out'), refused('bad_argument'))
  assert.throws(() => attempt([add, [...bad, 'row']], 'id'), refused('bad_argument'))
  assert.throws(
    () => attempt([add, ['set_photo', { path: '/tmp/picked.jpg' }]], 'path'),
    refused('bad_argument'),
  )
  assert.equal(attempts, 0)
  assert.equal(pending(), start)
  const check = await open(form.snapshot(), module, now)
  check.call('sync')
  for (const i of [0, 1]) {
    assert(!check.call('lists', {}, i).lists.some((l) => l.name === add[1].name))
  }
  const made = attempt(actions, 'list-id')
  assert.equal(made.entry.length, 2)
  const peerList = () => call('lists', {}, 1).lists.filter((l) => l.name === add[1].name)
  assert.equal(peerList().length, 1)
  assert.equal(peerList()[0].private, true)
  assert.deepEqual(attempt(actions, 'list-id'), { ...made, repeated: true })
  assert.throws(() => attempt([add], 'list-id'), refused('id_reused'))
  assert.throws(() => attempt(actions, 'list-id', 2), refused('not_on_a_screen'))
  const undo = made.entry
    .slice()
    .reverse()
    .map((entry) => ['undo', { entry }])
  assert.throws(() => attempt([undo[0], bad], 'undo-failed'), refused('not_there'))
  assert.equal(call('list', { list: made.id }).list.private, true)
  attempt(undo, 'undo-ok')
  assert.equal(peerList().length, 0)
  console.log('PASS refused form queues no edits, private list replay and grouped Undo are atomic')
}
{
  const form = await open(core.snapshot(), module, now)
  const jpeg = readFileSync('ui/album/sunset.jpg')
  const add = ['add_photo_collection', { collection: { title: 'Rivera winter', kind: 'collection' } }]
  const pick = ['add_photo_pick', { jpeg, ref_key: 'sample:golden-plate' }, 'collection']
  const files = () =>
    form
      .snapshot()
      .files.map(([name]) => name)
      .filter((name) => name.includes('.files/') || name.endsWith('.jpg'))
      .sort()
  const before = files()
  const group = (actions, token) => form.call('group', { actions }, 0, token)
  assert.throws(
    () =>
      group(
        [add, pick, ['set_private', { table: 'list', row: examples['04'].old.id, private: true }]],
        'fail-photo',
      ),
    refused('not_there'),
  )
  assert.deepEqual(files(), before)
  const made = group([add, pick], 'photos')
  assert.equal(made.entry.length, 2)
  assert.deepEqual(group([add, pick], 'photos'), { ...made, repeated: true })
  const other = readFileSync('../../assets/faces/animal-01.jpg')
  assert.throws(
    () => group([add, ['add_photo_pick', { ...pick[1], jpeg: other }, 'collection']], 'photos'),
    refused('id_reused'),
  )
  form.call('sync')
  const [{ file }] = form.call('photo_collection', { collection: made.collection }, 1).picks
  assert.equal(form.picture(1, file), 'data:image/jpeg;base64,' + jpeg.toString('base64'))
  console.log('PASS failed group discards staged and orphaned photos, repeated picks check file content')
}
{
  const form = await open(core.snapshot(), module, now)
  const { call } = form
  const calendar = call('calendars').calendars.find((c) => c.key === 'seed-family').id
  call('set_new_events_calendar', { calendar })
  const event = [
    'add_event',
    {
      title: 'Filter appointment',
      starts: '2026-12-19T10:00',
      ends: '2026-12-19T11:00',
      time_zone: 'America/Chicago',
    },
  ]
  const appointment = (todo) => [event, ['tie_appointment', { todo }, 'event']]
  const files = () => form.snapshot().files.filter(([name]) => name.startsWith('calendar-'))
  const start = files()
  const before = call('events').events
  assert.throws(
    () => call('group', { actions: appointment(examples['04'].old.id) }),
    refused('not_there'),
  )
  assert.deepEqual(call('events').events, before)
  assert.deepEqual(files(), start)
  assert.deepEqual(call('calendar_writes').writes, [])
  const { id } = call('add_todo', {
    title: 'Filter replacement',
    timing: { way: 'repeats', every: 'P6M', first_due: '2026-12-19' },
  })
  const booked = call('group', { actions: appointment(id) })
  assert.equal(booked.entry.length, 2)
  assert.equal(call('todo', { todo: id, today }).todo.appointment, booked.event)
  assert.notDeepEqual(files(), start)
  assert.deepEqual(call('calendar_writes').writes, [])
  console.log('PASS only committed appointments write to a local example calendar')
}
{
  const { call } = await open(core.snapshot(), module, now)
  const from = '2026-12-19T06:00:00.000Z',
    to = '2026-12-20T06:00:00.000Z'
  const rows = (i, extra = {}) => call('agenda', { from, to, ...extra }, i).agenda.items
  const birthday = rows(0).find((i) => i.made_by === 'person.birthday_event')
  assert.equal(birthday.for_whom[0].name, 'Nora')
  const args = { entity: birthday.for_whom[0].entity, today: '2026-12-20' }
  const { returns } = await import('../.build/maintenance/contracts/index.js')
  const { matchesAnswer } = await import('../.build/maintenance/contracts/operations.js')
  for (const index of [0, 1]) {
    const { page } = call('entity_page', args, index)
    assert.deepEqual(page.next_birthday, { event: birthday.event, day: '2027-12-19', turns: null })
    assert(matchesAnswer('entity_page', args, { page }))
    assert(!matchesAnswer('entity_page', { ...args, today: '2027-12-20' }, { page }))
    for (const patch of [{ turns: 0 }, { turns: '10' }, { day: '2027-02-29' }, { event: null }]) {
      assert(
        !returns('entity_page', {
          page: { ...page, next_birthday: { ...page.next_birthday, ...patch } },
        }),
      )
    }
    assert(!returns('entity_page', { page: { ...page, entity_type: 'vehicle' } }))
  }
  const share = (title) =>
    call('take_calendar_reading', {
      reading: {
        calendar: { key: 'anniversary', name: 'Special days', account: 'Local' },
        from: '2026-12-19',
        to: '2026-12-19',
        from_at: from,
        to_at: to,
        permission: true,
        finished: true,
        events: [
          {
            source_id: 'celebration',
            title,
            starts: '2026-12-19',
            ends: '2026-12-20',
            starts_at: from,
            ends_at: to,
            all_day: true,
          },
        ],
      },
    })
  for (const [title, keep] of [
    ['Elnora’s day', true],
    ['Nora’s day', true],
    ['Nora’s field trip', true],
    ['Nora turns 9', false],
    ['Noras birthday', false],
    ['Theo’s party', true],
  ]) {
    const reading = share(title)
    assert(reading.taken)
    call('sync')
    for (const device of [0, 1, 2]) {
      const all = rows(device)
      const shown = rows(device, { for_display: true })
      assert(all.some((i) => i.event === birthday.event))
      assert.deepEqual(
        shown,
        all.filter((i) => keep || i.event !== birthday.event),
      )
      assert(shown.some((i) => i.calendar?.id === reading.calendar && i.title === title))
    }
  }
  console.log('PASS birthday projection preserves V1 rows on personal and shared devices')
}
{
  // The personal editor supplies a retry token for individual events.
  // The example device should write and acknowledge exactly one local copy.
  const form = await open(core.snapshot(), module, now)
  const { call } = form
  const calendar = call('calendars').calendars.find((c) => c.key === 'seed-family').id
  call('set_new_events_calendar', { calendar })
  const draft = {
    title: 'Biscuit at the groomer',
    starts: '2026-12-19T10:00',
    ends: '2026-12-19T11:00',
    time_zone: 'America/Chicago',
  }
  const token = 'grooming-calendar'
  const access = call('status').access_revision
  const saved = call('add_event', draft, 0, token, access)
  assert.equal(saved.write?.calendar, calendar)
  const verify = (copy, title) => {
    assert.deepEqual(copy.call('calendar_writes').writes, [])
    const { row } = copy.call('example_event', { event: saved.event }).source
    assert.equal(row.source_id, 'local-' + saved.event)
    assert.equal(row.title, title)
    const file = copy.snapshot().files.find(([name]) => name === 'calendar-0-seed-family.json')
    const rows = JSON.parse(new TextDecoder().decode(file[1]))
    assert.equal(rows.filter((r) => r.source_id === row.source_id).length, 1)
  }
  verify(form, draft.title)
  const event = saved.event
  const { source: before } = call('example_event', { event })
  const title = 'Biscuit at the groomer with Sam'
  call('save_example_event', { event, before, change: { ...before.row, title } })
  verify(form, title)
  const copy = await open(form.snapshot(), module, now)
  const retry = copy.call('add_event', draft, 0, token, access)
  assert.equal(retry.entry, saved.entry)
  assert.equal(retry.repeated, true)
  verify(copy, title)
  console.log('PASS a personal event writes one calendar row and keeps a later edit on reload and retry')
}
{
  // The V1 group above is still accepted. Current clients ask Rust for one receipt.
  const form = await open(core.snapshot(), module, now)
  const { call } = form
  const todo = call('add_todo', {
    title: 'Grooming',
    timing: { way: 'repeats', every: 'P8W', first_due: '2026-12-19' },
  }).todo
  const read = (i = 0) => call('todo', { todo, today }, i).todo
  const draft = (revision) => ({
    title: 'Biscuit at the groomer',
    starts: '2026-12-19T10:00',
    ends: '2026-12-19T11:00',
    time_zone: 'America/Chicago',
    note: 'Bring the leash',
    booking: { todo, revision },
  })
  const old = draft(read().edit_revision)
  call('sync')
  call('tick', { todo, on: today }, 1)
  call('sync')
  const before = read()
  const events = call('events').events
  assert.throws(() => call('add_event', old), refused('record_changed'))
  assert.deepEqual(call('events').events, events)
  const request = draft(before.edit_revision)
  const booked = call('add_event', request, 0, 'grooming-current')
  assert.equal(typeof booked.entry, 'string')
  assert.equal(call('add_event', request, 0, 'grooming-current').entry, booked.entry)
  const reload = await open(form.snapshot(), module, now)
  const retry = reload.call('add_event', request, 0, 'grooming-current')
  assert.equal(retry.entry, booked.entry)
  assert.equal(retry.event, booked.event)
  assert.equal(retry.repeated, true)
  assert.throws(
    () => reload.call('add_event', { ...request, title: 'Different' }, 0, 'grooming-current'),
    refused('id_reused'),
  )
  assert.throws(
    () => reload.call('add_event', request, 2, 'grooming-current'),
    refused('not_on_a_screen'),
  )

  call('sync')
  const { event } = booked
  const tooEarly = {
    ...draft(read().edit_revision),
    starts: today + 'T15:00',
    ends: today + 'T16:00',
  }
  assert.throws(() => call('add_event', tooEarly), refused('record_changed'))
  call('sync')
  for (const i of [0, 1]) {
    assert.equal(read(i).appointment, event)
    assert.equal(read(i).due.due, '2026-12-19')
  }
  const detail = (i = 0) => call('event', { event }, i).event
  const first = detail()
  const person = call('status', {}, 1).person
  call('set_event_whom', { event, for: [person], revision: first.edit_revision }, 1)
  call('sync')
  const assigned = detail()
  const edit = { event, change: { title: 'Grooming and trim', note: null }, for: [] }
  assert.throws(
    () => call('change_own_event', { ...edit, revision: first.edit_revision }),
    refused('record_changed'),
  )
  const receipt = call('change_own_event', { ...edit, revision: assigned.edit_revision })
  call('sync')
  assert.equal(detail(1).item.title, edit.change.title)
  assert.equal(detail(1).item.note, null)
  assert.deepEqual(detail(1).item.for_whom, [])
  call('undo', { entry: receipt.entry })
  call('sync')
  assert.deepEqual(detail(), assigned)
  call('undo', { entry: booked.entry })
  call('sync')
  assert.equal(read(1).appointment, before.appointment)
  assert.throws(() => detail(), refused('not_there'))
  assert.throws(() => detail(1), refused('not_there'))
  assert.deepEqual(call('events').events, events)
  console.log('PASS reviewed appointment and edit each have one undo across two devices')
}
