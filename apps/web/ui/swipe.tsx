import { useEffect, useLayoutEffect, useRef, useState, type ReactNode, type RefObject } from 'react'
import { Pencil, Trash2, RefreshCw } from 'lucide-react'

// A downward drag at the top of an iPhone or iPad list requests one
// foreground round. Keep native scrolling, pinch and leading-edge Back
// until one finger has committed to a downward pull.
export function PullToRefresh({
  page,
  route,
  refresh,
}: {
  page: RefObject<HTMLDivElement | null>
  route: object
  refresh: () => void
}) {
  const action = useRef(refresh)
  const [prompt, set] = useState<'pull' | 'release'>()
  useLayoutEffect(() => {
    action.current = refresh
  })
  useLayoutEffect(() => {
    if (!page.current) return
    const surface = page.current
    let start: Touch | undefined
    let ready = false
    let scale = 1
    const cancel = () => {
      start = undefined
      ready = false
      set(undefined)
    }
    function begin(e: TouchEvent) {
      cancel()
      if (
        e.touches.length !== 1 ||
        !(e.target instanceof Element) ||
        e.target.closest('input,textarea,select,[contenteditable], [role="slider"]')
      )
        return
      // A split view may have its own scrolling directory or detail.
      for (let el: Element | null = e.target; el; el = el.parentElement) {
        if (el.scrollTop > 0) return
        if (el === surface) break
      }
      scale = surface.getBoundingClientRect().width / surface.offsetWidth || 1
      start = e.touches[0]
    }
    function move(e: TouchEvent) {
      if (!start) return
      const point = e.touches[0]
      if (
        e.touches.length !== 1 ||
        point.identifier !== start.identifier ||
        !e.cancelable ||
        e.defaultPrevented
      )
        return cancel()
      const dx = Math.abs(point.clientX - start.clientX) / scale
      const dy = (point.clientY - start.clientY) / scale
      if (Math.max(dx, Math.abs(dy)) < 7) {
        ready = false
        set(undefined)
        return
      }
      if (dy <= dx || surface.scrollTop > 0) return cancel()
      e.preventDefault()
      ready = dy >= 76
      set(ready ? 'release' : 'pull')
    }
    function finish(e: TouchEvent) {
      const trigger =
        start && ready && !e.touches.length && e.changedTouches[0]?.identifier === start.identifier
      cancel()
      if (trigger) {
        if (e.cancelable) e.preventDefault()
        action.current()
      }
    }
    surface.addEventListener('touchstart', begin, { passive: true })
    surface.addEventListener('touchmove', move, { passive: false })
    surface.addEventListener('touchend', finish, { passive: false })
    surface.addEventListener('touchcancel', cancel)
    return () => {
      surface.removeEventListener('touchstart', begin)
      surface.removeEventListener('touchmove', move)
      surface.removeEventListener('touchend', finish)
      surface.removeEventListener('touchcancel', cancel)
    }
  }, [page, route])
  return prompt ? (
    <small className="pullSync line" role="status">
      <RefreshCw aria-hidden />
      {prompt === 'release' ? 'Release to sync' : 'Pull down to sync'}
    </small>
  ) : null
}

// Keep a scroll gesture native until a horizontal drag has clearly won.
// The same actions are reachable from the row's ordinary menu.
export function SwipeRemove({
  children,
  name,
  remove,
  edit,
  revealed = false,
}: {
  children: ReactNode
  name: string
  remove: () => void
  edit?: () => void
  revealed?: boolean
}) {
  const width = edit ? 166 : 88
  const host = useRef<HTMLDivElement>(null)
  const [open, show] = useState(revealed)
  const [offset, drag] = useState<number>()
  const gesture = useRef<{ id: number; x: number; y: number; delta?: number }>(undefined)
  const swallow = useRef(false)
  useEffect(() => {
    if (!open) return
    const row = host.current
    const viewport = row?.closest('.viewport')
    const observer = new ResizeObserver(() => {
      if (row?.closest('.viewport[data-text] .shopping') && !row.closest('[inert]'))
        row
          .querySelector('.swipeRemove')
          ?.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: 'instant' })
    })
    if (row && viewport) {
      observer.observe(row)
      observer.observe(viewport)
    }
    const dismiss = (e: Event) => {
      // The preview focuses the device on the first touch. Closing on
      // pointer-down (or that focus) could move another row under the tap.
      const target = e.target
      if (!(target instanceof Element) || row?.contains(target)) return
      if (e.type === 'focusin' && (target.contains(row) || !target.matches(':focus-visible'))) return
      show(false)
    }
    document.addEventListener('click', dismiss, true)
    document.addEventListener('focusin', dismiss, true)
    return () => {
      observer.disconnect()
      document.removeEventListener('click', dismiss, true)
      document.removeEventListener('focusin', dismiss, true)
    }
  }, [open])
  function end(cancel = false) {
    const delta = gesture.current?.delta
    if (!cancel && delta !== undefined) show(delta < -width / 2)
    gesture.current = undefined
    drag(undefined)
  }
  return (
    <div
      className="swipeRow"
      ref={host}
      onKeyDown={(e) => {
        if (e.key === 'Escape' && open) {
          e.preventDefault()
          e.stopPropagation()
          show(false)
        }
      }}
    >
      {(open || offset !== undefined) && (
        <>
          {edit && (
            <button
              type="button"
              className="swipeRemove swipeEdit"
              aria-label={'Edit ' + name}
              onClick={edit}
            >
              <Pencil />
              Edit
            </button>
          )}
          <button type="button" className="swipeRemove" aria-label={'Remove ' + name} onClick={remove}>
            <Trash2 />
            Remove
          </button>
        </>
      )}
      <div
        className="swipeFace"
        data-moving={offset !== undefined}
        style={
          { '--reveal': Math.max(0, -(offset ?? (open ? -width : 0))) + 'px' } as React.CSSProperties
        }
        onPointerDown={(e) => {
          if (e.button !== 0 || !e.isPrimary) return
          gesture.current = { id: e.pointerId, x: e.clientX, y: e.clientY }
          swallow.current = false
        }}
        onPointerMove={(e) => {
          const point = gesture.current
          if (!point || point.id !== e.pointerId) return
          const delta = e.clientX - point.x
          if (point.delta === undefined) {
            if (Math.abs(delta) < 8 && Math.abs(e.clientY - point.y) < 8) return
            if (Math.abs(e.clientY - point.y) > Math.abs(delta) || (delta > 0 && !open)) {
              end(true)
              return
            }
            e.currentTarget.setPointerCapture(e.pointerId)
            swallow.current = true
          }
          const scale = e.currentTarget.getBoundingClientRect().width / e.currentTarget.offsetWidth
          point.delta = Math.max(-width, Math.min(0, (open ? -width : 0) + delta / scale))
          drag(point.delta)
        }}
        onPointerCancel={() => end(true)}
        onPointerUp={() => end()}
        onClickCapture={(e) => {
          if ((swallow.current || open) && e.detail !== 0) {
            e.preventDefault()
            e.stopPropagation()
            if (!swallow.current) show(false)
            swallow.current = false
          }
        }}
      >
        {children}
      </div>
    </div>
  )
}

const edgeWidth = 20
// Week, Month and a pushed Day use the release's 60 point threshold
// and 2:1 direction test. Scale the drag back to the device's own pixels.
export function useCalendarPaging(active: boolean, move: (amount: number) => void) {
  const press = useRef<{ pointer: number; x: number; y: number } | undefined>(undefined)
  const swiped = useRef(false)
  return {
    onPointerDown: (e: React.PointerEvent<HTMLDivElement>) => {
      swiped.current = false
      if (
        !active ||
        !e.isPrimary ||
        e.button !== 0 ||
        (e.target as Element).closest('.calTools,.calTitle,.filters,.todoRow,input,select,textarea')
      ) {
        press.current = undefined
        return
      }
      press.current = { pointer: e.pointerId, x: e.clientX, y: e.clientY }
    },
    onPointerCancel: () => {
      press.current = undefined
    },
    onPointerUp: (e: React.PointerEvent<HTMLDivElement>) => {
      const p = press.current
      press.current = undefined
      if (!p || p.pointer !== e.pointerId) return
      const dx = e.clientX - p.x,
        dy = e.clientY - p.y
      const scale = e.currentTarget.getBoundingClientRect().width / e.currentTarget.offsetWidth
      if (Math.abs(dx) <= 60 * scale || Math.abs(dx) <= Math.abs(dy) * 2) return
      swiped.current = true
      if (e.pointerType === 'touch' && dx > 0) {
        // A rightward swipe from the edge on a phone belongs to Back.
        // Do not move the date as the calendar leaves the screen.
        const page = e.currentTarget.closest<HTMLElement>('.phone .scroll')
        if (page && p.x - page.getBoundingClientRect().left <= edgeWidth * scale) return
      }
      move(dx < 0 ? 1 : -1)
    },
    onClickCapture: (e: React.MouseEvent<HTMLDivElement>) => {
      if (swiped.current && e.detail > 0) {
        swiped.current = false
        e.preventDefault()
        e.stopPropagation()
      }
    },
  }
}

// Deliberate, one-finger edge gestures keep ordinary scrolling, text selection
// and pinch zoom available. Measure from the content beside the iPad sidebar.
export function useNavigationSwipe(action: 'open' | 'close' | 'back' | undefined, invoke: () => void) {
  const host = useRef<HTMLDivElement>(null)
  const callback = useRef(invoke)
  useLayoutEffect(() => {
    callback.current = invoke
  })
  useLayoutEffect(() => {
    const el = host.current
    if (!el || !action) return
    const closing = action === 'close'
    const threshold = closing ? 50 : action === 'open' ? 40 : 60
    let start:
      | {
          point: Touch
          scale: number
          surface: HTMLElement
          back: HTMLButtonElement | null
          row: boolean
        }
      | undefined
    function cancel() {
      start?.surface.style.removeProperty('translate')
      start = undefined
    }
    function begin(e: TouchEvent) {
      cancel()
      if (
        e.touches.length !== 1 ||
        !(e.target instanceof Element) ||
        e.target.closest('input,textarea,select,[contenteditable]')
      )
        return
      const surface = e.target.closest<HTMLElement>(closing ? '.drawer .sheet' : '.scroll')
      if (!surface) return
      const box = surface.getBoundingClientRect()
      const scale = box.width / surface.offsetWidth || 1
      const point = e.touches[0]
      if (!closing && point.clientX - box.left > edgeWidth * scale) return
      // An album or contact selected on a wide tablet can fold to a
      // single column. Its Back button reveals the index on this route.
      const back =
        action === 'back' ? surface.querySelector<HTMLButtonElement>('button.back.icon') : null
      if (action === 'back' && !back) return
      start = { point, scale, surface, back, row: closing && !!e.target.closest('.swipeRow') }
    }
    function move(e: TouchEvent) {
      if (!start) return
      const { point, scale, surface } = start
      const touch = e.touches[0]
      if (e.touches.length !== 1 || touch.identifier !== point.identifier || !e.cancelable)
        return cancel()
      const x = (touch.clientX - point.clientX) / scale
      const y = (touch.clientY - point.clientY) / scale
      if (Math.max(Math.abs(x), Math.abs(y)) < 7) return
      if ((closing ? -x : x) <= Math.abs(y)) return cancel()
      e.preventDefault()
      // The row owns a left swipe inside Chats. Consume that horizontal
      // gesture so the browser doesn't treat the next tap as stopping a fling.
      if (start.row) return
      if (action !== 'open' && !matchMedia('(prefers-reduced-motion: reduce)').matches)
        surface.style.translate = x + 'px'
    }
    function finish(e: TouchEvent) {
      if (!start) return
      const { point, scale, back, row } = start
      cancel()
      if (row) return
      const touch = e.changedTouches[0]
      if (e.touches.length || !touch || touch.identifier !== point.identifier) return
      const x = (touch.clientX - point.clientX) * (closing ? -1 : 1)
      if (x <= threshold * scale || x <= Math.abs(touch.clientY - point.clientY)) return
      if (e.cancelable) e.preventDefault()
      if (back) {
        if (back.isConnected && !back.closest('[inert]')) back.click()
      } else callback.current()
    }
    el.addEventListener('touchstart', begin, { passive: true })
    el.addEventListener('touchmove', move, { passive: false })
    el.addEventListener('touchend', finish, { passive: false })
    el.addEventListener('touchcancel', cancel)
    return () => {
      cancel()
      el.removeEventListener('touchstart', begin)
      el.removeEventListener('touchmove', move)
      el.removeEventListener('touchend', finish)
      el.removeEventListener('touchcancel', cancel)
    }
  }, [action])
  return host
}

// iOS doesn't reliably dispatch contextmenu on a held button. Cancel the
// hold as soon as the pointer scrolls or its page is no longer active.
export function useRowMenu<T extends HTMLElement = HTMLButtonElement>(
  enabled: boolean,
  invoke: () => void,
) {
  const hold = useRef<{ x: number; y: number; timer: number } | undefined>(undefined)
  const opened = useRef(false)
  const latest = useRef(invoke)
  useLayoutEffect(() => {
    latest.current = invoke
  })
  function stop() {
    window.clearTimeout(hold.current?.timer)
    hold.current = undefined
  }
  useLayoutEffect(() => {
    if (enabled) opened.current = false
    return stop
  }, [enabled])
  function menu() {
    stop()
    if (!enabled || opened.current) return
    opened.current = true
    latest.current()
  }
  return {
    'aria-keyshortcuts': enabled ? 'Shift+F10' : undefined,
    onPointerDown: (e: React.PointerEvent<T>) => {
      stop()
      if (!enabled || !e.isPrimary || e.button !== 0) return
      opened.current = false
      if (e.pointerType === 'mouse') return
      const { clientX: x, clientY: y } = e
      hold.current = { x, y, timer: window.setTimeout(menu, 550) }
    },
    onPointerMove: (e: React.PointerEvent<T>) => {
      const start = hold.current
      if (start && Math.hypot(e.clientX - start.x, e.clientY - start.y) > 10) stop()
    },
    onPointerUp: stop,
    onPointerCancel: stop,
    onPointerLeave: stop,
    onContextMenu: (e: React.MouseEvent<T>) => {
      if (!enabled) return
      e.preventDefault()
      menu()
    },
    onKeyDown: (e: React.KeyboardEvent<T>) => {
      if (enabled && (e.key === 'ContextMenu' || (e.shiftKey && e.key === 'F10'))) {
        e.preventDefault()
        opened.current = false
        menu()
      }
    },
    onClickCapture: (e: React.MouseEvent<T>) => {
      // A long press can still synthesize a click after showing the menu.
      if (opened.current && e.detail) {
        e.preventDefault()
        e.stopPropagation()
      }
    },
  }
}
