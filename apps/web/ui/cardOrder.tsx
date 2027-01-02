import { useLayoutEffect, useRef, useState, type PointerEvent } from 'react'
import { ArrowDown, ArrowUp, GripHorizontal } from 'lucide-react'
import { IconButton } from './toolbar'

// Keep DOM order, focus and the board draft stable until release. Measure
// once in screen coordinates, including any scale on the simulated device.
function lift(handle: HTMLButtonElement, start: number, finish: (shift: number) => void) {
  const list = handle.closest('.cardOrder')!
  const pane = list.closest<HTMLElement>('.sheetBody, .scroll')!
  const rows = Array.from(list.querySelectorAll<HTMLElement>('.cardPosition'))
  const from = rows.findIndex((row) => row.contains(handle))
  const rects = rows.map((row) => row.getBoundingClientRect())
  const row = rows[from],
    box = rects[from]
  const scale = box.height / row.offsetHeight || 1
  const bounds = pane.getBoundingClientRect()
  const initialScroll = pane.scrollTop
  // Stop at the cards. Continuing into the presets or help text leaves
  // the pointer scrolling a sheet even after it reached the destination.
  const top = initialScroll + (rects[0].top - bounds.top) / scale
  const bottom = initialScroll + (rects.at(-1)!.bottom - bounds.bottom) / scale
  let y = start,
    target = from,
    frame = 0,
    moved = false
  function draw() {
    const delta = y - start + (pane.scrollTop - initialScroll) * scale
    const offset = Math.max(rects[0].top - box.top, Math.min(rects.at(-1)!.bottom - box.bottom, delta))
    target = from
    // Rows have different heights. Move a neighbour out of the way when
    // the lifted edge passes its midpoint, not by a fixed number of pixels.
    while (
      target + 1 < rows.length &&
      box.bottom + offset > rects[target + 1].top + rects[target + 1].height / 2
    )
      target++
    while (
      offset < 0 &&
      target > 0 &&
      box.top + offset < rects[target - 1].top + rects[target - 1].height / 2
    )
      target--
    rows.forEach((node, i) => {
      const distance =
        i === from
          ? offset
          : i > from && i <= target
            ? -box.height
            : i < from && i >= target
              ? box.height
              : 0
      node.style.translate = '0 ' + distance / scale + 'px'
    })
  }
  function scroll() {
    const edge = Math.min(48 * scale, bounds.height / 5)
    const speed = Math.max(0, y - bounds.bottom + edge) - Math.max(0, bounds.top + edge - y)
    const old = pane.scrollTop
    const step = Math.max(-12, Math.min(12, speed / (4 * scale)))
    if (step < 0 && old > top) pane.scrollTop = Math.max(top, old + step)
    if (step > 0 && old < bottom) pane.scrollTop = Math.min(bottom, old + step)
    if (pane.scrollTop !== old) draw()
    frame = requestAnimationFrame(scroll)
  }
  function update(clientY: number) {
    y = clientY
    if (!moved && Math.abs(y - start) < 5) return
    if (!moved) {
      moved = true
      row.dataset.lifted = 'true'
      frame = requestAnimationFrame(scroll)
    }
    draw()
  }
  function end(drop = false) {
    cancelAnimationFrame(frame)
    delete row.dataset.lifted
    rows.forEach((node) => node.style.removeProperty('translate'))
    if (!drop && moved) pane.scrollTop = initialScroll
    if (moved) finish(drop ? target - from : 0)
  }
  return { update, end }
}

export function CardOrder({
  name,
  index,
  count,
  move,
  arrows,
}: {
  name: string
  index: number
  count: number
  move: (by: number) => void
  arrows: boolean
}) {
  const button = useRef<HTMLButtonElement>(null)
  const drag = useRef<(ReturnType<typeof lift> & { id: number }) | null>(null)
  const ignoreClick = useRef(false)
  const stepsRef = useRef<HTMLDivElement>(null)
  const refocus = useRef(0)
  const [show, expand] = useState(false)
  function place(shift: number) {
    if (shift && index + shift >= 0 && index + shift < count) {
      refocus.current = shift
      expand(false)
      move(shift)
    }
  }
  function cancel(e?: PointerEvent) {
    if (!drag.current || (e && e.pointerId !== drag.current.id)) return
    drag.current.end()
    drag.current = null
  }
  useLayoutEffect(() => {
    if (!refocus.current) return
    // At the edge the button that just moved the card is disabled.
    // Keep the other direction reachable without a new trip through Tab.
    const steps = stepsRef.current?.querySelectorAll('button:enabled')
    const next = button.current ?? steps?.[refocus.current > 0 ? steps.length - 1 : 0]
    refocus.current = 0
    if (next instanceof HTMLButtonElement) {
      next.focus({ preventScroll: true })
      next.scrollIntoView({ block: 'nearest' })
    }
  }, [index])
  useLayoutEffect(() => () => cancel(), [arrows])
  const steps = (
    <>
      <IconButton
        icon={ArrowUp}
        label={'Move ' + name + ' up'}
        disabled={!index}
        onClick={() => place(-1)}
      />
      <IconButton
        icon={ArrowDown}
        label={'Move ' + name + ' down'}
        disabled={index === count - 1}
        onClick={() => place(1)}
      />
    </>
  )
  if (arrows)
    return (
      <div ref={stepsRef} className="line">
        {steps}
      </div>
    )
  return (
    <div className="orderActions">
      <button
        type="button"
        className="icon orderGrip"
        ref={button}
        aria-label={'Move ' + name}
        title="Drag to move, or tap for arrows"
        aria-expanded={show}
        aria-keyshortcuts="ArrowUp ArrowDown Home End"
        onContextMenu={(e) => e.preventDefault()}
        onClick={(e) => {
          if (!ignoreClick.current || !e.detail) expand(!show)
          ignoreClick.current = false
        }}
        onKeyDown={(e) => {
          if (e.key === 'Escape' && (drag.current || show)) {
            e.preventDefault()
            cancel()
            expand(false)
            return
          }
          if (e.altKey || e.ctrlKey || e.metaKey || e.shiftKey || drag.current) return
          const shifts: Record<string, number> = {
            Home: -index,
            End: count - 1 - index,
            ArrowUp: -1,
            ArrowDown: 1,
          }
          if (Object.hasOwn(shifts, e.key)) {
            e.preventDefault()
            place(shifts[e.key])
          }
        }}
        onPointerDown={(e) => {
          if (e.button !== 0 || !e.isPrimary || drag.current) return
          ignoreClick.current = false
          e.currentTarget.focus({ preventScroll: true })
          e.currentTarget.setPointerCapture(e.pointerId)
          const reset = () => cancel()
          window.addEventListener('resize', reset)
          window.addEventListener('blur', reset)
          const moving = lift(e.currentTarget, e.clientY, (shift) => {
            ignoreClick.current = true
            place(shift)
          })
          drag.current = {
            id: e.pointerId,
            update: moving.update,
            end(drop) {
              window.removeEventListener('resize', reset)
              window.removeEventListener('blur', reset)
              moving.end(drop)
            },
          }
        }}
        onPointerMove={(e) => {
          if (drag.current?.id === e.pointerId) drag.current.update(e.clientY)
        }}
        onPointerUp={(e) => {
          if (drag.current?.id !== e.pointerId) return
          drag.current.update(e.clientY)
          drag.current.end(true)
          drag.current = null
          // A quick tap after dragging can deliver a full pointer sequence
          // without a compatibility click. Handle that release exactly once.
          if (e.pointerType === 'touch' && !ignoreClick.current) {
            ignoreClick.current = true
            expand(!show)
          }
        }}
        onPointerCancel={cancel}
        onLostPointerCapture={cancel}
        onTouchEnd={(e) => {
          // The release already handled the gesture. A compatibility click
          // can land on a newly revealed arrow instead of this handle.
          if (ignoreClick.current && e.cancelable) e.preventDefault()
        }}
      >
        <GripHorizontal />
      </button>
      {show && <div className="line">{steps}</div>}
    </div>
  )
}
