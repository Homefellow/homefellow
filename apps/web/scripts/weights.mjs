// Verify the selected local GGUF against the browser manifest before serving it.
// Keep the open descriptor so a changed path can't swap out the verified file.
import { open } from 'node:fs/promises'
import { readFileSync } from 'node:fs'
import { createHash } from 'node:crypto'
export async function weights(path, compact = false) {
  const metadata = compact ? '../ui/ask/compact.json' : '../ui/ask/release.json'
  const { bytes, sha256 } = JSON.parse(readFileSync(new URL(metadata, import.meta.url)))
  const etag = '"' + sha256 + '"'
  if (!path) return
  const file = await open(path, 'r')
  try {
    const before = await file.stat()
    if (!before.isFile() || before.size !== bytes) throw Error('Unexpected Ask file size')
    const digest = createHash('sha256')
    for await (const chunk of file.createReadStream({ autoClose: false, start: 0 })) digest.update(chunk)
    if (digest.digest('hex') !== sha256) throw Error('Ask checksum mismatch')
    return async (req, res) => {
      const stat = await file.stat()
      if (stat.ctimeMs !== before.ctimeMs || stat.size !== bytes) {
        res.writeHead(410).end()
        return
      }
      const range = req.headers.range,
        tag = req.headers['if-range']
      let from = 0,
        to = bytes - 1
      const partial = range && (!tag || etag === tag)
      if (partial) {
        const match = range.match(/^bytes=(\d+)-(\d*)$/)
        if (match) {
          from = Number(match[1])
          if (match[2]) to = Math.min(to, Number(match[2]))
        }
        if (!match || from > to || from >= bytes) {
          res.writeHead(416, { 'Content-Range': 'bytes */' + bytes }).end()
          return
        }
      }
      res.writeHead(partial ? 206 : 200, {
        'Content-Type': 'application/octet-stream',
        ETag: etag,
        'Cache-Control': 'private, no-store, no-transform',
        'Content-Length': to - from + 1,
        'Accept-Ranges': 'bytes',
        ...(partial ? { 'Content-Range': 'bytes ' + from + '-' + to + '/' + bytes } : {}),
      })
      if (req.method === 'HEAD') {
        res.end()
        return
      }
      // An independent read stream can stop without closing another transfer's fd.
      const buffer = Buffer.alloc(512 * 1024)
      for (let pos = from; pos <= to && !res.destroyed;) {
        const { bytesRead } = await file.read(buffer, 0, Math.min(to - pos + 1, buffer.length), pos)
        if (!bytesRead) {
          res.destroy()
          return
        }
        pos += bytesRead
        if (!res.write(Buffer.from(buffer.subarray(0, bytesRead)))) {
          if (res.destroyed) return
          await new Promise((resolve) => {
            const done = () => {
              res.off('close', done)
              res.off('drain', done)
              resolve()
            }
            res.once('drain', done)
            res.once('close', done)
          })
        }
      }
      res.end()
    }
  } catch (e) {
    await file.close()
    throw e
  }
}
