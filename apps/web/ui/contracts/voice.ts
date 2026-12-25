// Both ends of the speech worker use this protocol. Speech and silence
// detection share an encoder, but only the former may return words.
import * as d from '../decode'

const kind = d.oneOf('listen', 'speak')
export type Kind = d.Checked<typeof kind>
const range = (v: unknown): v is [number, number] =>
  Array.isArray(v) && v.length === 2 && d.natural(v[0]) && d.natural(v[1]) && v[0] < v[1]
const index = d.dictionary(range)
const parts = {
  listen: ['encoder_model.ort', 'decoder_model_merged.ort', 'tokens.txt', 'wasm'],
  speak: [
    'lm_main.int8.onnx',
    'lm_flow.int8.onnx',
    'decoder.int8.onnx',
    'text_conditioner.onnx',
    'vocab.json',
    'token_scores.json',
    'slt',
    'rms',
    'wasm',
  ],
}
// The packer emits adjacent, non-overlapping half-open byte ranges.
// Permit future parts, but never an unbounded slice or a missing runtime.
function complete(kind: Kind, entries: d.Checked<typeof index>, bytes: number) {
  if (!parts[kind].every((name) => Object.hasOwn(entries, name))) return false
  let pos = 0
  for (const [a, b] of Object.values(entries).sort((a, b) => a[0] - b[0])) {
    if (a !== pos || b > bytes) return false
    pos = b
  }
  return pos === bytes
}
const release = d.refine(
  d.shape({ kind, id: d.nonempty, bytes: d.natural, notice: d.text, index, sha256: d.revision }),
  (v) => complete(v.kind, v.index, v.bytes),
)
export type Release = d.Checked<typeof release>
export const manifest = d.refine(
  d.shape({ packs: d.arrayOf(release) }),
  (v) => new Set(v.packs.map((p) => p.kind)).size === v.packs.length,
)

export const finite = (v: unknown): v is number => typeof v === 'number' && Number.isFinite(v)
export const samples = (v: unknown): v is Float32Array =>
  v instanceof Float32Array && v.length > 0 && v.every(Number.isFinite)
export const capture = d.refine(samples, (v) => v.length === 1600)
const blob = (v: unknown): v is Blob => v instanceof Blob
const clip = d.shape({ file: blob, index, pcm: samples })
export const speaker = d.oneOf('slt', 'rms')
const input = d.variants('kind', {
  listen: clip,
  activation: clip,
  speak: d.shape({ file: blob, index, text: d.nonempty, voice: speaker }),
})
export const voiceTask = d.refine(input, (v) =>
  complete(v.kind === 'speak' ? 'speak' : 'listen', v.index, v.file.size),
)
export type VoiceTask = d.Checked<typeof voiceTask>
const result = d.shape({
  text: d.optional(d.text),
  matched: d.optional(d.flag),
  pcm: d.optional(samples),
  done: d.optional(d.yes),
})
export type VoiceMessage = d.Checked<typeof result>
export function speech(kind: VoiceTask['kind'], data: unknown): data is VoiceMessage {
  if (!result(data) || 'failed' in data) return false
  if (kind === 'activation')
    return !!data.done && data.matched !== undefined && data.text === undefined && data.pcm === undefined
  if (data.matched !== undefined) return false
  if (data.done) return data.text === undefined && data.pcm === undefined
  return kind === 'listen'
    ? data.text !== undefined && data.pcm === undefined
    : data.pcm !== undefined && data.text === undefined
}
