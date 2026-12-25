import { useState } from 'react'
import { Image as Picture, Folder, FolderOpen, FileImage, Check } from 'lucide-react'
import { Message, Row } from './tableRows'
import { Sheet } from './actionSheet'
import { useDevice } from './deviceContext'
import { Photo } from './libraryPhoto'
import { samples, media, albums } from './sampleLibrary'
import { type Album, type PhotoPick, changedDestination, photoRoom } from './photoActions'
import { usePhotoImport } from './photoImport'
import { FilePicker } from './pickedPhotos'
import { format, plus } from './date'
import { arrange, kinds } from './photoCuration'
import { FolderControls, useFolderFilters, FolderPicker, LocalFolder } from './localFolder'
import type { PhotoFolder } from './photoFolders'
import { exampleIndex, pickIndex, sampleLook } from './photoLooks'

export function PhotoSources({ collection }: { collection: string }) {
  const d = useDevice()
  return (
    <Sheet title="Add photos">
      <section className="card">
        <Row
          icon={<Picture />}
          title="From Photos"
          note="Choose photos and add captions"
          onClick={() => d.show('addPhotos', { collection })}
        />
        <Row
          icon={<FileImage />}
          title="From files"
          note="Choose local files or try the examples"
          onClick={() => d.show('sampleFiles', { collection })}
        />
        <Row
          icon={<FolderOpen />}
          title="Curate a folder"
          note="Compare photos from this device or a sample folder"
          onClick={() => d.show('curate', { collection })}
        />
      </section>
      <small>Local examples only. Use fictional photos in this preview.</small>
    </Sheet>
  )
}
const count = (n: number) => n + (n === 1 ? ' photo' : ' photos')
export function SampleFolder({
  collection: current,
  picks,
  files = false,
}: {
  collection: Album
  picks: PhotoPick[]
  files?: boolean
}) {
  const d = useDevice()
  const { add, adding } = usePhotoImport()
  const [collection] = useState(current)
  const [folder, choose] = useState<number | null>(files ? 0 : (d.sheet?.folder ?? null))
  const [selecting, browse] = useState(false)
  const filters = useFolderFilters()
  const { order, show, filter, hide, toggle } = filters
  const [local, load] = useState<PhotoFolder>()
  const [chosen, update] = useState<number[]>([])
  const title = files ? 'From files' : 'Curate a folder'
  const room = photoRoom(picks.length)
  const already = picks.map(exampleIndex)
  const selected = chosen.filter((i) => !already.includes(i))
  const togglePick = (i: number) =>
    update(selected.includes(i) ? selected.filter((n) => n !== i) : [...selected, i])
  if (current.destination !== collection.destination)
    return (
      <Sheet title={title}>
        <p role="status">{changedDestination}</p>
      </Sheet>
    )
  if (local)
    return (
      <LocalFolder
        data={local}
        collection={collection}
        room={room}
        filters={filters}
        leave={() => load(undefined)}
      />
    )
  if (folder === null || selecting)
    return (
      <Sheet
        title={title}
        back={selecting}
        close={selecting ? () => browse(false) : undefined}
        dismiss={selecting ? () => browse(false) : undefined}
      >
        <FolderPicker open={load} />
        <h3>Choose a sample folder</h3>
        <section className="card">
          {albums.map((name, index) => (
            <Row
              key={name}
              title={name}
              icon={<Folder />}
              note={count(index ? media.filter((p) => p.album === index).length : media.length)}
              onClick={() => {
                if (index !== folder) {
                  update([])
                  filter(kinds[0])
                  toggle(false)
                }
                choose(index)
                browse(false)
              }}
            />
          ))}
        </section>
      </Sheet>
    )
  const items = media
    .filter((p) => !folder || p.album === folder)
    .map((p) => ({
      ref_key: 'sample:' + samples[p.i],
      caption: p.title,
      file: p.file + '.jpg',
      taken_on: plus(d.today, -p.days),
    }))
  const visible = files
    ? items.slice().sort((a, b) => a.file.localeCompare(b.file))
    : arrange(items, order, show, hide, sampleLook, (p) => p.taken_on)
  const queued = [...visible, ...items.filter((p) => !visible.includes(p))].filter((p) =>
    selected.includes(pickIndex(p)),
  )
  const offscreen = queued.filter((p) => !visible.includes(p)).length
  const save = () =>
    void add(
      collection,
      queued.map((p) => ({ index: pickIndex(p), day: p.taken_on })),
      'Added ' + count(queued.length),
      d.close,
    )
  return (
    <Sheet
      title={title}
      actionsBelow
      footer={
        <p className="grow" role="status">
          {selected.length
            ? count(selected.length) +
              ' chosen' +
              (offscreen ? ' · ' + offscreen + ' hidden by the filter' : '')
            : 'Room for ' + count(room)}{' '}
          · {collection.title}
        </p>
      }
      submit={save}
      disabled={adding || !queued.length || queued.length > room}
      label={adding ? 'Adding…' : 'Add ' + queued.length}
    >
      {files ? (
        <>
          <FilePicker collection={collection} disabled={adding || room <= 0} />
          <h3>Example files for {collection.title}</h3>
        </>
      ) : (
        <>
          <div className="wrap">
            <h2 className="grow">
              {albums[folder]} · {count(items.length)}
            </h2>
            <button type="button" className="soft" onClick={() => browse(true)}>
              Choose another folder
            </button>
          </div>
          <FolderControls {...filters} />
          <small>Sample dates, people and rankings. No face detection or photo analysis.</small>
        </>
      )}
      <div className={files ? 'card fileChoices' : 'photoGrid samplePicker sampleFolder'}>
        {visible.map((p) => {
          const i = pickIndex(p),
            on = selected.includes(i),
            exists = already.includes(i)
          const name = files ? p.file : p.caption
          return (
            <button
              type="button"
              key={p.ref_key}
              className={files ? 'row' : ''}
              aria-pressed={on}
              disabled={exists || (!on && selected.length >= room)}
              onClick={() => togglePick(i)}
            >
              <span className="thumbnail">
                <Photo pick={p} decorative />
                {on && <Check />}
              </span>
              <span className="grow">
                {name}
                <small>
                  {exists
                    ? 'Already here'
                    : format(p.taken_on, { month: 'short', day: 'numeric', year: 'numeric' })}
                </small>
              </span>
            </button>
          )
        })}
      </div>
      {!visible.length && <Message>No {show.toLowerCase()} in this sample folder.</Message>}
    </Sheet>
  )
}
