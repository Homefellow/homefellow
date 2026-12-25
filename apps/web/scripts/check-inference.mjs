import test from 'node:test'
import assert from 'node:assert/strict'
import {
  cpuThreads,
  createSession,
  modelOptions,
  digest,
  matchesPrefix,
  readPrefix,
} from '../ui/ask/inference.js'

const tools = [{ type: 'function', function: { name: 'lookup' } }]
const release = { runtime: 'example-runtime', sha256: 'example-weights' }
const data = new Uint8Array([5, 2, 3, 7])
const manifest = {
  tokens: 3,
  bytes: data.length,
  sha256: await digest(data),
  model: release.sha256,
  runtime: release.runtime,
  tools: await digest(new TextEncoder().encode(JSON.stringify(tools))),
}
const controller = new AbortController()
const signal = controller.signal
const description = { system: 'Sam', tools }
const other = { system: 'Jo', tools }

test('A changed tool, runtime or model invalidates the public prefix', async () => {
  assert.ok(await matchesPrefix(manifest, release, tools))
  assert.equal(await matchesPrefix(manifest, release, []), false)
  assert.equal(await matchesPrefix(manifest, { ...release, runtime: 'changed' }, tools), false)
  assert.equal(await matchesPrefix(manifest, { ...release, sha256: 'changed' }, tools), false)
  assert.equal(await matchesPrefix(null, release, tools), false)
})
test('Missing, truncated, corrupt and stopped loads never reach the worker', async () => {
  assert.deepEqual(await readPrefix(new Blob([data]), manifest, signal), data)
  for (const file of [undefined, new Blob(['123']), new Blob(['1234'])])
    assert.equal(await readPrefix(file, manifest, signal), undefined)
  await assert.rejects(readPrefix(new Blob([data]), manifest, AbortSignal.abort()), {
    name: 'AbortError',
  })
})
test('Thread policy bounds and explicit GPU requests', () => {
  assert.equal(cpuThreads({ hardwareConcurrency: 1 }), 1)
  assert.equal(cpuThreads({ hardwareConcurrency: 16, maxTouchPoints: 5 }), 2)
  assert.equal(cpuThreads({ hardwareConcurrency: 8, deviceMemory: 4 }), 2)
  assert.equal(cpuThreads({ hardwareConcurrency: 32, deviceMemory: 8 }), 4)
  assert.equal(modelOptions(2).n_gpu_layers, 0)
  assert.equal(modelOptions(2, 12).n_gpu_layers, 12)
})
test('Phone memory profile keeps context while bounding prompt scratch space', () => {
  const phone = modelOptions(8, undefined, true)
  assert.equal(phone.n_ctx, modelOptions(2).n_ctx)
  assert.equal(phone.n_threads, 2)
  assert.equal(modelOptions(1, 0, true).n_threads, 1)
  assert.equal(phone.n_batch, 128)
  assert.equal(phone.n_ubatch, 64)
  assert.equal(modelOptions(4).n_ubatch, 256)
})
test('The 2B Short thinking cap is 128. Full and Off have no short budget.', () => {
  const short = modelOptions(2, 0, false, 'short')
  assert.equal(short.reasoning_budget_tokens, 128)
  assert.equal(short.reasoning_format, 'deepseek')
  assert.equal(short.reasoning, true)
  const full = modelOptions(2, 0, false, 'full')
  assert.equal(full.reasoning, true)
  assert.equal(full.reasoning_budget_tokens, undefined)
  assert.equal(modelOptions(2).reasoning, undefined)
})
// Only count worker lifecycle operations. No answers are synthesized.
function record(restore, cache = true) {
  const log = []
  const session = createSession(
    async () => {
      log.push('load')
      return {
        exit: async () => {
          log.push('close')
        },
        restoreSlotState: async (bytes) => {
          log.push('restore')
          assert.equal(bytes, data)
          return restore()
        },
      }
    },
    async () => (cache ? { bytes: data, count: 3 } : undefined),
  )
  return { log, session, open: (d) => session.open(d, signal, () => {}) }
}
test('One warm worker, no duplicate load on first submission and no restore within the same context', async () => {
  const { log, session, open } = record(() => 3)
  await Promise.all([session.warm(), session.warm(), open(description)])
  await open(description)
  await open(other)
  await session.release()
  assert.deepEqual(log, ['load', 'restore', 'restore', 'close'])
})
test('A mismatched or rejected restore discards the worker before ordinary inference', async () => {
  for (const corrupt of [
    () => 1,
    () => {
      throw Error('decoder rejected snapshot')
    },
  ]) {
    const { log, session, open } = record(corrupt)
    await open(description)
    await session.release()
    assert.deepEqual(log, ['load', 'restore', 'close', 'load', 'close'])
  }
})
test('With no cache, a context switch always starts an empty worker', async () => {
  const { log, session, open } = record(undefined, false)
  await open(description)
  await open(other)
  await session.release()
  assert.deepEqual(log, ['load', 'close', 'load', 'close'])
})
test('Stopping a warm load cannot resurrect a closed worker', async () => {
  let finish,
    closed = 0
  const session = createSession(
    () =>
      new Promise((resolve) => {
        finish = resolve
      }),
    async () => undefined,
  )
  const heating = session.warm()
  const stop = session.release()
  finish({
    exit: async () => {
      closed++
    },
  })
  await Promise.all([heating, stop])
  assert.equal(closed, 1)
  assert.equal(session.ready(), false)
})

test('Identical prompts from a different access session cannot reuse a live slot', async () => {
  const { log, open, session } = record(undefined, false)
  await open({ ...description, scope: 'first' })
  await open({ ...description, scope: 'first' })
  await open({ ...description, scope: 'replacement' })
  await session.release()
  assert.deepEqual(log, ['load', 'close', 'load', 'close'])
})

test('A slow open retired during loading closes only its late worker', async () => {
  let finish
  const closes = []
  const handle = (name) => ({ exit: async () => closes.push(name) })
  const next = handle('next')
  const session = createSession(
    () =>
      finish
        ? Promise.resolve(next)
        : new Promise((resolve) => {
            finish = resolve
          }),
    async () => undefined,
  )
  const first = session.open(description, signal, () => {})
  await Promise.resolve()
  await session.release()
  const current = await session.open(other, signal, () => {})
  assert.equal(current, next)
  finish(handle('late'))
  await assert.rejects(first, { name: 'AbortError' })
  assert.equal(await session.open(other, signal, () => {}), current)
  assert.deepEqual(closes, ['late'])
  await session.release()
  assert.deepEqual(closes, ['late', 'next'])
})

test('A retired restore cannot discard the next owner’s warmed worker', async () => {
  let fail,
    loaded = 0
  let begin
  const started = new Promise((resolve) => {
    begin = resolve
  })
  const closed = []
  const session = createSession(
    async () => {
      const index = ++loaded
      return {
        exit: async () => closed.push(index),
        restoreSlotState: async () => {
          if (index > 1) return 3
          begin()
          return new Promise((_, reject) => {
            fail = reject
          })
        },
      }
    },
    async () => ({ count: 3, bytes: data }),
  )
  const first = session.open(description, signal, () => {})
  await started
  await session.release()
  const next = await session.open(other, signal, () => {})
  fail(Error('Worker exited'))
  await assert.rejects(first, { name: 'AbortError' })
  assert.equal(await session.open(other, signal, () => {}), next)
  assert.deepEqual(closed, [1])
  await session.release()
  assert.deepEqual(closed, [1, 2])
})
