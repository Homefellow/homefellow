import { useState, useRef, useLayoutEffect, type DragEvent } from 'react'
import { FolderOpen, Check, Images } from 'lucide-react'
import { Message } from './tableRows'
import { Sheet } from './actionSheet'
import { useDevice } from './deviceContext'
import { arrange, kinds } from './photoCuration'
import { PeopleCount } from './photoLooks'
import { droppedFolder, photoFolder, type PhotoFolder } from './photoFolders'
import { usePhotoImport } from './photoImport'
import { usePreviews } from './pickedPhotos'
import { dateWords } from './factValues'
import type { Album } from './photoActions'
const count = (n: number) => n + (n === 1 ? ' photo' : ' photos')
export function useFolderFilters() {
  const [order, sort] = useState('Best shots')
  const [show, filter] = useState(kinds[0])
  const [hide, toggle] = useState(false)
  return { order, sort, show, filter, hide, toggle }
}
type Filters = ReturnType<typeof useFolderFilters>
export function FolderControls({ order, sort, show, filter, hide, toggle }: Filters) {
  return (
    <div className="wrap folderControls">
      <div className="segments" role="group" aria-label="Show">
        {kinds.map((label) => (
          <button type="button" key={label} aria-pressed={show === label} onClick={() => filter(label)}>
            {label}
          </button>
        ))}
      </div>
      <button className="chip" type="button" aria-pressed={hide} onClick={() => toggle(!hide)}>
        <Images />
        Hide similar shots
      </button>
      <div className="segments" role="group" aria-label="Order">
        {['Best shots', 'Newest'].map((label) => (
          <button type="button" key={label} aria-pressed={order === label} onClick={() => sort(label)}>
            {label}
          </button>
        ))}
      </div>
    </div>
  )
}
export function FolderPicker({ open }: { open: (folder: PhotoFolder) => void }) {
  const d = useDevice()
  const input = useRef<HTMLInputElement>(null)
  const [reading, busy] = useState(false)
  const [error, warn] = useState('')
  const [over, target] = useState(false)
  const request = useRef<AbortController | null>(null)
  const active = d.active && !d.shared && d.appAccess.has('photos')
  useLayoutEffect(() => {
    if (!active) busy(false)
    return () => request.current?.abort()
  }, [active])
  async function drop(e: DragEvent) {
    e.preventDefault()
    target(false)
    if (!active || reading) return
    const controller = new AbortController()
    request.current = controller
    busy(true)
    warn('')
    try {
      const data = await droppedFolder(e.dataTransfer, controller.signal)
      if (!controller.signal.aborted) open(data)
    } catch {
      if (!controller.signal.aborted) warn('Couldn’t open that folder. Choose it again.')
    } finally {
      if (!controller.signal.aborted) busy(false)
    }
  }
  return (
    <div
      className="folderIntro folderPicker stack smallGap"
      data-drop={over || undefined}
      onDragOver={(e) => {
        e.preventDefault()
        target(true)
      }}
      onDragLeave={(e) => {
        if (!(e.relatedTarget instanceof Node) || !e.currentTarget.contains(e.relatedTarget))
          target(false)
      }}
      onDrop={drop}
    >
      <FolderOpen />
      <h2>Drop a folder of photos here</h2>
      <input
        type="file"
        multiple
        hidden
        ref={input}
        {...{ webkitdirectory: '' }}
        aria-label="Photo folder"
        disabled={!active || reading}
        onChange={(e) => {
          const files = Array.from(e.currentTarget.files || [])
          e.currentTarget.value = ''
          if (active && files.length) open(photoFolder(files))
        }}
      />
      <button
        type="button"
        className="solid"
        disabled={!active || reading}
        onClick={() => input.current?.click()}
      >
        Choose a folder
      </button>
      <small>
        Use fictional pictures. The first 300 photos are compared here on your device. You can also drop
        individual photos.
      </small>
      {reading && <p role="status">Opening folder…</p>}
      {error && <p role="alert">{error}</p>}
    </div>
  )
}

export function LocalFolder({
  data,
  collection,
  room,
  filters,
  leave,
}: {
  data: PhotoFolder
  collection: Album
  room: number
  filters: Filters
  leave: () => void
}) {
  const d = useDevice()
  const { rows, read, loading, total } = usePreviews(data.files, d.active, true)
  const { add, adding, progress } = usePhotoImport()
  const [selected, choose] = useState<number[]>([])
  const [manual, mark] = useState<Record<number, number | undefined>>({})
  const [editing, edit] = useState(false)
  const { order, show, hide } = filters
  const items = loading ? [] : rows.map((p, i) => ({ ...p, i }))
  const visible = arrange(
    items,
    order,
    show,
    hide,
    (p) => p.score && { ...p.score, faces: p.score.faces ?? manual[p.i] },
    (p) => p.sortDate,
  )
  const unseen = items.filter((p) => selected.includes(p.i) && !visible.includes(p))
  const chosen = [...visible.filter((p) => selected.includes(p.i)), ...unseen]
  const save = () =>
    void add(
      collection,
      chosen.map((p) => ({ file: p.file })),
      undefined,
      d.finish,
    )
  const unknown = items.some((p) => p.score?.faces === undefined)
  const scanning = loading ? 'Looking through ' + (read + 1) + ' of ' + total + ' photos…' : ''
  return (
    <Sheet
      title="Curate a folder"
      actionsBelow
      label={'Add ' + selected.length}
      submit={save}
      disabled={loading || adding || !chosen.length || chosen.length > room}
      footer={
        <p role="status" className="grow">
          {progress ||
            scanning ||
            (selected.length
              ? count(selected.length) +
                ' chosen' +
                (unseen.length ? ' · ' + unseen.length + ' hidden by the filter' : '')
              : 'Room for ' + count(room))}{' '}
          · {collection.title}
        </p>
      }
    >
      <div className="wrap">
        <h2 className="grow">
          {data.title} · {data.more ? 'the first 300 photos' : count(total)}
        </h2>
        <button type="button" className="soft" disabled={adding} onClick={leave}>
          Choose another folder
        </button>
      </div>
      {!loading && !items.length && <Message>No photos in that folder. Try another.</Message>}
      {!!items.length && (
        <>
          <FolderControls {...filters} />
          {read > items.length && <small>Couldn’t open {read - items.length} of these files.</small>}
          {unknown && (
            <div className="wrap">
              <small className="grow">
                This browser couldn’t count people in every photo. Mark them here to use the filters.
              </small>
              <button
                type="button"
                className="chip"
                aria-pressed={editing}
                disabled={adding}
                onClick={() => {
                  if (!editing) filters.filter('All photos')
                  edit(!editing)
                }}
              >
                {editing ? 'Done marking' : 'Mark people'}
              </button>
            </div>
          )}
          {!visible.length && <Message>No {show.toLowerCase()} here.</Message>}
          <div className="photoGrid samplePicker sampleFolder curatedFolder">
            {visible.map((p) => {
              const on = selected.includes(p.i)
              return (
                <div className="stack smallGap" key={p.i}>
                  <button
                    type="button"
                    aria-pressed={on}
                    disabled={adding || (!on && selected.length >= room)}
                    onClick={() => choose(on ? selected.filter((n) => n !== p.i) : [...selected, p.i])}
                  >
                    <span className="thumbnail">
                      <img className="sample" src={p.thumbnail} alt="" />
                      {on && <Check />}
                    </span>
                    <span className="grow">
                      {p.file.name}
                      {p.day && <small>{dateWords(p.day)}</small>}
                    </span>
                  </button>
                  {editing && p.score?.faces === undefined && (
                    <PeopleCount
                      label={'People in ' + p.file.name}
                      value={manual[p.i]}
                      change={(n) => mark({ ...manual, [p.i]: n })}
                    />
                  )}
                </div>
              )
            })}
          </div>
          {selected.length > room && <p>Room for {count(room)}. Choose fewer photos.</p>}
        </>
      )}
    </Sheet>
  )
}
