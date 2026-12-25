import { painting } from './painting'
import { SampleWeather } from './weather'
import { useEffect, useRef, useCallback, type ReactNode } from 'react'
import { Info } from 'lucide-react'
import { IconButton } from './toolbar'
import { useDevice, type DeviceState, type EntityGroups } from './deviceContext'
import { format } from './date'
import { sampleUrl } from './sampleLibrary'
import { framePhotoSettings, restingFiles } from './framePhotos'
import { useHubSlide } from './frameHub'

export function isNight(
  wall: string,
  settings: Pick<DeviceState['settings'], 'night_from' | 'night_to'>,
) {
  const { night_from: start, night_to: end } = settings
  const current = Number(wall.slice(-5, -3)) * 60 + Number(wall.slice(-2))
  return (
    start != null &&
    end != null &&
    (start < end
      ? current >= start && current < end
      : start > end && (current >= start || current < end))
  )
}
export const clock = (wall: string) => String(+wall.slice(-5, -3) % 12 || 12) + wall.slice(-3)
// Today and the resting display use the same local selection. A removed
// collection immediately falls back to the time-of-day painting.
export function useFrameImage(d: DeviceState, slide = 0, session?: bigint, night = false) {
  const hour = +d.wall.slice(-5, -3)
  const options = framePhotoSettings(d)
  const files = !night && d.active && options.enabled ? restingFiles(d) : []
  // The demo's painting tour repeats from Today's plate. A photo frame
  // starts a fresh pass each rest, then reshuffles at the end of a pass.
  const tour = options.source === 'paintings'
  const seed = (!tour && session) || BigInt(d.today.replaceAll('-', ''))
  const index = !files.length
    ? 0
    : (options.shuffle ?? true)
      ? photoIndex(files.length, tour ? slide % files.length : slide, seed)
      : slide % files.length
  const current = files[index]
  const remote = useHubSlide(d, current?.request)
  if (!current || (current.request && !remote))
    return { file: painting(hour), photo: false, src: '/art/paintings/' + painting(hour) + '.jpg' }
  const { file, proof } = current
  const src =
    options.source === 'paintings'
      ? '/art/paintings/' + file + '.jpg'
      : remote ||
        (proof && d.home.picture(d.index, proof)) ||
        d.tabletPhotos.urls?.get(file) ||
        sampleUrl(file)
  return { file, photo: true, src }
}

export function FramePhotoCard() {
  const d = useDevice()
  const { file, photo, src } = useFrameImage(d)
  return (
    <button className="photoButton" aria-label="Photos · Rest" onClick={() => restNow(d)}>
      <span className={photo ? 'frameSlide' : 'frameArt'} data-plate={photo ? undefined : file}>
        <img className="sample" src={src} alt="" />
      </span>
      <div className="shade">
        <strong>Photos</strong>
      </div>
    </button>
  )
}

// RestingPhotoRules uses an unsigned 64-bit sequence. When two passes
// meet, move the first photo out of the way without changing the last one.
function photoIndex(count: number, slide: number, seed: bigint) {
  const order = (cycle: number) => {
    const key = BigInt.asUintN(64, seed + BigInt(cycle) * 0x9e37_79b9_7f4a_7c15n)
    let state = key ^ 0xbf58_476d_1ce4_e5b9n || 1n
    const indices = Array.from({ length: count }, (_, i) => i)
    for (let i = count - 1; i > 0; i--) {
      state = BigInt.asUintN(64, state * 6364136223846793005n + 1442695040888963407n)
      const j = Number((state >> 33n) % BigInt(i + 1))
      const last = indices[i]
      indices[i] = indices[j]
      indices[j] = last
    }
    return indices
  }
  if (count <= 2) return order(0)[slide % count]
  const cycle = Math.floor(slide / count)
  const current = order(cycle)
  if (cycle > 0 && current[0] === order(cycle - 1)[count - 1]) {
    const first = current[0]
    current[0] = current[1]
    current[1] = first
  }
  return current[slide % count]
}

// ScreenReading.family uses the household order with children in chart
// order when the screen has permission to see the chart.
export function screenFamily(groups: EntityGroups, children: { child: string }[]) {
  const order = new Map(children.map(({ child }, index) => [child, index]))
  const residents = groups.people.filter((p) => !p.left && p.lives_here !== false)
  const kids = residents.filter((p) => p.kind === 'child')
  const rank = (id: string) => order.get(id) ?? children.length
  return [
    ...residents.filter((p) => p.kind === 'adult'),
    ...residents.filter((p) => p.kind !== 'child' && p.kind !== 'adult'),
    ...kids.sort((a, b) => rank(a.id) - rank(b.id)),
    ...groups.animals.filter((p) => !p.left),
  ]
}

// Match ScreenMetrics on each simulated screen, including in split view.
export function frameMetrics(width: number, height: number) {
  const portrait = height > width
  const scale = Math.min(
    1.2,
    Math.max(0.55, Math.min(width / (portrait ? 1032 : 1376), height / (portrait ? 1376 : 1032))),
  )
  const small = !portrait && height <= 840 && width < 900
  return {
    '--frame-space': scale + 'px',
    '--frame-type': Math.min(1.15, Math.max(small ? 0.68 : 0.9, scale)) + 'px',
  }
}
// The dimmed preview has its own example clock. Otherwise a resting
// screen follows the current household time, including nights set remotely.
export function restNow(d: DeviceState) {
  d.setFilter('')
  if (d.route.dim) d.go('night', { example: true })
  else d.go('rest')
}
export function useRest(d: DeviceState) {
  const touched = useRef(Date.now())
  const ref = useRef(d)
  ref.current = d
  const reset = useCallback(() => {
    touched.current = Date.now()
  }, [])
  useEffect(() => {
    if (!d.shared) return
    reset()
    const check = () => {
      const current = ref.current
      if (
        current.route.name === 'rest' ||
        current.route.name === 'night' ||
        !current.settings.rests_after ||
        Date.now() - touched.current < current.settings.rests_after * 60000
      )
        return
      restNow(current)
    }
    const id = setInterval(check, 5000)
    return () => clearInterval(id)
  }, [d.shared, d.settings.rests_after, reset])
  return reset
}
export function FrameClock() {
  const d = useDevice()
  const timer = useRef<number | undefined>(undefined)
  const hold = useRef(false)
  const clear = () => clearTimeout(timer.current)
  useEffect(() => clear, [])
  return (
    <button
      className="clock"
      title="Tap to rest. Hold for screen help"
      aria-keyshortcuts="Shift+F10"
      aria-description="Press and hold or use Shift+F10 for Family Screen help"
      onKeyDown={(e) => {
        if (e.key === 'ContextMenu' || (e.shiftKey && e.key === 'F10')) {
          e.preventDefault()
          if (!e.repeat) d.show('help')
        }
      }}
      onContextMenu={(e) => {
        e.preventDefault()
        clear()
        if (!hold.current) d.show('help')
      }}
      onPointerDown={() => {
        hold.current = false
        timer.current = window.setTimeout(() => {
          hold.current = true
          d.show('help')
        }, 650)
      }}
      onPointerCancel={clear}
      onPointerUp={clear}
      onPointerLeave={clear}
      onClick={(e) => {
        if (!hold.current || e.detail === 0) restNow(d)
        hold.current = false
      }}
    >
      <span className="srOnly">Rest screen </span>
      {clock(d.wall)}
    </button>
  )
}

export function FrameBar({ title, actions }: { title: string; actions?: ReactNode }) {
  const d = useDevice()
  return (
    <div className="frameHeading line">
      <h1>{title}</h1>
      <p className="grow">{format(d.today, { weekday: 'long', month: 'long', day: 'numeric' })}</p>
      {actions || <IconButton icon={Info} label="Family Screen help" onClick={() => d.show('help')} />}
      <SampleWeather />
      <FrameClock />
    </div>
  )
}
