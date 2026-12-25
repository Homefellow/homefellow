import { readerImage } from '../photoProof'
import { scanLines, type Reading, type ScanKind } from './types'

// A single user gesture starts a session. The same worker can read multiple
// frames in a live view. Never queue additional frames while it is busy.
export function scanner(kind: ScanKind, signal: AbortSignal) {
  let worker: Worker | undefined
  signal.addEventListener('abort', () => worker?.terminate(), { once: true })
  return async (source: File | HTMLVideoElement): Promise<Reading> => {
    signal.throwIfAborted()
    const { photo, imageBytes } = await readerImage(source, signal, kind === 'label')
    signal.throwIfAborted()
    worker ??= new Worker('/reader/worker.js')
    const current = worker
    const lines = await new Promise<string[]>((resolve, reject) => {
      const interrupt = () => reject(Error('Interrupted scan'))
      const timer = setTimeout(cancel, 20000)
      const finish = () => {
        clearTimeout(timer)
        signal.removeEventListener('abort', cancel)
        current.onmessage = current.onmessageerror = current.onerror = null
      }
      function cancel() {
        finish()
        current.terminate()
        if (worker === current) worker = undefined
        interrupt()
      }
      signal.addEventListener('abort', cancel, { once: true })
      current.onerror = (event) => {
        event.preventDefault()
        cancel()
      }
      current.onmessageerror = cancel
      current.onmessage = ({ data }: MessageEvent<unknown>) => {
        if (!scanLines(kind, data)) return cancel()
        finish()
        resolve(data)
      }
      try {
        current.postMessage({ kind, image: imageBytes }, [imageBytes.buffer])
      } catch {
        cancel()
      }
    })
    return { photo, lines }
  }
}

export async function camera(video: HTMLVideoElement, signal: AbortSignal, device?: string) {
  const stream = await navigator.mediaDevices.getUserMedia({
    video: {
      ...(device ? { deviceId: { exact: device } } : { facingMode: { ideal: 'environment' } }),
      width: { ideal: 1600 },
    },
    audio: false,
  })
  function close() {
    signal.removeEventListener('abort', close)
    for (const track of stream.getTracks()) track.stop()
    if (video.srcObject === stream) video.srcObject = null
  }
  if (signal.aborted) {
    close()
    signal.throwIfAborted()
  }
  signal.addEventListener('abort', close, { once: true })
  video.muted = true
  video.srcObject = stream
  await video.play()
  signal.throwIfAborted()
  return { stream, close }
}
