import { useLayoutEffect, useRef, useState } from 'react'

function currentPane() {
  const pane = document.fullscreenElement
  if (pane instanceof HTMLElement && pane.matches('.pane[data-device]')) return pane
}

// A side-by-side preview can include a personal phone. Only the selected
// frame enters the browser's top layer and gets the full display size.
export function useFullPane() {
  const [size, set] = useState<{ index: number; width: number; height: number }>()
  useLayoutEffect(() => {
    let observer: ResizeObserver | undefined
    const changed = () => {
      observer?.disconnect()
      const pane = currentPane()
      if (!pane) {
        set(undefined)
        return
      }
      const measure = () => {
        if (currentPane() === pane)
          set({ index: Number(pane.dataset.device), width: pane.clientWidth, height: pane.clientHeight })
      }
      measure()
      observer = new ResizeObserver(measure)
      observer.observe(pane)
    }
    changed()
    document.addEventListener('fullscreenchange', changed)
    return () => {
      observer?.disconnect()
      document.removeEventListener('fullscreenchange', changed)
    }
  }, [])
  return size
}

export function DisplayOptions() {
  const ref = useRef<HTMLDivElement>(null)
  const supported =
    !!document.fullscreenEnabled && typeof HTMLElement.prototype.requestFullscreen === 'function'
  const [full, show] = useState(!!currentPane())
  const [pending, set] = useState(false)
  const [error, fail] = useState(false)
  useLayoutEffect(() => {
    const changed = () => show(!!currentPane())
    document.addEventListener('fullscreenchange', changed)
    return () => document.removeEventListener('fullscreenchange', changed)
  }, [])
  async function toggle() {
    const frame = ref.current?.closest<HTMLElement>('.pane')
    if (!frame || pending) return
    set(true)
    fail(false)
    try {
      if (frame === document.fullscreenElement) await document.exitFullscreen()
      else await frame.requestFullscreen({ navigationUI: 'hide' })
    } catch {
      fail(true)
    } finally {
      set(false)
    }
  }
  return (
    <>
      <div className="guideRow line" ref={ref}>
        <div className="grow">
          Fill the display
          <small role="status">
            {error
              ? 'The browser declined. Use its display controls or try again.'
              : !supported
                ? 'Use the browser’s full screen controls where available.'
                : full
                  ? 'Hold the clock to return here, or use the browser’s exit control.'
                  : 'Hide the preview controls while this tablet is on display.'}
          </small>
        </div>
        {supported && (
          <button type="button" className="chip" disabled={pending} onClick={toggle}>
            {full ? 'Exit full screen' : 'Full screen'}
          </button>
        )}
      </div>
      <details className="guideRow pinHelp">
        <summary>Keep the tablet in one app</summary>
        <p>
          Full screen can be closed. Guided Access and App pinning lock the browser. Other tabs and
          websites may still be available.
        </p>
        <h2>On iPad</h2>
        <ol>
          <li>
            Go to Settings → Accessibility → Guided Access. Turn it on and set a passcode for grown-ups.
          </li>
          <li>In Guided Access, set Display Auto-Lock to Never.</li>
          <li>
            Return here, press the top or Home button three times and tap Start. To leave, press it three
            times and enter the passcode.
          </li>
        </ol>
        <h2>On Android</h2>
        <ol>
          <li>In Security settings, turn on App pinning. Require the tablet PIN to unpin.</li>
          <li>Open recent apps, tap the browser icon and choose Pin.</li>
          <li>To leave, swipe up and hold or hold Back and Recents together, then enter the PIN.</li>
        </ol>
      </details>
    </>
  )
}
