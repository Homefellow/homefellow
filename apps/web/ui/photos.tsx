import { maxPicksPerCollection } from './contracts/limits'
import { layer } from './sheets'
import { usePersonalSplit } from './personalSplit'
import { CardKit } from './cardKit'
import { libraryOn } from './hubAccess'
import { HubLibrary } from './hubLibrary'
import { useState, useLayoutEffect, useRef } from 'react'
import {
  Plus,
  Download,
  Star,
  Mail,
  Image as Picture,
  Check,
  Images,
  ImagePlus,
  ListFilter,
  PenLine,
  Ellipsis,
  EllipsisVertical,
  FolderOpen,
  Trash2,
} from 'lucide-react'
import { Header, IndexAdd, More, Back, IconButton } from './toolbar'
import { Row, Message } from './tableRows'
import { Field, Choice, Toggle } from './formControls'
import { Sheet, Confirm } from './actionSheet'
import { useDevice } from './deviceContext'
import { usePageState, usePageCommands } from './pageState'
import { samples, sampleNames } from './sampleLibrary'
import { cardSummary, cardList, years } from './contactBook'
import { Photo } from './libraryPhoto'
import { dateWords } from './factValues'
import {
  type Album,
  type PhotoPick,
  albumDelivery,
  liked,
  vote,
  removeAlbum,
  removePick,
  changedDestination,
  photoRoom,
  collectionFull,
} from './photoActions'
import { usePhotoImport } from './photoImport'
import { FilePicker, PickedPhotos } from './pickedPhotos'
import { PhotoSources, SampleFolder } from './photoSources'
import { usePhotoSort, MarkPhoto, exampleIndex as index } from './photoLooks'
import { kinds } from './photoCuration'
import { mayBePhoto } from './photoFolders'

const groups = [
  ['holiday_card', 'Holiday cards'],
  ['collection', 'Collections'],
  ['frame', 'Frames'],
]
const kindName: Record<string, string> = {
  holiday_card: 'Holiday cards',
  collection: 'Collection',
  frame: 'Frame',
}
function albumGroup(c: Album) {
  return c.kind === 'holiday_card' || c.kind === 'frame' ? c.kind : 'collection'
}
function photos(n: number) {
  return n + (n === 1 ? ' photo' : ' photos')
}
function summary(c: Album) {
  return [
    c.year,
    photos(c.pick_count),
    !!c.vote_count && c.vote_count + (c.vote_count === 1 ? ' like' : ' likes'),
  ]
    .filter(Boolean)
    .join(' · ')
}
function Like({ pick: p, full = false }: { pick: PhotoPick; full?: boolean }) {
  const d = useDevice(),
    voted = liked(d, p)
  return (
    <button
      type="button"
      aria-pressed={voted}
      aria-label={
        full
          ? undefined
          : (voted ? 'Unlike ' : 'Like ') +
            (p.caption || 'photo') +
            (p.votes ? ', ' + p.votes + (p.votes === 1 ? ' like' : ' likes') : '')
      }
      className={'vote ' + (full ? 'soft' : '')}
      onClick={() => vote(d, p)}
    >
      <Star fill={voted ? 'currentColor' : 'none'} />
      {full ? (voted ? 'Liked' : 'Like') : p.votes || ''}
    </button>
  )
}
function Shot({ p, collection }: { p: PhotoPick; collection: string }) {
  const d = useDevice()
  const title = p.caption || 'Photo'
  return (
    <div className="photoCell">
      <button className="thumbnail" onClick={() => d.show('shot', { collection, id: p.id })}>
        <Photo pick={p} />
      </button>
      <div className="line">
        <small className="grow">{title}</small>
        <Like pick={p} />
      </div>
    </div>
  )
}
function usePhotoFilters(collection: string) {
  const { route } = useDevice()
  const [show, filter] = usePageState<string>(
    'show:' + collection,
    route.id === collection && route.groups ? 'Group shots' : 'All photos',
  )
  const [hide, toggle] = usePageState('hide:' + collection, false)
  return { show, filter, hide, toggle }
}
function PhotoFilters() {
  const d = useDevice()
  const { show, filter, hide, toggle } = usePhotoFilters(layer(d.sheet, 'photoFilter').collection)
  return (
    <Sheet title="Show">
      <section className="card">
        {kinds.map((kind) => (
          <Row
            key={kind}
            title={kind}
            arrow={false}
            current={show === kind}
            onClick={() => {
              filter(kind)
              d.close()
            }}
          >
            {show === kind && <Check />}
          </Row>
        ))}
        <Toggle label="Hide similar shots" on={hide} change={toggle} />
      </section>
      <small>
        Group shots have three or more people. Pictures are checked on this device. The examples use
        sample labels.
      </small>
    </Sheet>
  )
}
function Display({ picks, collection }: { picks: PhotoPick[]; collection: string }) {
  const d = useDevice()
  const [order, sort] = usePageState('order:' + collection, 'Most liked')
  const { show, filter, hide, toggle } = usePhotoFilters(collection)
  const { rows, unknown, progress } = usePhotoSort(picks, order, show, hide)
  return (
    <>
      <div className="wrap photoSort">
        <div className="segments" role="group" aria-label="Order">
          {['Most liked', 'Newest', 'Best shots'].map((n) => (
            <button key={n} aria-pressed={order === n} onClick={() => sort(n)}>
              {n}
            </button>
          ))}
        </div>
        {d.layout === 'mac' ? (
          <>
            <Choice label="Show" value={show} change={filter} options={kinds} />
            <button className="chip" aria-pressed={hide} onClick={() => toggle(!hide)}>
              <Images />
              Hide similar shots
            </button>
          </>
        ) : (
          <button
            type="button"
            className="icon showPhotos"
            aria-label="Show"
            aria-haspopup="dialog"
            data-filtered={hide || show !== 'All photos' || undefined}
            onClick={() => d.show('photoFilter', { collection })}
          >
            <ListFilter />
          </button>
        )}
      </div>
      {(show !== 'All photos' || order === 'Best shots' || hide) && (
        <small role="status">
          {show !== 'All photos' && show + ' · '}
          {progress || rows.length + ' of ' + photos(picks.length)}
          {!!unknown &&
            !progress &&
            show !== 'All photos' &&
            ' · People unknown in ' +
              photos(unknown) +
              '. Open a photo in All photos to set the count here.'}
        </small>
      )}
      {rows.length ? (
        <div className="photoGrid">
          {rows.map((p) => (
            <Shot p={p} key={p.id} collection={collection} />
          ))}
        </div>
      ) : progress ? null : (
        <Message>No {show.toLowerCase()} here.</Message>
      )}
    </>
  )
}
function AlbumButtons({ c }: { c: Album }) {
  const d = useDevice()
  const collection = c.id
  if (!d.adult && (!c.pick_count || !photoRoom(c.pick_count))) return null
  return (
    <>
      {c.pick_count > 0 && photoRoom(c.pick_count) > 0 && (
        <IconButton
          label="Add photos"
          icon={ImagePlus}
          onClick={() => d.show('addPhotos', { collection })}
        />
      )}
      {d.adult && (
        <IconButton
          label="More"
          icon={d.android ? EllipsisVertical : Ellipsis}
          onClick={() => d.show('collectionMenu', { collection })}
        />
      )}
    </>
  )
}

function Collection({ c, back }: { c: Album; back: () => void }) {
  const d = useDevice(),
    collection = c.id,
    year = c.year || d.today.slice(0, 4)
  const picks = d.read('photo_collection', { collection }).picks
  const book = d.appAccess.has('contacts')
  const mac = d.layout === 'mac'
  const full = !photoRoom(picks.length)
  const exportKit = (
    <button className="chip" disabled={!picks.length} onClick={() => d.show('cardKit', { collection })}>
      Export card kit
    </button>
  )
  const addressBook = book && (
    <button className="chip" onClick={() => d.push('contacts', { year, card: true })}>
      Open address book
    </button>
  )
  const add = () => d.show(mac ? 'photoSources' : 'addPhotos', { collection })
  const [drop, highlight] = useState(false)
  return (
    <div
      className="stack photoCollection"
      data-drop={drop || undefined}
      onDragOver={(e) => {
        if (d.shared || !d.active || d.sheet || !e.dataTransfer.types.includes('Files')) return
        e.preventDefault()
        highlight(true)
      }}
      onDragLeave={(e) => {
        if (!(e.relatedTarget instanceof Node) || !e.currentTarget.contains(e.relatedTarget))
          highlight(false)
      }}
      onDrop={(e) => {
        highlight(false)
        if (d.shared || !d.active || d.sheet) return
        const files = Array.from(e.dataTransfer.files)
        if (!files.some(mayBePhoto)) return
        e.preventDefault()
        if (full) d.alert(collectionFull)
        else d.show('pickedPhotos', { collection, destination: c.destination, files })
      }}
    >
      {drop && <p className="dropHint">Drop to add</p>}
      <Header
        title={c.title}
        subtitle={[kindName[albumGroup(c)], c.year, c.pick_count + ' of ' + maxPicksPerCollection]
          .filter(Boolean)
          .join(' · ')}
        back={!d.wide && back}
      >
        {mac ? (
          <>
            {d.adult && <More onClick={() => d.show('collectionMenu', { collection })} />}
            {!full &&
              (d.wide ? (
                <button className="solid" onClick={add}>
                  <Plus />
                  Add photos
                </button>
              ) : (
                <IconButton label="Add photos" className="pill" icon={Plus} onClick={add} />
              ))}
          </>
        ) : (
          (!d.wide || d.android) && (
            <div className="pill">
              <AlbumButtons c={c} />
            </div>
          )
        )}
      </Header>
      {full && <p>{collectionFull}</p>}
      {c.note && <p>{c.note}</p>}
      {c.kind === 'holiday_card' && (
        <section className="card wrap cardBanner">
          <Mail />
          <div className="grow">
            <h2 className="sectionTitle">Holiday card</h2>
            {book && <small>{cardSummary(cardList(d, year), year)}</small>}
          </div>
          {mac ? (
            <>
              {addressBook}
              {exportKit}
            </>
          ) : (
            <div className="wrap">
              {exportKit}
              {addressBook}
            </div>
          )}
        </section>
      )}
      {!picks.length ? (
        <div className="emptyCollection stack">
          <Picture />
          <h2>No photos yet</h2>
          {mac ? (
            <div className="wrap photoDrop">
              <button className="soft" onClick={() => d.show('addPhotos', { collection })}>
                From Photos
              </button>
              <button className="soft" onClick={() => d.show('sampleFiles', { collection })}>
                From files
              </button>
              <button className="soft" onClick={() => d.show('curate', { collection })}>
                <FolderOpen />
                Curate a folder
              </button>
              <small>Or drop fictional photos here.</small>
            </div>
          ) : (
            <button className="soft" onClick={add}>
              Add photos
            </button>
          )}
        </div>
      ) : (
        <Display picks={picks} collection={collection} />
      )}
    </div>
  )
}
export function Photos() {
  const d = useDevice()
  const pane = usePersonalSplit('Photos')
  const items: Album[] = d.read('photo_collections').collections
  const mac = d.layout === 'mac'
  const split = !mac && d.wide && !!(items.length || libraryOn(d))
  const column = useRef<HTMLDivElement>(null)
  // A tablet changes its selection in place. When the columns fold,
  // Back returns to the index in one step regardless of prior selections.
  const [id, select] = usePageState<string>('selection', d.route.library ? 'library' : d.route.id || '')
  const showLibrary = id === 'library'
  const back = d.route.id || d.route.library ? d.back : () => select('')
  const open = (next: string) => {
    pane.reveal()
    if (split) select(next)
    else d.push('photos', next === 'library' ? { library: true } : { id: next })
  }
  const selected = showLibrary
    ? undefined
    : (items.find((c) => c.id === id) ?? (d.wide ? items[0] : undefined))
  usePageCommands(mac ? 'mac' : 'tablet', (key) => {
    if (key === 'n' && d.adult) d.show('editCollection')
    else if (key === 'e' && d.adult && selected && !pane.browsing)
      d.show('editCollection', { collection: selected.id })
    else return false
    return true
  })
  useLayoutEffect(() => {
    const list = column.current
    if (!list || !d.wide) return
    const reveal = () =>
      list
        .querySelector('.collectionCard.selected')
        ?.scrollIntoView({ inline: 'nearest', block: 'nearest' })
    const observer = new ResizeObserver(reveal)
    observer.observe(list)
    reveal()
    return () => observer.disconnect()
  }, [d.wide, showLibrary, selected?.id, pane.index])
  const detail = showLibrary ? (
    <HubLibrary collections={items} back={back} />
  ) : selected ? (
    <Collection key={selected.id} c={selected} back={back} />
  ) : (
    <div className="stack">
      {!d.wide && <Back action={back} />}
      <Message>{id ? 'This collection has been removed.' : 'Choose a collection.'}</Message>
    </div>
  )
  if (!d.wide && (id || showLibrary)) return detail
  const list = (
    <div className="stack collectionList" ref={column}>
      {(!split || d.android) && (
        <Header
          title="Photos"
          back={!d.wide || d.android}
          subtitle={
            (mac && d.wide) || d.android
              ? items.length +
                (items.length === 1 ? ' collection · ' : ' collections · ') +
                photos(items.reduce((n, c) => n + c.pick_count, 0))
              : undefined
          }
        >
          {d.adult &&
            (mac || !!items.length) &&
            (mac ? (
              <button
                className={'newPhotoCollection ' + (items.length ? 'chip' : 'solid')}
                aria-label="New collection"
                title="New collection"
                onClick={() => d.show('editCollection')}
              >
                <Plus />
                <span>New collection</span>
              </button>
            ) : (
              <IndexAdd label="New collection" onClick={() => d.show('editCollection')} />
            ))}
        </Header>
      )}
      {!items.length && (
        <section className="emptyCollection stack">
          <Images />
          <h2>No collections yet</h2>
          {d.adult && (
            <>
              <button
                className="solid"
                onClick={() => d.show('editCollection', { kind: 'holiday_card' })}
              >
                Holiday cards
              </button>
              <button className="soft" onClick={() => d.show('editCollection')}>
                New collection
              </button>
            </>
          )}
        </section>
      )}
      <div
        className="collectionGroups"
        onKeyDown={(event) => {
          if (!d.wide || event.altKey || event.metaKey || event.ctrlKey || event.shiftKey) return
          const buttons = [
            ...event.currentTarget.querySelectorAll<HTMLButtonElement>('.collectionCard button.row'),
          ]
          const at = buttons.indexOf(event.target as HTMLButtonElement)
          if (
            at < 0 ||
            !['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(event.key)
          )
            return
          const next =
            event.key === 'Home'
              ? buttons[0]
              : event.key === 'End'
                ? buttons.at(-1)
                : buttons[at + (['ArrowUp', 'ArrowLeft'].includes(event.key) ? -1 : 1)]
          event.preventDefault()
          if (next) {
            next.click()
            const current = event.currentTarget.closest('.device')
            requestAnimationFrame(() =>
              current?.querySelector<HTMLButtonElement>('.collectionCard.selected button.row')?.focus(),
            )
          }
        }}
      >
        {groups.map(([kind, title]) => {
          const group = items.filter((c) => albumGroup(c) === kind)
          return group.length ? (
            <div key={kind} className="stack smallGap collectionGroup">
              <h2 className="sectionTitle">{title}</h2>
              {group.map((c) => {
                const cover = c.pick_count
                  ? d.read('photo_collection', { collection: c.id }).picks[0]
                  : null
                const more = () => d.show('collectionMenu', { collection: c.id })
                return (
                  <section
                    key={c.id}
                    className={'card line collectionCard ' + (selected?.id === c.id ? 'selected' : '')}
                  >
                    <Row
                      title={c.title}
                      note={summary(c)}
                      onMenu={d.adult ? more : undefined}
                      current={selected?.id === c.id}
                      icon={
                        <span className="cover" aria-hidden>
                          {cover ? <Photo pick={cover} /> : <Picture />}
                        </span>
                      }
                      arrow={!d.wide}
                      onClick={() => {
                        if (!d.wide || pane.browsing || selected?.id !== c.id) open(c.id)
                      }}
                    >
                      {mac && c.pick_count > 0 && (
                        <span className="collectionCount">{c.pick_count}</span>
                      )}
                    </Row>
                    {d.adult && d.wide && mac && (
                      <IconButton icon={Ellipsis} label={'Manage ' + c.title} onClick={more} />
                    )}
                  </section>
                )
              })}
            </div>
          ) : null
        })}
        {!!libraryOn(d) && (
          <section className={'card collectionCard line' + (showLibrary ? ' selected' : '')}>
            <Row
              title="Home library"
              icon={
                <span className="cover">
                  <Images />
                </span>
              }
              note="Photos from the example hub"
              arrow={!d.wide}
              onClick={() => {
                if (!showLibrary) open('library')
              }}
            />
          </section>
        )}
      </div>
    </div>
  )
  return d.wide && (items.length || libraryOn(d)) ? (
    <div className="library photoLibrary" {...pane.panes}>
      {split && !d.android && (
        <div className="photoToolbar">
          {pane.toggle}
          <h1>Photos</h1>
          <div className="pill">
            {d.adult && !!items.length && (
              <IconButton label="New collection" icon={Plus} onClick={() => d.show('editCollection')} />
            )}
            {!pane.browsing && selected && <AlbumButtons c={selected} />}
          </div>
        </div>
      )}
      {pane.index && list}
      <div className="libraryDetail">{detail}</div>
    </div>
  ) : (
    list
  )
}
export function IncomingPhotos() {
  const d = useDevice()
  const { add, adding } = usePhotoImport()
  const choices = [6, 7, 9]
  const [selected, pick] = useState(choices)
  const collections: Album[] = d.read('photo_collections').collections
  return (
    <Sheet title="Save to Photos">
      <h2>{adding ? 'Adding photos…' : photos(selected.length)}</h2>
      <div className="photoGrid samplePicker">
        {choices.map((i) => (
          <button
            type="button"
            key={i}
            aria-label={sampleNames[i]}
            disabled={adding}
            aria-pressed={selected.includes(i)}
            onClick={() =>
              pick(selected.includes(i) ? selected.filter((j) => j !== i) : [...selected, i])
            }
          >
            <span className="thumbnail">
              <Photo decorative pick={{ ref_key: 'sample:' + samples[i] }} />
              {selected.includes(i) && <Check />}
            </span>
            <small>{sampleNames[i]}</small>
          </button>
        ))}
      </div>
      <p>Choose a collection to save the selected examples. Pictures already there will be skipped.</p>
      {!collections.length && !d.adult && <small>A grown-up can make a collection first.</small>}
      <section className="card">
        {collections.map((c) => {
          const existing = d.read('photo_collection', { collection: c.id }).picks
          const available = selected.filter((i) => !existing.some((p) => index(p) === i))
          const full = available.length > photoRoom(existing.length)
          const save = () => {
            void add(
              c,
              available.map((index) => ({ index, day: d.today })),
              'Added ' + photos(available.length),
              (id) => d.push('photos', { id }),
            )
          }
          return (
            <Row
              key={c.id}
              icon={<Images />}
              title={c.title}
              note={
                full
                  ? 'Collection full'
                  : !selected.length
                    ? summary(c)
                    : !available.length
                      ? 'Already here'
                      : 'Add ' + photos(available.length)
              }
              onClick={!adding && available.length && !full ? save : undefined}
            />
          )
        })}
      </section>
      {d.adult && (
        <button
          className="soft"
          type="button"
          disabled={adding || !selected.length}
          onClick={() => d.show('editCollection', { incoming: selected })}
        >
          <Plus />
          New collection
        </button>
      )}
    </Sheet>
  )
}

function CollectionForm({ c: current }: { c?: Album }) {
  const [c] = useState(current)
  const [deliver] = useState(() => albumDelivery(c))
  const { add, adding, progress } = usePhotoImport()
  const d = useDevice(),
    currentYear = d.today.slice(0, 4)
  const [kind, set] = useState(c?.kind || d.sheet?.kind || 'collection')
  const [year, select] = useState(c?.year || (!c && kind === 'holiday_card' ? currentYear : ''))
  const [title, edit] = useState(c?.title || '')
  const [note, text] = useState(c?.note || '')
  const example =
    kind === 'holiday_card'
      ? (year || currentYear) + ' holiday cards'
      : kind === 'frame'
        ? 'Kitchen frame'
        : 'Summer at the lake'
  function save() {
    const fields = { title: title.trim(), kind, year: year || null, note: note.trim() || null }
    if (!c) {
      if (d.sheet?.incomingFiles) {
        void add(fields, d.sheet.incomingFiles, undefined, (id) => d.push('photos', { id }))
        return
      }
      const incoming = d.sheet?.incoming
      if (incoming) {
        void add(
          fields,
          incoming.map((index) => ({ index, day: d.today })),
          'Added ' + photos(incoming.length),
          (id) => d.push('photos', { id }),
        )
        return
      }
    }
    const id = deliver(d, fields)
    if (!id) return
    if (c) d.finish()
    else d.push('photos', { id })
  }
  return (
    <Sheet
      title={c?.title || 'New collection'}
      submit={save}
      disabled={adding || !title.trim()}
      label={adding ? 'Adding…' : c ? 'Save' : 'Create'}
    >
      <Field label="Title" value={title} change={edit} placeholder={example} disabled={adding} />
      {d.sheet?.incomingFiles && <p role="status">{progress || photos(d.sheet.incomingFiles.length)}</p>}
      <section className="card">
        <h3>What’s it for?</h3>
        {[
          ['collection', 'Photos to pick from together.'],
          ['holiday_card', 'The photos for this year’s card.'],
          ['frame', 'Shown on the family screen.'],
        ].map(([k, n]) => (
          <Row
            key={k}
            title={kindName[k]}
            note={n}
            arrow={false}
            onClick={
              adding
                ? undefined
                : () => {
                    set(k)
                    if (k === 'holiday_card' && !year) select(currentYear)
                  }
            }
          >
            {kind === k && <Check />}
          </Row>
        ))}
      </section>
      <Choice
        label="Year"
        options={[['', 'No year'], ...new Set([...years(d), year].filter(Boolean))]}
        value={year}
        change={select}
        disabled={adding}
      />
      <Field
        label="Note"
        value={note}
        change={text}
        type="textarea"
        placeholder="Pick by December 1"
        disabled={adding}
      />
    </Sheet>
  )
}
function RemoveCollection({ current }: { current: Album }) {
  const d = useDevice()
  const [opened] = useState(current)
  return (
    <Confirm
      title={'Remove ' + opened.title + '?'}
      text="This collection will be removed for everyone. You can undo this."
      blocked={
        opened.revision !== current.revision
          ? 'This collection changed. Check the latest photos first.'
          : undefined
      }
      action={() => {
        if (removeAlbum(d, opened)) d.go('photos')
      }}
    />
  )
}
function AddPhotos({ c, picks }: { c: Album; picks: PhotoPick[] }) {
  const [target] = useState(c)
  const changed = c.destination !== target.destination
  const d = useDevice()
  const [chosen, select] = useState<number[]>([])
  const [notes, edit] = useState<Record<number, string>>({})
  const [day, set] = useState(d.today)
  const already = picks.map(index)
  const selected = chosen.filter((i) => !already.includes(i))
  const space = photoRoom(picks.length)
  const { add, adding } = usePhotoImport()
  const save = () =>
    void add(
      target,
      selected.map((index) => ({ index, caption: notes[index]?.trim(), day: day || undefined })),
      'Added ' + photos(selected.length),
      d.close,
    )
  return (
    <Sheet
      title="Add photos"
      label={adding ? 'Adding…' : 'Add ' + selected.length}
      disabled={changed || adding || !selected.length || selected.length > space}
      submit={save}
    >
      {changed && <p role="status">{changedDestination}</p>}
      <FilePicker collection={target} disabled={changed || adding || space <= 0} />
      <h3>Sample photos</h3>
      <div className="photoGrid samplePicker">
        {samples.map((key, i) => (
          <button
            type="button"
            key={key}
            aria-pressed={selected.includes(i)}
            disabled={adding || already.includes(i)}
            onClick={() => select(chosen.includes(i) ? chosen.filter((n) => n !== i) : [...chosen, i])}
          >
            <span className="thumbnail">
              <Photo pick={{ ref_key: 'sample:' + key, caption: sampleNames[i] }} />
              {selected.includes(i) && <Check />}
            </span>
            <small>{already.includes(i) ? 'Already here' : 'Choose'}</small>
          </button>
        ))}
      </div>
      {already.length === samples.length && <p>Every sample photo is here.</p>}
      {selected.map((i) => (
        <Field
          key={i}
          label={'Caption for ' + sampleNames[i]}
          placeholder={sampleNames[i]}
          value={notes[i] || ''}
          disabled={adding}
          change={(s) => edit({ ...notes, [i]: s })}
        />
      ))}
      {!!selected.length && (
        <Field label="Taken on" value={day} type="date" change={set} disabled={adding} />
      )}
      {selected.length > space && <p>Room for {space} more photos.</p>}
    </Sheet>
  )
}
function FullPhoto({ p }: { p: PhotoPick }) {
  const d = useDevice()
  const people = d.family.filter((person) => p.voters.includes(person.id)).map((person) => person.name)
  return (
    <Sheet title={p.caption || 'Photo'}>
      <div className="fullSample">
        <Photo pick={p} />
      </div>
      {p.taken_on && <h3>Taken {dateWords(p.taken_on)}</h3>}
      {!!people.length && (
        <p>
          {new Intl.ListFormat('en').format(people)} {people.length === 1 ? 'likes' : 'like'} this
        </p>
      )}
      {p.added_by && <small>Picked by {d.entity(p.added_by)?.name || 'the household'}</small>}
      <Like pick={p} full />
      {p.file && d.home.picture(d.index, p.file) && <MarkPhoto pick={p} />}
      {d.adult && (
        <button
          type="button"
          className="danger"
          onClick={() => {
            if (removePick(d, p)) d.close()
          }}
        >
          Take out
        </button>
      )}
    </Sheet>
  )
}
export function PhotoSheet() {
  const d = useDevice(),
    s = layer(
      d.sheet,
      'photoFilter',
      'editCollection',
      'removeCollection',
      'shot',
      'cardKit',
      'photoSources',
      'sampleFiles',
      'curate',
      'addPhotos',
      'pickedPhotos',
      'collectionMenu',
    ),
    collection = s.collection
  if (!collection && s.name === 'editCollection') return <CollectionForm />
  const c = d.read('photo_collections').collections.find((p) => p.id === collection)
  if (!c)
    return (
      <Sheet title="Photos">
        <Message>This collection was removed.</Message>
      </Sheet>
    )
  const picks = d.read('photo_collection', { collection: c.id }).picks
  switch (s.name) {
    case 'photoFilter':
      return <PhotoFilters />
    case 'editCollection':
      return <CollectionForm key={c.id} c={c} />
    case 'removeCollection':
      return <RemoveCollection key={c.id} current={c} />
    case 'shot': {
      const p = picks.find((p) => p.id === s.id)
      return p ? <FullPhoto p={p} /> : <Sheet title="Photos">This photo was taken out.</Sheet>
    }
    case 'cardKit':
      return <CardKit c={c} picks={picks} />
    case 'photoSources':
      return <PhotoSources collection={s.collection} />
    case 'sampleFiles':
    case 'curate':
      return <SampleFolder key={c.id} collection={c} picks={picks} files={s.name === 'sampleFiles'} />
    case 'addPhotos':
      return <AddPhotos key={c.id} c={c} picks={picks} />
    case 'pickedPhotos':
      if (s.destination !== c.destination)
        return (
          <Sheet title="Add photos">
            <Message>{changedDestination}</Message>
          </Sheet>
        )
      return <PickedPhotos key={c.id} collection={c} files={s.files} room={photoRoom(picks.length)} />
    default:
      return (
        <Sheet title={c.title}>
          <section className="card">
            <Row
              title="Edit"
              icon={<PenLine />}
              onClick={() => d.show('editCollection', { collection })}
            />
            {d.layout === 'mac' && c.kind === 'holiday_card' && (
              <Row
                title="Export card kit"
                icon={<Download />}
                onClick={() => d.show('cardKit', { collection: s.collection })}
              />
            )}
            <Row
              title="Remove"
              icon={<Trash2 />}
              className="danger"
              onClick={() => d.show('removeCollection', { collection: s.collection })}
            />
          </section>
        </Sheet>
      )
  }
}
