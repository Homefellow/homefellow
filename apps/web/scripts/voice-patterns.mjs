// Build only for the optional local voice runtime. Make reference
// patterns from synthetic speech with the verified Listen encoder. Audio,
// weights and user data never enter the source tree.
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { InferenceSession, Tensor, env } from 'onnxruntime-web/wasm'
import { template } from '../ui/voice/activation.js'

function synthetic(phrase, voice) {
  const pcm = execFileSync('ffmpeg', [
    '-loglevel',
    'error',
    '-f',
    'lavfi',
    '-i',
    "flite=text='" + phrase + "':voice=" + voice,
    '-ar',
    '16000',
    '-ac',
    '1',
    '-f',
    'f32le',
    'pipe:1',
  ])
  const samples = new Float32Array(Uint8Array.from(pcm).buffer)
  // Match the short pre-roll and tail from Phrases.
  const first = samples.findIndex((v) => Math.abs(v) > 0.008)
  const last = samples.findLastIndex((v) => Math.abs(v) > 0.008)
  if (first < 0) throw Error('Missing synthetic voice')
  const clip = new Float32Array(last - first + 1 + 6400)
  clip.set(samples.subarray(first, last + 1), 3200)
  return clip
}

export async function activationPatterns(source, pack) {
  if (pack.id !== 'moonshine-tiny-en')
    throw Error('Check wake phrase support before changing the Listen encoder')
  const file = new Blob([readFileSync(source + 'listen.bin')])
  const part = (name) => file.slice(...pack.index[name]).arrayBuffer()
  env.wasm.numThreads = 1
  env.logLevel = 'error'
  env.wasm.wasmBinary = await part('wasm')
  const encoder = await InferenceSession.create(await part('encoder_model.ort'), {
    executionProviders: ['wasm'],
  })
  try {
    // Flite pronounces the name differently as one word and as two.
    // Include acoustically similar distractions to reject near misses.
    const groups = [
      ['Hey Homefellow', 'Hey home fellow'],
      [
        'Hey home hello',
        'Hey young fellow',
        'The home fellow',
        'Hey home fill it up',
        'Hello fellow',
        'Home fellow',
        'Hey home',
        'Stay home fellow',
        'Hey home phone',
        'Hey home family',
        'Homefellow',
        'Yay Homefellow',
        'Hey fellow',
      ],
    ]
    const patterns = [[], []]
    for (const [i, group] of groups.entries()) {
      for (const voice of ['slt', 'rms', 'awb', 'kal16'])
        for (const text of group) {
          const samples = synthetic(text, voice)
          const shape = [1, samples.length]
          const { last_hidden_state: states } = await encoder.run({
            input_values: new Tensor('float32', samples, shape),
            attention_mask: new Tensor('int64', new BigInt64Array(samples.length).fill(1n), shape),
          })
          if (states.dims[2] !== 288) throw Error('Unexpected activation model shape')
          patterns[i].push(Buffer.from(template(states.data)).toString('base64'))
        }
    }
    return patterns
  } finally {
    await encoder.release()
  }
}
