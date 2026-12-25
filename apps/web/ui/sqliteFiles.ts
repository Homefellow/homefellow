import { File, OpenFile, PreopenDirectory, wasi } from '@bjorn3/browser_wasi_shim'

// The WASI shim copies typed arrays but wraps an ArrayBuffer. Only consume
// complete, uniquely owned buffers. A partial view must never expose bytes
// outside its range, even if SQLite later grows the file.
export function restoreFiles(ownership: 'copy' | 'take') {
  const taken = new Set<ArrayBuffer>()
  return (bytes: Uint8Array) => {
    const buffer = bytes.buffer
    if (
      ownership === 'take' &&
      buffer instanceof ArrayBuffer &&
      bytes.byteLength === buffer.byteLength &&
      !taken.has(buffer)
    ) {
      taken.add(buffer)
      return new File(buffer)
    }
    return new File(bytes)
  }
}

// A page-at-a-time SQLite append should not copy the database once per page.
// Keep capacity in the ArrayBuffer. Only the view's exact logical length is
// visible to WASI reads, stat, the SQLite VFS and our persisted snapshot.
class DatabaseFile extends OpenFile {
  override fd_filestat_set_size(size: bigint) {
    if (this.file.readonly) return wasi.ERRNO_BADF
    if (size < 0n) return wasi.ERRNO_INVAL
    if (size > 0xffffffffn) return wasi.ERRNO_FBIG
    const data = this.file.data
    const length = Number(size)
    if (length === data.byteLength) return wasi.ERRNO_SUCCESS
    if (length < data.byteLength) {
      // Do not let a later extension reveal data beyond the new end.
      data.fill(0, length)
      this.file.data = data.subarray(0, length)
      return wasi.ERRNO_SUCCESS
    }
    try {
      const capacity = data.buffer.byteLength - data.byteOffset
      if (length <= capacity) {
        this.file.data = new Uint8Array(data.buffer, data.byteOffset, length)
      } else {
        // Grow geometrically. Bound spare space for large databases.
        const spare = Math.min(2 * 1024 * 1024, Math.ceil(capacity / 2))
        const room = Math.ceil(Math.max(length, capacity + spare) / 4096) * 4096
        const bytes = new Uint8Array(room)
        bytes.set(data)
        this.file.data = bytes.subarray(0, length)
      }
    } catch (error) {
      if (error instanceof RangeError) return wasi.ERRNO_NOSPC
      throw error
    }
    return wasi.ERRNO_SUCCESS
  }

  override fd_allocate(offset: bigint, length: bigint) {
    if (offset < 0n || length < 0n) return wasi.ERRNO_INVAL
    const end = offset + length
    return end > this.file.size ? this.fd_filestat_set_size(end) : wasi.ERRNO_SUCCESS
  }

  override fd_write(data: Uint8Array) {
    const ret = this.fd_allocate(this.file_pos, BigInt(data.byteLength))
    return ret ? { ret, nwritten: 0 } : super.fd_write(data)
  }

  override fd_pwrite(data: Uint8Array, offset: bigint) {
    const ret = this.fd_allocate(offset, BigInt(data.byteLength))
    return ret ? { ret, nwritten: 0 } : super.fd_pwrite(data, offset)
  }
}

export class DatabaseDirectory extends PreopenDirectory {
  override path_open(...args: Parameters<PreopenDirectory['path_open']>) {
    const result = super.path_open(...args)
    // Let the shim enforce flags, path resolution, creation and truncation.
    // Only change growth of SQLite files and their sidecars.
    if (result.fd_obj instanceof OpenFile && /\.sqlite(?:$|-)/.test(args[1])) {
      const handle = new DatabaseFile(result.fd_obj.file)
      handle.file_pos = result.fd_obj.file_pos
      result.fd_obj = handle
    }
    return result
  }
}
