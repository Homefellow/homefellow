// The MediaStream source is never connected to an audible output. Batch the
// input so the main thread gets 10 updates per second at 16 kHz.
class Microphone extends AudioWorkletProcessor {
  buffer = new Float32Array(1600)
  offset = 0
  process(inputs) {
    for (const sample of inputs[0][0] || []) {
      this.buffer[this.offset++] = sample
      if (this.offset === this.buffer.length) {
        this.port.postMessage(this.buffer, [this.buffer.buffer])
        this.buffer = new Float32Array(1600)
        this.offset = 0
      }
    }
    return true
  }
}
registerProcessor('microphone', Microphone)
