// Kill the worker after a real auto-applied tool, before ask_answer.
// Reopen the device image. No model weights or network are needed.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { registerHooks } from 'node:module'
import { setImmediate } from 'node:timers/promises'
import { build } from 'esbuild'
await build({
  entryPoints: [
    'ui/core.ts',
    'ui/riveras.ts',
    'ui/store.ts',
    'ui/ask/controller.ts',
    'ui/ask/review.ts',
  ],
  bundle: true,
  outdir: '.build/ask-turn',
  format: 'esm',
})
const { open } = await import('../.build/ask-turn/core.js')
const { prepareRiveras } = await import('../.build/ask-turn/riveras.js')
const module = await WebAssembly.compile(readFileSync('.build/core.wasm'))
const today = '2026-12-14'
const now = Date.parse(today + 'T18:58:00Z')
const original = process.argv[2] ? await WebAssembly.compile(readFileSync(process.argv[2])) : module
const prior = await prepareRiveras(original, now, today)
prior.call('ask_set_policy', { auto: true })
const { editable, editChanges } = await import('../.build/ask-turn/ask/review.js')

// The public card, reopened editor, submitted change and both agendas
// should agree on the last day. The stored end is still exclusive.
for (const [ends, last, edit, submitted, expected] of [
  ['2026-12-19', '2026-12-18', { ends: '2026-12-18' }, {}, [16, 17, 18]],
  ['2026-12-16', '2026-12-16', { ends: '2026-12-17' }, { last_day: '2026-12-17' }, [16, 17]],
  ['2026-12-16', '2026-12-16', { starts: '2026-12-15' }, { starts: '2026-12-15' }, [15, 16]],
]) {
  const draft = await open(prior.snapshot(), module, now)
  const { call } = draft
  const title = 'School break'
  const { chat, turn } = call('ask_begin', { question: 'Add the school break.' })
  const result = call('ask_tool', {
    chat,
    turn,
    today,
    name: 'calendar_write',
    arguments: { op: 'add', title, starts: '2026-12-16', ends },
  })
  assert.ok(result.draft && !result.applied)
  call('ask_answer', { chat, turn, text: 'Review the dates.' })
  const { call: run } = await open(draft.snapshot(), module, now)
  const line = run('ask_chat', { chat }).lines.at(-1)
  const card = line.proposals[0]
  const fields = editable(card)
  assert.equal(fields.find((f) => f.key === 'ends').initial, last)
  const change = editChanges(fields, edit)
  assert.deepEqual(change, submitted)
  const target = { chat, today, message: line.id, proposal: card.id }
  run('ask_confirm_proposal', { ...target, edit: change })
  run('sync')
  for (const i of [0, 1]) {
    // December midnight for the Riveras in America/Chicago is 06:00 UTC.
    const days = [15, 16, 17, 18, 19].filter((day) => {
      const from = new Date(Date.UTC(2026, 11, day, 6)).toISOString()
      const to = new Date(Date.UTC(2026, 11, day + 1, 6)).toISOString()
      return run('agenda', { from, to }, i).agenda.items.some((e) => e.title === title)
    })
    assert.deepEqual(days, expected)
  }
}
console.log('PASS reviewed all-day events show and save the selected days on both devices')

for (const [values, expected] of [
  [{ who: 'Morgan' }, false],
  [{ due: '2026-12-18T25:00' }, false],
  [{ due: '2026-12-18 or 2026-12-19' }, false],
  [{ who: 'Sam' }, true],
  [{}, true],
]) {
  const { call } = await open(prior.snapshot(), module, now)
  const title = 'Pick up Eli'
  const { chat, turn } = call('ask_begin', { question: 'Add a task.' })
  const result = call('ask_tool', {
    chat,
    turn,
    today,
    name: 'todo_write',
    arguments: { op: 'add', title, due: '2026-12-18', ...values },
  })
  assert.equal(!!result.applied, expected)
  const { line } = call('ask_answer', { chat, turn, text: 'Check the task.' })
  const tasks = (i) => call('due', { today }, i).todos.filter((t) => t.title === title)
  call('sync')
  for (const i of [0, 1]) {
    const rows = tasks(i)
    assert.equal(rows.length, Number(expected))
    if (expected) assert.equal(!!rows[0].who, !!values.who)
  }
  if (expected) {
    call('ask_undo_proposal', { chat, message: line.id, proposal: line.proposals[0].id, today })
    call('sync')
    for (const i of [0, 1]) assert.equal(tasks(i).length, 0)
  }
}
console.log(
  'PASS Auto Add rejects unresolved assignees and malformed dates, valid tasks undo on both devices',
)

const initial = await open(prior.snapshot(), module, now)
const { call } = initial
assert.equal(call('ask_policy').policy.mode, 'auto_add')
const question = 'Put watermelon on the list.'
const { chat, turn } = call('ask_begin', { question })
const add = {
  chat,
  turn,
  name: 'list_write',
  arguments: { op: 'add_items', items: 'Watermelon' },
  today,
}
assert.ok(call('ask_tool', add).applied)
const { call: after } = await open(initial.snapshot(), module, now)
const items = (run, i) => run('list', {}, i).list.to_get.filter((r) => r.text === 'Watermelon')
const stopped = after('ask_chat', { chat })
assert.equal(stopped.active, false)
assert.equal(stopped.lines.length, 2)
const line = stopped.lines[1]
assert.equal(line.ending, 'stopped')
assert.equal(line.proposals.length, 1)
assert.equal(line.proposals[0].status.auto, true)
assert.throws(() => after('ask_answer', { chat, turn, text: 'Late reply' }))
after('sync')
for (const i of [0, 1]) assert.equal(items(after, i).length, 1)
const undo = { chat, message: line.id, proposal: line.proposals[0].id, today }
after('ask_undo_proposal', undo)
assert.throws(() => after('ask_undo_proposal', undo))
after('sync')
for (const i of [0, 1]) assert.equal(items(after, i).length, 0)
console.log('PASS interrupted browser Auto Add restores one applied card and one Undo on two devices')

// A valid time can still be a guess. Even an upgraded Auto Add choice
// must leave events in the chat until the person confirms a card.
{
  const draft = await open(prior.snapshot(), module, now)
  const run = draft.call
  const { chat, turn } = run('ask_begin', { question: 'Book the groomer for Friday.' })
  const title = 'Grooming review'
  const count = (call, i) =>
    call('events', {}, i).events.filter((e) => !e.gone && e.title === title).length
  const event = (starts) =>
    run('ask_tool', {
      chat,
      turn,
      name: 'calendar_write',
      arguments: { op: 'add', title, starts },
      today,
    })
  const malformed = event('2026-12-18T25:00')
  assert.ok(!malformed.draft && !malformed.applied)
  const result = event('2026-12-18T16:00')
  assert.ok(result.draft && !result.applied)
  assert.equal(JSON.parse(result.text).status, 'draft_ready')
  const { line } = run('ask_answer', { chat, turn, text: 'Review the time.' })
  assert.equal(line.proposals.length, 1)
  const [card] = line.proposals
  assert.equal(card.status.state, 'pending')
  assert.equal(card.details[0].value, 'Friday, 2026-12-18 at 4:00 pm')
  const { call: resumed } = await open(draft.snapshot(), module, now)
  assert.equal(resumed('ask_policy').policy.mode, 'auto_add')
  resumed('sync')
  for (const i of [0, 1]) assert.equal(count(resumed, i), 0)
  const key = { chat, message: line.id, proposal: card.id, today }
  resumed('ask_confirm_proposal', key)
  assert.throws(() => resumed('ask_confirm_proposal', key))
  resumed('sync')
  for (const i of [0, 1]) assert.equal(count(resumed, i), 1)
  resumed('ask_undo_proposal', key)
  resumed('sync')
  for (const i of [0, 1]) assert.equal(count(resumed, i), 0)
  console.log('PASS calendar additions wait through restart for review, then sync and undo once')
}

// The worker can request a tool. Only the core can return a receipt.
// Finish a turn containing both an applied card and a pending one.
{
  const { call: run } = await open(prior.snapshot(), module, now)
  const active = run('ask_begin', { question })
  const action = (items) =>
    run('ask_tool', {
      ...add,
      chat: active.chat,
      turn: active.turn,
      arguments: { ...add.arguments, items },
    })
  const receipt = action('Watermelon')
  assert.ok(receipt.applied)
  assert.equal(JSON.parse(receipt.text).status, 'applied_auto')
  assert.ok(!action('Watermelon').draft)
  run('ask_set_policy', { auto: false })
  const draft = action('Peaches')
  assert.ok(draft.draft && !draft.applied)
  assert.equal(JSON.parse(draft.text).status, 'draft_ready')
  const { line } = run('ask_answer', { chat: active.chat, turn: active.turn, text: '', failed: true })
  assert.equal(line.ending, 'gave_up')
  assert.equal(line.proposals.length, 1)
  assert.equal(line.proposals[0].id, JSON.parse(receipt.text).proposal_id)
  assert.equal(items(run, 0).length, 1)
  run('ask_undo_proposal', {
    chat: active.chat,
    message: line.id,
    proposal: line.proposals[0].id,
    today,
  })
  assert.equal(items(run, 0).length, 0)
  console.log(
    'PASS structured calls reject duplicates and a failed answer keeps only the applied receipt',
  )
}

const again = after('ask_begin', { chat, question })
assert.ok(turn && again.turn && turn !== again.turn)
assert.throws(() => after('ask_tool', add))
assert.throws(() => after('ask_stop', { chat, turn }))
assert.throws(() => after('ask_answer', { chat, turn, text: 'Old answer' }))
assert.equal(after('ask_chat', { chat }).active, true)
const sam = after('status').person
const jo = after('status', {}, 1).person
after('set_device_person', { person: jo, change: true })
assert.deepEqual(after('ask_chats').chats, [])
assert.equal(after('ask_policy').policy.mode, 'confirm_all')
assert.throws(() => after('ask_chat', { chat }))
after('set_device_person', { person: sam, change: true })
assert.throws(() => after('ask_tool', { ...add, turn: again.turn }))
assert.equal(after('ask_chat', { chat }).lines.at(-1).ending, 'stopped')
assert.equal(after('ask_policy').policy.mode, 'auto_add')
assert.equal(items(after, 0).length, 0)
console.log('PASS late tool, stop and answer cannot cross a turn or person change')

// Start a recorded question through the mounted device controller and
// replace the reader during its first model call. No fixture-only writes.
// Resolve the same dynamic import as the browser, with the real WASM
// initialized from disk. No HTTP server is needed for the controller test.
const agent = new URL('../.build/agent/oi-kit.js', import.meta.url)
const { default: init } = await import(agent.href)
await init({ module_or_path: readFileSync('.build/agent/oi-kit_bg.wasm') })
const hooks = registerHooks({
  resolve(specifier, context, next) {
    return next(specifier === '/agent/oi-kit.js' ? agent.href : specifier, context)
  },
})
globalThis.location = { search: '?scene=home&preview=1' }
globalThis.addEventListener = globalThis.removeEventListener = () => {}
globalThis.window = globalThis
globalThis.matchMedia = () => ({ matches: false })
const { Household } = await import('../.build/ask-turn/store.js')
const { conversation, checkConversations } = await import('../.build/ask-turn/ask/controller.js')
const home = new Household('riveras', await prepareRiveras(module, now, today))
const unmount = home.subscribe(() => checkConversations(home))
const view = () => ({
  index: 0,
  home,
  today,
  shared: false,
  status: home.read(0, 'status'),
  pref: (_, fallback) => fallback,
  appAccess: new Set(['lists']),
  read: (...args) => home.read(0, ...args),
})
const first = view()
const active = conversation(first)
active.drafts.set('home', 'Sam’s shopping note')
const before = home.read(0, 'list').list.to_get.map((r) => r.id)
const work = active.send(first, 'Add the ingredients.', 'food')
const current = active.current
assert.ok(current)
// Wait for the provider callback, so we still interrupt an active turn.
const deadline = performance.now() + 5000
while (active.phase === 'Opening Ask…' && performance.now() < deadline) await setImmediate()
hooks.deregister()
assert.equal(active.phase, 'Checking the family records…')
const other = home.read(1, 'status').person
home.write(0, 'set_device_person', { person: other, change: true })
const replacement = conversation(view())
assert.notEqual(active, replacement)
assert.equal(replacement.drafts.size, 0)
assert.equal(active.drafts.size, 0)
assert.equal(active.streaming, '')
assert.deepEqual(home.read(0, 'ask_chats').chats, [])
assert.notEqual(conversation(first), replacement)
assert.equal(await work, undefined)
assert.equal(replacement.unread, '')
home.write(0, 'set_device_person', { person: first.status.person, change: true })
assert.equal(home.read(0, 'ask_chat', { chat: current }).lines.at(-1).ending, 'stopped')
assert.deepEqual(
  home.read(0, 'list').list.to_get.map((r) => r.id),
  before,
)
assert.equal(conversation(view()).drafts.size, 0)
unmount()
console.log(
  'PASS live WASI person switch retires the controller, drafts and tool access before delivery',
)
