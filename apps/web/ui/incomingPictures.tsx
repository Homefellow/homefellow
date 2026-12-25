import { maxPicksPerCollection } from './contracts/limits'
import { useState } from 'react'
import { Check, Images, Plus } from 'lucide-react'
import { Row } from './tableRows'
import { Sheet } from './actionSheet'
import { useDevice } from './deviceContext'
import { type Album, photoRoom } from './photoActions'
import { usePreviews } from './pickedPhotos'
import { usePhotoImport } from './photoImport'
import { dateWords } from './factValues'

const photos = (n: number) => n + (n === 1 ? ' photo' : ' photos')

// Shared files have no destination until the person chooses one. This
// component mounts only after the app and the personal device are checked.
export function IncomingPictures({ files }: { files: File[] }) {
  const d = useDevice()
  const { add, adding, progress } = usePhotoImport()
  const { rows, loading, read, total } = usePreviews(files, d.active)
  const [selection, choose] = useState<number[]>()
  const selected = selection ?? rows.slice(0, maxPicksPerCollection).map((_, i) => i)
  const choices = selected.map((i) => ({ file: rows[i].file }))
  const collections: Album[] = d.read('photo_collections').collections
  if (loading)
    return (
      <Sheet title="Save to Photos">
        <p role="status">
          Looking through {read + 1} of {total} photos…
        </p>
      </Sheet>
    )
  return (
    <Sheet title="Save to Photos">
      <h2 role="status">{progress || photos(selected.length)}</h2>
      {files.length > total && <small>Showing the first {total} photos.</small>}
      {rows.length < read && <p>Couldn’t open {read - rows.length} of these files. Try JPEG or PNG.</p>}
      {rows.length > maxPicksPerCollection && (
        <small>Choose up to {maxPicksPerCollection} photos.</small>
      )}
      {rows.length > 0 && (
        <>
          <div className="photoGrid samplePicker pickedPreviews">
            {rows.map((row, i) => {
              const on = selected.includes(i)
              return (
                <button
                  key={i}
                  type="button"
                  aria-pressed={on}
                  disabled={adding || (!on && selected.length >= maxPicksPerCollection)}
                  onClick={() => choose(on ? selected.filter((n) => n !== i) : [...selected, i])}
                >
                  <span className="thumbnail">
                    <img className="sample" src={row.thumbnail} alt={'Photo ' + (i + 1)} />
                    {on && <Check />}
                  </span>
                  {row.day && <small>{dateWords(row.day)}</small>}
                </button>
              )
            })}
          </div>
          <p>
            Choose a collection to save small copies and the date taken. Photos already there will be
            skipped.
          </p>
          {!collections.length && !d.adult && <small>A grown-up can make a collection first.</small>}
          {!!collections.length && (
            <section className="card">
              {collections.map((c) => {
                const room = photoRoom(c.pick_count)
                const fits = selected.length > 0 && selected.length <= room
                return (
                  <Row
                    key={c.id}
                    title={c.title}
                    icon={<Images />}
                    note={
                      !room
                        ? 'Collection full'
                        : fits
                          ? 'Add ' + photos(selected.length)
                          : 'Room for ' + photos(room)
                    }
                    onClick={
                      !adding && fits
                        ? () => void add(c, choices, undefined, (id) => d.push('photos', { id }))
                        : undefined
                    }
                  />
                )
              })}
            </section>
          )}
          {d.adult && (
            <button
              className="soft"
              type="button"
              disabled={adding || !selected.length}
              onClick={() => d.show('editCollection', { incomingFiles: choices })}
            >
              <Plus />
              New collection
            </button>
          )}
        </>
      )}
    </Sheet>
  )
}
