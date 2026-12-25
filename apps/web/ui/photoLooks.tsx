import { useEffect } from 'react'
import { Choice } from './formControls'
import { useDevice } from './deviceContext'
import { usePageState } from './pageState'
import type { PhotoPick } from './photoActions'
import { arrange, faceFinder, lookAtPhoto, type PhotoLook } from './photoCuration'
import { samples, media } from './sampleLibrary'
import { fromHub } from './hubPhotos'

// The Riveras' sample folders ship with local example measurements. They
// remain the same offline, even before a bundled image has been opened.
const similar = [
  'shore',
  'shore',
  'sunset',
  'home',
  'cabin',
  'cabin',
  'sam',
  'jo',
  'eli',
  'biscuit',
  'nora',
]
const ranking = [2, 0, 3, 6, 7, 8, 10, 9, 4, 5, 1]
type Reference = Pick<PhotoPick, 'ref_key'>
export function pickIndex(p: Reference) {
  return p.ref_key?.startsWith('sample:') ? samples.indexOf(p.ref_key.slice(7)) : -1
}
export function exampleIndex(p: PhotoPick) {
  return Math.max(pickIndex(p), fromHub(p))
}
export function sampleLook(p: Reference): PhotoLook | undefined {
  const i = pickIndex(p)
  if (i < 0) return
  return {
    faces: media.find((item) => item.i === i)?.people.filter((label) => label !== 'Biscuit').length,
    quality: 1 - (2 * ranking.indexOf(i)) / (ranking.length - 1),
    sampleGroup: similar[i],
  }
}

export function PeopleCount({
  value,
  change,
  label = 'People in this photo',
}: {
  value?: number
  change: (v: number | undefined) => void
  label?: string
}) {
  return (
    <Choice
      label={label}
      value={value}
      change={(n) => change(n === '' ? undefined : Number(n))}
      options={[
        ['', 'Unknown'],
        ['0', 'None'],
        ['1', 'One or two'],
        ['3', 'Three or more'],
      ]}
    />
  )
}

type Counts = Record<string, number | undefined>
export function MarkPhoto({ pick }: { pick: PhotoPick }) {
  const [manual, mark] = usePageState<Counts>('localPhotoCounts', {})
  const [results] = usePageState<Record<string, PhotoLook | null>>('photoLooks', {})
  const file = pick.file
  if (
    !file ||
    pickIndex(pick) >= 0 ||
    results[file]?.faces !== undefined ||
    (!(file in results) && faceFinder())
  )
    return null
  return (
    <section className="card">
      <PeopleCount value={manual[file]} change={(value) => mark({ ...manual, [file]: value })} />
      <small>For filters in this view only. Other devices won’t see this count.</small>
    </section>
  )
}

// Analyse only proofs already in this device's authorized collection.
// The route drops both computed and hand-marked counts when it goes away.
export function usePhotoSort(picks: PhotoPick[], order: string, show: string, hide: boolean) {
  const d = useDevice()
  const [manual] = usePageState<Counts>('localPhotoCounts', {})
  const [results, save] = usePageState<Record<string, PhotoLook | null>>('photoLooks', {})
  const looking = hide || show !== 'All photos' || order === 'Best shots'
  const local = picks.filter((p) => pickIndex(p) < 0 && p.file && d.home.picture(d.index, p.file))
  const pending = looking ? local.filter((p) => p.file && !(p.file in results)) : []
  const file = pending[0]?.file
  const src = file && d.home.picture(d.index, file)
  useEffect(() => {
    if (!d.active || d.shared || !src || !file) return
    const controller = new AbortController()
    const img = new Image()
    img.src = src
    async function read() {
      let score: PhotoLook | null = null
      try {
        await img.decode()
        controller.signal.throwIfAborted()
        score = await lookAtPhoto(img, faceFinder(), controller.signal)
      } catch {
        // Unavailable pictures stay in All photos and never count as scenery.
      }
      if (file && !controller.signal.aborted) save({ ...results, [file]: score })
    }
    void read()
    return () => controller.abort()
  }, [d.active, d.shared, src, file, results, save])
  function look(p: PhotoPick) {
    const sample = sampleLook(p)
    if (sample) return sample
    if (!p.file) return
    const result = results[p.file]
    if (!result) return
    return result.faces === undefined ? { ...result, faces: manual[p.file] } : result
  }
  const rows = arrange(picks, order, show, hide, look, (p) => p.added_at ?? undefined)
  const unknown = local.filter((p) => look(p)?.faces === undefined).length
  const progress = pending.length
    ? 'Looking through ' + (local.length - pending.length + 1) + ' of ' + local.length + ' photos…'
    : undefined
  return { rows, unknown, progress }
}
