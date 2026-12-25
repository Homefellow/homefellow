// Exercise the same forms, envelope and projections as the browser without building WASI.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { build } from 'esbuild'

await build({
  entryPoints: [
    'ui/core.ts',
    'ui/todayReading.ts',
    'ui/maintenance.ts',
    'ui/entry.ts',
    'ui/additionDraft.ts',
    'ui/contracts/index.ts',
    'ui/contracts/operations.ts',
    'ui/contracts/refusals.ts',
  ],
  bundle: true,
  format: 'esm',
  outdir: '.build/requests',
})
const { commandBytes } = await import('../.build/requests/core.js')
const { accepts, returns } = await import('../.build/requests/contracts/index.js')
const { matchesAnswer } = await import('../.build/requests/contracts/operations.js')
const { failure, refusalCode } = await import('../.build/requests/contracts/refusals.js')
const { readAgenda } = await import('../.build/requests/todayReading.js')
const { maintenanceDelivery } = await import('../.build/requests/maintenance.js')
const { reviewAppliance } = await import('../.build/requests/entry.js')
const { startAddition } = await import('../.build/requests/additionDraft.js')
const examples = JSON.parse(readFileSync('../../crates/ffi/tests/fixtures/exchanges.json', 'utf8'))
const seen = []
function exchange(op, args, id) {
  const example = examples[op]
  const sent = JSON.parse(new TextDecoder().decode(commandBytes(op, args, 0, id)))
  const expected = { op, args: example.browserRequest ?? example.request, index: 0 }
  if (op === 'save_service') {
    assert.ok(id)
    expected.id = id
  }
  assert.deepEqual(sent, expected, op + ' encoded request')
  assert(accepts(op, args))
  assert(accepts(op, sent.args))
  assert(!accepts(op, example.badRequest))
  assert(returns(op, example.reply))
  assert(matchesAnswer(op, sent.args, example.reply))
  assert(!returns(op, example.badReply))
  if (example.denied) {
    assert(failure(example.denied))
    assert.equal(refusalCode(example.denied.error), 'not_on_a_screen')
    assert(!returns(op, example.denied))
  }
  seen.push(op)
  return example.reply
}

const day = '2028-01-31'
const entity = '10000000000000000000000000000001'
const screen = { household: { time_zone: 'UTC' }, shared: true, family: [], read: exchange }
const [row] = readAgenda(screen, day, 1).items
assert(row.calendar.busy_only)
for (const key of ['title', 'place', 'note', 'calendar_notes']) assert.equal(row[key], null)
const problemOnAgenda = (repeat_problem) => {
  const reply = structuredClone(examples.agenda.reply)
  reply.agenda.items[0].repeat_problem = repeat_problem
  return returns('agenda', reply)
}
const why = 'pattern_not_understood'
assert(problemOnAgenda(examples.agenda.unsupported))
assert(!problemOnAgenda(examples.agenda.missingPart))
assert(problemOnAgenda({ why, problem: { problem: 'no_frequency' } }))
assert(problemOnAgenda({ why: 'too_many' }))
assert(problemOnAgenda({ why: 'too_much_work' }))
assert(!problemOnAgenda({ why }))
assert(!problemOnAgenda({ why, problem: { problem: 'bad_value' } }))
assert(!problemOnAgenda({ why, problem: { problem: 'new_failure' } }))
assert(!problemOnAgenda({ why: 'new_failure' }))
const deliver = maintenanceDelivery(true)
const visit = {
  kind: 'log',
  entity,
  draft: { work: ['oil_change'], on: day, reading: { odometer: 12123, unit: 'mi' } },
  complete: [
    {
      id: '10000000000000000000000000000002',
      title: 'Change the oil',
      every: 'P3M',
      due: day,
      earliest: '2028-01-10',
    },
  ],
}
let first
deliver(visit, (_, id) => {
  first = id
})
const saved = deliver(visit, ({ op, args }, id) => {
  assert.equal(id, first)
  return exchange(op, args, id)
})
assert.equal(saved.id, '10000000000000000000000000000003')
assert.equal(saved.entry, '10000000000000000000000000000004')
assert(saved.repeated)
const form = startAddition('applianceReview', '', { kind: 'furnace', last: 'unknown', filterMonths: 4 })
const plan = reviewAppliance(exchange, form, 'Hall', day, entity)
assert.equal(plan.with.todos.length, 1)
assert.equal(plan.with.todos[0].timing.first_due, examples.plan_appliance.reply.tasks[0].first_due)
assert.equal(plan.with.todos[0].timing.every, 'P4M')
assert(accepts('plan_appliance', examples.plan_appliance.omitted))
assert(accepts('plan_appliance', examples.plan_appliance.explicitNull))
assert.deepEqual(seen, ['agenda', 'save_service', 'plan_appliance'])
console.log('TypeScript passed', seen.join(', '))
