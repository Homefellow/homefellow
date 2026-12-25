// The database, its device keys and pending pictures form a single snapshot.
// Refuse a broken envelope before mounting any files, without rewriting it.
import * as d from '../decode'

// A browser backup is a local file selection. The lower-level V1 bridge
// retains its original refusal order for callers outside the typed client.
export const demoBackupLimit = 32 * 1024 * 1024
export const backupBytes = (v: unknown): v is Uint8Array<ArrayBuffer> =>
  v instanceof Uint8Array &&
  v.buffer instanceof ArrayBuffer &&
  v.length > 0 &&
  v.length <= demoBackupLimit

const file = (v: unknown): v is [string, Uint8Array] =>
  Array.isArray(v) && v.length === 2 && d.nonempty(v[0]) && v[1] instanceof Uint8Array

export const picturePath = /^(device-(0|[1-9]\d*)\.files)\/([\da-f]{32})$/
const count = d.refine(d.natural, (n) => n >= 1 && n <= 32)
export const image = d.refine(d.shape({ count, files: d.arrayOf(file) }), (v) => {
  const names = new Set<string>()
  for (const [name] of v.files) {
    if (names.has(name) || /[\\\0]/.test(name) || name === '.' || name === '..') return false
    names.add(name)
    if (name.includes('/')) {
      const match = picturePath.exec(name)
      if (!match || Number(match[2]) >= v.count) return false
    } else if (/^device-\d+\.files$/.test(name)) return false
  }
  return true
})
export type Image = d.Checked<typeof image>

const instant = d.refine(d.integer, (ms) => Math.abs(ms) <= 8640000000000000)
export const savedHousehold = d.shape({
  image: d.optional(image), // A version without an image is a deliberate reset.
  version: d.nonempty,
  clockOffset: d.optional(d.refine(d.integer, (ms) => instant(Date.now() + ms))),
  lastSyncAt: d.optional(instant),
  routineOnly: d.optional(d.flag),
})
export type Saved = d.Checked<typeof savedHousehold>
const jpeg = (v: unknown): v is ArrayBuffer => {
  if (!(v instanceof ArrayBuffer) || v.byteLength < 3) return false
  const bytes = new Uint8Array(v, 0, 3)
  return bytes[0] === 0xff && bytes[1] === 0xd8 && bytes[2] === 0xff
}
const tabletPhoto = d.shape({ id: d.nonempty, jpeg, order: d.optional(d.natural) })
export const tabletPhotos = d.arrayOf(tabletPhoto)
export type TabletPhoto = d.Checked<typeof tabletPhoto>

const module = (v: unknown): v is WebAssembly.Module => v instanceof WebAssembly.Module
export const seed = d.shape({
  day: d.fullDate,
  at: instant,
  module,
  untagged: d.optional(d.flag),
  large: d.optional(d.flag),
})
export const catchUp = d.shape({ round: d.nonempty, image, module, at: instant })
const stopped = d.shape({
  index: d.natural,
  failure: d.optional(d.shape({ error: d.nonempty, message: d.text, detail: d.optional(d.object) })),
  stop: d.optional(d.shape({ reason: d.nonempty, retry_after_secs: d.optional(d.nullable(d.natural)) })),
  files: d.optional(d.oneOf('send', 'fetch')),
  waiting: d.optional(d.natural),
  problem: d.optional(d.nullable(d.text)),
})
export const syncReport = d.shape({
  events: d.arrayOf(d.shape({ type: d.nonempty })),
  stopped: d.arrayOf(d.refine(stopped, (v) => !!(v.stop || v.failure || v.files))),
})
export const delivered = d.shape({ round: d.nonempty, image, report: syncReport })
