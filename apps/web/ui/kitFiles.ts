import { photoPickMaxBytes } from './contracts/limits'
import { strToU8, zipSync } from 'fflate'
import { download } from './download'
import { sampleUrl } from './sampleLibrary'

export type Winner = { caption?: string; proof?: string; sample?: string; original?: Uint8Array }
export type KitFile = { file: File; bytes: Uint8Array }
export type Kit = { folder: string; entries: KitFile[] }

export function photoName(i: number, caption?: string) {
  const name = (caption ?? '')
    .normalize('NFD')
    .replace(/\p{M}/gu, '')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-/, '')
    .slice(0, 40)
    .replace(/-$/, '')
  return String(i + 1).padStart(2, '0') + '-' + (name || 'photo') + '.jpg'
}
function entry(name: string, type: string, bytes: Uint8Array): KitFile {
  return { file: new File([new Uint8Array(bytes)], name, { type }), bytes }
}
async function photo(winner: Winner, signal: AbortSignal) {
  if (winner.original) return winner.original
  if (winner.proof?.startsWith('data:image/jpeg;base64,')) {
    return Uint8Array.from(atob(winner.proof.split(',')[1]), (c) => c.charCodeAt(0))
  }
  if (!winner.sample) throw Error()
  const response = await fetch(sampleUrl(winner.sample), {
    mode: 'same-origin',
    redirect: 'error',
    signal,
  })
  if (!response.ok || !response.headers.get('content-type')?.startsWith('image/jpeg')) throw Error()
  const blob = await response.blob()
  if (blob.size > photoPickMaxBytes) throw Error()
  const bitmap = await createImageBitmap(blob)
  bitmap.close()
  return new Uint8Array(await blob.arrayBuffer())
}

export async function cardKit(
  year: string,
  choices: Winner[],
  greeting: string,
  recipients: { format: string; csv: string } | undefined,
  signal: AbortSignal,
): Promise<Kit> {
  const entries = await Promise.all(
    choices.map(async (winner, i) =>
      entry(photoName(i, winner.caption), 'image/jpeg', await photo(winner, signal)),
    ),
  )
  signal.throwIfAborted()
  if (recipients)
    entries.push(
      entry(
        'recipients-' + recipients.format + '-' + year + '.csv',
        'text/csv',
        strToU8(recipients.csv),
      ),
    )
  const line = greeting.trim()
  if (line) entries.push(entry('card-notes.txt', 'text/plain', strToU8(line + '\n')))
  return { folder: 'card-kit-' + year, entries }
}

export function downloadKit(kit: Kit) {
  const files = Object.fromEntries(kit.entries.map(({ file, bytes }) => [file.name, bytes]))
  download(
    new Blob([new Uint8Array(zipSync(files, { level: 0 }))], { type: 'application/zip' }),
    kit.folder + '.zip',
  )
}

export function directoryPicker() {
  return (
    window as Window & {
      showDirectoryPicker?: (request: { mode: 'readwrite' }) => Promise<FileSystemDirectoryHandle>
    }
  ).showDirectoryPicker?.bind(window)
}

async function free(parent: FileSystemDirectoryHandle, name: string) {
  try {
    await parent.getDirectoryHandle(name)
    return false
  } catch (error) {
    if (error instanceof DOMException) {
      if (error.name === 'NotFoundError') return true
      if (error.name === 'TypeMismatchError') return false
    }
    throw error
  }
}

// Only write a new folder below the directory the person chose. Never
// overwrite a previous kit or recursively delete a directory on failure.
export async function saveKit(parent: FileSystemDirectoryHandle, kit: Kit, signal: AbortSignal) {
  let name = kit.folder,
    n = 1
  while (!(await free(parent, name))) {
    signal.throwIfAborted()
    name = kit.folder + ' ' + ++n
  }
  signal.throwIfAborted()
  const folder = await parent.getDirectoryHandle(name, { create: true })
  const created: FileSystemFileHandle[] = []
  try {
    for (const { file } of kit.entries) {
      signal.throwIfAborted()
      if (!(await free(folder, file.name))) throw Error()
      const handle = await folder.getFileHandle(file.name, { create: true })
      if ((await handle.getFile()).size) throw Error()
      created.push(handle)
      signal.throwIfAborted()
      const stream = await handle.createWritable()
      try {
        signal.throwIfAborted()
        await stream.write(file)
        signal.throwIfAborted()
        await stream.close()
      } catch (error) {
        await stream.abort().catch(() => {})
        throw error
      }
    }
    signal.throwIfAborted()
    return name
  } catch (error) {
    for (const handle of created) {
      try {
        if (await handle.isSameEntry(await folder.getFileHandle(handle.name)))
          await folder.removeEntry(handle.name)
      } catch {
        // The user may have withdrawn access or moved a file.
      }
    }
    try {
      if (await folder.isSameEntry(await parent.getDirectoryHandle(name))) await parent.removeEntry(name)
    } catch {
      // removeEntry intentionally leaves any nonempty directory in place.
    }
    throw error
  }
}
