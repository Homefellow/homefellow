import { useLayoutEffect, useRef, useState } from 'react'
import { Camera } from 'lucide-react'
import { SwitchCamera } from './reader/SwitchCamera'
import { camera } from './reader/scan'
import { readerImage } from './photoProof'

// Capture only the frame the person chose. The same cropper as a file
// selection handles the unsaved image. No barcode or text reader runs.
export function PortraitCamera({
  select,
  close,
}: {
  select: (file: File) => void
  close: (failure?: string) => void
}) {
  const video = useRef<HTMLVideoElement>(null)
  const capture = useRef<() => void>(null)
  const [device, selectCamera] = useState<string>()
  const [ready, allow] = useState(false)
  useLayoutEffect(() => {
    const preview = video.current!
    const session = new AbortController()
    const { signal } = session
    function end(message?: string) {
      if (signal.aborted) return
      session.abort()
      close(message)
    }
    const timeout = window.setTimeout(
      () => end('The camera stopped. Try again when you’re ready.'),
      60000,
    )
    signal.addEventListener(
      'abort',
      () => {
        clearTimeout(timeout)
        capture.current = null
      },
      { once: true },
    )
    document.addEventListener(
      'visibilitychange',
      () => {
        if (document.hidden) end()
      },
      { signal },
    )
    window.addEventListener('pagehide', () => end(), { signal })
    const fail = () => end('Camera unavailable. Check your permission or choose a photo.')
    preview.focus({ preventScroll: true })
    preview.parentElement?.scrollIntoView({ block: 'center' })
    camera(preview, signal, device)
      .then(({ stream, close: release }) => {
        if (signal.aborted) return
        for (const track of stream.getTracks())
          track.addEventListener('ended', fail, { once: true, signal })
        capture.current = async () => {
          if (!capture.current) return
          capture.current = null
          allow(false)
          try {
            const picture = readerImage(preview, signal, false)
            release()
            const { imageBytes } = await picture
            if (signal.aborted) return
            session.abort()
            select(new File([imageBytes], 'Picture.png', { type: 'image/png' }))
          } catch {
            fail()
          }
        }
        allow(true)
      })
      .catch(fail)
    return () => session.abort()
  }, [device])
  return (
    <div role="region" aria-label="Camera" className="localReader portraitCamera stack smallGap">
      <video ref={video} muted playsInline tabIndex={-1} aria-label="Camera preview" />
      {ready && (
        <SwitchCamera
          preview={video.current}
          select={(next) => {
            allow(false)
            selectCamera(next)
          }}
        />
      )}
      <div className="cameraActions">
        <button type="button" className="solid" disabled={!ready} onClick={() => capture.current?.()}>
          <Camera />
          Capture picture
        </button>
        <button type="button" className="soft" onClick={() => close()}>
          Stop camera
        </button>
      </div>
      <small role="status">{ready ? 'Use a fictional example.' : 'Opening the camera…'}</small>
    </div>
  )
}
