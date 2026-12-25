// File names and content determine whether a local review still applies.
// Neither host-specific paths nor timestamps enter the record.
import { createHash } from 'node:crypto'
import { createReadStream } from 'node:fs'
import { lstat, readdir } from 'node:fs/promises'
import { posix } from 'node:path'

export const sha = (bytes) => createHash('sha256').update(bytes).digest('hex')

export async function fingerprint(...paths) {
  return hashPaths(paths)
}

// A checkpoint retains the original dist/ names when copied to a new directory.
export async function bundleDigest(directory) {
  return hashPaths([directory], 'dist')
}

async function hashPaths(paths, root) {
  const hash = createHash('sha256')
  async function include(path, name) {
    const info = await lstat(path)
    if (info.isDirectory()) {
      for (const file of (await readdir(path)).sort())
        await include(posix.join(path, file), posix.join(name, file))
    } else {
      if (!info.isFile()) throw Error('Expected an ordinary file in the review: ' + path)
      const contents = createHash('sha256')
      for await (const chunk of createReadStream(path)) contents.update(chunk)
      hash.update(JSON.stringify([name, contents.digest('hex')]) + '\n')
    }
  }
  for (const path of paths.sort()) await include(path, root ?? path)
  return hash.digest('hex')
}
