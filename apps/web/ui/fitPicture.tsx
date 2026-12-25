import { proof } from './contracts/selectedPhotos'
import { layer } from './sheets'
import { useEffect, useRef, useState, type PointerEvent, type ReactNode } from 'react'
import {
  ArrowDown,
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  Camera,
  Images,
  ImagePlus,
  RotateCcw,
  ZoomIn,
  ZoomOut,
} from 'lucide-react'
import { Sheet } from './actionSheet'
import { Row } from './tableRows'
import { IconButton } from './toolbar'
import { useDevice } from './deviceContext'
import { samples, sampleUrl, sampleNames } from './sampleLibrary'
import { PortraitCamera } from './portraitCamera'

export type FittedPicture = { url: string; jpeg: Uint8Array<ArrayBuffer> }
export type PictureSource = string | File

export function portraitBytes(url: string) {
  const prefix = 'data:image/jpeg;base64,'
  if (!url.startsWith(prefix)) throw Error('Choose the picture again.')
  return Uint8Array.from(atob(url.slice(prefix.length)), (c) => c.charCodeAt(0))
}

export type PortraitOptions = {
  item: { id?: string; name: string }
  mac?: boolean
  pending?: string
  visible?: boolean
} & (
  | { select: (picture: FittedPicture) => void; fit?: never }
  | { fit: (source: PictureSource) => void; select?: never }
)
export function SamplePictures({
  item,
  select,
  fit,
  mac,
  visible = true,
  pending,
  tray,
}: PortraitOptions & { tray: (tile: ReactNode) => ReactNode }) {
  const d = useDevice()
  const [menu, showMenu] = useState(false)
  const filesOnly = mac ?? d?.layout === 'mac'
  const [open, expand] = useState(false)
  const input = useRef<HTMLInputElement>(null)
  const restoreFocus = useRef(false)
  const [error, warn] = useState('')
  const [capturing, shoot] = useState(false)
  const available =
    visible &&
    !filesOnly &&
    d?.active !== false &&
    typeof navigator.mediaDevices?.getUserMedia === 'function'
  useEffect(() => {
    if (!available) shoot(false)
  }, [available])
  useEffect(() => {
    if (capturing || !restoreFocus.current) return
    restoreFocus.current = false
    input.current?.parentElement?.querySelector<HTMLButtonElement>('.takePortrait')?.focus()
  }, [capturing])
  function choose(sample: PictureSource) {
    warn('')
    if (fit) fit(sample)
    else
      d.show('fitPicture', {
        id: item.id,
        draftName: item.id ? undefined : item.name,
        sample,
        select,
      })
  }
  if (available && capturing)
    return (
      <section className="card">
        <PortraitCamera
          select={(photo) => {
            shoot(false)
            choose(photo)
          }}
          close={(message = '') => {
            warn(message)
            restoreFocus.current = true
            shoot(false)
          }}
        />
      </section>
    )
  const tile = (
    <button
      type="button"
      className="trayCaption photoTile"
      aria-label={filesOnly ? 'Choose a photo' : 'Add a photo'}
      aria-expanded={filesOnly ? undefined : menu}
      onClick={() => {
        if (filesOnly) input.current?.click()
        else showMenu(!menu)
      }}
    >
      <span className="traySymbol">
        {filesOnly ? (
          <ImagePlus aria-hidden />
        ) : pending ? (
          <img src={pending} alt="" />
        ) : (
          <Camera aria-hidden />
        )}
      </span>
      <span className="trayLabel">{filesOnly ? 'Choose a photo' : 'Add a photo'}</span>
    </button>
  )
  return (
    <>
      {tray(tile)}
      <section className="card portraitOptions">
        <input
          type="file"
          hidden
          aria-label="Photo file"
          accept="image/jpeg,image/png,image/webp,image/avif,image/heic,image/heif"
          ref={input}
          onChange={(e) => {
            const file = e.target.files?.[0]
            e.target.value = ''
            if (!file) return
            if (!file.size || !/^image\/(jpeg|png|webp|avif|heic|heif)$/i.test(file.type)) {
              warn('Choose a picture this browser can open, such as a JPEG or PNG.')
              return
            }
            choose(file)
          }}
        />
        {!filesOnly && menu && (
          <>
            <Row
              title="Choose a photo"
              icon={<ImagePlus />}
              note="Use a fictional example. Only the cropped picture is saved in this browser."
              onClick={() => input.current?.click()}
            />
            {available && (
              <Row
                className="takePortrait"
                title="Take a photo"
                icon={<Camera />}
                onClick={() => {
                  warn('')
                  shoot(true)
                }}
              />
            )}
          </>
        )}
        {error && <p role="alert">{error}</p>}
        <Row
          title={open ? 'Hide sample photos' : 'Choose a sample photo'}
          icon={<Images />}
          onClick={() => expand(!open)}
          arrow={!open}
        />
        {open && (
          <div className="samplePictures">
            {samples.map((key, i) => (
              <button key={key} type="button" onClick={() => choose(key)}>
                <img alt="" src={sampleUrl(key)} />
                <small>{sampleNames[i]}</small>
              </button>
            ))}
          </div>
        )}
      </section>
    </>
  )
}

// Same aperture and crop as native Photos.crop. Store offsets in fractions
// of the circle diameter so resizing the sheet preserves the chosen pixels.
const hole = 260 / 300
type Fit = { x: number; y: number; zoom: number }
const reset = { x: 0, y: 0, zoom: 1 }
type Point = { x: number; y: number }
function touch(points: Map<number, Point>) {
  const [a, b] = points.values()
  return b
    ? { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2, distance: Math.hypot(a.x - b.x, a.y - b.y) }
    : { ...a, distance: 0 }
}
function crop(image: HTMLImageElement, fit: Fit): FittedPicture {
  const w = image.naturalWidth,
    h = image.naturalHeight
  const side = Math.min(w, h) / fit.zoom
  const canvas = document.createElement('canvas')
  const pixels = Math.max(1, Math.min(1024, Math.round(side)))
  canvas.width = canvas.height = pixels
  const context = canvas.getContext('2d', { alpha: false })!
  context.imageSmoothingQuality = 'high'
  context.drawImage(
    image,
    (w - side) / 2 - fit.x * side,
    (h - side) / 2 - fit.y * side,
    side,
    side,
    0,
    0,
    pixels,
    pixels,
  )
  const url = canvas.toDataURL('image/jpeg', 0.82)
  const jpeg = portraitBytes(url)
  if (!proof(jpeg)) throw Error('Picture unavailable')
  return { url, jpeg }
}

export function FitPicture({ item }: { item: { name: string } }) {
  const d = useDevice()
  const { sample, select } = layer(d.sheet, 'fitPicture')
  return (
    <FitPortrait
      name={item.name}
      sample={sample}
      select={select}
      close={d.close}
      mainButton={d.layout !== 'phone' || d.width <= 480}
    />
  )
}

export function FitPortrait({
  name,
  sample,
  select,
  close,
  mainButton = true,
}: {
  name: string
  sample: PictureSource
  select: (picture: FittedPicture) => void
  close: () => void
  mainButton?: boolean
}) {
  const [fileUrl, setFileUrl] = useState<string>()
  useEffect(() => {
    if (typeof sample === 'string') return
    const url = URL.createObjectURL(sample)
    setFileUrl(url)
    return () => URL.revokeObjectURL(url)
  }, [sample])
  const image = useRef<HTMLImageElement>(null)
  const points = useRef(new Map<number, Point>()).current
  const [ratio, size] = useState(0)
  const [fit, change] = useState(reset)
  const [failed, fail] = useState(false)
  const width = ratio > 1 ? ratio : 1
  const height = ratio && ratio < 1 ? 1 / ratio : 1
  function adjust(dx: number, dy: number, scale: (n: number) => number = (n) => n) {
    change((previous) => {
      const zoom = Math.min(4, Math.max(1, scale(previous.zoom)))
      const clamp = (value: number, edge: number) => {
        const limit = (edge * zoom - 1) / 2
        return Math.min(limit, Math.max(-limit, value))
      }
      return { zoom, x: clamp(previous.x + dx, width), y: clamp(previous.y + dy, height) }
    })
  }
  function drag(e: PointerEvent<HTMLDivElement>) {
    if (!points.has(e.pointerId)) return
    const was = touch(points)
    points.set(e.pointerId, { x: e.clientX, y: e.clientY })
    const now = touch(points)
    const diameter = e.currentTarget.getBoundingClientRect().width * hole
    adjust((now.x - was.x) / diameter, (now.y - was.y) / diameter, (zoom) =>
      was.distance > 0 && now.distance > 0 ? (zoom * now.distance) / was.distance : zoom,
    )
  }
  function use() {
    if (!image.current || !ratio) return
    try {
      select(crop(image.current, fit))
      close()
    } catch {
      fail(true)
    }
  }
  const directions = [
    ['Left', ArrowLeft, -1, 0],
    ['Up', ArrowUp, 0, -1],
    ['Down', ArrowDown, 0, 1],
    ['Right', ArrowRight, 1, 0],
  ] as const
  return (
    <Sheet
      title={'Fit ' + name + '’s photo'}
      close={close}
      submit={use}
      mainButton={mainButton}
      label="Use photo"
      disabled={!ratio}
    >
      <div
        className="fitPhoto"
        role="group"
        aria-label="Position picture"
        tabIndex={0}
        onPointerDown={(e) => {
          if (e.button !== 0 || points.size >= 2) return
          e.currentTarget.setPointerCapture(e.pointerId)
          points.set(e.pointerId, { x: e.clientX, y: e.clientY })
        }}
        onPointerMove={drag}
        onLostPointerCapture={(e) => points.delete(e.pointerId)}
        onPointerUp={(e) => points.delete(e.pointerId)}
        onPointerCancel={(e) => points.delete(e.pointerId)}
        onContextMenu={(e) => e.preventDefault()}
        onKeyDown={(e) => {
          const direction = directions.find(([name]) => 'Arrow' + name === e.key)
          if (direction && !e.metaKey && !e.ctrlKey && !e.altKey) {
            e.preventDefault()
            const step = e.shiftKey ? 0.1 : 0.025
            adjust(step * direction[2], step * direction[3])
          }
        }}
      >
        <img
          ref={image}
          draggable={false}
          alt={'Photo for ' + name}
          src={typeof sample === 'string' ? sampleUrl(sample) : fileUrl}
          onLoad={(e) => size(e.currentTarget.naturalWidth / e.currentTarget.naturalHeight)}
          onError={() => fail(true)}
          style={{
            left: 50 + fit.x * hole * 100 + '%',
            top: 50 + fit.y * hole * 100 + '%',
            width: width * fit.zoom * hole * 100 + '%',
            height: height * fit.zoom * hole * 100 + '%',
          }}
        />
      </div>
      <div className="line fitZoom">
        <ZoomOut />
        <input
          type="range"
          min="1"
          max="4"
          step="0.01"
          value={fit.zoom}
          aria-label="Size"
          onChange={(e) => {
            const next = e.target.valueAsNumber
            adjust(0, 0, () => next)
          }}
        />
        <ZoomIn />
      </div>
      <div className="line fitPan">
        {directions.map(([name, icon, x, y]) => (
          <IconButton
            key={name}
            icon={icon}
            label={'Move picture ' + name.toLowerCase()}
            disabled={(x ? width : height) * fit.zoom <= 1}
            onClick={() => adjust(x * 0.05, y * 0.05)}
          />
        ))}
        <IconButton
          icon={RotateCcw}
          label="Reset crop"
          disabled={fit.zoom === 1 && !fit.x && !fit.y}
          onClick={() => change(reset)}
        />
      </div>
      <small className="fitHint">
        Drag to position. Pinch or use the slider to resize. Your picture stays in this browser.
      </small>
      {failed && <p role="alert">Couldn’t fit this picture. Try another picture or a JPEG copy.</p>}
    </Sheet>
  )
}
