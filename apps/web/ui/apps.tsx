import { isTab } from './destinations'
import { useLayoutEffect, useRef, useState } from 'react'
import { ArrowLeftRight, Check, Clock3, Info } from 'lucide-react'
import { Sheet } from './actionSheet'
import { SearchBox } from './formControls'
import { places, frameIcon } from './places'
import { useDevice } from './deviceContext'
import { restNow } from './frameDisplay'
import tokens from '../../../assets/design/tokens.json'
import { appKeys as keys, isBuiltInApp } from './builtInApps'
import { shortcutOrder } from './appAccess'

const iconFill = (name: string) => ({
  backgroundColor: tokens.fills[isBuiltInApp(name) ? keys.indexOf(name) + 1 : 0],
})
export function AppPicker() {
  const d = useDevice()
  const apps = d.appAccess.available
  const extra = d.picker?.extra ?? []
  const [query, set] = useState('')
  const [editing, edit] = useState(!!d.sheet?.edit)
  const [replacement, change] = useState('')
  const pins = shortcutOrder(d).slice(0, 2)
  const list = [...extra, ...apps]
  const itemKey = list.join('|')
  const previous = useRef(itemKey)
  const body = useRef<HTMLDivElement>(null)
  const selection = d.picker?.selection ?? d.route.name
  useLayoutEffect(() => {
    if (!d.active) return
    // A rotation, extra shortcut or another device disabling an app can
    // change the choices in an open panel. Never save a stale replacement.
    if (!list.length && !d.shared) {
      d.close()
      return
    }
    if (previous.current !== itemKey) {
      edit(false)
      change('')
      set('')
      previous.current = itemKey
    }
  }, [d.active, d.shared, d.close, itemKey, list.length])
  useLayoutEffect(() => {
    const el = body.current
    if (!el) return
    el.parentElement?.scrollTo(0, 0)
    const dialog = el.closest<HTMLElement>('[role=dialog]')
    if (dialog && !dialog.contains(document.activeElement)) dialog.focus({ preventScroll: true })
  }, [editing, replacement])
  const q = query.toLowerCase().trim()
  const rows = (editing ? apps : list).filter(
    (n) => places[n][0].toLowerCase().includes(q) || n.toLowerCase().includes(q),
  )
  function select(name: string) {
    if (editing) {
      if (!isBuiltInApp(name) || !apps.includes(name)) return
      if (pins.includes(name)) {
        d.setPref('pins', pins.slice().reverse())
        edit(false)
      } else change(name)
    } else if (name === selection) d.close()
    else if (isTab(name)) d.openTab(name)
    else d.alert('This destination is unavailable.')
  }
  const close = () => {
    if (replacement) change('')
    else if (editing) {
      edit(false)
      set('')
    } else d.close()
  }
  const count = list.length
  const panelSize = d.largeType || count > 4 ? 'long' : count <= 2 ? 'small' : 'medium'
  return (
    <Sheet
      title={editing ? 'Edit shortcuts' : 'Apps'}
      close={close}
      dismiss={close}
      closeLabel={editing ? 'Cancel' : undefined}
      back={!!replacement}
    >
      <div ref={body} data-size={panelSize} className="stack pickerBody">
        {replacement ? (
          <>
            <h2>Which shortcut should {places[replacement][0]} replace?</h2>
            {pins.map((k) => {
              const [label, Icon] = places[k]
              return (
                <button
                  type="button"
                  className="soft"
                  key={k}
                  onClick={() => {
                    d.setPref(
                      'pins',
                      pins.map((p) => (p === k ? replacement : p)),
                    )
                    edit(false)
                    change('')
                  }}
                >
                  <Icon />
                  {label}
                </button>
              )
            })}
          </>
        ) : (
          <>
            {editing ? (
              <p className="muted">
                Pick an app to pin, or choose a numbered app to swap the two shortcuts.
              </p>
            ) : (
              count >= 7 && <SearchBox placeholder="Find an app" value={query} change={set} />
            )}
            <div
              className="pickerGrid"
              style={{
                gridTemplateColumns:
                  'repeat(' + (d.largeType ? 1 : count <= 4 || d.shared ? 2 : 3) + ', minmax(0,1fr))',
              }}
            >
              {rows.map((n) => {
                const [label, defaultIcon] = places[n]
                const Icon = d.androidFrame ? frameIcon(n) : defaultIcon
                const rank = isBuiltInApp(n) ? pins.indexOf(n) : -1
                return (
                  <button
                    key={n}
                    aria-pressed={editing ? rank >= 0 : selection === n}
                    aria-description={rank >= 0 && editing ? 'Shortcut ' + (rank + 1) : undefined}
                    type="button"
                    onClick={() => select(n)}
                  >
                    <span className="pickerIcon" style={iconFill(n)}>
                      <Icon />
                      {editing && rank >= 0 && <b aria-hidden="true">{rank + 1}</b>}
                    </span>
                    {label}
                    {d.androidFrame && selection === n && <Check aria-hidden />}
                  </button>
                )
              })}
            </div>
            {!rows.length && <p role="status">No matching apps</p>}
            {!editing && !d.shared && apps.length > 1 && (
              <button
                type="button"
                className="soft"
                onClick={() => {
                  edit(true)
                  set('')
                }}
              >
                <ArrowLeftRight />
                Edit shortcuts
              </button>
            )}
            {d.shared && !d.androidFrame && (
              <div className="wrap">
                <button
                  type="button"
                  className="chip"
                  onClick={() => {
                    d.close()
                    d.show('help')
                  }}
                >
                  <Info />
                  Family Screen help
                </button>
                <button type="button" className="chip" onClick={() => restNow(d)}>
                  <Clock3 />
                  Rest now
                </button>
              </div>
            )}
          </>
        )}
      </div>
    </Sheet>
  )
}
