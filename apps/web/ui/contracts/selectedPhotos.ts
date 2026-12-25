import { photoPickMaxBytes } from './limits'
import * as d from '../decode'
import * as r from './records'

// Only in-memory selections reach this API. The bridge supplies a private
// path and Rust still checks the file and current authority when saving.
export const proof = (v: unknown): v is Uint8Array<ArrayBuffer> =>
  v instanceof Uint8Array &&
  v.buffer instanceof ArrayBuffer &&
  v.length <= photoPickMaxBytes &&
  v[0] === 0xff &&
  v[1] === 0xd8 &&
  v[2] === 0xff
export const picture = d.shape({ jpeg: proof, path: d.absent })
export const selection = d.refine(
  d.both(r.newPhotoPick, d.shape({ jpeg: d.optional(proof), path: d.absent })),
  (v) => !!(v.jpeg || v.file || v.ref_key) && !(v.jpeg && v.file),
)
