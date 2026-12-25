import { exportFormat } from './contracts/records'
import type { Checked } from './decode'
import { useLayoutEffect, useState } from 'react'
import { Check, Download, FolderOpen } from 'lucide-react'
import { Sheet } from './actionSheet'
import { Field, Toggle, Choice } from './formControls'
import { useDevice, type DeviceState } from './deviceContext'
import { formats } from './contactBook'
import type { Album, PhotoPick } from './photoActions'
import { Photo } from './libraryPhoto'
import { samples } from './sampleLibrary'
import { pickIndex } from './photoLooks'
import { fromHub, libraryAsset, libraryOrigin } from './hubPhotos'
import { ShareButton } from './shareActions'
import { cardKit, downloadKit, directoryPicker, saveKit, type Kit } from './kitFiles'

function ready(d: DeviceState, pick: PhotoPick) {
  return pickIndex(pick) >= 0 || !!(pick.file && d.home.picture(d.index, pick.file))
}

export function defaultWinners(picks: PhotoPick[]) {
  const liked = picks.filter((p) => p.votes > 0).sort((a, b) => b.votes - a.votes)
  return (liked.length ? liked.slice(0, 6) : picks.slice(0, 1)).map((p) => p.id)
}

type Prepared = { key: string; kit: Kit; signal: AbortSignal; printCount: number }
export function CardKit({ c, picks }: { c: Album; picks: PhotoPick[] }) {
  const d = useDevice()
  const year = c.year || d.today.slice(0, 4)
  const [greeting, edit] = useState('')
  const [format, select] = useState<Checked<typeof exportFormat>>('shutterfly')
  const [complete, check] = useState(true)
  const [include, add] = useState(!!d.appAccess.has('contacts'))
  const [selected, choose] = useState<string[]>(() => defaultWinners(picks.filter((p) => ready(d, p))))
  const [attempt, retry] = useState(0)
  const [prepared, set] = useState<Prepared>()
  const [error, fail] = useState('')
  const [saving, wait] = useState(false)
  const live = d.active && !d.shared && c.kind === 'holiday_card' && d.appAccess.has('photos')
  const winners = picks.filter((p) => selected.includes(p.id) && ready(d, p))
  const library = live && winners.some((p) => fromHub(p) >= 0) ? libraryOrigin(d) : undefined
  const book =
    d.appAccess.has('contacts') && include
      ? d.read('contacts_export_csv', { format, year, only_complete: complete })
      : undefined

  // Prepare behind the review, so a subsequent tap can enter the native
  // share sheet immediately. Revoke the previous selection on every change,
  // including a synced edit to a recipient or removal of a winning photo.
  const key = JSON.stringify([
    d.index,
    library,
    c.id,
    year,
    format,
    greeting,
    book?.csv,
    attempt,
    winners.map((p) => [p.id, p.file, p.ref_key, p.caption]),
  ])
  useLayoutEffect(() => {
    set(undefined)
    fail('')
    wait(false)
    if (!live || !winners.length) return
    const controller = new AbortController()
    const { signal } = controller
    const timer = setTimeout(async () => {
      try {
        const choices = []
        let printCount = 0
        for (const p of winners) {
          const index = fromHub(p)
          // Losing the home library never takes away the saved copy.
          const original =
            library && index >= 0
              ? await libraryAsset(d, index, 'original', signal).catch(() => undefined)
              : undefined
          signal.throwIfAborted()
          if (original) printCount++
          choices.push({
            caption: p.caption ?? undefined,
            proof: p.file ? d.home.picture(d.index, p.file) : undefined,
            sample: samples[pickIndex(p)],
            original,
          })
        }
        const kit = await cardKit(year, choices, greeting, book && { format, csv: book.csv }, signal)
        if (!signal.aborted) set({ key, kit, signal, printCount })
      } catch {
        if (!signal.aborted)
          fail('Couldn’t prepare these photos. Check that they’re available and try again.')
      }
    }, 300)
    return () => {
      clearTimeout(timer)
      controller.abort()
    }
  }, [key, live])
  const current = live && prepared?.key === key && !prepared.signal.aborted ? prepared : undefined
  const picker = d.layout === 'mac' ? directoryPicker() : undefined
  const count = winners.length + (winners.length === 1 ? ' photo' : ' photos')
  const addresses = book ? book.rows + (book.rows === 1 ? ' household' : ' households') : ''
  async function folder() {
    if (!current || saving || !picker) return
    wait(true)
    fail('')
    try {
      const parent = await picker({ mode: 'readwrite' })
      current.signal.throwIfAborted()
      await saveKit(parent, current.kit, current.signal)
      if (current.signal.aborted) return
      d.alert('Saved ' + [count, addresses].filter(Boolean).join(' and '))
      d.close()
    } catch (e) {
      if (!current.signal.aborted && !(e instanceof DOMException && e.name === 'AbortError'))
        fail('Couldn’t save the folder. Choose another location or download the ZIP.')
    } finally {
      if (!current.signal.aborted) wait(false)
    }
  }
  function download() {
    if (!current || saving) return
    try {
      downloadKit(current.kit)
      d.close()
    } catch {
      fail('Couldn’t download the kit. Choose fewer photos and try again.')
    }
  }
  return (
    <Sheet title="Export card kit">
      {!live && d.active ? (
        <p>This collection is no longer a holiday card.</p>
      ) : (
        <>
          <h3>Winning photos</h3>
          <div className="photoGrid samplePicker">
            {picks.map((p) => (
              <button
                type="button"
                key={p.id}
                className="thumbnail"
                disabled={!ready(d, p) || saving}
                aria-pressed={selected.includes(p.id)}
                onClick={() =>
                  choose(
                    selected.includes(p.id) ? selected.filter((id) => id !== p.id) : [...selected, p.id],
                  )
                }
              >
                <Photo pick={p} />
                {selected.includes(p.id) && <Check />}
              </button>
            ))}
          </div>
          <Field
            label="Greeting"
            value={greeting}
            placeholder={'Warm wishes from ' + d.household.name.replace(/^The /, 'the ')}
            change={edit}
            type="textarea"
            disabled={saving}
          />
          {d.appAccess.has('contacts') && (
            <section className="card">
              <Toggle label="Add the card list" on={include} change={add} disabled={saving} />
              {include && (
                <>
                  <Choice
                    label="Addresses for"
                    options={formats}
                    value={format}
                    change={(v) => {
                      if (exportFormat(v)) select(v)
                    }}
                    disabled={saving}
                  />
                  <Toggle
                    label="Only complete addresses"
                    on={complete}
                    change={check}
                    disabled={saving}
                  />
                </>
              )}
            </section>
          )}
          <small role="status">
            {winners.length ? [count, addresses].filter(Boolean).join(' · ') : 'Choose a photo or two.'}
            {!!current?.printCount && <> · {current.printCount} at print size from the home library</>}
          </small>
          {error && <p role="alert">{error}</p>}
          {error && !current && (
            <button type="button" className="soft" onClick={() => retry(attempt + 1)}>
              Try again
            </button>
          )}
          {picker && (
            <button type="button" className="soft" disabled={saving || !current} onClick={folder}>
              <FolderOpen />
              {saving ? 'Saving…' : 'Save in a folder'}
            </button>
          )}
          {current && !saving && (
            <ShareButton
              label="Share card kit"
              data={{ files: current.kit.entries.map((e) => e.file) }}
            />
          )}
          <button className="solid" type="button" disabled={saving || !current} onClick={download}>
            <Download />
            Download card kit
          </button>
        </>
      )}
    </Sheet>
  )
}
