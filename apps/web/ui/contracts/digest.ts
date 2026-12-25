// A missing or malformed worker response is an interrupted check. Only an
// actual hash can say a saved file differs from the expected release.
import * as d from '../decode'

const message = d.shape({
  digest: d.optional(d.revision),
  progress: d.optional(d.refine(d.natural, (v) => v <= 100)),
})
export function digestMessage(value: unknown): value is d.Checked<typeof message> {
  return (
    message(value) &&
    !('error' in value) &&
    (value.digest === undefined) !== (value.progress === undefined)
  )
}
export async function fileDigest(
  url: URL,
  file: Blob,
  signal: AbortSignal,
  progress?: (n: number) => void,
) {
  signal.throwIfAborted()
  const worker = new Worker(url, { type: 'module' })
  let stop: () => void = () => {}
  try {
    return await new Promise<string>((resolve, reject) => {
      stop = () => reject(new DOMException('Stopped', 'AbortError'))
      signal.addEventListener('abort', stop, { once: true })
      const failed = () => reject(Error('The local file could not be checked.'))
      let previous = 0
      worker.onmessage = ({ data }: MessageEvent<unknown>) => {
        if (!digestMessage(data)) return failed()
        if (data.digest !== undefined) return resolve(data.digest)
        if (data.progress === undefined || data.progress < previous) return failed()
        previous = data.progress
        progress?.(previous)
      }
      worker.onerror = worker.onmessageerror = failed
      worker.postMessage(file)
    })
  } finally {
    worker.terminate()
    signal.removeEventListener('abort', stop)
  }
}
