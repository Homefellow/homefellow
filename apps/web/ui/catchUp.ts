// This worker has its own copy of the saved WASI files. It never opens
// IndexedDB. The active tab decides whether the result is still current.
import { open } from './client'

import { catchUp } from './contracts/storage'

self.onmessage = async ({ data }: MessageEvent<unknown>) => {
  try {
    if (!catchUp(data)) throw Error('Invalid device request.')
    const core = await open(data.image, data.module, data.at)
    const report = core.call('sync')
    const image = core.snapshot()
    self.postMessage(
      { round: data.round, report, image },
      { transfer: image.files.map(([, bytes]) => bytes.buffer) },
    )
  } catch {
    self.postMessage({ failed: true })
  }
}
