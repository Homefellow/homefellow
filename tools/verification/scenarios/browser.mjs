import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { fileURLToPath } from 'node:url'
import { compare, verify } from '../../../apps/web/scripts/client-state.mjs'

const steps = JSON.parse(readFileSync(new URL('groceries.json', import.meta.url)))

// A skipped retry or foreign Undo can produce the same visible list. Require
// the four actions at separate checkpoints, and exercise this guard below.
const retryOrUndo = ([op]) => op === 'retry_add' || op === 'undo'
function checkActions(trip) {
  const required = trip.map(({ actions }) => actions.filter(retryOrUndo)).filter((group) => group.length)
  assert.deepEqual(
    required,
    [[['retry_add', 'Sam']], [['undo', 'Jo', 'Sam']], [['undo', 'Sam', 'Sam']], [['retry_add', 'Sam']]],
    'missing or reordered retry and Undo checkpoints',
  )
  assert.equal(trip.length, 7)
  assert.equal(trip[1].checkpoint, 'reopened without a reply')
  assert.deepEqual(trip[1].actions, [['lose_reply_and_reopen', 'Sam']])
  assert.equal(trip.at(-1).checkpoint, 'retry after Undo')
}
checkActions(steps)
const reject = (trip) => assert.throws(() => checkActions(trip), /missing or reordered retry and Undo/)
reject([])
reject(steps.filter((_, i) => i !== 4)) // Remove Jo's entire Undo checkpoint.
for (const omitted of [[3], [6], [3, 6]]) {
  const trip = structuredClone(steps)
  for (const i of omitted) trip[i].actions = trip[i].actions.filter(([op]) => op !== 'retry_add')
  reject(trip)
}

const web = new URL('../../../apps/web/', import.meta.url)
process.chdir(fileURLToPath(web))
const proof = await verify()
const { build } = createRequire(new URL('package.json', web))('esbuild')
const {
  outputFiles: [bundle],
} = await build({
  entryPoints: ['ui/core.ts'],
  bundle: true,
  format: 'esm',
  write: false,
  footer: { js: '//# sourceURL=browser-core.mjs' },
})
const { open } = await import(
  'data:text/javascript;base64,' + Buffer.from(bundle.contents).toString('base64')
)
const wasm = await WebAssembly.compile(readFileSync('dist/core.wasm'))
const load = (image) => open(image, wasm, Date.parse('2026-12-14T18:58:00Z'))
const seed = await load()
const { call } = seed
call('start', {
  name: 'Sam',
  household: 'The Riveras',
  label: 'Sam phone',
  zone: 'America/Chicago',
  week: 'sunday',
})
call('set_household_app', { app: 'lists', enabled: true })
const person = call('add_entity', {
  entity: { name: 'Jo', fields: { type: 'person', role: 'adult' } },
}).id
call('pair', { name: 'Jo phone', person, adult: true })
assert.deepEqual(call('sync').stopped, [])

// Browser sync visits every device in the instance. Give each device a
// private WASI instance, preserving its actual database, journal and keys.
const initial = seed.snapshot().files
const isMail = ([name]) => name.startsWith('mail.sqlite')
let mailbox = initial.filter(isMail)
const authors = new Map()
const phones = new Map()
for (const [slot, actor] of ['Sam', 'Jo'].entries()) {
  const prefix = new RegExp('^(device|journal|key)-' + slot + '([.-])')
  const files = initial
    .filter(([name]) => prefix.test(name))
    .map(([name, bytes]) => [name.replace(prefix, '$1-0$2'), bytes])
  const phone = await load({ count: 1, files: [...files, ...mailbox] })
  const status = phone.call('status')
  assert.ok(status.person && status.device)
  assert.equal(status.unsent, 0)
  assert.equal(status.device, call('status', {}, slot).device)
  assert.deepEqual(phone.call('list').list.to_get, [])
  authors.set(status.person, actor)
  phones.set(actor, phone)
}
assert.equal(authors.size, 2)
assert.equal(authors.get(person), 'Jo')

const adds = new Map()
async function act([op, actor, arg]) {
  const phone = phones.get(actor)
  switch (op) {
    case 'offline':
    case 'sync':
    case 'lose_reply_and_reopen': {
      const files = phone.snapshot().files.filter((file) => !isMail(file))
      if (op === 'offline') {
        phones.set(actor, await load({ count: 1, files }))
        break
      }
      const connected = await load({ count: 1, files: [...files, ...mailbox] })
      assert.deepEqual(connected.call('sync').stopped, [])
      mailbox = connected.snapshot().files.filter(isMail)
      // Keep the accepted send, but discard the sender's new state as if
      // the app closed before the acknowledgement was persisted.
      phones.set(
        actor,
        op === 'sync' ? connected : await load({ count: 1, files: [...files, ...mailbox] }),
      )
      break
    }
    case 'try_offline_sync': {
      const { stopped } = phone.call('sync', { after_edit: true })
      assert.deepEqual(
        stopped.map((s) => [s.index, s.failure.detail.error]),
        [[0, 'unknown_household']],
      )
      break
    }
    case 'add': {
      assert(!adds.has(actor))
      const add = (device) => device.call('add_list_items', { text: arg }, 0, 'groceries-' + actor)
      const saved = add(phone)
      assert(saved.id && saved.entry && !saved.repeated)
      adds.set(actor, { add, saved })
      break
    }
    case 'retry_add': {
      const { add, saved } = adds.get(actor)
      const again = add(phone)
      assert.equal(again.repeated, true)
      assert.equal(again.id, saved.id)
      assert.equal(again.entry, saved.entry)
      break
    }
    case 'undo': {
      const { entry } = adds.get(arg).saved
      assert.equal(phone.call('undo', { entry }).undoes, entry)
      break
    }
    default:
      assert.fail('Unknown action ' + op)
  }
}

function observe(phone) {
  const { list } = phone.call('list')
  assert(list.groceries && list.made)
  assert.deepEqual(list.ticked, [])
  const to_get = list.to_get
    .map(({ text, added, ticked }) => {
      assert(!ticked && added.screen === null && authors.has(added.person))
      return [text, authors.get(added.person)]
    })
    .sort()
  return { unsent: phone.call('status').unsent, to_get }
}

for (const step of steps) {
  assert(step.actions.length)
  for (const action of step.actions) await act(action)
  const actual = Object.fromEntries([...phones].map(([name, phone]) => [name, observe(phone)]))
  const check = (expected) =>
    assert.deepEqual(actual, expected, 'grocery mismatch at ' + step.checkpoint)
  check(step.expect)
  // Change only the expectation. Check against the same observed devices.
  if (step === steps[1] || step === steps.at(-1)) {
    const wrong = structuredClone(step.expect)
    if (step === steps[1]) wrong.Sam.unsent = 0
    else wrong.Jo.to_get[0][1] = 'Sam'
    assert.throws(() => check(wrong), /grocery mismatch at/)
  }
}
for (const op of ['household', 'list'])
  assert.deepEqual(phones.get('Sam').call(op), phones.get('Jo').call(op))
compare(proof, await verify())
console.log(
  `PASS browser WASM · ${steps.length} checkpoints, snapshot restore, missing actions and wrong expectations rejected`,
)
