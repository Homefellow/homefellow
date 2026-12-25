import { useEffect, useSyncExternalStore } from 'react'
import { connection, connectionBlocked, type LimitedNetwork } from '../network'

import { fileDigest } from '../contracts/digest'
import { manifest, type Kind, type Release } from '../contracts/voice'

const listeners = new Set<() => void>()
let revision = 0
function update() {
  revision++
  for (const f of listeners) f()
}
const subscribe = (f: () => void) => {
  listeners.add(f)
  return () => {
    listeners.delete(f)
  }
}
const snapshot = () => revision
let folder: FileSystemDirectoryHandle | undefined
const fileName = (kind: Kind) => 'homefellow-speech-' + kind
// A hint to recheck the local pack when Ask next opens. The file still
// has to pass verification, and this never starts a transfer.
export function hasDictation() {
  try {
    return localStorage.getItem(fileName('listen')) === 'saved'
  } catch {
    return false
  }
}
function savedHint(saved: boolean) {
  try {
    if (saved) localStorage.setItem(fileName('listen'), 'saved')
    else localStorage.removeItem(fileName('listen'))
  } catch {}
}
async function verify(file: Blob, release: Release, signal: AbortSignal) {
  if (file.size !== release.bytes) return false
  return (await fileDigest(new URL('/voice/digest.js', location.href), file, signal)) === release.sha256
}

export class VoicePack {
  release?: Release
  file?: Blob
  stored = false
  problem = ''
  temporary = false
  progress = 0
  phase = ''
  abort?: AbortController
  constructor(readonly kind: Kind) {}
  get ready() {
    return !!this.file
  }
  get label() {
    return this.kind === 'listen' ? 'Listen' : 'Read aloud'
  }
  get bytes() {
    return this.release?.bytes || 0
  }
  get state() {
    return this.file && this.release ? { file: this.file, index: this.release.index } : undefined
  }
  async check(release?: Release) {
    this.release = release
    if (!folder) return
    try {
      const f = await (await folder.getFileHandle(fileName(this.kind))).getFile()
      this.stored = true
      // An installation can outlive the build that included the runtime.
      // It must remain removable. Never run it without a verified manifest.
      if (!release) return
      if (await verify(f, release, new AbortController().signal)) {
        this.file = f
        if (this.kind === 'listen') savedHint(true)
      } else this.problem = 'A different or incomplete version was saved. Download again to replace it.'
    } catch (e) {
      if (!(e instanceof Error && e.name === 'NotFoundError'))
        this.problem = 'Couldn’t open the saved file. You can try downloading again.'
    }
  }
  async download(once?: LimitedNetwork) {
    const release = this.release
    if (!release || connectionBlocked(once) || this.abort || this.ready) return
    const ac = (this.abort = new AbortController())
    const signal = ac.signal
    this.phase = 'Downloading'
    this.progress = 0
    this.problem = ''
    update()
    const key = fileName(this.kind)
    let writer: FileSystemWritableFileStream | undefined
    // A previous installation can still be usable in an older client.
    // Verify the replacement before writing over an existing file.
    const replacing = this.stored
    let opened = false
    const stop = () => {
      if (connectionBlocked(once)) ac.abort('network')
      update()
    }
    const link = connection()
    link?.addEventListener('change', stop)
    window.addEventListener('offline', stop)
    try {
      let handle: FileSystemFileHandle | undefined
      if (
        folder &&
        typeof FileSystemFileHandle !== 'undefined' &&
        typeof FileSystemFileHandle.prototype.createWritable === 'function'
      ) {
        const storage = await navigator.storage.estimate()
        if (storage.quota && storage.quota - (storage.usage || 0) < release.bytes)
          throw new DOMException('No space', 'QuotaExceededError')
        handle = await folder.getFileHandle(key, { create: true })
        if (!replacing) {
          writer = await handle.createWritable()
          opened = true
        }
      }
      if (connectionBlocked(once)) ac.abort('network')
      signal.throwIfAborted()
      const response = await fetch('/voice/' + this.kind + '.bin', {
        signal,
        cache: 'no-store',
        redirect: 'error',
      })
      if (!response.ok || !response.body) throw Error()
      const reader = response.body.getReader()
      const chunks: BlobPart[] = []
      for (;;) {
        const { done, value } = await reader.read()
        if (done) break
        signal.throwIfAborted()
        const prev = Math.floor((this.progress * 100) / release.bytes)
        this.progress += value.byteLength
        if (this.progress > release.bytes) throw Error()
        if (writer) await writer.write(value)
        else chunks.push(value)
        if (Math.floor((this.progress * 100) / release.bytes) !== prev) update()
      }
      this.phase = 'Checking'
      update()
      if (writer) {
        await writer.close()
        writer = undefined
      }
      let file = opened && handle ? await handle.getFile() : new Blob(chunks)
      if (!(await verify(file, release, signal))) throw Error()
      signal.throwIfAborted()
      if (handle && replacing) {
        writer = await handle.createWritable()
        await writer.write(file)
        signal.throwIfAborted()
        await writer.close()
        writer = undefined
        file = await handle.getFile()
      }
      this.file = file
      this.stored = !!handle
      if (this.kind === 'listen') savedHint(this.stored)
      this.temporary = !handle
    } catch (error) {
      const reason = signal.reason
      ac.abort()
      try {
        await writer?.abort()
      } catch {}
      if (opened)
        try {
          await folder?.removeEntry(key)
          this.stored = false
        } catch {}
      this.problem =
        reason === 'network'
          ? 'Connection changed. Try again on an unmetered connection.'
          : reason
            ? 'Download stopped.'
            : error instanceof Error && error.name === 'QuotaExceededError'
              ? 'Free up some space in this browser and try again.'
              : 'The file couldn’t be downloaded and verified. Try again.'
    } finally {
      this.abort = undefined
      this.phase = ''
      link?.removeEventListener('change', stop)
      window.removeEventListener('offline', stop)
      update()
    }
  }
  async remove() {
    try {
      if (!this.temporary) await folder?.removeEntry(fileName(this.kind))
    } catch (e) {
      if (!(e instanceof Error && e.name === 'NotFoundError')) {
        this.problem = 'Couldn’t remove that file. Stop any playback and try again.'
        update()
        return
      }
    }
    this.file = undefined
    this.stored = false
    if (this.kind === 'listen') savedHint(false)
    this.temporary = false
    this.problem = ''
    this.progress = 0
    update()
  }
}
export const packs = { listen: new VoicePack('listen'), speak: new VoicePack('speak') }
let loading: Promise<void> | undefined
let checked = false
async function inspect() {
  let files: Release[] = []
  try {
    folder = await navigator.storage.getDirectory()
  } catch {}
  try {
    const r = await fetch('/voice/available.json', { redirect: 'error' })
    if (r.ok) {
      const items: unknown = await r.json()
      if (manifest(items)) files = items.packs
    }
  } catch {}
  try {
    for (const pack of Object.values(packs)) await pack.check(files.find((f) => f?.kind === pack.kind))
  } finally {
    checked = true
    update()
  }
}
export function useVoicePacks(enabled = true) {
  useSyncExternalStore(subscribe, snapshot)
  useEffect(() => {
    if (!enabled) return
    loading ??= inspect()
    const link = connection()
    link?.addEventListener('change', update)
    window.addEventListener('online', update)
    window.addEventListener('offline', update)
    return () => {
      link?.removeEventListener('change', update)
      window.removeEventListener('online', update)
      window.removeEventListener('offline', update)
    }
  }, [enabled])
  return { ...packs, checked, blocked: connectionBlocked() }
}
