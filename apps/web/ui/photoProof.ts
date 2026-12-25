import { faceFinder, lookAtPhoto, type PhotoLook } from './photoCuration'

// A file stays in the picker. The only parts passed to Rust are pixels rendered
// on a fresh opaque canvas and, when present, the camera's calendar day.
const headerLimit = 1024 * 1024
const qualities = [0.85, 0.78, 0.7, 0.62, 0.55, 0.48]
const text = (a: Uint8Array, i: number, n: number) => String.fromCharCode(...a.subarray(i, i + n))

function cameraDate(value: string) {
  if (!/^(19|2\d)\d\d:\d\d:\d\d$/.test(value)) return
  const iso = value.replaceAll(':', '-')
  const ms = Date.parse(iso + 'T00:00:00Z')
  if (Number.isFinite(ms) && new Date(ms).toISOString().slice(0, 10) === iso) return iso
}

// Only follow IFD0 -> Exif IFD -> DateTimeOriginal or DateTimeDigitized.
// Never follow a chain of arbitrary pointers or keep the metadata itself.
function exif(bytes: Uint8Array) {
  if (text(bytes, 0, 6) === 'Exif\0\0') bytes = bytes.subarray(6)
  const endian = text(bytes, 0, 2)
  if (endian !== 'II' && endian !== 'MM') return
  const v = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength)
  const u16 = (i: number) => v.getUint16(i, endian === 'II')
  const u32 = (i: number) => v.getUint32(i, endian === 'II')
  function field(table: number, tag: number, type: number) {
    const count = u16(table)
    if (table + 2 + count * 12 > bytes.length) return
    for (let i = table + 2; i < table + 2 + count * 12; i += 12) {
      if (u16(i) === tag && u16(i + 2) === type) return i
    }
  }
  try {
    if (u16(2) !== 42) return
    const pointer = field(u32(4), 0x8769, 4)
    if (!pointer || u32(pointer + 4) !== 1) return
    const table = u32(pointer + 8)
    const date = field(table, 0x9003, 2) ?? field(table, 0x9004, 2)
    if (date && u32(date + 4) >= 10) {
      const start = u32(date + 8)
      const day = cameraDate(text(bytes, start, 10))
      if (!day) return
      const time = u32(date + 4) >= 19 ? text(bytes, start + 11, 8) : ''
      return /^(?:[01]\d|2[0-3]):[0-5]\d:[0-5]\d$/.test(time) ? day + 'T' + time : day
    }
  } catch {
    // A truncated header doesn't necessarily mean the photo can't be drawn.
  }
}

function takenOn(bytes: Uint8Array, type: string) {
  const v = new DataView(bytes.buffer)
  if (type === 'image/jpeg') {
    for (let i = 2; i + 4 <= bytes.length && bytes[i] === 255;) {
      if (bytes[i + 1] === 255) {
        i++
        continue
      }
      if (bytes[i + 1] === 0xda || bytes[i + 1] === 0xd9) break
      const end = i + 2 + v.getUint16(i + 2)
      if (end <= i + 3) break
      if (bytes[i + 1] === 0xe1 && text(bytes, i + 4, 6) === 'Exif\0\0')
        return exif(bytes.subarray(i + 4, end))
      i = end
    }
  } else if (type === 'image/png' || type === 'image/webp') {
    const webp = type === 'image/webp'
    for (let i = webp ? 12 : 8; i + 8 <= bytes.length;) {
      const size = v.getUint32(i + (webp ? 4 : 0), webp)
      const name = text(bytes, i + (webp ? 0 : 4), 4)
      if (name === (webp ? 'EXIF' : 'eXIf')) return exif(bytes.subarray(i + 8, i + 8 + size))
      i += 8 + size + (webp ? size % 2 : 4)
    }
  } else if (type === 'image/tiff') return exif(bytes)
  else if (type === 'image/avif' || type === 'image/heic') {
    // An Exif item commonly begins with a four-byte offset and Exif identifier.
    for (let i = bytes.indexOf(69); i >= 0; i = bytes.indexOf(69, i + 1)) {
      if (text(bytes, i, 6) === 'Exif\0\0') return exif(bytes.subarray(i))
    }
  }
}

// Check raster signatures before decoding even for a drag from another app,
// where a MIME type can be absent. Do not render URLs or SVG content.
function rasterType(bytes: Uint8Array) {
  const magic = text(bytes, 0, 12)
  if (magic.startsWith('\xff\xd8\xff')) return 'image/jpeg'
  if (magic.startsWith('\x89PNG\r\n\x1a\n')) return 'image/png'
  if (magic.startsWith('RIFF') && magic.endsWith('WEBP')) return 'image/webp'
  if (/^GIF8[79]a/.test(magic)) return 'image/gif'
  if (magic.startsWith('BM')) return 'image/bmp'
  if (/^(II\x2a\0|MM\0\x2a)/.test(magic)) return 'image/tiff'
  if (magic.slice(4, 8) === 'ftyp') {
    if (/^avi[fs]$/.test(magic.slice(8))) return 'image/avif'
    if (/^(hei[cfsx]|mif1|msf1)$/.test(magic.slice(8))) return 'image/heic'
  }
  throw Error('Unreadable photo')
}

function draw(image: ImageBitmap | HTMLVideoElement, side: number, canvas: HTMLCanvasElement) {
  const w = 'videoWidth' in image ? image.videoWidth : image.width
  const h = 'videoHeight' in image ? image.videoHeight : image.height
  if (!w || !h) throw Error('Empty photo')
  const scale = Math.min(1, side / Math.max(w, h))
  canvas.width = Math.max(1, Math.round(w * scale))
  canvas.height = Math.max(1, Math.round(h * scale))
  const ctx = canvas.getContext('2d', { alpha: false, colorSpace: 'srgb' })!
  ctx.fillStyle = 'white'
  ctx.fillRect(0, 0, canvas.width, canvas.height)
  ctx.imageSmoothingQuality = 'high'
  ctx.drawImage(image, 0, 0, canvas.width, canvas.height)
}

async function render<T>(
  file: File,
  signal: AbortSignal,
  read: (canvas: HTMLCanvasElement, image: ImageBitmap, day?: string) => Promise<T>,
) {
  signal.throwIfAborted()
  const header = new Uint8Array(await file.slice(0, headerLimit).arrayBuffer())
  signal.throwIfAborted()
  const type = rasterType(header)
  const image = await createImageBitmap(file.slice(0, file.size, type), {
    imageOrientation: 'from-image',
  })
  const canvas = document.createElement('canvas')
  try {
    signal.throwIfAborted()
    if (!image.width || !image.height) throw Error('Empty photo')
    return await read(canvas, image, takenOn(header, type))
  } finally {
    image.close()
    canvas.width = canvas.height = 0
  }
}

// Pass only redrawn pixels to local text and barcode readers. A label
// preview lives in the open draft, never in the photo library.
export async function readerImage(
  source: File | HTMLVideoElement,
  signal: AbortSignal,
  preview: boolean,
) {
  async function pixels(canvas: HTMLCanvasElement, image: ImageBitmap | HTMLVideoElement) {
    draw(image, 1920, canvas)
    const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, 'image/png'))
    signal.throwIfAborted()
    if (!blob?.size) throw Error('Unreadable photo')
    const photo = preview ? canvas.toDataURL('image/jpeg', 0.9) : undefined
    const imageBytes = new Uint8Array(await blob.arrayBuffer())
    return { photo, imageBytes }
  }
  if (source instanceof File) {
    if (!source.size || source.size > 32 * 1024 * 1024) throw Error('Unreadable photo')
    return render(source, signal, pixels)
  }
  const canvas = document.createElement('canvas')
  try {
    return await pixels(canvas, source)
  } finally {
    canvas.width = canvas.height = 0
  }
}

export type PhotoFile = {
  file: File
  thumbnail: string
  day?: string
  sortDate?: string
  score?: PhotoLook
}
export function previewPhoto(file: File, signal: AbortSignal, curate = false) {
  return render<PhotoFile>(file, signal, async (canvas, image, date) => {
    const score = curate ? await lookAtPhoto(image, faceFinder(), signal) : undefined
    draw(image, 320, canvas)
    // Creation time is unavailable on a browser File. Its modification
    // time can order a folder, but must never supply a pick's capture day.
    const sortDate = date || (file.lastModified ? new Date(file.lastModified).toISOString() : undefined)
    return {
      file,
      thumbnail: canvas.toDataURL('image/jpeg', 0.8),
      day: date?.slice(0, 10),
      sortDate,
      score,
    }
  })
}

// RestingPhotos uses a device-only 1920 px opaque copy. Neither the name
// nor capture metadata is needed for the slideshow.
export function makeTabletPhoto(file: File, signal: AbortSignal) {
  return render(file, signal, async (canvas, image) => {
    draw(image, 1920, canvas)
    const jpeg = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, 'image/jpeg', 0.84))
    signal.throwIfAborted()
    if (!jpeg?.size || jpeg.type !== 'image/jpeg') throw Error('Unreadable photo')
    return { id: crypto.randomUUID(), jpeg: await jpeg.arrayBuffer() }
  })
}

export function makePhotoProof(file: File, signal: AbortSignal) {
  return render(file, signal, async (canvas, image, day) => {
    let side = Math.min(2048, Math.max(image.width, image.height))
    do {
      draw(image, side, canvas)
      for (const quality of qualities) {
        signal.throwIfAborted()
        const blob = await new Promise<Blob | null>((resolve) =>
          canvas.toBlob(resolve, 'image/jpeg', quality),
        )
        if (!blob?.size || blob.type !== 'image/jpeg') throw Error('Unreadable photo')
        if (blob.size <= 900 * 1024)
          return { jpeg: new Uint8Array(await blob.arrayBuffer()), taken_on: day?.slice(0, 10) }
      }
      side = Math.floor((side * 4) / 5)
    } while (side >= 640)
    throw Error('Photo too large')
  })
}
