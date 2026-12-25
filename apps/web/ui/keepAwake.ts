import { useEffect, useState } from 'react'

type Status = 'off' | 'starting' | 'on' | 'denied' | 'lost' | 'unsupported'

// Only follow a deliberate request on this display. Browser visibility and
// power policy remain in charge. Switching devices ends the request.
export function useKeepAwake(active: boolean) {
  const supported = !!navigator.wakeLock?.request
  const [wanted, set] = useState(false)
  const [status, report] = useState<Status>(supported ? 'off' : 'unsupported')
  useEffect(() => {
    if (!active) {
      set(false)
      if (supported) report('off')
      return
    }
    if (!wanted) return
    let lock: WakeLockSentinel | undefined
    let ticket = 0
    function release() {
      ticket++
      const previous = lock
      lock = undefined
      void previous?.release().catch(() => {})
    }
    async function visible() {
      release()
      if (document.visibilityState !== 'visible') return
      const request = ticket
      report('starting')
      try {
        const next = await navigator.wakeLock.request('screen')
        if (request !== ticket) {
          void next.release().catch(() => {})
          return
        }
        lock = next
        const released = () => {
          if (lock !== next) return
          lock = undefined
          if (document.visibilityState === 'visible') {
            report('lost')
            set(false)
          }
        }
        next.addEventListener('release', released, { once: true })
        if (next.released) released()
        else report('on')
      } catch {
        if (request === ticket) {
          report('denied')
          set(false)
        }
      }
    }
    void visible()
    document.addEventListener('visibilitychange', visible)
    return () => {
      document.removeEventListener('visibilitychange', visible)
      release()
    }
  }, [active, wanted, supported])
  return {
    status,
    wanted,
    set: (value: boolean) => {
      if (!value) report('off')
      set(value)
    },
  }
}

export const wakeNote: Record<Status, string> = {
  off: 'Only while this tab and the Family Screen are visible.',
  on: 'Keeping this display awake. Your device can override this to save power.',
  starting: 'Asking the browser to stay awake…',
  denied: 'The browser declined. Check battery saver and display settings.',
  lost: 'Your device released the screen. Turn this on to try again.',
  unsupported: 'Use your device’s display settings. This browser can’t keep the screen awake.',
}
