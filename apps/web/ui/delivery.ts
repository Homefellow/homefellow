import { open, type Core } from './client'
import { compileCore } from './core'

import { delivered } from './contracts/storage'
import type { Checked } from './decode'

// Transfer only copies of the in-memory files. Keep the live device
// sessions on the page available for reading and as a fallback.
export async function deliver(source: Core, clock: () => number, signal: AbortSignal) {
  const id = crypto.randomUUID()
  const image = source.snapshot()
  const devices = Array.from({ length: image.count }, (_, i) => source.call('status', {}, i).device)
  const module = await compileCore()
  if (signal.aborted) return
  const worker = new Worker('/catchUp.js', { type: 'module' })
  try {
    const round = await new Promise<Checked<typeof delivered> | undefined>((resolve) => {
      signal.addEventListener('abort', () => resolve(undefined), { once: true })
      worker.onerror = (event) => {
        event.preventDefault()
        resolve(undefined)
      }
      worker.onmessageerror = () => resolve(undefined)
      worker.onmessage = ({ data }: MessageEvent<unknown>) =>
        resolve(
          delivered(data) && data.round === id && data.image.count === image.count ? data : undefined,
        )
      worker.postMessage(
        { round: id, image, module, at: clock() },
        image.files.map(([, bytes]) => bytes.buffer),
      )
    })
    if (!round || signal.aborted) return
    const core = await open(round.image, module, clock)
    // Sync can change a role, person or access. It cannot swap local
    // devices or their positions. Keep the original live copy on mismatch.
    if (signal.aborted || devices.some((device, i) => core.call('status', {}, i).device !== device))
      return
    return { core, report: round.report }
  } finally {
    worker.terminate()
  }
}
