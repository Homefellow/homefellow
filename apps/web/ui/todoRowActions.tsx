import {
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type MouseEvent,
  type PointerEvent,
} from 'react'
import { Check, Pencil, SkipForward, Undo2, UserRoundCheck, X } from 'lucide-react'
import { Face } from './faces'
import { Message, Row } from './tableRows'
import { Sheet } from './actionSheet'
import { showsInspector } from './screenPlacement'
import { useDevice } from './deviceContext'
import type { DueTodo } from './todayReading'
import { useRowMenu } from './swipe'
import { findTodo, finishTodo, standingTicks, takeBack } from './todoActions'

export type MarkTask = (by?: string) => boolean | void
const version = (t: DueTodo) =>
  JSON.stringify([
    t.id,
    t.title,
    t.who,
    t.open,
    t.due,
    t.repeats,
    t.repeats_every,
    t.done,
    t.last_done,
    t.stopped,
  ])

// A context menu can stay open while another person checks a recurring
// task. Never apply their old choice to the next occurrence.
export function TodoMenu() {
  const d = useDevice(),
    s = d.sheet!
  const [panel, show] = useState<'options' | 'stop' | 'person'>(s.stop ? 'stop' : 'options')
  const item = findTodo(d, s.id)
  const ticks = item?.due ? standingTicks(item) : []
  if (
    !item?.due ||
    item.gone ||
    (s.completed
      ? s.version !== item.edit_revision || !ticks.length || !ticks.some((t) => t.id === s.tick)
      : s.version !== version(item.due) || s.tick !== ticks[0]?.id || !item.due.open || item.due.done)
  )
    return (
      <Sheet title="To-do">
        <Message>This to-do has changed. Open it again to see what’s next.</Message>
      </Sheet>
    )
  const task = item
  const done = (by?: string) => {
    if (s.mark ? s.mark(by) : finishTodo(d, task.due, { by })) d.close()
  }
  const stop = () => {
    if (d.write('not_needed', { todo: task.id }, 'No longer needed')) d.close()
  }
  if (panel === 'stop')
    return (
      <Sheet
        title="Stop repeating?"
        closeLabel="Cancel"
        close={() => (s.stop ? d.close() : show('options'))}
      >
        <h2>{task.title}</h2>
        <p>Stop future reminders for this to-do and keep its history.</p>
        <button type="button" className="soft danger" onClick={stop}>
          Stop repeating
        </button>
      </Sheet>
    )
  if (panel === 'person')
    return (
      <Sheet title="Done by" close={() => show('options')} back>
        <section className="card">
          {d.family
            .filter((p) => p.entity_type === 'person' && !p.left)
            .map((p) => (
              <Row key={p.id} icon={<Face who={p} />} title={p.name} onClick={() => done(p.id)} />
            ))}
        </section>
      </Sheet>
    )
  return (
    <Sheet title="To-do options">
      <h3>{task.title}</h3>
      <section className="card">
        {s.completed ? (
          <>
            <Row
              title={ticks[0].skipped ? 'Not skipped after all' : 'Not done after all'}
              icon={<Undo2 />}
              onClick={() => {
                if (takeBack(d, item)) d.close()
              }}
            />
            <Row title="Open" onClick={() => d.show('todo', { id: task.id })} />
          </>
        ) : (
          <>
            <Row title="Done" icon={<Check />} arrow={false} onClick={() => done()} />
            <Row title="Done by" icon={<UserRoundCheck />} onClick={() => show('person')} />
            {task.due.repeats && (
              <Row
                title="Skip this time"
                arrow={false}
                icon={<SkipForward />}
                onClick={() => {
                  if (finishTodo(d, task.due, { skip: true })) d.close()
                }}
              />
            )}
            <Row
              title="Not needed"
              arrow={false}
              icon={<X />}
              onClick={() => (task.due.repeats ? show('stop') : stop())}
            />
            <Row title="Edit" icon={<Pencil />} onClick={() => d.show('editTodo', { todo: task })} />
          </>
        )}
      </section>
    </Sheet>
  )
}

export function useTaskMenu(t: DueTodo, held: boolean, mark?: MarkTask) {
  const d = useDevice()
  const enabled =
    d.active && !d.shared && (d.canOpenMenu || showsInspector(d)) && t.open && !t.done && !held
  const open = (stop = false) => {
    const item = d.read('todo', { todo: t.id, today: d.today }).todo
    d.show('todoMenu', { id: t.id, version: version(t), tick: standingTicks(item)[0]?.id, mark, stop })
  }
  const menu = useRowMenu<HTMLDivElement>(enabled, () => open())
  const swipe = enabled && d.layout !== 'mac'
  const root = useRef<HTMLDivElement>(null)
  const pointer = useRef<{ id: number; x: number; y: number; delta?: number } | undefined>(undefined)
  const [reveal, setReveal] = useState(0)
  const [moving, move] = useState<number>()
  const swallowed = useRef(false)
  const trailing = t.repeats ? 180 : 96
  const leading = 80
  const end = () => {
    pointer.current = undefined
    move(undefined)
  }
  useLayoutEffect(() => {
    setReveal(0)
    end()
  }, [swipe, version(t)])
  useLayoutEffect(() => {
    if (!reveal) return
    const row = root.current!
    // Chromium may consume the first click just after a fling even when
    // the tap lands on a stationary action. Handle a single tap here and
    // cancel its compatibility click. Keep dragging and pinch zoom native.
    let tap: { button: HTMLButtonElement; x: number; y: number } | undefined
    const cancel = () => {
      tap = undefined
    }
    const begin = (event: TouchEvent) => {
      cancel()
      const button = (event.target as Element).closest<HTMLButtonElement>('.taskSwipeActions button')
      if (!button || event.touches.length !== 1) return
      const point = event.touches[0]
      tap = { button, x: point.clientX, y: point.clientY }
    }
    const check = (event: TouchEvent) => {
      const point = event.changedTouches[0]
      if (tap && (!point || Math.hypot(point.clientX - tap.x, point.clientY - tap.y) > 10)) cancel()
    }
    const activate = (event: TouchEvent) => {
      check(event)
      if (!event.cancelable || !tap || event.touches.length) return
      const { button } = tap
      cancel()
      const point = event.changedTouches[0]
      if (!button.contains(document.elementFromPoint(point.clientX, point.clientY))) return
      event.preventDefault()
      button.click()
    }
    row.addEventListener('touchstart', begin, { passive: true })
    row.addEventListener('touchmove', check, { passive: true })
    row.addEventListener('touchcancel', cancel)
    row.addEventListener('touchend', activate, { passive: false })
    const dismiss = (e: Event) => {
      if (e.target instanceof Node && !root.current?.contains(e.target)) setReveal(0)
    }
    document.addEventListener('click', dismiss, true)
    return () => {
      row.removeEventListener('touchstart', begin)
      row.removeEventListener('touchmove', check)
      row.removeEventListener('touchcancel', cancel)
      row.removeEventListener('touchend', activate)
      document.removeEventListener('click', dismiss, true)
    }
  }, [reveal])
  const markDone = () => (mark ? mark() : finishTodo(d, t))
  const handlers = {
    ...menu,
    ref: root,
    'data-task-swipe': swipe || undefined,
    'data-sliding': moving !== undefined || undefined,
    onPointerDown: (e: PointerEvent<HTMLDivElement>) => {
      if ((e.target as Element).closest('.taskSwipeActions')) return
      menu.onPointerDown(e)
      if (!e.isPrimary || e.button !== 0) return
      swallowed.current = false
      if (!swipe) return
      const page = e.currentTarget.closest<HTMLElement>('.scroll')
      if (
        page &&
        e.clientX - page.getBoundingClientRect().left <
          (20 * page.getBoundingClientRect().width) / page.offsetWidth
      )
        return
      pointer.current = { id: e.pointerId, x: e.clientX, y: e.clientY }
    },
    onPointerMove: (e: PointerEvent<HTMLDivElement>) => {
      menu.onPointerMove(e)
      const from = pointer.current
      if (!from || !swipe || e.pointerId !== from.id) return
      const dx = e.clientX - from.x,
        dy = e.clientY - from.y
      if (from.delta === undefined) {
        if (Math.abs(dx) < 10 && Math.abs(dy) < 10) return
        if (Math.abs(dx) < Math.abs(dy) * 1.5) return end()
        e.currentTarget.setPointerCapture(e.pointerId)
        swallowed.current = true
      }
      const scale = e.currentTarget.getBoundingClientRect().width / e.currentTarget.offsetWidth
      from.delta = reveal + dx / scale
      move(Math.min(leading, Math.max(-trailing, from.delta)))
    },
    onPointerUp: (e: PointerEvent<HTMLDivElement>) => {
      menu.onPointerUp()
      const from = pointer.current
      if (!from || from.id !== e.pointerId) return
      const delta = from.delta
      end()
      if (!swipe || delta === undefined) return
      if (delta > Math.min(200, e.currentTarget.offsetWidth * 0.65)) {
        setReveal(0)
        markDone()
      } else
        setReveal(delta > leading / 2 ? leading : delta < -Math.min(60, trailing / 2) ? -trailing : 0)
    },
    onPointerCancel: () => {
      menu.onPointerCancel()
      end()
    },
    onClickCapture: (e: MouseEvent<HTMLDivElement>) => {
      menu.onClickCapture(e)
      if ((e.target as Element).closest('.taskSwipeActions')) return
      if (e.detail && (swallowed.current || reveal)) {
        e.stopPropagation()
        e.preventDefault()
        if (!swallowed.current) setReveal(0)
        swallowed.current = false
      }
    },
    onKeyDown: (e: React.KeyboardEvent<HTMLDivElement>) => {
      if (reveal && e.key === 'Escape') {
        e.stopPropagation()
        e.preventDefault()
        setReveal(0)
      } else menu.onKeyDown(e)
    },
  }
  const shift = moving ?? reveal
  const tools = swipe && shift !== 0 && (
    <div
      className="taskSwipeActions"
      data-side={shift > 0 ? 'leading' : 'trailing'}
      style={{ width: shift > 0 ? leading : trailing }}
      onClick={() => setReveal(0)}
    >
      {shift > 0 ? (
        <button type="button" onClick={markDone}>
          <span>Done</span>
        </button>
      ) : (
        <>
          {t.repeats && (
            <button type="button" onClick={() => finishTodo(d, t, { skip: true })}>
              <span>Skip this time</span>
            </button>
          )}
          <button
            type="button"
            onClick={() =>
              t.repeats ? open(true) : d.write('not_needed', { todo: t.id }, 'No longer needed')
            }
          >
            <span>Not needed</span>
          </button>
        </>
      )}
    </div>
  )
  return {
    handlers,
    tools,
    style: tools ? ({ '--task-shift': shift + 'px' } as CSSProperties) : undefined,
  }
}
