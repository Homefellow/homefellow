// capture.js supplies 100 ms blocks of mono audio at 16 kHz. Keep the
// leading edge of a quiet consonant and a little silence after each item.
// Only the pauses separate items. A phrase can contain any number of words.
const block = 1600
const tail = 8
const leading = 2
function audible(input: Float32Array, threshold: number) {
  let energy = 0
  for (const sample of input) energy += sample * sample
  return energy > input.length * threshold ** 2
}
// Only used on echo-cancelled inputs during a spoken reply. Keep the
// first syllable, but don't stop reading for a click or a brief noise.
export class Interruption {
  private recent: Float32Array[] = []
  append(input: Float32Array) {
    this.recent.push(input)
    if (this.recent.length > 6) this.recent.shift()
    const loud = this.recent.slice(-4).filter((data) => audible(data, 0.018))
    if (loud.length >= 3) return this.recent
  }
}
export class Phrases {
  private samples: Float32Array
  private size = 0
  private quiet = 0
  private spoken = 0

  constructor(seconds = 20) {
    this.samples = new Float32Array(seconds * 16000)
  }
  get started() {
    return this.spoken >= 2
  }

  append(input: Float32Array) {
    const speech = audible(input, 0.006)
    if (speech) {
      this.spoken++
      this.quiet = 0
    } else if (this.spoken) {
      this.quiet++
    } else if (this.size === leading * block) {
      this.samples.copyWithin(0, block, this.size)
      this.size -= block
    }
    this.samples.set(input, this.size)
    this.size += input.length
    const clip = this.quiet >= tail ? this.flush() : undefined
    return { speech, clip, full: this.size >= this.samples.length }
  }

  flush() {
    // Ignore an isolated click. Retain two blocks of trailing quiet.
    const end = this.size - Math.max(0, this.quiet - 2) * block
    const clip = this.spoken >= 2 ? this.samples.slice(0, end) : undefined
    this.size = this.quiet = this.spoken = 0
    return clip
  }
}

// Match ScreenListen's trimming of edge punctuation produced by dictation.
export const spokenItem = (text: string) => text.replace(/^[\s.,!?;]+|[\s.,!?;]+$/gu, '')
