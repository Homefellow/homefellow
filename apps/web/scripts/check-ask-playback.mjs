// Audit only the fictional Ask tour. Keep the full JSONL outside the bundle.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import examples from '../ui/ask/native-examples.json' with { type: 'json' }

if (!process.argv[2]) throw Error('Pass the native ask-tour JSONL used for these recordings.')
const traces = readFileSync(process.argv[2], 'utf8')
  .trim()
  .split('\n')
  .map((line) => JSON.parse(line))

for (const [id, { question, answer, run }] of Object.entries(examples)) {
  const matches = traces.filter(
    (r) => r.suite_id === 'ask-tour' && r.question === question && r.verdict === 'pass',
  )
  assert.equal(matches.length, 1, id + ' requires a single passing source run')
  const [r] = matches
  assert.equal(r.teacher_model, 'Homefellow Ask 2B')
  assert.equal(r.household, 'riveras')
  assert.equal(r.asking, 'sam')
  assert.equal(r.policy, 'confirm_all')
  assert.equal(r.thinking_mode, 'off')
  const calls = r.stats.model_calls
  assert.deepEqual(
    run.calls,
    calls.map((c) => c.ms),
  )
  assert.equal(run.steps.length + 1, calls.length)
  assert.equal(r.messages.length, 2 * calls.length)
  assert.equal(r.messages[0].role, 'user')
  for (const [i, step] of run.steps.entries()) {
    const request = r.messages[2 * i + 1],
      reply = r.messages[2 * i + 2]
    assert.equal(request.role, 'assistant')
    assert.equal(request.tool_calls.length, 1)
    const fn = request.tool_calls[0].function
    assert.equal(reply.role, 'tool')
    assert.equal(reply.name, fn.name)
    const { result, status, title, confirm_label } = JSON.parse(reply.content)
    assert.deepEqual(step, {
      round: i + 1,
      name: fn.name,
      args: fn.arguments,
      result: result ?? { status, title, confirm_label },
    })
  }
  const last = r.messages.at(-1)
  assert.equal(last.role, 'assistant')
  assert.equal(last.tool_calls?.length ?? 0, 0)
  assert.equal(answer, last.content)
  assert.equal(answer, r.final_answer)
  assert.equal(run.ends.length, calls.at(-1).out)
  assert.equal(run.ends.at(-1), answer.length)
  assert(run.ends.every((end, i) => Number.isInteger(end) && end > (run.ends[i - 1] ?? 0)))
  console.log(id, run.steps.map((s) => s.name).join(' → '), run.ends.length, 'answer tokens')
}
