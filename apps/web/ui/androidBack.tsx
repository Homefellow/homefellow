import { useLayoutEffect, useReducer, useRef } from 'react'
import { useDevice } from './deviceContext'
import { usePageState } from './pageState'

// DOM types in the pinned TypeScript predate CloseWatcher. Browsers that
// lack it still have visible Back buttons, Escape and the edge gesture.
type Watcher = EventTarget & { destroy(): void }
type Browser = Window & { CloseWatcher?: new () => Watcher }

export function useCloseRequest(enabled: boolean, back: () => void) {
  const target = useRef(back)
  useLayoutEffect(() => {
    target.current = back
  })
  // Close requests consume one watcher even if Back only revealed a
  // discard prompt inside the current editor. Re-arm after that render.
  const [generation, rearm] = useReducer((n: number) => n + 1, 0)
  useLayoutEffect(() => {
    const Watch = (window as Browser).CloseWatcher
    if (!enabled || !Watch) return
    const watcher = new Watch()
    const close = () => {
      target.current()
      rearm()
    }
    watcher.addEventListener('close', close)
    return () => {
      watcher.removeEventListener('close', close)
      watcher.destroy()
    }
  }, [enabled, generation])
}

// Register once in the focused device. The personal Today search drawer
// has local state and can open without re-rendering the rest of the app.
// At the root, leave the user's browser history alone.
export function AndroidBack({ nested, back }: { nested: boolean; back: () => void }) {
  const d = useDevice()
  const [searching] = usePageState('showSearch', d.route.query != null)
  useCloseRequest(nested || !!d.sheet || (!d.shared && searching), back)
  return null
}
