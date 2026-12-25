import { execFileSync } from 'node:child_process'
import type { Page } from '@playwright/test'
// A generated signal enters through Web Audio in place of a physical input.
function speech(phrase: string) {
  const sound = execFileSync('ffmpeg', [
    '-loglevel',
    'error',
    '-f',
    'lavfi',
    '-i',
    "flite=text='" + phrase + "':voice=slt",
    '-ar',
    '16000',
    '-ac',
    '1',
    '-f',
    'f32le',
    'pipe:1',
  ])
  return Array.from(new Float32Array(Uint8Array.from(sound).buffer))
}
export type FakeMic = Window &
  typeof globalThis & {
    testMic: {
      tracks: MediaStreamTrack[]
      deny: boolean
      quiet: boolean
      samples: number[]
      repeat: () => void
    }
  }
function signal(phrases: string[]) {
  return phrases.flatMap((phrase, i) =>
    i ? [...new Float32Array(22400), ...speech(phrase)] : speech(phrase),
  )
}
export async function nextRecording(p: Page, phrases: string[]) {
  await p.evaluate((samples) => {
    ;(window as FakeMic).testMic.samples = samples
  }, signal(phrases))
}
export async function installSyntheticMic(
  p: Page,
  phrases = ['What do I need to do'],
  echoCancelled = false,
) {
  const samples = signal(phrases)
  await p.addInitScript(
    ({ samples, echoCancelled }) => {
      const state = {
        samples,
        tracks: [] as MediaStreamTrack[],
        deny: false,
        quiet: false,
        repeat: () => {},
      }
      Object.assign(window, { testMic: state })
      Object.defineProperty(MediaDevices.prototype, 'getUserMedia', {
        value: async () => {
          if (state.deny) throw new DOMException('Denied', 'NotAllowedError')
          const context = new AudioContext()
          await context.resume()
          const out = context.createMediaStreamDestination()
          const samples = state.samples
          const buffer = context.createBuffer(1, samples.length, 16000)
          buffer.copyToChannel(Float32Array.from(samples), 0)
          const play = (delay: number) => {
            const track = context.createBufferSource()
            track.buffer = buffer
            track.connect(out)
            track.start(context.currentTime + delay)
          }
          // The synthetic stream has no loopback. Exercise both kinds of
          // browser reporting without claiming physical echo cancellation.
          Object.defineProperty(out.stream.getAudioTracks()[0], 'getSettings', {
            value: () => ({ echoCancellation: echoCancelled }),
          })
          state.repeat = () => play(0)
          if (!state.quiet) play(0.48)
          state.tracks.push(...out.stream.getTracks())
          return out.stream
        },
      })
    },
    { samples, echoCancelled },
  )
}

// Real byte-range layout for the synthetic, intercepted speech packs.
// The worker in these tests never loads ONNX or accesses the network.
export function speechIndex(kind: string, bytes: number) {
  const names =
    kind === 'listen'
      ? ['encoder_model.ort', 'decoder_model_merged.ort', 'tokens.txt', 'wasm']
      : [
          'lm_main.int8.onnx',
          'lm_flow.int8.onnx',
          'decoder.int8.onnx',
          'text_conditioner.onnx',
          'vocab.json',
          'token_scores.json',
          'slt',
          'rms',
          'wasm',
        ]
  return Object.fromEntries(names.map((name, i) => [name, [i, i === names.length - 1 ? bytes : i + 1]]))
}
