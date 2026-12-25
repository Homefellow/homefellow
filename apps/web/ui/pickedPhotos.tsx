import { useLayoutEffect, useRef, useState } from 'react'
import { Check, ImagePlus } from 'lucide-react'
import { Sheet } from './actionSheet'
import { Field } from './formControls'
import { useDevice } from './deviceContext'
import { type Album, collectionFull } from './photoActions'
import { dateWords } from './factValues'
import { previewPhoto, type PhotoFile } from './photoProof'
import { usePhotoImport } from './photoImport'

export function FilePicker({ collection, disabled }: { collection: Album; disabled?: boolean }) {
  const d = useDevice()
  const ref = useRef<HTMLInputElement>(null)
  if (d.shared) return null
  return (
    <section className="stack smallGap">
      <input
        type="file"
        hidden
        multiple
        ref={ref}
        aria-label="Photo files"
        accept="image/jpeg,image/png,image/webp,image/avif,image/heic,image/heif,image/gif,image/tiff,image/bmp"
        disabled={disabled || !d.active}
        onChange={(e) => {
          const files = Array.from(e.currentTarget.files || [])
          e.currentTarget.value = ''
          if (files.length && d.active)
            d.show('pickedPhotos', {
              collection: collection.id,
              destination: collection.destination,
              files,
            })
        }}
      />
      <button type="button" className="soft" disabled={disabled} onClick={() => ref.current?.click()}>
        <ImagePlus /> Choose photos
      </button>
      <small>
        Use fictional photos. Only small copies and the date taken are shared with this household in your
        browser.
      </small>
    </section>
  )
}

const count = (n: number) => n + (n === 1 ? ' photo' : ' photos')

// A sheet owns the only references to the originals. Discard an in-flight
// decode on Cancel, when changing devices or when Photos is turned off.
export function usePreviews(files: File[], active: boolean, curate = false) {
  const [loaded, show] = useState<{ rows: PhotoFile[]; read: number }>({ rows: [], read: 0 })
  const total = Math.min(300, files.length)
  useLayoutEffect(() => {
    if (!active || loaded.read === total) return
    const controller = new AbortController()
    const rows = loaded.rows.slice()
    async function preview() {
      for (let i = loaded.read; i < total; i++) {
        try {
          rows.push(await previewPhoto(files[i], controller.signal, curate))
        } catch {
          // Invalid files are reported together, without losing readable ones.
        }
        if (controller.signal.aborted) return
        show({ rows: rows.slice(), read: i + 1 })
      }
    }
    void preview()
    return () => controller.abort()
  }, [active, files, total, curate])
  return { rows: loaded.rows, loading: loaded.read < total, read: loaded.read, total }
}

export function PickedPhotos({
  collection,
  files,
  room,
}: {
  collection: Album
  files: File[]
  room: number
}) {
  const d = useDevice()
  const { add, adding, progress } = usePhotoImport()
  const { rows, loading, read, total } = usePreviews(files, d.active)
  const [chosen, choose] = useState<number[]>()
  const [notes, edit] = useState<Record<number, string>>({})
  const [initialRoom] = useState(room)
  const selected = chosen ?? rows.slice(0, initialRoom).map((_, i) => i)
  const skipped = read - rows.length
  const save = () =>
    void add(
      collection,
      selected.map((i) => ({ file: rows[i].file, caption: notes[i] })),
      undefined,
      d.finish,
    )
  return (
    <Sheet
      title="Add photos"
      label={'Add ' + selected.length}
      disabled={loading || adding || !selected.length || selected.length > room}
      submit={save}
    >
      <h3>
        {collection.title} · {count(selected.length)} chosen
      </h3>
      <small>
        Only small copies and the date taken go to the household. The originals stay on this device.
      </small>
      {files.length > total && <p>Showing the first {total} photos.</p>}
      {!room ? <p>{collectionFull}</p> : rows.length > room && <p>Room for {count(room)}.</p>}
      {(progress || loading) && (
        <p role="status">{progress || 'Looking through ' + (read + 1) + ' of ' + total + ' photos…'}</p>
      )}
      {!loading && !!skipped && (
        <p role="status">
          Couldn’t open {skipped} {skipped === 1 ? 'file' : 'files'}. Try a JPEG or PNG.
        </p>
      )}
      {!loading && (
        <div className="photoGrid samplePicker pickedPreviews">
          {rows.map((photo, i) => {
            const on = selected.includes(i)
            return (
              <button
                key={i}
                type="button"
                aria-pressed={on}
                disabled={adding || (!on && selected.length >= room)}
                onClick={() => choose(on ? selected.filter((n) => n !== i) : [...selected, i])}
              >
                <span className="thumbnail">
                  <img className="sample" src={photo.thumbnail} alt={'Photo ' + (i + 1)} />
                  {on && <Check />}
                </span>
                <small aria-hidden={photo.day ? undefined : true}>
                  {photo.day ? dateWords(photo.day) : 'Photo ' + (i + 1)}
                </small>
              </button>
            )
          })}
        </div>
      )}
      {!loading &&
        selected.map((i) => (
          <Field
            key={i}
            label={'Caption for photo ' + (i + 1)}
            value={notes[i] || ''}
            change={(value) => edit({ ...notes, [i]: value })}
            disabled={adding}
            placeholder="Optional"
          />
        ))}
    </Sheet>
  )
}
