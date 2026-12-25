import { useEffect, useLayoutEffect, useRef, useState, useImperativeHandle, type Ref } from 'react'
import { Camera, Image as Picture } from 'lucide-react'
import { SwitchCamera } from './SwitchCamera'
import { camera, scanner } from './scan'
import type { Reading, ScanKind } from './types'

const actions = {
  vin: ['Scan the VIN', 'Choose a photo of the VIN', 'Point at the printed VIN or its barcode.'],
  label: [
    'Take a photo of the label',
    'Choose a photo of the label',
    'Fit the model and serial numbers into the picture.',
  ],
  invite: ['Scan with camera', 'Scan the code', 'Point at the demo invitation.'],
  pair: ['Scan with camera', 'Choose a photo of the pairing code', 'Point at the demo pairing code.'],
}

type Phase = 'starting' | 'live' | 'reading'
export function Reader({
  kind,
  found,
  active = true,
  cameraRef,
  savedMatrix,
  reading,
}: {
  kind: ScanKind
  found: (value: Reading) => void
  active?: boolean
  cameraRef?: Ref<() => void>
  savedMatrix?: (file: File) => Promise<string>
  reading?: (busy: boolean) => void
}) {
  const [phase, setPhase] = useState<Phase>()
  const [error, fail] = useState('')
  const input = useRef<HTMLInputElement>(null)
  const video = useRef<HTMLVideoElement>(null)
  const current = useRef<AbortController>(null)
  const take = useRef<() => void>(null)
  const [shoot, choose, hint] = actions[kind]
  function stop(message = '') {
    current.current?.abort()
    current.current = null
    take.current = null
    setPhase(undefined)
    reading?.(false)
    fail(message)
  }
  useEffect(() => {
    if (!active) stop()
    const hide = () => {
      if (document.hidden) stop()
    }
    const leave = () => stop()
    window.addEventListener('pagehide', leave)
    document.addEventListener('visibilitychange', hide)
    return () => {
      window.removeEventListener('pagehide', leave)
      document.removeEventListener('visibilitychange', hide)
      current.current?.abort()
    }
  }, [active])
  // A long form can push the preview below its scroll port as it replaces
  // the camera button. WebKit waits for a visible video before delivering
  // frames. Reveal it before play, then include the shutter once ready.
  useLayoutEffect(() => {
    if (phase !== 'starting' && phase !== 'live') return
    const preview = video.current!
    if (phase === 'starting') preview.focus({ preventScroll: true })
    preview.parentElement?.scrollIntoView({ block: 'center', inline: 'nearest' })
  }, [phase])
  useImperativeHandle(cameraRef, () => () => {
    void start()
  })
  async function start(file?: File, device?: string) {
    if (!active || current.current) return
    const session = new AbortController()
    current.current = session
    const signal = session.signal
    reading?.(true)
    const read = scanner(kind, signal)
    const preview = video.current!
    let timer: number | undefined
    const idle = window.setTimeout(() => stop('The scan stopped. Try again when you’re ready.'), 60000)
    signal.addEventListener(
      'abort',
      () => {
        clearTimeout(idle)
        clearTimeout(timer)
      },
      { once: true },
    )
    fail('')
    const readFrame = async () => {
      try {
        // A saved invitation in the app’s exact format works without
        // loading the decoder. For other pictures look for a QR code.
        const matrix = file && savedMatrix ? await savedMatrix(file).catch(() => undefined) : undefined
        if (signal.aborted) return
        const result = matrix ? { matrix, lines: [] } : await read(file || preview)
        if (signal.aborted) return
        if (matrix || result.lines.length || kind === 'label') {
          stop()
          found(result)
        } else if (file) {
          stop(
            kind === 'vin'
              ? 'No valid VIN found. Check the photo or type it in.'
              : 'No code found. Try a clearer photo.',
          )
        } else timer = window.setTimeout(readFrame, 300)
      } catch {
        if (!signal.aborted)
          stop(
            kind === 'invite'
              ? 'Choose the saved PNG or a clear photo of the demo invitation.'
              : 'Couldn’t read the photo. Choose another or enter the details by hand.',
          )
      }
    }
    if (file) {
      setPhase('reading')
      await readFrame()
      return
    }
    setPhase('starting')
    try {
      const { stream, close } = await camera(preview, signal, device)
      if (signal.aborted) return
      for (const track of stream.getTracks()) {
        track.addEventListener('ended', () => stop('Camera stopped. You can choose a photo instead.'), {
          once: true,
          signal,
        })
      }
      setPhase('live')
      if (kind === 'label')
        take.current = () => {
          if (!take.current) return
          take.current = null
          setPhase('reading')
          void readFrame()
          close()
        }
      else await readFrame()
    } catch {
      if (!signal.aborted)
        stop(
          kind === 'vin'
            ? 'Camera unavailable. Type the VIN or choose a photo.'
            : 'Camera unavailable. Check your permission or choose a photo.',
        )
    }
  }
  return (
    <section className="localReader stack smallGap">
      <video
        ref={video}
        muted
        playsInline
        tabIndex={-1}
        aria-label="Camera preview"
        hidden={phase !== 'live' && phase !== 'starting'}
      />
      {phase === 'live' && (
        <SwitchCamera
          preview={video.current}
          select={(device) => {
            stop()
            void start(undefined, device)
          }}
        />
      )}
      <input
        type="file"
        hidden
        ref={input}
        accept="image/*"
        onChange={(e) => {
          const file = e.currentTarget.files?.[0]
          e.currentTarget.value = ''
          if (file) void start(file)
        }}
      />
      {!phase ? (
        <div className="wrap">
          {typeof navigator.mediaDevices?.getUserMedia === 'function' && (
            <button type="button" className="soft" disabled={!active} onClick={() => void start()}>
              <Camera />
              {shoot}
            </button>
          )}
          <button
            type="button"
            className="soft"
            disabled={!active}
            onClick={() => input.current?.click()}
          >
            <Picture />
            {choose}
          </button>
        </div>
      ) : (
        <>
          <small role="status">
            {phase === 'live'
              ? hint
              : phase === 'starting'
                ? 'Waiting for the camera…'
                : 'Reading the photo…'}
          </small>
          {phase === 'live' && kind === 'label' && (
            <button className="solid" type="button" onClick={() => take.current?.()}>
              Use photo
            </button>
          )}
          <button type="button" className="chip" onClick={() => stop()}>
            Stop scanning
          </button>
        </>
      )}
      {error && <small role="alert">{error}</small>}
    </section>
  )
}
