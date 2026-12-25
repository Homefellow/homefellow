// One dedicated worker per turn. Termination releases every model and any audio.
// These input names and shapes are specific to the two exports in prepare-voice.
import { InferenceSession, Tensor, env } from 'onnxruntime-web/wasm'
import * as d from '../decode'
import { voiceTask, finite, samples } from '../contracts/voice'
import { matchesActivation } from './activation.js'
declare const HF_ACTIVATION: string[][]
env.wasm.numThreads = 1
env.logLevel = 'error'
type Tensors = Record<string, Tensor>
type ReadPart = (name: string) => Blob
const fl = (x: Float32Array, dims: number[]) => new Tensor('float32', x, dims)
const ints = (x: BigInt64Array, dims: number[]) => new Tensor('int64', x, dims)
const ones = (n: number) => ints(new BigInt64Array(n).fill(1n), [1, n])
const scalar = (n: number) => fl(Float32Array.of(n), [1, 1])
const empty = (n: number) => fl(new Float32Array(), [1, 0, n])
async function session(part: ReadPart, name: string) {
  return InferenceSession.create(await part(name).arrayBuffer(), {
    executionProviders: ['wasm'],
    logSeverityLevel: 3,
  })
}

// Moonshine Tiny uses 16 kHz mono, an encoder and a merged decoder with
// separate attention caches. Only decoder attention changes after step one.
async function encode(part: ReadPart, pcm: Float32Array) {
  const encoder = await session(part, 'encoder_model.ort')
  const { last_hidden_state: states } = await encoder.run({
    input_values: fl(pcm, [1, pcm.length]),
    attention_mask: ones(pcm.length),
  })
  await encoder.release()
  return states
}
async function recognize(part: ReadPart, pcm: Float32Array) {
  const tokens = (await part('tokens.txt').text())
    .trim()
    .split('\n')
    .map((line) => atob(line.split(' ')[0]))
  const states = await encode(part, pcm)
  const decoder = await session(part, 'decoder_model_merged.ort')
  const inputs: Tensors = { encoder_hidden_states: states, encoder_attention_mask: ones(states.dims[1]) }
  const past = decoder.inputNames.filter((k) => k.startsWith('past_key_values.'))
  for (const k of past) inputs[k] = fl(new Float32Array(), [1, 8, 0, 36])
  let text = '',
    next = 1
  for (let i = 0; i < 128; i++) {
    inputs.input_ids = ints(BigInt64Array.of(BigInt(next)), [1, 1])
    inputs.use_cache_branch = new Tensor('bool', Uint8Array.of(i ? 1 : 0), [1])
    const result = await decoder.run(inputs)
    const scores = d.decode(samples, result.logits.data)
    next = 0
    for (let k = 1; k < scores.length; k++) if (scores[k] > scores[next]) next = k
    if (next === 2) break
    for (const k of past)
      if (!i || k.includes('decoder')) inputs[k] = result[k.replace('past_key_values', 'present')]
    if (next >= tokens.length) throw Error()
    text += tokens[next]
  }
  return new TextDecoder()
    .decode(Uint8Array.from(text, (c) => c.charCodeAt(0)))
    .replaceAll('▁', ' ')
    .trim()
}

// Find the highest scoring SentencePiece segmentation for the TTS model.
// Byte fallback preserves input outside its English vocabulary.
type Vocabulary = Record<string, number>
function tokenize(text: string, vocab: Vocabulary, scores: Vocabulary) {
  const s = '▁' + text.trim().replace(/\s+/g, '▁')
  const paths = [{ score: 0, ids: [] as number[] }]
  for (let i = 0; i < s.length; i++) {
    const prev = paths[i]
    if (!prev) continue
    const next = String.fromCodePoint(s.codePointAt(i)!)
    if (!Object.hasOwn(vocab, next)) {
      const bytes = Array.from(new TextEncoder().encode(next), (b) => 4 + b)
      const score = prev.score - 100
      if (!paths[i + next.length] || score > paths[i + next.length].score)
        paths[i + next.length] = { score, ids: [...prev.ids, ...bytes] }
    }
    for (let j = i + 1; j <= Math.min(i + 32, s.length); j++) {
      const piece = s.slice(i, j)
      if (!Object.hasOwn(vocab, piece)) continue
      const score = prev.score + scores[piece]
      if (!paths[j] || score > paths[j].score) paths[j] = { score, ids: [...prev.ids, vocab[piece]] }
    }
  }
  return paths[s.length].ids
}
function initialState(model: InferenceSession) {
  const state: Tensors = {}
  for (const meta of model.inputMetadata) {
    if (!meta.isTensor || !meta.name.startsWith('state_')) continue
    const shape = meta.shape.map((n) => (typeof n === 'number' ? n : 1))
    const size = shape.reduce((a, b) => a * b, 1)
    state[meta.name] =
      meta.type === 'bool'
        ? new Tensor('bool', new Uint8Array(size), shape)
        : meta.type === 'int64'
          ? ints(new BigInt64Array(size), shape)
          : fl(new Float32Array(size), shape)
  }
  return state
}
async function advance(model: InferenceSession, state: Tensors, input: Tensors) {
  const output = await model.run({ ...state, ...input })
  for (const k in state) state[k] = output['out_' + k]
  return output
}
function* chunks(text: string) {
  // Limit decoder context and stream long answers without modifying the chat.
  const chars = Array.from(text)
  for (let pos = 0; pos < chars.length;) {
    let end = Math.min(chars.length, pos + 164)
    if (end < chars.length) {
      let i = end
      while (i > pos + 96 && !/\s/.test(chars[i])) i--
      if (i > pos + 96) end = i
    }
    const chunk = chars.slice(pos, end).join('')
    if (chunk.trim()) yield chunk
    pos = end
  }
}
async function speak(part: ReadPart, text: string, voice: string) {
  const vocab = d.decode(d.dictionary(d.natural), JSON.parse(await part('vocab.json').text()))
  const scores = d.decode(d.dictionary(finite), JSON.parse(await part('token_scores.json').text()))
  if (!Object.keys(vocab).every((key) => Object.hasOwn(scores, key))) throw Error()
  const prompt = new Float32Array(await part(voice).arrayBuffer())
  const tx = await session(part, 'text_conditioner.onnx')
  const lm = await session(part, 'lm_main.int8.onnx')
  const flow = await session(part, 'lm_flow.int8.onnx')
  const decode = await session(part, 'decoder.int8.onnx')
  for (const chunk of chunks(text)) {
    const tokens = tokenize(chunk, vocab, scores)
    const { embeddings } = await tx.run({
      token_ids: ints(BigInt64Array.from(tokens, BigInt), [1, tokens.length]),
    })
    const cache = initialState(lm),
      audio = initialState(decode)
    const step = (sequence: Tensor, text_embeddings: Tensor) =>
      advance(lm, cache, { sequence, text_embeddings })
    await step(empty(32), fl(prompt, [1, prompt.length / 1024, 1024]))
    await step(empty(32), embeddings)
    // Pocket TTS starts with a missing audio frame, then samples 32 values per
    // frame through a six-step flow. Small batches let playback start early.
    let frame = new Float32Array(32).fill(NaN)
    const batch: number[] = []
    let limit = 225
    for (let f = 0; f < limit; f++) {
      const result = await step(fl(frame, [1, 1, 32]), empty(1024))
      if (Number(result.eos_logit.data[0]) > -4) limit = Math.min(limit, f + 3)
      frame = Float32Array.from(
        { length: 32 },
        () => Math.sqrt(-1.2 * Math.log(1 - Math.random())) * Math.cos(Math.random() * Math.PI * 2),
      )
      const steps = 6
      for (let j = 0; j < steps; j++) {
        const { flow_dir } = await flow.run({
          x: fl(frame, [1, 32]),
          s: scalar(j / steps),
          t: scalar((j + 1) / steps),
          c: result.conditioning,
        })
        for (let k = 0; k < frame.length; k++) frame[k] += Number(flow_dir.data[k]) / steps
      }
      batch.push(...frame)
      if (batch.length === 32 * 20 || f + 1 === limit) {
        const { audio_frame } = await advance(decode, audio, {
          latent: fl(Float32Array.from(batch), [1, batch.length / 32, 32]),
        })
        postMessage({ pcm: d.decode(samples, audio_frame.data) })
        batch.length = 0
      }
    }
  }
}

self.onmessage = async ({ data }: MessageEvent<unknown>) => {
  try {
    if (!voiceTask(data)) throw Error()
    const part = (name: string) => data.file.slice(...data.index[name])
    env.wasm.wasmBinary = await part('wasm').arrayBuffer()
    if (data.kind === 'activation') {
      // Score the acoustic pattern only. Never decode ambient words.
      const states = await encode(part, data.pcm)
      postMessage({
        done: true,
        matched: matchesActivation(d.decode(samples, states.data), HF_ACTIVATION),
      })
      return
    }
    if (data.kind === 'listen') postMessage({ text: await recognize(part, data.pcm) })
    else await speak(part, data.text, data.voice)
    postMessage({ done: true })
  } catch {
    // Do not include runtime diagnostics, speech, or household information in errors.
    postMessage({ failed: true })
  }
}
