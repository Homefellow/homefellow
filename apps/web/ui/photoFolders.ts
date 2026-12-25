// Match the Mac folder curator. Keep transient file handles for at most
// 300 pictures, using the folder-relative path only to establish order.
const scanLimit = 20000
const limit = 300
const names = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' })
const imageName = /\.(jpe?g|png|webp|avif|hei[cf]|gif|bmp|tiff?)$/i
export const mayBePhoto = (file: File) => imageName.test(file.name) || file.type.startsWith('image/')
export type PhotoFolder = { title: string; files: File[]; more: boolean }
const hidden = (name: string) =>
  name.startsWith('.') || /\.(photoslibrary|photolibrary|app|bundle)$/i.test(name)

export function photoFolder(files: File[]): PhotoFolder {
  const title = files[0]?.webkitRelativePath?.split('/')[0]
  const photos: File[] = []
  for (const file of files) {
    if (mayBePhoto(file) && !(file.webkitRelativePath || file.name).split('/').some(hidden))
      photos.push(file)
    if (photos.length === scanLimit) break
  }
  if (title) photos.sort((a, b) => names.compare(a.webkitRelativePath, b.webkitRelativePath))
  return {
    title: title || 'Photos dropped here',
    files: photos.slice(0, limit),
    more: photos.length > limit,
  }
}

// A dropped directory is available only during this event. Read every batch
// of the directory reader, including the ones after Chromium's first 100.
export async function droppedFolder(data: DataTransfer, signal: AbortSignal): Promise<PhotoFolder> {
  const directory = Array.from(data.items)
    .map((item) => item.webkitGetAsEntry?.())
    .find((entry) => entry?.isDirectory)
  if (!directory) return photoFolder(Array.from(data.files))
  const photos: FileSystemFileEntry[] = []
  async function walk(entry: FileSystemDirectoryEntry) {
    const reader = entry.createReader()
    while (photos.length < scanLimit) {
      signal.throwIfAborted()
      const entries = await new Promise<FileSystemEntry[]>((ok, fail) => reader.readEntries(ok, fail))
      if (!entries.length) break
      for (const child of entries) {
        if (photos.length === scanLimit) return
        if (hidden(child.name)) continue
        if (child.isDirectory) await walk(child as FileSystemDirectoryEntry)
        else if (child.isFile && imageName.test(child.name)) photos.push(child as FileSystemFileEntry)
      }
    }
  }
  if (!hidden(directory.name)) await walk(directory as FileSystemDirectoryEntry)
  photos.sort((a, b) => names.compare(a.fullPath, b.fullPath))
  const files: File[] = []
  for (const entry of photos.slice(0, limit)) {
    signal.throwIfAborted()
    try {
      files.push(await new Promise<File>((ok, fail) => entry.file(ok, fail)))
    } catch {
      // Removable media can go away between enumeration and selection.
    }
  }
  return { title: directory.name, files, more: photos.length > limit }
}
