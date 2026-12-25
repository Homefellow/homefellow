// Exercise the same message decoders as both worker endpoints. No live
// model, account, media permissions or household are needed.
import assert from 'node:assert/strict'
import { build } from 'esbuild'
await build({
  entryPoints: [
    'ui/contracts/digest.ts',
    'ui/contracts/voice.ts',
    'ui/contracts/inference.ts',
    'ui/reader/types.ts',
  ],
  format: 'esm',
  bundle: true,
  outdir: '.build/workers',
})
const { fileDigest, digestMessage } = await import('../.build/workers/contracts/digest.js')
const { modelFiles, prompt, timings } = await import('../.build/workers/contracts/inference.js')
assert(modelFiles({ available: true }))
assert(!modelFiles({ available: 'true' }))
assert(!modelFiles({ available: false, compact: 1 }))
assert(!prompt({ cache: 1, total: 2, processed: null }))
assert(!timings({ cache_n: 1, prompt_n: 0, predicted_n: 1, prompt_ms: -1, predicted_ms: 4 }))
const sha256 = 'a'.repeat(64)
assert(digestMessage({ digest: sha256 }))
for (const bad of [
  {},
  null,
  { progress: 101 },
  { progress: 1.5 },
  { digest: 'ok' },
  { digest: sha256, progress: 100 },
  { digest: sha256, error: true },
]) {
  assert(!digestMessage(bad))
}
let active = 0
const url = new URL('https://example.invalid/hash')
const file = new Blob(['test'])
const ac = new AbortController()
let replies = []
const original = globalThis.Worker
try {
  globalThis.Worker = class {
    constructor() {
      active++
    }
    postMessage() {
      for (const data of replies) queueMicrotask(() => this.onmessage({ data }))
    }
    terminate() {
      active--
    }
  }
  const progress = []
  replies = [{ progress: 56 }, { digest: sha256 }]
  assert.equal(await fileDigest(url, file, ac.signal, (n) => progress.push(n)), sha256)
  assert.deepEqual(progress, [56])
  for (const bad of [
    [null],
    [{ progress: 50 }, { progress: 42 }],
    [{ digest: 'broken' }],
    [{ error: true }],
  ]) {
    replies = bad
    await assert.rejects(fileDigest(url, file, ac.signal), /could not be checked/)
  }
  replies = []
  const checking = fileDigest(url, file, ac.signal)
  ac.abort()
  await assert.rejects(checking, { name: 'AbortError' })
  await assert.rejects(fileDigest(url, file, ac.signal), { name: 'AbortError' })
  assert.equal(active, 0)
} finally {
  globalThis.Worker = original
}
console.log('PASS digest response, monotone progress, cancellation and release of every worker')

const { manifest, capture, speech, voiceTask } = await import('../.build/workers/contracts/voice.js')
const index = {
  'encoder_model.ort': [0, 1],
  'decoder_model_merged.ort': [1, 2],
  'tokens.txt': [2, 3],
  wasm: [3, 4],
}
const pack = { id: 'test', kind: 'listen', notice: 'Test', bytes: file.size, sha256, index }
assert(manifest({ packs: [pack] }))
assert(!manifest({ packs: [pack, pack] }))
for (const bad of [
  { bytes: 3 },
  { bytes: 5 },
  { kind: 'speak' },
  { kind: 'play' },
  { sha256: 'unchecked' },
  { index: { ...index, wasm: [3, 3] } },
  { index: { ...index, wasm: [2, 4] } },
  { index: { ...index, wasm: [3.5, 4] } },
  { index: { ...index, wasm: undefined } },
])
  assert(!manifest({ packs: [{ ...pack, ...bad }] }))
const pcm = new Float32Array(1600)
assert(capture(pcm))
assert(!capture(pcm.subarray(1)))
assert(!capture(Array(1600).fill(0)))
const task = { kind: 'listen', pcm, file, index }
assert(voiceTask(task))
assert(!voiceTask({ ...task, file: new Blob(['a']) }))
assert(!voiceTask({ ...task, kind: 'speak' }))
assert(speech('listen', { text: '' }))
assert(speech('speak', { pcm }))
assert(speech('listen', { done: true }))
assert(speech('activation', { matched: false, done: true }))
for (const bad of [
  { done: true },
  { text: 'a' },
  { text: 'a', done: true, matched: true },
  { matched: 'true', done: true },
  { matched: true },
  { failed: true },
]) {
  assert(!speech('activation', bad))
}
assert(!speech('listen', { pcm }))
assert(!speech('speak', { text: 'hi' }))
pcm[50] = NaN
assert(!capture(pcm))
assert(!voiceTask(task))
assert(!speech('speak', { pcm }))
console.log('PASS speech manifests, bounded model parts, typed activation and microphone samples')

const { scanLines, scanRequest } = await import('../.build/workers/reader/types.js')
const image = Uint8Array.of(
  137,
  80,
  78,
  71,
  13,
  10,
  26,
  10,
  0,
  0,
  0,
  13,
  73,
  72,
  68,
  82,
  0,
  0,
  0,
  1,
  0,
  0,
  0,
  1,
  8,
  6,
  0,
  0,
  0,
  0,
  0,
  0,
  0,
)
assert(scanRequest({ kind: 'invite', image }))
assert(!scanRequest({ kind: 'unknown', image }))
assert(!scanRequest({ kind: 'label', image: image.slice(1) }))
image[16] = 1
assert(!scanRequest({ kind: 'pair', image }))
assert(scanLines('label', ['first', 'second']))
assert(!scanLines('pair', ['first', 'second']))
assert(!scanLines('label', [null]))
assert(!scanLines('vin', Array(1)))
console.log('PASS scanner metadata, dimensions, known destinations and typed lines')
