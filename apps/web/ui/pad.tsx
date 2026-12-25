import { layer } from './sheets'
import { useEffect, useRef, useState } from 'react'
import { Delete, Lock } from 'lucide-react'
import { Face } from './faces'
import { Sheet } from './actionSheet'
import { useDevice, type DeviceState } from './deviceContext'
import type { Refusal } from './core'
import { completeOnScreen } from './todoActions'

export function WhoDidIt() {
  const d = useDevice(),
    id = layer(d.sheet, 'who').id
  const task = d.read('due', { today: d.today }).todos.find((t) => t.id === id)
  function done(by: string) {
    const person = d.entity(by)
    if (person && task?.open && !task.done && completeOnScreen(d, id, by, person.name)) d.close()
  }
  return (
    <Sheet title="Who did it?" center>
      <h2>Who did it?</h2>
      <p>{task?.open && !task.done ? task.title : 'That to-do has already changed.'}</p>
      {task?.open && !task.done && (
        <div className="whoFaces wrap">
          {d.family
            .filter((p) => p.entity_type === 'person')
            .map((p) => (
              <button type="button" key={p.id} onClick={() => done(p.id)}>
                <Face who={p} size={96} ring={false} />
                {p.name}
              </button>
            ))}
        </div>
      )}
      <button className="chip" type="button" onClick={d.close}>
        Cancel
      </button>
    </Sheet>
  )
}

// Use only names already on this screen. Like ScreenReading.family, keep
// grown-ups in household order and skip children and people living away.
export function screenGrownUps(d: DeviceState, phone = false) {
  const names = d.family
    .filter((p) => p.entity_type === 'person' && p.kind !== 'child')
    .map((p) => p.name + (phone ? '’s' : ''))
  if (!names.length) return phone ? 'a grown-up’s' : 'A grown-up'
  return new Intl.ListFormat('en-GB', { type: 'disjunction' }).format(names)
}

// Number keys are large enough to use at arm’s length. Typing and pasting
// a code are also supported. Only the device’s Rust store judges a code.
export function CodePad({
  title,
  why,
  action,
  label,
  hint,
  cancel,
}: {
  hint?: string
  cancel?: () => void
  title: string
  why: string
  action: (code: string, refused: (r: Refusal) => void) => void
  label: string
}) {
  const d = useDevice()
  const [digits, type] = useState('')
  const [message, report] = useState('')
  const [wait, count] = useState(0)
  const until = useRef(0)
  const locked = wait > 0
  useEffect(() => {
    if (!locked) return
    // Browser timers can be suspended on a sleeping tablet. The store
    // enforces the wait, so use its deadline even when callbacks are late.
    const check = () => count(Math.max(0, Math.ceil((until.current - Date.now()) / 1000)))
    const t = setInterval(check, 1000)
    document.addEventListener('visibilitychange', check)
    return () => {
      clearInterval(t)
      document.removeEventListener('visibilitychange', check)
    }
  }, [locked])
  const submit = (pin = digits) => {
    if (pin.length !== 4 || wait) return
    // A stale draft can also leave the pad open. Never retain a code
    // after a submission, even if the write was refused before commit.
    type('')
    action(pin, (e) => {
      if (e.code === 'code_wait') {
        const seconds = e.waitSeconds
        until.current = Date.now() + seconds * 1000
        count(seconds)
      } else report(e.message)
    })
  }
  function press(key: string) {
    if (wait || digits.length === 4) return
    report('')
    const value = digits + key
    type(value)
    if (value.length === 4) submit(value)
  }
  return (
    <Sheet
      title="A grown-up’s code"
      center
      dismiss={cancel}
      submit={() => submit()}
      disabled={locked || digits.length !== 4}
    >
      <span className="lockCircle">
        <Lock />
      </span>
      <h2>A grown-up’s code</h2>
      <p>
        {title} · {why}
      </p>
      {d.settings.code_set ? (
        <div className="stack pin">
          <label className="slots">
            <input
              aria-label="Grown-up code"
              type="password"
              maxLength={4}
              disabled={locked}
              inputMode="numeric"
              autoComplete="off"
              value={digits}
              onChange={(e) => {
                report('')
                type(e.target.value.replace(/\D/g, ''))
              }}
            />
            {[0, 1, 2, 3].map((i) => (
              <i key={i} className={i < digits.length ? 'full' : ''} />
            ))}
          </label>
          <small className="danger" aria-live="polite">
            {locked
              ? 'Too many tries. Try again in ' + wait + (wait === 1 ? ' second.' : ' seconds.')
              : message}
          </small>
          <div className="pinKeys">
            {['1', '2', '3', '4', '5', '6', '7', '8', '9', 'cancel', '0', 'delete'].map((k) =>
              k === 'cancel' ? (
                <button key={k} type="button" onClick={cancel ?? d.close}>
                  Cancel
                </button>
              ) : k === 'delete' ? (
                <button
                  key={k}
                  type="button"
                  disabled={locked || !digits}
                  aria-label="Delete"
                  onClick={() => type(digits.slice(0, -1))}
                >
                  <Delete />
                </button>
              ) : (
                <button
                  key={k}
                  type="button"
                  disabled={locked || digits.length === 4}
                  className="pinKey"
                  onClick={() => press(k)}
                >
                  {k}
                </button>
              ),
            )}
          </div>
          {digits.length === 4 && (
            <button type="submit" className="solid">
              {label}
            </button>
          )}
        </div>
      ) : (
        <>
          <p>No code is set yet. A grown-up sets one on their phone in Settings, Devices.</p>
          <button className="chip" type="button" onClick={cancel ?? d.close}>
            Close
          </button>
        </>
      )}
      <small>{hint ?? 'Or do it on ' + screenGrownUps(d, true) + ' phone.'}</small>
    </Sheet>
  )
}
