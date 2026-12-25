import { savedHousehold, tabletPhotos, type Saved, type TabletPhoto } from './contracts/storage'

export type Slot = 'riveras' | 'new'
export type TabletChanges = Map<string, TabletPhoto | null> | null
const tabletRange = (slot: Slot, device: string) => IDBKeyRange.bound([slot, device], [slot, device, []])

export class StorageBlocked extends Error {
  constructor() {
    super('Close the other Homefellow tabs, then try again to open the saved demo.')
  }
}

// A blocked request remains queued in the browser, even after its caller
// has left. Only the live attempt may upgrade, cache or clear a connection.
let opening: Promise<IDBDatabase> | undefined
function database() {
  if (opening) return opening
  const attempt = new Promise<IDBDatabase>((resolve, reject) => {
    const req = indexedDB.open('homefellow-local-demo', 3)
    let abandoned = false
    req.onblocked = () => {
      abandoned = true
      reject(new StorageBlocked())
    }
    req.onupgradeneeded = (event) => {
      if (abandoned) {
        req.transaction!.abort()
        return
      }
      const db = req.result
      db.createObjectStore('frames')
      if (event.oldVersion >= 2) return
      const homes =
        event.oldVersion === 0 ? db.createObjectStore('homes') : req.transaction!.objectStore('homes')
      const heads = db.createObjectStore('heads', { keyPath: ['slot', 'version'] })
      heads.createIndex('bySlot', 'slot', { unique: true })
      if (event.oldVersion === 1) {
        const rows = homes.openCursor()
        rows.onsuccess = () => {
          const row = rows.result
          if (!row) return
          heads.add({ slot: row.key, version: row.value.version })
          row.continue()
        }
      }
    }
    req.onsuccess = () => {
      const db = req.result
      if (abandoned || opening !== attempt) {
        db.close()
        return
      }
      db.onclose = release
      db.onversionchange = () => {
        release()
        db.close()
      }
      resolve(db)
    }
    req.onerror = () => reject(req.error)
  })
  function release() {
    if (opening === attempt) opening = undefined
  }
  opening = attempt
  // Include synchronous storage-policy refusals from indexedDB.open.
  void attempt.catch(release)
  return attempt
}

export function slots(persistent: boolean) {
  async function read(key: Slot) {
    if (!persistent) return
    const db = await database()
    return new Promise<Saved | undefined>((resolve, reject) => {
      const q = db.transaction('homes').objectStore('homes').get(key)
      q.onsuccess = () => {
        const record: unknown = q.result
        if (record === undefined || savedHousehold(record)) resolve(record)
        else reject(Error('Couldn’t read this saved copy. Its files have been left untouched.'))
      }
      q.onerror = () => reject(q.error)
    })
  }
  // Resting pictures belong to just one tablet. They never enter the WASI
  // image, a sync worker, a calendar, an Ask tool, or an exported backup.
  // Ephemeral WebKit can stall an IndexedDB transaction containing a Blob.
  // Use a byte buffer per file and recreate its URL only on the active frame.
  async function readTablet(slot: Slot, device: string) {
    if (!persistent) return []
    const db = await database()
    return new Promise<TabletPhoto[]>((resolve, reject) => {
      const request = db.transaction('frames').objectStore('frames').getAll(tabletRange(slot, device))
      request.onsuccess = () => {
        const photos: unknown = request.result
        if (tabletPhotos(photos)) resolve(photos.sort((a, b) => (a.order ?? 0) - (b.order ?? 0)))
        else reject(Error('Couldn’t read this tablet’s saved photos.'))
      }
      request.onerror = () => reject(request.error)
    })
  }
  async function replace(
    key: Slot,
    previous: string | undefined,
    next?: Saved,
    frames = new Map<string, TabletChanges>(),
  ) {
    if (!persistent) return
    const db = await database()
    return new Promise<void>((resolve, reject) => {
      // Compare and swap without waiting for an IDB read or deserializing the
      // whole previous household. A stale delete misses, then the unique index
      // rejects the new head and rolls back the entire transaction. Keep a
      // version but no image after reset so an older tab cannot resurrect it.
      const record = next ?? { version: crypto.randomUUID() }
      const tx = db.transaction(['homes', 'heads', 'frames'], 'readwrite', { durability: 'strict' })
      let failure: DOMException | null = null
      tx.oncomplete = () => resolve()
      tx.onabort = () => {
        const error = failure ?? tx.error
        reject(
          error?.name === 'ConstraintError'
            ? Error('Another tab changed this demo. Reload before making more changes.')
            : (error ?? Error('Could not save in this browser.')),
        )
      }
      try {
        const heads = tx.objectStore('heads')
        if (previous) heads.delete([key, previous])
        const advance = heads.add({ slot: key, version: record.version })
        // WebKit can omit the failing request’s error from an explicit commit.
        const put = tx.objectStore('homes').put(record, key)
        const storage = tx.objectStore('frames')
        if (!next) storage.delete(IDBKeyRange.bound([key], [key, []]))
        const pictures = []
        for (const [device, changes] of frames) {
          if (!changes) pictures.push(storage.delete(tabletRange(key, device)))
          else
            for (const [id, item] of changes) {
              const file = [key, device, id]
              pictures.push(item ? storage.put(item, file) : storage.delete(file))
            }
        }
        for (const request of [advance, put, ...pictures])
          request.onerror = () => {
            if (request.error?.name !== 'AbortError') failure ??= request.error
          }
        // Queue every operation before yielding the page, including when a
        // keyboard save is followed immediately by navigation.
        tx.commit?.()
      } catch (e) {
        tx.abort()
        reject(e)
      }
    })
  }

  return { read, readTablet, replace }
}
