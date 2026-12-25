import { useEffect, useRef, useState } from 'react'
import { QrCode, Tv } from 'lucide-react'
import { type Household, resumeSync } from './store'
import { Choice, Field } from './formControls'
import { Face } from './faces'
import { personalDevices } from './deviceContext'
import { Code, CopyInvitation } from './invitations'
import { Reader } from './reader/Reader'

import type { Reply } from './contracts'
type Offer = Reply<'near_start_demo'>
type Match = Reply<'near_scan_demo'>
type Assign = 'choose' | 'own' | 'children' | 'screen'
type Outcome =
  | {
      joined: (index: number, name: string, shared: boolean, waiting: boolean) => void
      refill?: undefined
    }
  | {
      joined?: never
      refill: { device: string; name: string; done: (via: 'nearby' | 'mailbox') => void }
    }

export function Nearby({
  house,
  owner,
  initialKind = 'phone',
  visible = true,
  name = '',
  assign = 'choose',
  refill,
  joined,
  cancel,
  linkInstead,
}: Outcome & {
  house: Household
  owner: number
  initialKind?: string
  visible?: boolean
  name?: string
  assign?: Assign
  cancel: () => void
  linkInstead?: () => Promise<void>
}) {
  const me = house.read(owner, 'status').person
  const people = refill
    ? []
    : house
        .read(owner, 'home_lists')
        .lists.people.filter(
          (p) => p.lives_here !== false && !p.left && (assign !== 'children' || p.kind === 'child'),
        )
  const sender = house.read(owner, 'devices').devices.find((d) => d.this_device)?.name || 'Family phone'
  const [person, select] = useState<string>(
    assign === 'own' ? (me ?? '') : assign === 'screen' ? 'shared' : '',
  )
  const [kind, choose] = useState(initialKind)
  const [text, edit] = useState(name)
  const [request, set] = useState<Offer>()
  const [pair, compare] = useState<Match>()
  const [error, fail] = useState('')
  const [pending, wait] = useState(false)
  const [paste, show] = useState(false)
  const [away, cover] = useState(document.hidden)
  useEffect(() => {
    const hide = () => cover(document.hidden)
    document.addEventListener('visibilitychange', hide)
    return () => document.removeEventListener('visibilitychange', hide)
  }, [])
  const entered = useRef<HTMLInputElement>(null)
  const heading = useRef<HTMLHeadingElement>(null)
  const busy = !refill && (house.paused || !!house.syncError)
  const screen = assign === 'screen'
  const shared = person === 'shared'
  const who = people.find((p) => p.id === person)
  const label =
    text.trim() || (shared ? 'The kitchen screen' : (who?.name || 'New') + (who ? '’s ' : ' ') + kind)
  const initial = assign === 'screen' ? 'New screen' : 'New ' + kind
  const active = useRef('')
  function end() {
    if (!active.current) return
    try {
      house.write(owner, 'near_cancel_demo', { id: active.current })
    } catch {
      /* The other side already ended this session. */
    }
    active.current = ''
  }
  useEffect(() => {
    // A dedicated display waits for a grown-up as soon as it opens.
    // Starting a code never admits a device. Retire it on exit or a change of home.
    if (screen && !busy) start()
    return end
  }, [house, owner])
  useEffect(() => {
    if ((!screen && request) || pair) heading.current?.focus()
  }, [request, pair])
  function start() {
    fail('')
    try {
      const row = refill
        ? house.write(owner, 'near_refill_start_demo', { name: refill.name, device: refill.device })
        : house.write(owner, 'near_start_demo', { name: initial })
      active.current = row.id
      set(row)
    } catch (e) {
      fail((e as Error).message)
    }
  }
  function scan(fields: { code: string } | { matrix: string }) {
    fail('')
    try {
      const found = house.write(owner, 'near_scan_demo', { id: request!.id, ...fields })
      compare(found)
      show(false)
    } catch (e) {
      fail((e as Error).message)
    }
  }
  function stop(message = '') {
    end()
    set(undefined)
    compare(undefined)
    show(false)
    fail(message)
  }
  async function invite() {
    if (!linkInstead || busy || pending) return
    stop()
    wait(true)
    try {
      await linkInstead()
    } catch (e) {
      fail((e as Error).message)
    } finally {
      wait(false)
    }
  }
  async function add() {
    if (!request || !pair || pending || busy || (!refill && !shared && !who)) return
    if (pair.sender !== pair.receiver) return stop('The numbers didn’t match. Start again.')
    wait(true)
    fail('')
    try {
      if (refill) {
        const copy = house.write(owner, 'near_refill_confirm_demo', {
          id: request.id,
          confirmation: pair.receiver,
          matches: true,
        })
        active.current = ''
        if (!copy.copy_loaded || !copy.via)
          return stop('That device is missing some changes. Try another device.')
        refill.done(copy.via)
        return
      }
      const result = house.write(owner, 'near_confirm_demo', {
        id: request.id,
        confirmation: pair.receiver,
        matches: true,
        name: label,
        adult: !shared && who?.kind !== 'child',
        person: who?.id,
        shared,
        tablet: kind === 'tablet',
        computer: kind === 'computer',
        own: assign === 'own',
      })
      active.current = ''
      const index = house.count - 1
      await house.saving
      if (house.error) throw Error(house.error)
      joined(
        index,
        label,
        shared,
        !result.copy_loaded || result.settings_saved === false || !!house.syncError,
      )
    } catch (e) {
      stop((e as Error).message)
    } finally {
      wait(false)
    }
  }
  return (
    <div className="nearby stack" style={away ? { visibility: 'hidden' } : undefined}>
      {(!screen || pair) && (
        <h2 ref={heading} tabIndex={-1}>
          {pair ? 'Do the numbers match?' : 'Hold your devices together'}
        </h2>
      )}
      {!request ? (
        <>
          <p>
            This example uses two local devices in your browser. No camera or network pairing is needed.
          </p>
          {refill ? (
            <small>
              {sender} checks its membership list and can send a copy. Your device and the changes
              already here stay yours.
            </small>
          ) : (
            assign !== 'screen' && (
              <Choice label="New device type" value={kind} change={choose} options={personalDevices} />
            )
          )}
          <button className="solid" type="button" disabled={busy || pending} onClick={start}>
            <QrCode />
            {screen && error ? 'Try again' : 'Show this device’s code'}
          </button>
        </>
      ) : !pair ? (
        <>
          {screen ? (
            <p>Scan from {sender}. This code works here for ten minutes.</p>
          ) : (
            <p>
              Use {sender} to scan this {refill ? 'device' : kind}’s code. It works here for ten minutes.
            </p>
          )}
          <Code matrix={request.matrix} pair={(matrix) => scan({ matrix })} />
          {(!screen || paste) && (
            <Reader
              kind="pair"
              active={visible && !busy && !away}
              reading={(active) => {
                if (active) fail('')
              }}
              found={({ lines }) => {
                const code = lines[0]
                if (/^HF-NEAR-DEMO-1:[a-f0-9]{32}$/.test(code)) scan({ code })
                else fail('That isn’t this device’s pairing code.')
              }}
            />
          )}
          {paste ? (
            <div className="stack smallGap">
              <small>
                This code works only in this browser. Your clipboard may keep a copy after it expires.
              </small>
              <CopyInvitation pairing text={request.code} />
              <label className="field">
                <span>Paste local pairing code</span>
                <input
                  className="inviteLink"
                  autoComplete="off"
                  autoCapitalize="off"
                  spellCheck={false}
                  maxLength={128}
                  ref={entered}
                />
              </label>
              <button
                className="soft"
                type="button"
                onClick={() => {
                  const code = entered.current!.value.trim()
                  entered.current!.value = ''
                  scan({ code })
                }}
              >
                Check code
              </button>
            </div>
          ) : (
            <button type="button" className="soft" onClick={() => show(true)}>
              {screen ? 'Can’t scan? Show as text' : 'Paste a code'}
            </button>
          )}
        </>
      ) : (
        <>
          <div className="numbers">
            {[
              [sender, pair.sender],
              [pair.name, pair.receiver],
            ].map(([name, value], i) => (
              <div className="card stack smallGap" key={i}>
                <small>{name}</small>
                <strong>{value}</strong>
              </div>
            ))}
          </div>
          <p>
            {refill
              ? `${pair.name} already belongs. Only bring it up to date if both numbers are the same.`
              : 'Only add this device if both numbers are the same.'}
          </p>
          {!refill && assign !== 'screen' && assign !== 'own' && (
            <>
              <h3>Whose is this?</h3>
              <div className="wrap">
                {people.map((p) => (
                  <button
                    type="button"
                    key={p.id}
                    className="chip"
                    aria-pressed={person === p.id}
                    onClick={() => {
                      select(p.id)
                      edit('')
                    }}
                  >
                    <Face who={p} preview={p.picture ? house.picture(owner, p.picture) : undefined} />
                    {p.name}
                  </button>
                ))}
                {assign === 'choose' && (
                  <button
                    className="chip"
                    type="button"
                    aria-pressed={shared}
                    onClick={() => {
                      select('shared')
                      edit('')
                    }}
                  >
                    <Tv />
                    The household’s, shared
                  </button>
                )}
              </div>
              {!people.length && assign === 'children' && <p>Add a child to Household first.</p>}
            </>
          )}
          {shared ? (
            <p>
              Everyone can see this screen. A grown-up chooses what it shows. Personal Ask stays off.
            </p>
          ) : (
            who && (
              <small>
                {who.name} will use this as {who.kind === 'child' ? 'a child' : 'a grown-up'}.
              </small>
            )
          )}
          {(shared || who) && (
            <>
              <Field label={shared ? 'Screen name' : 'Device name'} value={text} change={edit} />
              <small>
                Appears in Devices as <strong>{label}</strong>.
              </small>
            </>
          )}
          <button
            className="solid"
            type="button"
            disabled={
              (!refill && (!person || (!who && !shared))) ||
              busy ||
              pending ||
              pair.sender !== pair.receiver
            }
            onClick={add}
          >
            {pending ? 'Bringing in your home…' : refill ? 'Bring it up to date' : 'Add'}
          </button>
          <button
            className="soft"
            type="button"
            disabled={pending}
            onClick={() =>
              stop(
                refill
                  ? 'No copy was sent side by side. Try a new code.'
                  : 'Nothing was added. Try a new code.',
              )
            }
          >
            They don’t match
          </button>
        </>
      )}
      {busy && <small role="status">{house.syncError || resumeSync}</small>}
      {error && <p role="alert">{error}</p>}
      {screen && error && request && !pair && (
        <button
          type="button"
          className="soft"
          disabled={busy || pending}
          onClick={() => {
            stop()
            start()
          }}
        >
          Try again
        </button>
      )}
      {linkInstead && !pair && (request || error) && (
        <button type="button" className="soft" disabled={busy || pending} onClick={invite}>
          Send a link instead
        </button>
      )}
      <button
        type="button"
        className="soft"
        disabled={pending}
        onClick={() => {
          end()
          cancel()
        }}
      >
        {screen && !pair ? 'Use a local invitation' : 'Cancel'}
      </button>
    </div>
  )
}
