import { useEffect, useRef, useState } from 'react'
import { Copy, Download, Link2, QrCode } from 'lucide-react'
import { type Household, type Slot, load, resumeSync, scenario } from './store'
import { download } from './download'
import { Choice } from './formControls'
import { personalDevices } from './deviceContext'
import { useFitText } from './fitText'
import { Reader } from './reader/Reader'

import type { Reply } from './contracts'
import { localLink as link, reference } from './inviteLink'

export type Invitation = Reply<'inspect_invite_demo'>
export type Offer = Reply<'issue_invite_demo'>
export function incomingInvite() {
  if (!scenario) return reference(location.href)
}
export function clearInvite() {
  if (incomingInvite()) history.replaceState(history.state, '', location.pathname + location.search)
}

// Render the QR produced by the core, with four clear modules around it.
// The payload identifies an example on this browser. It contains no ticket.
const modules = 33,
  quiet = 4,
  edge = modules + quiet * 2,
  pixels = edge * 8
export function Code({ matrix, pair }: { matrix: string; pair?: (bits: string) => void }) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const [error, fail] = useState(false)
  useEffect(() => {
    const c = canvas.current?.getContext('2d')
    if (!c) {
      fail(true)
      return
    }
    c.fillStyle = 'white'
    c.fillRect(0, 0, pixels, pixels)
    c.fillStyle = 'black'
    for (let i = 0; i < matrix.length; i++) {
      if (matrix[i] === '1')
        c.fillRect(((i % modules) + quiet) * 8, (Math.floor(i / modules) + quiet) * 8, 8, 8)
    }
  }, [matrix])
  return (
    <>
      <canvas
        className="inviteCode"
        ref={canvas}
        role="img"
        aria-label={pair ? 'Local pairing code' : 'Single-use local invitation code'}
        width={pixels}
        height={pixels}
      />
      {error ? (
        <small role="alert">
          {pair
            ? 'Couldn’t read this image. Paste the pairing code instead.'
            : 'Couldn’t save a code. Copy the link instead.'}
        </small>
      ) : pair ? (
        <button
          type="button"
          className="solid"
          onClick={() => {
            try {
              pair(readImage(canvas.current!.getContext('2d')!))
            } catch {
              fail(true)
            }
          }}
        >
          <QrCode />
          Scan with the other device
        </button>
      ) : (
        <button
          type="button"
          className="soft"
          onClick={() =>
            canvas.current?.toBlob((blob) => {
              if (blob) download(blob, 'Homefellow-invite.png')
              else fail(true)
            })
          }
        >
          <Download />
          Save code
        </button>
      )}
    </>
  )
}

export async function issueInvitation(house: Household, index: number, adult: boolean) {
  const offer = house.write(index, 'issue_invite_demo', { adult })
  await house.saving
  if (house.error) throw Error(house.error)
  return offer
}

export function CopyInvitation({ text, pairing = false }: { text: string; pairing?: boolean }) {
  const [message, say] = useState('')
  const field = useFitText(text)
  async function copy() {
    try {
      await navigator.clipboard.writeText(text)
      say('Copied')
    } catch {
      field.current?.focus()
      field.current?.select()
      say(pairing ? 'Select Copy to copy this code.' : 'Select Copy to copy this link.')
    }
  }
  return (
    <>
      <textarea
        className="inviteLink"
        rows={1}
        aria-label={pairing ? 'Local pairing code text' : 'Local invite link'}
        readOnly
        spellCheck={false}
        ref={field}
        onFocus={(e) => e.currentTarget.select()}
        value={text}
      />
      <button type="button" className={pairing ? 'soft' : 'solid'} onClick={copy}>
        <Copy />
        {pairing ? 'Copy the code' : 'Copy link'}
      </button>
      {message && <small role="status">{message}</small>}
    </>
  )
}

export function InviteActions({
  house,
  index,
  adult,
  initialLink,
}: {
  house: Household
  index: number
  adult: boolean
  initialLink?: Offer
}) {
  const [offer, set] = useState(initialLink)
  const [mode, show] = useState<'link' | 'code' | undefined>(initialLink ? 'link' : undefined)
  const [busy, wait] = useState(false)
  const [error, fail] = useState('')
  const disabled = house.paused || !!house.syncError
  async function open(view: 'link' | 'code') {
    if (busy || disabled) return
    wait(true)
    fail('')
    try {
      let ready = offer
      if (ready) {
        try {
          house.read(index, 'inspect_invite_demo', { id: ready.id })
        } catch {
          ready = undefined
        }
      }
      if (!ready) {
        ready = await issueInvitation(house, index, adult)
        set(ready)
      }
      show(view)
    } catch (e) {
      fail((e as Error).message)
    } finally {
      wait(false)
    }
  }
  return (
    <div className="inviteOffer stack smallGap">
      {mode && offer ? (
        <>
          <h3>{adult ? 'A grown-up’s invitation' : 'A child’s invitation'}</h3>
          {mode === 'link' ? (
            <CopyInvitation text={link(house.slot, offer.id)} />
          ) : (
            <Code matrix={offer.matrix} />
          )}
          <small>
            Open {mode === 'link' ? 'this link' : 'the saved image from “I have an invite”'} in this
            browser. It works once, for a day.
          </small>
          <button type="button" className="soft" onClick={() => show(undefined)}>
            {mode === 'link' ? 'Close link' : 'Close code'}
          </button>
        </>
      ) : (
        <>
          <button
            type="button"
            className="solid"
            disabled={disabled || busy}
            onClick={() => open('link')}
          >
            <Link2 />
            Send a link
          </button>
          <button
            type="button"
            className="soft"
            disabled={disabled || busy}
            onClick={() => open('code')}
          >
            <QrCode />
            Show a code to scan
          </button>
          <small>
            {disabled ? house.syncError || resumeSync : 'Works once, for a day. Only in this browser.'}
          </small>
        </>
      )}
      {error && <small role="alert">{error}</small>}
    </div>
  )
}

const invalid = 'Choose the saved PNG from Show a code to scan.'
// A saved example PNG can be read without camera access. Accept only
// the app's own format and compare every module against pending invites.
async function scan(file: File) {
  if (file.size > 2 * 1024 * 1024 || file.size < 24) throw Error(invalid)
  const header = new DataView(await file.slice(0, 24).arrayBuffer())
  if (
    header.getUint32(0) !== 0x89504e47 ||
    header.getUint32(4) !== 0x0d0a1a0a ||
    header.getUint32(16) !== pixels ||
    header.getUint32(20) !== pixels
  )
    throw Error(invalid)
  const url = URL.createObjectURL(file)
  try {
    const img = new Image()
    img.src = url
    await img.decode()
    const canvas = document.createElement('canvas')
    canvas.width = canvas.height = pixels
    const c = canvas.getContext('2d')!
    c.drawImage(img, 0, 0)
    return readImage(c)
  } catch {
    throw Error(invalid)
  } finally {
    URL.revokeObjectURL(url)
  }
}

function readImage(c: CanvasRenderingContext2D) {
  const image = c.getImageData(0, 0, pixels, pixels).data
  let matrix = ''
  for (let y = quiet; y < quiet + modules; y++)
    for (let x = quiet; x < quiet + modules; x++) {
      const pos = 4 * ((8 * y + 4) * pixels + (8 * x + 4))
      const value = image[pos]
      if (
        (value !== 0 && value !== 255) ||
        value !== image[pos + 1] ||
        value !== image[pos + 2] ||
        image[pos + 3] !== 255
      )
        throw Error(invalid)
      matrix += value === 0 ? '1' : '0'
    }
  return matrix
}

export function InviteEntry({
  house,
  owner,
  busy,
  initial,
  choose,
  offer,
  join,
  cancel,
  kind,
  deviceType,
}: {
  kind: string
  deviceType: (kind: string) => void
  house: Household
  owner: number
  busy: boolean
  initial?: string
  choose: (invite?: Invitation) => void
  offer?: Invitation
  join: () => void
  cancel: () => void
}) {
  const [pasting, paste] = useState(false)
  const [reading, read] = useState(false)
  const [error, fail] = useState('')
  const field = useRef<HTMLInputElement>(null)
  function check(input: { id: string } | { matrix: string }) {
    try {
      const found = house.read(owner, 'id' in input ? 'inspect_invite_demo' : 'scan_invite_demo', input)
      choose(found)
      fail('')
      paste(false)
    } catch (e) {
      fail((e as Error).message)
    }
  }
  useEffect(() => {
    if (initial) check({ id: initial })
  }, [house, initial])
  function submit() {
    const value = field.current!.value.trim()
    field.current!.value = ''
    const ref = reference(value)
    const id = ref?.id || /^HF-DEMO-1:([a-f0-9]{32})$/.exec(value)?.[1]
    if (!id) fail('That isn’t a Homefellow demo invite. Paste a local invite link.')
    else if (ref && ref.slot !== house.slot) fail('Choose the household that made this invitation.')
    else check({ id })
  }
  const here = house.display(owner).name || 'your home'
  return (
    <section className="card stack smallGap inviteEntry">
      {offer ? (
        <>
          <h2>{offer.adult ? 'A grown-up’s invitation' : 'A child’s invitation'}</h2>
          <p>
            {load<Slot | undefined>('active', undefined) === house.slot
              ? 'You’re already in ' + here.replace(/^The /, 'the ') + '. Add another local device?'
              : 'Join ' + here.replace(/^The /, 'the ') + ' on this device?'}
          </p>
          <small>
            {offer.adult
              ? 'Grown-ups can invite people and manage the home.'
              : 'A child can add and tick things.'}
          </small>
          <Choice label="Device type" value={kind} change={deviceType} options={personalDevices} />
          <button type="button" className="solid" disabled={busy} onClick={join}>
            {busy ? 'Bringing in your home…' : 'Join this device'}
          </button>
          <button type="button" className="soft" disabled={busy} onClick={cancel}>
            Cancel
          </button>
        </>
      ) : (
        <>
          <Reader
            kind="invite"
            active={!busy}
            savedMatrix={scan}
            reading={(active) => {
              read(active)
              if (active) fail('')
            }}
            found={({ matrix, lines }) => {
              if (matrix) return check({ matrix })
              const id = /^HF-DEMO-1:([a-f0-9]{32})$/.exec(lines[0])?.[1]
              if (id) check({ id })
              else fail('That isn’t a Homefellow demo invitation. Choose the code from this browser.')
            }}
          />
          <small>
            Scan or choose a photo of an invitation from this demo. It stays in this browser.
          </small>
          {pasting ? (
            <>
              <input
                autoFocus
                className="inviteLink"
                aria-label="Paste local invite link"
                placeholder="Local invite link"
                ref={field}
                maxLength={1024}
                spellCheck={false}
                autoComplete="off"
                onKeyDown={(e) => {
                  if (e.key === 'Enter' && !e.nativeEvent.isComposing && !reading && !busy) {
                    e.preventDefault()
                    submit()
                  }
                }}
              />
              <button type="button" className="solid" disabled={reading || busy} onClick={submit}>
                Check invite
              </button>
            </>
          ) : (
            <button
              type="button"
              className="soft"
              disabled={reading || busy}
              onClick={() => paste(true)}
            >
              Paste invite
            </button>
          )}
          {error && <p role="alert">{error}</p>}
        </>
      )}
    </section>
  )
}
