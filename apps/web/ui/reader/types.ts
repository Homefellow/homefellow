import * as d from '../decode'

export const scanKind = d.oneOf('vin', 'label', 'invite', 'pair')
export type ScanKind = d.Checked<typeof scanKind>
export type Reading = { photo?: string; matrix?: string; lines: string[] }

// readerImage sends a freshly rendered PNG. Reject other file types and
// outsized frames before handing them to a native decoder in the worker.
const signature = [137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82]
function frame(value: unknown): value is Uint8Array {
  if (
    !(value instanceof Uint8Array) ||
    value.length < 33 ||
    value.length > 32 * 1024 * 1024 ||
    !signature.every((byte, i) => value[i] === byte)
  )
    return false
  const bytes = new DataView(value.buffer, value.byteOffset, value.byteLength)
  const width = bytes.getUint32(16),
    height = bytes.getUint32(20)
  return width > 0 && height > 0 && width <= 1920 && height <= 1920
}
export const scanRequest = d.shape({ kind: scanKind, image: frame })
const texts = d.arrayOf(d.text)
export function scanLines(kind: ScanKind, data: unknown): data is string[] {
  return texts(data) && (kind === 'label' || data.length <= 1)
}
