import { layer } from './sheets'
import { useEffect, useRef, useState } from 'react'
import { Lock, Download, Printer } from 'lucide-react'
import { Confirm, Sheet } from './actionSheet'
import { useDevice } from './deviceContext'
import type { Reply } from './contracts'
import { demoBackupLimit } from './contracts/storage'
import { download } from './download'
import { resumeSync, type Household } from './store'

// The real recovery key never leaves WASI. This is a handwriting and
// printing exercise. None of these labels can admit a device.
const practiceWords = [
  'Riveras',
  'garden',
  'pencil',
  'berries',
  'porch',
  'noon',
  'bluebell',
  'beach',
  'jacket',
  'kitchen',
  'lilac',
  'basket',
  'supper',
  'stones',
  'cousins',
  'golden',
  'bicycle',
  'stairs',
  'sketch',
  'window',
  'maple',
  'picnic',
  'paint',
  'Biscuit',
]
const wordOptions = [...practiceWords].sort((a, b) => a.localeCompare(b))
const heading = 'Homefellow · Practice words only'
const warning =
  'These examples cannot restore a household. The local demo uses its own key inside this browser.'
const practiceText = [heading, warning, '', ...practiceWords.map((word, i) => i + 1 + '. ' + word)].join(
  '\n',
)
function saveWords() {
  download(
    new Blob([practiceText], { type: 'text/plain;charset=utf-8' }),
    'Homefellow practice words.txt',
  )
}
function print() {
  // Isolate print output even when another personal device is visible next to this one.
  const paper = document.createElement('pre')
  paper.className = 'practicePrint'
  paper.textContent = practiceText
  document.body.append(paper)
  try {
    window.print()
  } finally {
    paper.remove()
  }
}

export function recoveryNotice(state: Reply<'recovery_info'>) {
  if (!state.cause?.name) return 'The recovery words have changed. Keep the new words somewhere safe.'
  return (
    (state.cause.removed
      ? state.cause.name + ' was removed.'
      : 'New recovery words were made on ' + state.cause.name + '.') + ' The old words no longer work.'
  )
}

export function RecoveryWords() {
  const d = useDevice()
  const intent = layer(d.sheet, 'newRecovery', 'recoveryWords')
  const creating = intent.name === 'newRecovery'
  const [confirmed, confirm] = useState(!creating || !!intent.first)
  const [version, setVersion] = useState<number>(intent.version)
  const [made, setMade] = useState(!!intent.mustKeep)
  const [open, reveal] = useState(!!intent.mustKeep)
  const [saving, offer] = useState(false)
  const locked = () => {
    reveal(false)
    offer(false)
  }
  useEffect(() => {
    if (!d.active) locked()
    const hide = () => {
      if (document.hidden) locked()
    }
    document.addEventListener('visibilitychange', hide)
    window.addEventListener('pagehide', locked)
    return () => {
      document.removeEventListener('visibilitychange', hide)
      window.removeEventListener('pagehide', locked)
    }
  }, [d.active])
  if (!d.adult || d.shared) return null
  const state = d.read('recovery_info')
  const make = creating && !made
  const blocked = make && (d.home.paused || d.home.syncError)
  // A different grown-up can replace the key while this prompt is open.
  // A date alone cannot distinguish two changes made in the same instant.
  if (version !== state.version || (!make && !state.kept))
    return (
      <Sheet title="Recovery code">
        <p>Device access or the recovery code changed. Close this page and review the latest details.</p>
      </Sheet>
    )
  if (!confirmed)
    return (
      <Confirm
        blocked={blocked ? resumeSync : undefined}
        title="Make a new recovery code?"
        cancelLabel="Cancel"
        label="Replace code"
        text="The previous code and backups made with it will stop working for everyone. Other grown-ups will need the new words."
        action={() => confirm(true)}
      />
    )
  if (!open || !d.active)
    return (
      <Sheet title="Recovery code" closeLabel="Cancel">
        <div className="card stack">
          <Lock aria-hidden="true" />
          <h2>Unlock to {make ? 'make a recovery code' : 'see the recovery code'}.</h2>
          <p>
            A phone asks for your face, fingerprint or passcode. This browser uses a practice unlock and
            shows example words. Keep real recovery words private.
          </p>
          {blocked && <small>{d.home.syncError || resumeSync}</small>}
          <button
            type="button"
            className="solid"
            disabled={!!blocked || !d.active}
            onClick={() => {
              if (make) {
                if (!d.write('new_recovery_demo', {}, false)) return
                const latest = d.read('recovery_info').version
                if (latest === null) return d.alert('Open Recovery again to review the current code.')
                setVersion(latest)
                setMade(true)
              }
              reveal(true)
            }}
          >
            Unlock demo
          </button>
        </div>
      </Sheet>
    )
  return (
    <Sheet
      title="Your recovery code"
      center={made}
      dismiss={made ? () => d.alert('Keep these words before closing.') : undefined}
      closeLabel="Later"
    >
      {made && <h2>Your recovery code</h2>}
      <p>Keep the 24 words somewhere safe in case every phone is lost.</p>
      <div className="card stack recoveryPractice">
        <strong>Practice words only</strong>
        <small>{warning}</small>
        <ol aria-label="24 practice words">
          {practiceWords.map((word, i) => (
            <li key={word}>
              <span aria-hidden="true">{i + 1}</span>
              {word}
            </li>
          ))}
        </ol>
      </div>
      <button
        type="button"
        className="solid"
        onClick={() => {
          if (d.write('recovery_shown_demo', {}, false)) d.close()
        }}
      >
        I’ve kept them safe
      </button>
      <button type="button" className="soft" aria-expanded={saving} onClick={() => offer(!saving)}>
        Save or print
      </button>
      {saving && (
        <div className="card stack">
          <small>Only the example words will be saved or printed.</small>
          <button type="button" onClick={saveWords}>
            <Download /> Save example as text
          </button>
          <button type="button" onClick={print}>
            <Printer /> Print example
          </button>
        </div>
      )}
    </Sheet>
  )
}

export type BackupSelection = { bytes: Uint8Array<ArrayBuffer>; at: string; ready: boolean }

export function BackupPicker({
  label,
  check,
  selected,
  select,
  disabled = false,
  onChecking,
}: {
  label: string
  check: (bytes: BackupSelection['bytes']) => Reply<'preview_backup_demo'>
  selected?: BackupSelection
  select: (file?: BackupSelection) => void
  disabled?: boolean
  onChecking?: (busy: boolean) => void
}) {
  const input = useRef<HTMLInputElement>(null)
  const [problem, fail] = useState('')
  const [busy, setBusy] = useState(false)
  const selection = useRef(0)
  useEffect(() => () => onChecking?.(false), [onChecking])
  async function read(file: File) {
    const request = ++selection.current
    const current = () => input.current && selection.current === request
    fail('')
    select()
    onChecking?.(true)
    setBusy(true)
    try {
      if (!file.size) throw Error('This file is empty. Choose another demo backup.')
      if (file.size > demoBackupLimit) throw Error('Choose a demo backup up to 32 MB.')
      const bytes = new Uint8Array(await file.arrayBuffer())
      if (!current()) return
      if (bytes.length !== file.size) throw Error('Couldn’t read the whole file. Please try again.')
      const { at, size, ready } = check(bytes)
      if (bytes.length !== size) throw Error('Couldn’t verify this copy. Please choose another file.')
      select({ bytes, at, ready: ready === true })
    } catch (e) {
      if (current())
        fail(e instanceof Error ? e.message : 'Couldn’t open this backup. Please choose another file.')
    } finally {
      if (current()) {
        setBusy(false)
        onChecking?.(false)
      }
    }
  }
  return (
    <>
      <input
        hidden
        type="file"
        ref={input}
        aria-label="Choose a saved demo backup"
        accept=".hfbackup"
        onChange={(e) => {
          const file = e.target.files?.[0]
          e.target.value = ''
          if (file) void read(file)
        }}
      />
      <button
        type="button"
        className="soft"
        onClick={() => input.current?.click()}
        disabled={busy || disabled}
      >
        {busy ? 'Checking…' : label}
      </button>
      {problem && (
        <p className="danger" role="alert">
          {problem}
        </p>
      )}
      {selected && (
        <div className="card stack">
          <strong>Backup from this household</strong>
          {!selected.ready && <p>Some changes may be missing. Keep your earlier backup.</p>}
          <small>
            {new Date(selected.at).toLocaleString()} · {Math.ceil(selected.bytes.length / 1024)} KB
          </small>
          <button type="button" onClick={() => select()} disabled={disabled}>
            Remove attachment
          </button>
        </div>
      )}
    </>
  )
}

export function FileBackup({ loaded }: { loaded: (result?: Reply<'load_file_demo'>) => void }) {
  const d = useDevice()
  const [file, select] = useState<BackupSelection>()
  const [partial, review] = useState<Reply<'export_backup_demo'>>()
  function offer(result: Reply<'export_backup_demo'>) {
    download(
      new Blob([result.backup.slice()], { type: 'application/octet-stream' }),
      result.ready ? 'Homefellow-Demo.hfbackup' : 'Homefellow-Demo-Partial.hfbackup',
    )
    review(undefined)
  }
  function save() {
    const result = d.write('export_backup_demo', {}, 'Backup prepared')
    if (!result) return
    loaded()
    if (result.ready) offer(result)
    else review(result)
  }
  return (
    <>
      <button type="button" className="soft" onClick={save}>
        Save a backup
      </button>
      {partial && (
        <div role="alert" className="card stack">
          <p>
            This file may be missing changes. Keep your earlier backup and save another after this device
            catches up.
          </p>
          <button type="button" onClick={() => offer(partial)}>
            Download a separate copy
          </button>
          <button type="button" onClick={() => review(undefined)}>
            Cancel
          </button>
        </div>
      )}
      <BackupPicker
        label="Bring in a backup"
        check={(backup) => d.read('preview_backup_demo', { backup })}
        selected={file}
        select={select}
      />
      {file && (
        <button
          type="button"
          className="solid"
          onClick={() => {
            const result = d.write('load_file_demo', { backup: file.bytes }, 'Backup opened')
            if (result) {
              select(undefined)
              loaded(result)
            }
          }}
        >
          Bring in this file
        </button>
      )}
      <small>
        Choose only a demo file saved from this household in this browser. After a reset these files
        can’t be opened.
      </small>
    </>
  )
}

// Keep practice entry closed to the inert word list. No text field,
// clipboard read or log ever needs a visitor’s real recovery phrase.
export function RecoveryEntry({
  house,
  owner,
  busy,
  add,
  invite,
}: {
  house: Household
  owner: number
  busy: boolean
  add: (backup?: BackupSelection['bytes']) => void
  invite?: () => void
}) {
  const [mode, step] = useState<'choose' | 'adult' | 'child' | 'words' | 'wrong'>('choose')
  const [words, fill] = useState<string[]>(() => practiceWords.map(() => ''))
  const [selected, select] = useState<BackupSelection>()
  const [pasteError, fail] = useState(false)
  const [checking, check] = useState(false)
  const wordSheet = useRef<HTMLElement>(null)
  useEffect(() => {
    if (mode !== 'words') return
    wordSheet.current?.focus({ preventScroll: true })
    wordSheet.current?.scrollIntoView({ block: 'start' })
  }, [mode])
  const disabled = busy || checking || house.paused || !!house.syncError
  const invitation = invite && (
    <button type="button" disabled={busy} className="soft" onClick={invite}>
      I have an invite
    </button>
  )
  if (busy) return <p role="status">Bringing in your home…</p>
  if (mode === 'child')
    return (
      <>
        <p>A child’s device needs an invitation from a grown-up in this household.</p>
        {invitation}
        <button type="button" onClick={() => step('choose')}>
          Choose again
        </button>
      </>
    )
  if (mode === 'wrong')
    return (
      <>
        <p role="alert">
          These words don’t open a household. If someone made a new code, ask them for an invite.
        </p>
        <button type="button" className="solid" onClick={() => step('words')}>
          Try other words
        </button>
        {invitation}
      </>
    )
  const stored = mode === 'choose'
  const next = () => {
    if (words.some((word, i) => word !== practiceWords[i])) step('wrong')
    else step('adult')
  }
  return (
    <>
      {mode === 'words' && (
        <section
          className="card stack enterPractice"
          ref={wordSheet}
          tabIndex={-1}
          aria-label="24 practice words"
          onPaste={(e) => {
            e.preventDefault()
            const given = e.clipboardData.getData('text').replaceAll('\r', '').trim()
            if (given !== practiceText && given !== practiceWords.join(' ')) {
              fail(true)
              return
            }
            fill(practiceWords)
            fail(false)
          }}
        >
          <h2>24 practice words</h2>
          <small>
            Use only this demo’s example. Choose each word from the list or paste the saved practice
            sheet.
          </small>
          <button
            className="soft"
            type="button"
            onClick={() => {
              fill(practiceWords)
              fail(false)
            }}
          >
            Paste example
          </button>
          {pasteError && (
            <p className="danger" role="alert">
              Only the demo’s practice sheet can be pasted.
            </p>
          )}
          <div className="practiceInputs">
            {words.map((word, i) => (
              <label key={i}>
                <span>{i + 1}</span>
                <select
                  aria-label={'Practice word ' + (i + 1)}
                  value={word}
                  onChange={(e) => {
                    const all = [...words]
                    all[i] = e.target.value
                    fill(all)
                  }}
                >
                  <option value="">…</option>
                  {wordOptions.map((w) => (
                    <option key={w} value={w}>
                      {w}
                    </option>
                  ))}
                </select>
              </label>
            ))}
          </div>
        </section>
      )}
      {mode !== 'adult' && (
        <BackupPicker
          label="Attach a backup file (optional)"
          check={(backup) => house.read(owner, 'preview_backup_demo', { backup })}
          selected={selected}
          select={select}
          onChecking={check}
        />
      )}
      {mode === 'adult' && (
        <>
          <h2>Is this a grown-up’s device?</h2>
          <p>Only a grown-up’s device can use the recovery code. Children can join with an invite.</p>
          {selected && <small>One verified demo backup attached.</small>}
          <button
            className="solid"
            type="button"
            disabled={disabled}
            onClick={() => add(selected?.bytes)}
          >
            Yes
          </button>
          <button className="soft" type="button" onClick={() => step('child')}>
            No
          </button>
        </>
      )}
      {stored && (
        <>
          <button className="solid" type="button" disabled={disabled} onClick={() => step('adult')}>
            Recover a local copy
          </button>
          <button className="soft" type="button" onClick={() => step('words')}>
            Use 24 practice words
          </button>
        </>
      )}
      {mode === 'words' && (
        <>
          <button
            className="solid"
            type="button"
            disabled={disabled || words.some((w) => !w)}
            onClick={next}
          >
            Recover
          </button>
          <button type="button" onClick={() => step('choose')}>
            Use the saved demo key
          </button>
        </>
      )}
      {(house.syncError || house.paused) && <small>{house.syncError || resumeSync}</small>}
    </>
  )
}
