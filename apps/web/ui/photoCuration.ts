// Same fallback as Android PhotoCuration and PhotoLooker. All derived
// measurements live in this tab, apart from the household and the mailbox.
export type PhotoLook = {
  faces?: number
  quality: number
  print?: Uint8Array
  sampleGroup?: string
}

type FaceFinder = {
  detect(input: HTMLCanvasElement): Promise<unknown[]>
}

export function faceFinder() {
  const Finder = (
    window as Window & { FaceDetector?: new (options: { maxDetectedFaces: number }) => FaceFinder }
  ).FaceDetector
  try {
    if (Finder) return new Finder({ maxDetectedFaces: 12 })
  } catch {
    // Missing or blocked face counting is unknown. It cannot mean scenery.
  }
}

function lightness(canvas: HTMLCanvasElement) {
  const width = canvas.width,
    height = canvas.height
  const pixels = canvas.getContext('2d')!.getImageData(0, 0, width, height).data
  const grey = new Uint8Array(width * height)
  for (let i = 0; i < grey.length; i++) {
    const n = i * 4
    grey[i] = (299 * pixels[n] + 587 * pixels[n + 1] + 114 * pixels[n + 2]) / 1000
  }
  return { grey, width, height }
}
type Grey = ReturnType<typeof lightness>

function sharpness({ grey: g, width: w, height: h }: Grey) {
  if (w < 3 || h < 3) return -1
  let sum = 0,
    squares = 0
  for (let y = 1; y < h - 1; y++) {
    for (let i = y * w + 1; i < (y + 1) * w - 1; i++) {
      const lap = 4 * g[i] - g[i - 1] - g[i + 1] - g[i - w] - g[i + w]
      sum += lap
      squares += lap * lap
    }
  }
  const n = (w - 2) * (h - 2)
  const variance = Math.max(0, squares / n - (sum / n) ** 2)
  const sharp = Math.min(1, Math.log10(1 + variance) / 3.5)
  const light = g.reduce((a, b) => a + b, 0) / g.length / 255
  const exposure = Math.max(0, (0.12 - light) / 0.12, (light - 0.9) / 0.1)
  return Math.max(-1, sharp * 2 - 1 - exposure * 0.5)
}

// Compare the mean brightness of neighbouring cells on a nine-by-eight grid.
function differencePrint({ grey, width: w, height: h }: Grey) {
  const values = new Uint8Array(8)
  for (let y = 0; y < 8; y++) {
    const top = Math.floor((y * h) / 8),
      bottom = Math.max(top + 1, Math.floor(((y + 1) * h) / 8))
    let previous = 0
    for (let x = 0; x < 9; x++) {
      const left = Math.floor((x * w) / 9),
        right = Math.max(left + 1, Math.floor(((x + 1) * w) / 9))
      let sum = 0
      for (let row = top; row < bottom; row++)
        for (let col = left; col < right; col++) sum += grey[row * w + col]
      const mean = Math.floor(sum / ((bottom - top) * (right - left)))
      if (x && previous > mean) values[y] |= 1 << (x - 1)
      previous = mean
    }
  }
  return values
}

export async function lookAtPhoto(
  image: ImageBitmap | HTMLImageElement,
  detector: FaceFinder | undefined,
  signal: AbortSignal,
): Promise<PhotoLook> {
  const canvas = document.createElement('canvas')
  const width = image.width,
    height = image.height
  const resize = (side: number) => {
    const scale = Math.min(1, side / Math.max(width, height))
    canvas.width = Math.max(1, Math.floor(width * scale))
    canvas.height = Math.max(1, Math.floor(height * scale))
    const ctx = canvas.getContext('2d', { alpha: false, willReadFrequently: true })!
    ctx.fillStyle = 'white'
    ctx.fillRect(0, 0, canvas.width, canvas.height)
    ctx.imageSmoothingQuality = 'high'
    ctx.drawImage(image, 0, 0, canvas.width, canvas.height)
  }
  try {
    let faces: number | undefined
    if (detector) {
      try {
        resize(1024)
        faces = (await detector.detect(canvas)).length
      } catch {
        // One unavailable system service must not prevent local ranking.
      }
    }
    signal.throwIfAborted()
    resize(256)
    const quality = sharpness(lightness(canvas))
    resize(32)
    return { quality, print: differencePrint(lightness(canvas)), faces }
  } finally {
    canvas.width = canvas.height = 0
  }
}

function similar(a?: PhotoLook, b?: PhotoLook) {
  if (a?.sampleGroup) return a.sampleGroup === b?.sampleGroup
  if (!a?.print || !b?.print) return false
  let distance = 0
  for (let y = 0; y < 8; y++) {
    let n = a.print[y] ^ b.print[y]
    while (n) {
      distance++
      if (distance >= 64 * 0.16) return false
      n &= n - 1
    }
  }
  return true
}

// Similarity is transitive within a burst. Keep the best photo, breaking
// ties by its original position, before applying the current view order.
function burstWinners(scores: (PhotoLook | undefined)[]) {
  const parent = scores.map((_, i) => i)
  function root(i: number) {
    while (parent[i] !== i) {
      parent[i] = parent[parent[i]]
      i = parent[i]
    }
    return i
  }
  for (let i = 0; i < scores.length; i++) {
    for (let j = 0; j < i; j++) if (similar(scores[i], scores[j])) parent[root(i)] = root(j)
  }
  const best = new Map<number, number>()
  scores.forEach((score, i) => {
    const group = root(i),
      prev = best.get(group)
    if (prev === undefined || (score?.quality ?? -1) > (scores[prev]?.quality ?? -1)) best.set(group, i)
  })
  return new Set(best.values())
}

export const kinds = ['All photos', 'Group shots', 'With people', 'Scenery']
export function arrange<T>(
  rows: T[],
  order: string,
  show: string,
  hide: boolean,
  look: (p: T) => PhotoLook | undefined,
  day: (p: T) => string | undefined,
) {
  const scores = rows.map(look)
  const best = hide ? burstWinners(scores) : undefined
  const visible = rows
    .map((_, i) => i)
    .filter((i) => {
      if (best && !best.has(i)) return false
      if (show === 'All photos') return true
      const faces = scores[i]?.faces
      if (faces === undefined) return false
      return show === 'Group shots' ? faces >= 3 : show === 'With people' ? faces >= 1 : faces === 0
    })
  if (order === 'Newest') visible.sort((a, b) => (day(rows[b]) ?? '').localeCompare(day(rows[a]) ?? ''))
  if (order === 'Best shots')
    visible.sort((a, b) => (scores[b]?.quality ?? -2) - (scores[a]?.quality ?? -2))
  return visible.map((i) => rows[i])
}
