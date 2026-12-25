import { maxHubPhotoSearchQuery, maxHubPhotoSearchPeople } from './contracts/limits'
import { readLibrary, clear, take, type Filters } from './hubBrowser'
import { layer } from './sheets'
import { useState, useEffect } from 'react'
import { Check, Images, FolderPlus, Star, WifiOff } from 'lucide-react'
import { Header } from './toolbar'
import { Message, Row } from './tableRows'
import { SearchBox } from './formControls'
import { Sheet } from './actionSheet'
import { useDevice } from './deviceContext'
import { usePageState } from './pageState'
import { Photo } from './libraryPhoto'
import { format, plus } from './date'
import { libraryOrigin, samePicture } from './hubPhotos'
import { type Album, type PhotoPick, photoRoom } from './photoActions'
import { usePhotoImport } from './photoImport'

import { media, sampleNames, samples } from './sampleLibrary'
const taken = (i: number, day: string) => plus(day, -media.find((m) => m.i === i)!.days)
const picture = (i: number) => ({ ref_key: 'sample:' + samples[i], caption: sampleNames[i] })
const when = (day: string) => format(day, { month: 'long', day: 'numeric', year: 'numeric' })
const count = (n: number) => n + ' photo' + (n === 1 ? '' : 's')
const toggle = <T,>(list: T[], item: T) =>
  list.includes(item) ? list.filter((i) => i !== item) : [...list, item]
function Unavailable({ offline, back }: { offline: boolean; back: () => void }) {
  return (
    <section className="card emptyLibrary stack">
      <WifiOff />
      <Message>
        {offline
          ? 'Can’t reach the home hub right now.'
          : 'The home library is no longer available on this device.'}
      </Message>
      {offline && (
        <p>
          The offline example is selected. Change the address in Settings → Devices to try the sample
          library.
        </p>
      )}
      <button type="button" className="soft" onClick={back}>
        Back to Photos
      </button>
    </section>
  )
}

export function HubLibrary({ collections, back }: { collections: Album[]; back: () => void }) {
  const d = useDevice()
  const [filter, set] = usePageState('hubFilter', clear)
  const [limit, more] = usePageState('hubLimit', take)
  const [chosen, select] = usePageState<number[] | null>(
    'hubSelection',
    d.route.selecting ? [2, 9] : null,
  )
  const [draft, type] = usePageState('libraryWords', filter.words)
  const origin = libraryOrigin(d)
  const searchable = origin?.mode === 'example'
  function change(delta: Partial<Filters>) {
    set({ ...filter, ...delta })
    more(take)
  }
  useEffect(() => {
    if (!searchable || draft === filter.words) return
    const timer = setTimeout(() => change({ words: draft }), 250)
    return () => clearTimeout(timer)
  }, [draft, filter, searchable])
  if (!origin) return <Unavailable offline={false} back={back} />
  const years = Array.from({ length: 6 }, (_, i) => String(Number(d.today.slice(0, 4)) - i))
  let result: ReturnType<typeof readLibrary>
  try {
    result = readLibrary(d.read, origin, filter, limit)
  } catch {
    return <Unavailable offline back={back} />
  }
  const { albums, people, filtering, tooLong, shown, visibleCount, nextLimit } = result
  const canAdd = collections.some((c) => photoRoom(c.pick_count) > 0)
  const show = (items: number[], choosing = false) =>
    d.show('hubPhoto', { items, choosing, added: () => select(null) })
  return (
    <div className="hubLibrary stack">
      <Header
        back={!d.wide && back}
        title="Home library"
        subtitle={d.wide ? 'Photos and tags from the example hub' : undefined}
      >
        {(chosen || (canAdd && visibleCount > 0)) && (
          <button type="button" className="pill" onClick={() => select(chosen ? null : [])}>
            {chosen ? 'Done' : 'Select'}
          </button>
        )}
      </Header>
      <div role="group" aria-label="Albums" className="hubChips">
        {albums.map(({ id, name, asset_count }) => (
          <button key={id} aria-pressed={filter.album === id} onClick={() => change({ album: id })}>
            {name}
            {!!id && <small>{count(asset_count)}</small>}
          </button>
        ))}
      </div>
      {result.searchable && (
        <div
          onKeyDown={(e) => {
            if (e.key === 'Enter') {
              e.preventDefault()
              change({ words: draft })
            }
          }}
        >
          <SearchBox value={draft} change={type} placeholder="Search photos" />
        </div>
      )}
      {!!people.length && (
        <div className="hubChips" role="group" aria-label="People in every photo">
          {people.map(({ id, name }) => (
            <button
              key={id}
              aria-pressed={filter.who.includes(id)}
              disabled={!filter.who.includes(id) && filter.who.length >= maxHubPhotoSearchPeople}
              onClick={() => change({ who: toggle(filter.who, id) })}
            >
              {name}
            </button>
          ))}
        </div>
      )}
      <div className="line hubOptions">
        <select
          className="pill"
          aria-label="Year"
          value={filter.year}
          onChange={(e) => change({ year: e.target.value })}
        >
          <option value="">Any year</option>
          {years.map((year) => (
            <option key={year}>{year}</option>
          ))}
        </select>
        <button
          className="pill"
          aria-pressed={filter.favorites}
          onClick={() => change({ favorites: !filter.favorites })}
        >
          <Star fill={filter.favorites ? 'currentColor' : 'none'} /> Favorites
        </button>
        {filtering && (
          <button
            className="plain"
            onClick={() => {
              type('')
              change({ ...clear, album: filter.album })
            }}
          >
            Clear filters
          </button>
        )}
      </div>
      <div className="wrap hubCount">
        <span className="grow" role="status" aria-atomic="true">
          {tooLong
            ? 'Use up to ' + maxHubPhotoSearchQuery + ' characters.'
            : visibleCount
              ? count(visibleCount)
              : 'No photos match. Try fewer filters.'}
        </span>
        {!d.wide && <small>Example hub</small>}
      </div>
      {!!visibleCount && (
        <div className="photoGrid">
          {shown.map((m) => (
            <button
              key={m.i}
              type="button"
              className="thumbnail"
              aria-label={
                sampleNames[m.i] +
                ', ' +
                (m.day ? when(m.day) : 'No date') +
                (m.favorite ? ', favorite' : '')
              }
              aria-pressed={chosen ? chosen.includes(m.i) : undefined}
              onClick={() => (chosen ? select(toggle(chosen, m.i)) : show([m.i]))}
            >
              <Photo pick={picture(m.i)} decorative />
              {m.favorite && <Star className="favorite" fill="currentColor" />}
              {chosen && <span className="pickMark">{chosen.includes(m.i) && <Check />}</span>}
            </button>
          ))}
        </div>
      )}
      {nextLimit !== undefined && (
        <button className="soft" onClick={() => more(nextLimit)}>
          Show more
        </button>
      )}
      {chosen && (
        <div className="addMany line">
          <span className="grow">{chosen.length} selected</span>
          <button
            type="button"
            className="solid"
            disabled={!chosen.length || !canAdd}
            onClick={() => show(chosen, true)}
          >
            Add to collection
          </button>
        </div>
      )}
      {!canAdd && <p className="muted">A collection with space is needed before you can add photos.</p>}
    </div>
  )
}

export function HubPhoto() {
  const d = useDevice(),
    s = layer(d.sheet, 'hubPhoto')
  const [choosing, choose] = useState(!!s.choosing)
  const origin = libraryOrigin(d)
  const available = !!origin && origin.mode !== 'unavailable'
  const { add, adding, progress } = usePhotoImport(available && choosing)
  if (!available)
    return (
      <Sheet title="Home library">
        <p>This library is no longer available.</p>
      </Sheet>
    )
  const selected: number[] = s.items
  const first = selected[0]
  const collections: Album[] = d
    .read('photo_collections')
    .collections.filter((c: Album) => photoRoom(c.pick_count) > 0)
  return (
    <Sheet
      title={choosing ? 'Add to collection' : sampleNames[first]}
      back={choosing && !s.choosing}
      close={choosing && !s.choosing ? () => choose(false) : undefined}
    >
      {choosing ? (
        <div className="stack">
          <div className="hubProofs" aria-label={count(selected.length)}>
            {selected.map((i) => (
              <Photo key={i} pick={picture(i)} />
            ))}
          </div>
          {adding && <p role="status">{progress}</p>}
          <p>
            Choose where to add {selected.length === 1 ? 'this photo' : count(selected.length)}. Photos
            already there will be skipped.
          </p>
          <section className="card">
            {collections.map((c) => {
              const existing: PhotoPick[] = d.read('photo_collection', { collection: c.id }).picks
              const available = selected.filter((i) => !existing.some((p) => samePicture(p, i)))
              const full = available.length > photoRoom(existing.length)
              const save = () => {
                void add(
                  c,
                  available.map((i) => ({ index: i, day: taken(i, d.today), library: true })),
                  'Added ' + count(available.length) + ' to ' + c.title,
                  (id) => {
                    s.added?.()
                    d.push('photos', { id })
                  },
                )
              }
              return (
                <Row
                  key={c.id}
                  title={c.title}
                  icon={<Images />}
                  note={
                    full
                      ? 'Not enough space'
                      : !available.length
                        ? selected.length === 1
                          ? 'That photo is here already'
                          : 'All these photos are here already'
                        : 'Add ' + count(available.length)
                  }
                  onClick={!adding && !full && available.length ? save : undefined}
                />
              )
            })}
            {!collections.length && <Message>No collections with space for more photos.</Message>}
          </section>
        </div>
      ) : (
        <>
          <div className="hubLarge">
            <Photo pick={picture(first)} />
          </div>
          <p>{when(taken(first, d.today))} · Home library example</p>
          {!!collections.length && (
            <button className="solid" type="button" onClick={() => choose(true)}>
              <FolderPlus />
              Add to collection
            </button>
          )}
        </>
      )}
    </Sheet>
  )
}
