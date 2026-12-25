import { createContext, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { RefreshCw, X } from 'lucide-react'
import { CardOrder } from './cardOrder'
import { IconButton } from './toolbar'
import { Toggle } from './formControls'
import { useDevice } from './deviceContext'

import type { Checked } from './decode'
import type { resolvedTodayBoard } from './contracts/records'

type Layout = Checked<typeof resolvedTodayBoard>
type Placement = Layout['widgets'][number]

// The desktop drawer and the style buttons on the board share the
// last accepted layout. A refusal leaves both controls where they were.
export const CardStyle = createContext<ReactNode>(null)

export function useTodayDrawer(board: Layout) {
  const d = useDevice()
  const [announcement, announce] = useState('')
  function commit(change: { preset?: string; board?: { widgets: Placement[] } }, message: string) {
    if (d.layout !== 'mac' || d.shared) return
    if (d.write('set_today_board', change, false)) announce(message)
  }
  function edit(card: Placement, patch: Partial<Placement>, message: string) {
    const widgets = board.widgets.map((w) => (w.id === card.id ? { ...w, ...patch } : w))
    commit({ board: { widgets } }, message)
  }
  function move(index: number, shift: number, name: string) {
    const widgets = board.widgets.slice()
    widgets.splice(index + shift, 0, ...widgets.splice(index, 1))
    commit(
      { board: { widgets } },
      name + ' moved to position ' + (index + shift + 1) + ' of ' + widgets.length + '.',
    )
  }
  function style(id: string) {
    const card = board.widgets.find((w) => w.id === id)
    const spec = board.catalog.find((c) => c.id === id)
    if (!card || !spec || spec.variants.length < 2) return null
    const index = spec.variants.findIndex((v) => v.id === card.variant)
    const next = spec.variants[(index + 1) % spec.variants.length]
    const label = spec.variants[index]?.label || 'Style'
    return (
      <button
        type="button"
        className="switchStyle"
        aria-label={'Switch ' + spec.name + ' style, ' + label}
        onClick={() =>
          edit(card, { variant: next.id }, spec.name + ' style changed to ' + next.label + '.')
        }
      >
        <RefreshCw />
        {label}
      </button>
    )
  }
  return { board, commit, edit, move, style, announcement }
}

export function TodayDrawer({
  editor,
  close,
}: {
  editor: ReturnType<typeof useTodayDrawer>
  close: () => void
}) {
  const { board, commit, edit, move, announcement } = editor
  const dialog = useRef<HTMLDivElement>(null)
  const done = useRef<HTMLButtonElement>(null)
  useLayoutEffect(() => dialog.current?.focus({ preventScroll: true }), [])
  return (
    <div className="todayDrawer" role="dialog" aria-label="Customize Today" tabIndex={-1} ref={dialog}>
      <div className="line">
        <h2 className="grow">Customize Today</h2>
        <IconButton icon={X} label="Close Customize" onClick={close} />
      </div>
      <div className="panelCards stack">
        <h3>Starter layouts</h3>
        <div className="starterLayouts" role="group" aria-label="Starter layouts">
          {board.presets.map((p) => (
            <button
              type="button"
              key={p.id}
              aria-pressed={board.preset === p.id}
              onClick={() => commit({ preset: p.id }, p.label + ' applied.')}
            >
              <strong>{p.label}</strong>
              <small>{p.description}</small>
            </button>
          ))}
        </div>
        <h3>Cards on Today</h3>
        {board.widgets.map((w, i) => {
          const spec = board.catalog.find((c) => c.id === w.id)
          if (!spec) return null
          return (
            <section key={w.id} aria-label={spec.name}>
              <div className="line">
                <div className="grow">
                  <Toggle
                    label={spec.name}
                    on={w.on}
                    change={(on) => edit(w, { on }, spec.name + (on ? ' shown.' : ' hidden.'))}
                  />
                </div>
                <CardOrder
                  name={spec.name}
                  index={i}
                  count={board.widgets.length}
                  move={(shift) => move(i, shift, spec.name)}
                  arrows
                />
              </div>
              {w.on && spec.variants.length > 1 && (
                <div className="wrap" role="group" aria-label="Style">
                  <small>Style</small>
                  {spec.variants.map((v) => (
                    <button
                      type="button"
                      key={v.id}
                      aria-pressed={v.id === w.variant}
                      onClick={() =>
                        edit(w, { variant: v.id }, spec.name + ' style changed to ' + v.label + '.')
                      }
                    >
                      {v.label}
                    </button>
                  ))}
                </div>
              )}
              {w.on && spec.sizes.length > 1 && (
                <div className="wrap" role="group" aria-label="Size">
                  <small>Size</small>
                  {spec.sizes.map((s) => (
                    <button
                      type="button"
                      key={s.size}
                      aria-pressed={s.size === w.size}
                      onClick={() =>
                        edit(w, { size: s.size }, spec.name + ' size changed to ' + s.label + '.')
                      }
                    >
                      {s.label}
                    </button>
                  ))}
                </div>
              )}
            </section>
          )
        })}
      </div>
      <div className="line">
        {board.customized && (
          <button
            type="button"
            className="muted"
            onClick={() => {
              commit({}, 'Automatic layout restored.')
              done.current?.focus({ preventScroll: true })
            }}
          >
            Reset to default
          </button>
        )}
        <span className="srOnly" aria-live="polite" aria-atomic="true">
          {announcement}
        </span>
        <button className="solid" type="button" ref={done} onClick={close}>
          Done
        </button>
      </div>
    </div>
  )
}
