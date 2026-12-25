import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { Check, X, Trash2 } from 'lucide-react'
import { Choice, Toggle } from './formControls'
import { Sheet } from './actionSheet'
import { useDevice, type DeviceState } from './deviceContext'
import { CodePad, screenGrownUps } from './pad'
import { samples, sampleNames, sampleUrl } from './sampleLibrary'
import { albumSlides, collectionSlide, frameAlbums, type FrameSlide } from './frameHub'
import { address } from './hubAccess'
import { params, scenario } from './browserMode'
import type { TabletPhoto } from './store'
import { makeTabletPhoto } from './photoProof'
import { usePhotoURLs } from './tabletPhotos'
import type { Album, PhotoPick } from './photoActions'

const paintings = [
  'plate-day',
  'plate-midday',
  'golden-plate',
  'hero-plate',
  'plate-night',
  'ending-night',
]
const intervals = [
  ['30', '30 sec'],
  ['60', '1 min'],
  ['180', '3 min'],
  ['300', '5 min'],
]
const words = (length: number) => length + (length === 1 ? ' photo' : ' photos')
type Options = {
  enabled?: boolean
  source?: string
  sourceTitle?: string
  seconds?: string
  shuffle?: boolean
  local?: string[]
}
export const framePhotoSettings = (d: DeviceState) => d.pref<Options>('framePhotos', {})
const maxPhotos = 200
function localFiles(d: DeviceState, s: Options) {
  const urls = d.tabletPhotos.urls
  const kept = s.local?.filter((name) => samples.includes(name) || urls?.has(name)) ?? []
  return [...new Set([...kept, ...(urls?.keys() ?? [])])]
}

export function frameSummary(d: DeviceState) {
  const s = framePhotoSettings(d)
  if (!s.enabled || s.source === 'paintings') return 'Paintings'
  const name = s.source?.startsWith('hub:')
    ? frameAlbums(d).find(([key]) => key === s.source)?.[1]
    : s.source && s.source !== 'local'
      ? collections(d).find((item) => item.id === s.source)?.title
      : undefined
  const count = localFiles(d, s).length
  if (!name && !count) return 'Paintings'
  return (
    (name || words(count)) + ' · Every ' + (intervals.find(([v]) => v === s.seconds)?.[1] ?? '1 min')
  )
}
function collections(d: DeviceState): Album[] {
  return d.appAccess.frames ? d.read('photo_collections', { kind: 'frame' }).collections : []
}

// Only frame collections reach this device. A removed or unreachable
// selection falls back to this tablet's own pictures, then paintings.
export function restingFiles(d: DeviceState): FrameSlide[] {
  const selected = framePhotoSettings(d)
  if (!selected.enabled) return []
  const source = selected.source || 'local'
  const local = localFiles(d, selected)
  if (source.startsWith('hub:')) {
    const slides = albumSlides(d, source.slice(4))
    if (slides.length) return slides
  } else if (source === 'paintings') {
    return paintings.map((file) => ({ file }))
  } else if (source !== 'local' && collections(d).some((c) => c.id === source)) {
    const picks: PhotoPick[] = d.read('photo_collection', { collection: source }).picks
    const available = picks.flatMap((p) => collectionSlide(d, source, p)).slice(0, maxPhotos)
    if (available.length) return available
  }
  return local.map((file) => ({ file }))
}

function Choices({
  label,
  value,
  items,
  pick,
}: {
  label: string
  value: string
  items: string[][]
  pick: (v: string, title: string) => void
}) {
  return (
    <div className="stack smallGap" role="group" aria-label={label}>
      <strong>{label}</strong>
      <div className="wrap sourceChoices">
        {items.map(([code, text]) => (
          <button
            type="button"
            key={code}
            className="chip"
            aria-pressed={code === value}
            onClick={() => pick(code, text)}
          >
            {text}
          </button>
        ))}
      </div>
    </div>
  )
}

function LocalPicker({
  local,
  cancel,
  add,
}: {
  local: string[]
  cancel: () => void
  add: (names: string[], files: TabletPhoto[]) => void
}) {
  const [picked, choose] = useState<string[]>([])
  const [files, attach] = useState<TabletPhoto[]>([])
  const urls = usePhotoURLs(files)
  const input = useRef<HTMLInputElement>(null)
  const [notice, say] = useState('')
  const [loading, loadingFiles] = useState(false)
  const job = useRef<AbortController | undefined>(undefined)
  useLayoutEffect(() => () => job.current?.abort(), [])
  const count = picked.length + files.length
  const room = Math.min(50, maxPhotos - local.length) - count
  async function select(incoming: File[]) {
    if (!incoming.length || loading || !room) return
    const controller = (job.current = new AbortController())
    loadingFiles(true)
    const next: TabletPhoto[] = []
    const queue = incoming.slice(0, room)
    for (const [i, file] of queue.entries()) {
      say('Preparing photo ' + (i + 1) + ' of ' + queue.length + '…')
      try {
        next.push(await makeTabletPhoto(file, controller.signal))
      } catch {
        if (controller.signal.aborted) return
      }
    }
    if (controller.signal.aborted) return
    attach([...files, ...next])
    const missed = queue.length - next.length
    say(
      [
        missed ? 'Couldn’t read ' + words(missed) + '. Choose a JPEG or PNG instead.' : '',
        incoming.length > room ? 'Only the first ' + words(room) + ' fit this selection.' : '',
      ]
        .filter(Boolean)
        .join(' '),
    )
    loadingFiles(false)
  }
  return (
    <Sheet title="Add photos" center dismiss={cancel}>
      <h2>Add photos</h2>
      <p>
        Only this tablet keeps a copy of the photos you choose. Pick up to{' '}
        {Math.min(50, maxPhotos - local.length)} at a time.
      </p>
      <input
        ref={input}
        type="file"
        multiple
        accept="image/*"
        hidden
        aria-label="Choose photos from this device"
        onChange={(e) => {
          const incoming = Array.from(e.target.files ?? [])
          e.target.value = ''
          void select(incoming)
        }}
      />
      <button
        type="button"
        className="soft"
        disabled={loading || room <= 0}
        onClick={() => input.current?.click()}
      >
        Choose photos from this device
      </button>
      {notice && <small role="status">{notice}</small>}
      {!!files.length && (
        <div className="frameExamples">
          {files.map(({ id }, index) => (
            <button
              type="button"
              key={id}
              disabled={loading}
              aria-label={'Remove selected photo ' + (index + 1)}
              onClick={() => attach(files.filter((p) => p.id !== id))}
            >
              <img alt="" src={urls?.get(id)} />
              <span>
                <X />
              </span>
            </button>
          ))}
        </div>
      )}
      <strong>Sample photos</strong>
      <div className="frameExamples">
        {samples.map((file, i) => {
          const here = local.includes(file),
            selected = picked.includes(file)
          return (
            <button
              type="button"
              aria-label={sampleNames[i] + (here ? ' · Already added' : '')}
              key={file}
              disabled={here || loading || (!selected && room <= 0)}
              aria-pressed={here || selected}
              onClick={() => choose(selected ? picked.filter((p) => p !== file) : [...picked, file])}
            >
              <img alt="" src={sampleUrl(file)} />
              {(here || selected) && (
                <span>
                  <Check />
                </span>
              )}
            </button>
          )
        })}
      </div>
      <div className="line frameImportActions">
        <button type="button" onClick={cancel} className="chip">
          Cancel
        </button>
        <span className="grow" />
        <button
          type="button"
          className="solid"
          onClick={() => add(picked, files)}
          disabled={!count || loading}
        >
          Add {count ? words(count) : 'photos'}
        </button>
      </div>
    </Sheet>
  )
}

function OptionsPage() {
  const d = useDevice()
  const options = framePhotoSettings(d)
  const hub = d.settings.hub_device as string | undefined
  const location = hub && address(d, hub)
  const origin = options.source || 'local'
  const unavailableHub = origin.startsWith('hub:') && !hub
  const source = unavailableHub ? 'local' : origin
  const local = localFiles(d, options)
  const tablet = d.tabletPhotos
  const [mode, show] = useState<'settings' | 'add' | 'remove'>(d.sheet?.demoPicker ? 'add' : 'settings')
  const set = (patch: Options) => d.setPref('framePhotos', { ...options, ...patch })
  const cancel = () => show('settings')
  const items = [
    ['local', 'Photos on this tablet'],
    ...collections(d).map((c) => [c.id, c.title]),
    ...frameAlbums(d),
    ['paintings', 'House paintings'],
  ]
  const missing = !items.some(([code]) => code === source)
  if (missing) items.push([source, (options.sourceTitle || 'Earlier source') + ' · Unavailable'])
  if (mode === 'add')
    return (
      <LocalPicker
        local={local}
        cancel={cancel}
        add={(names, files) => {
          if (files.length && !d.home.saveTablet(d.index, [...tablet.images, ...files])) return
          set({ local: [...local, ...names, ...files.map((p) => p.id)], source: 'local', enabled: true })
          cancel()
        }}
      />
    )
  if (mode === 'remove')
    return (
      <Sheet title="Remove all resting photos" center dismiss={cancel}>
        <h2>Remove all resting photos from this tablet?</h2>
        <p>Only the pictures you added here will be removed. Household collections stay as they are.</p>
        <button
          type="button"
          className="solid danger"
          onClick={() => {
            if (tablet.images.length && !d.home.saveTablet(d.index, [])) return
            set({ local: [] })
            cancel()
          }}
        >
          Remove all
        </button>
        <button type="button" className="chip" onClick={cancel}>
          Cancel
        </button>
      </Sheet>
    )
  return (
    <Sheet title="Resting screen photos" center>
      <h2>Resting screen photos</h2>
      <p>
        Photos added here stay on this tablet. Or show a frame the family picks together. Night stays
        dark.
      </p>
      <Toggle
        label="Show photos while resting"
        on={!!options.enabled}
        change={(enabled) => set({ enabled })}
      />
      <Choices
        label="Change photo every"
        items={intervals}
        value={options.seconds || '60'}
        pick={(seconds) => set({ seconds })}
      />
      <Toggle
        label="Shuffle order"
        on={options.shuffle ?? true}
        change={(shuffle) => set({ shuffle })}
      />
      <Choices
        label="Photos from"
        items={items}
        value={source}
        pick={(source, sourceTitle) => set({ source, sourceTitle, enabled: true })}
      />
      {missing && (
        <small role="status">
          Until this source returns, the screen uses{' '}
          {local.length ? 'photos stored on this tablet' : 'the house painting'}.
        </small>
      )}
      {hub && (
        <>
          <Choice
            label="Home hub address"
            value={location}
            options={[
              ['', 'Not set'],
              ['example', 'Example hub'],
              ['albums', 'Albums only'],
              ['unavailable', 'Offline example'],
            ]}
            change={(value) => d.setPref('library.' + hub, value)}
          />
          <small>
            {location === 'unavailable'
              ? 'The sample hub is offline.'
              : 'These albums are local examples.'}{' '}
            This choice stays on this tablet.
          </small>
        </>
      )}
      {(source === 'local' || source === 'paintings') && (
        <>
          {tablet.failed && (
            <small role="alert">Couldn’t open this tablet’s photos. Reload to try again.</small>
          )}
          {local.length >= maxPhotos && (
            <small role="status">
              This tablet holds up to {maxPhotos} photos. Remove one before adding more.
            </small>
          )}
          <div className="line">
            <button
              type="button"
              className="solid"
              disabled={!tablet.ready || local.length >= maxPhotos}
              onClick={() => show('add')}
            >
              Add photos
            </button>
            <span className="grow" />
            <span aria-live="polite">{words(local.length)}</span>
          </div>
          {local.length > 0 && (
            <>
              <div className="frameExamples">
                {local.map((file, index) => (
                  <button
                    key={file}
                    type="button"
                    aria-label={
                      'Remove ' +
                      (sampleNames[samples.indexOf(file)] ?? 'photo ' + (index + 1)) +
                      ' from this tablet'
                    }
                    disabled={!tablet.ready}
                    onClick={() => {
                      if (
                        tablet.urls?.has(file) &&
                        !d.home.saveTablet(
                          d.index,
                          tablet.images.filter((p) => p.id !== file),
                        )
                      )
                        return
                      set({ local: local.filter((v) => v !== file) })
                    }}
                  >
                    <img loading="lazy" src={tablet.urls?.get(file) ?? sampleUrl(file)} alt="" />
                    <span>
                      <X />
                    </span>
                  </button>
                ))}
              </div>
              <button
                type="button"
                className="danger"
                disabled={!tablet.ready}
                onClick={() => show('remove')}
              >
                <Trash2 />
                Remove all photos
              </button>
            </>
          )}
        </>
      )}
      <div className="line">
        <span className="grow" />
        <button type="button" className="solid" onClick={d.finish}>
          Done
        </button>
      </div>
    </Sheet>
  )
}

export function RestingPhotos() {
  const d = useDevice()
  const [admitted, admit] = useState(false)
  useLayoutEffect(() => {
    if (!d.active) admit(false)
  }, [d.active])
  const gate = d.status.role === 'shared' && d.settings.code_set
  // The comparison opens a temporary, freshly seeded kitchen. Its link
  // supplies the public example PIN through the real command once. Never
  // try a code on a saved household or a normal visit to the controls.
  const tried = useRef(false)
  useEffect(() => {
    if (
      tried.current ||
      !gate ||
      !d.sheet?.sampleCode ||
      !scenario ||
      d.home.slot !== 'riveras' ||
      d.index !== 2 ||
      !['framePhotos', 'framePicker', 'hubFrame'].includes(params.get('scene') || '')
    )
      return
    tried.current = true
    if (d.write('check_screen_code', { code: '2468' }, false)) admit(true)
  }, [])
  if (!d.active) return null
  if (gate && !admitted)
    return (
      <CodePad
        title="Photo frame"
        why="A grown-up can change the pictures on this screen."
        hint={'You can change this code in Devices on ' + screenGrownUps(d, true) + ' phone.'}
        label="Open photo frame"
        action={(code, refused) => {
          if (d.write('check_screen_code', { code }, false, refused)) admit(true)
        }}
      />
    )
  return <OptionsPage />
}
