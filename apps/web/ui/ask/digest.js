// Hash a stream in a separate worker to avoid loading a second 1.3 GB copy.
import { sha256 } from '@noble/hashes/sha2.js'
self.onmessage = async ({ data: file }) => {
  try {
    if (!(file instanceof Blob) || !file.size) throw Error()
    const hash = sha256.create()
    const stream = file.stream().getReader()
    let total = 0,
      percent = 0
    for (;;) {
      const { done, value } = await stream.read()
      if (done) break
      hash.update(value)
      total += value.byteLength
      const progress = Math.floor((100 * total) / file.size)
      if (progress > percent) {
        percent = progress
        self.postMessage({ progress })
      }
    }
    if (total !== file.size) throw Error()
    self.postMessage({
      digest: Array.from(hash.digest(), (n) => n.toString(16).padStart(2, '0')).join(''),
    })
  } catch {
    self.postMessage({ error: true })
  }
}
