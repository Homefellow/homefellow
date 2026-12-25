// Exercise the production bindgen module and Rust state machine with a
// deterministic provider. No weights or browser profile required.
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import init, { runTurn } from '../.build/agent/oi-kit.js'
await init({ module_or_path: await readFile('.build/agent/oi-kit_bg.wasm') })

const guide = {
  system: 'Answer with household facts.',
  tools: ['lists', 'list_write'].map((name) => ({ name, inputSchema: { type: 'object' } })),
  max_calls: 4,
  max_per_round: 2,
  max_lookups: 3,
}
const call = (name, args = '{}') => ({
  id: 'repeated',
  type: 'function',
  function: { name, arguments: args },
})
const request = (...tool_calls) => ({ content: '', tool_calls })
const done = { content: 'Milk and eggs.' }
const encode = (fn) => async (json) => JSON.stringify(await fn(JSON.parse(json)))

function turn(replies, options = {}) {
  const prompts = [],
    actions = []
  const answer = runTurn(
    JSON.stringify({ ...guide, ...options }),
    'What do we need?',
    encode(({ round, messages }) => {
      prompts.push(messages)
      assert.equal(round, prompts.length)
      return replies[round - 1]
    }),
    encode(({ calls, remaining }) => {
      assert.equal(remaining, (options.max_lookups ?? guide.max_lookups) - actions.length)
      actions.push(...calls)
      return {
        messages: calls.map(({ id }) => ({ tool_call_id: id, content: 'found ' + id })),
        drafts: calls.filter((c) => c.function.name === 'list_write').length,
      }
    }),
  )
  return { answer, prompts, actions }
}

const list = call('lists', '{"list":"Groceries"}')
const write = call('list_write')
const batch = turn([request(list, list), request(list), done])
assert.equal(await batch.answer, done.content)
assert.deepEqual(batch.prompts[0], [
  { role: 'system', content: guide.system },
  { role: 'user', content: 'What do we need?' },
])
assert.equal(new Set(batch.actions.map((a) => a.id)).size, 3)
const history = batch.prompts[2]
assert.deepEqual(
  history.map((m) => m.role),
  ['system', 'user', 'assistant', 'tool', 'tool', 'assistant', 'tool'],
)
assert.deepEqual(
  history.filter((m) => m.role === 'tool').map((m) => [m.tool_call_id, m.content]),
  batch.actions.map((a) => [a.id, 'found ' + a.id]),
)
assert.deepEqual(history[2].tool_calls, batch.actions.slice(0, 2))
assert.equal(JSON.parse(batch.actions[0].function.arguments).list, 'Groceries')

for (const invalid of [call('unknown'), call('lists', 'broken'), call('lists', '[]')]) {
  const initial = turn([request(write, invalid)])
  await assert.rejects(initial.answer)
  assert.equal(initial.actions.length, 0)
}
const malformed = turn([request(call('lists', JSON.stringify('private household detail')))])
await assert.rejects(malformed.answer, { message: "Ask couldn't read the tool arguments." })
assert.equal(malformed.actions.length, 0)
for (const [replies, options, count] of [
  [[request(write, list, list)], {}, 0],
  [[request(list), request(write, list)], { max_lookups: 2 }, 1],
  [[request(list), request(write)], { max_calls: 1 }, 1],
  [[request(list)], { tools: [] }, 0],
]) {
  const result = turn(replies, options)
  await assert.rejects(result.answer)
  assert.equal(result.actions.length, count)
}
await assert.rejects(turn([{ content: '' }]).answer)
assert.equal(await turn([request(write), { content: '' }]).answer, '')
const fail = async () => {
  throw Error('stopped')
}
await assert.rejects(runTurn(JSON.stringify(guide), 'Ask', fail, fail))
await assert.rejects(
  runTurn(
    JSON.stringify(guide),
    'Ask',
    encode(() => request(list)),
    fail,
  ),
)
await assert.rejects(
  runTurn(
    JSON.stringify(guide),
    'Ask',
    encode(() => request(list)),
    encode(() => ({ messages: [{ tool_call_id: 'stale', content: 'stale' }], drafts: 0 })),
  ),
)
const fresh = turn([done], { tools: [], max_calls: 1, max_per_round: 0, max_lookups: 0 })
assert.equal(await fresh.answer, done.content)
assert.deepEqual(fresh.prompts, [batch.prompts[0]])
console.log(
  'PASS oi-kit WASM, multi-round prompts, batch validation, tool IDs, limits, drafts, failures and isolation',
)
