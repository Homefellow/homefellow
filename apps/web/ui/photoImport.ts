import { photoPickMaxBytes } from './contracts/limits'
import { useLayoutEffect, useRef, useState } from 'react'
import { useDevice } from './deviceContext'
import { samples, sampleNames, sampleUrl } from './sampleLibrary'
import { type Checked, decode, rowId } from './decode'
import type { selection } from './contracts/selectedPhotos'
import type { newPhotoCollection } from './contracts/records'
import type { Action } from './contracts/edits'
import { groupDelivery } from './groupDelivery'
import { makePhotoProof } from './photoProof'
import { type Album, changedDestination, photoRoom } from './photoActions'
import { libraryAsset } from './hubPhotos'

type Selection = { index: number; caption?: string; day?: string; library?: boolean }
export type FileSelection = { file: File; caption?: string }
function files(input: Selection[] | FileSelection[]): input is FileSelection[] {
  return input.every((item) => 'file' in item)
}

// Resolve only bundled photos. Stage every selected proof before creating
// any records, including an incoming collection. Keep source ids intact so
// simultaneous picks of the same picture converge on a single row.
async function proof(item: Selection, signal: AbortSignal) {
  const name = samples[item.index]
  const response = await fetch(sampleUrl(name), { mode: 'same-origin', redirect: 'error', signal })
  if (!response.ok || !response.headers.get('Content-Type')?.startsWith('image/jpeg')) throw Error()
  // An OK response can still be a broken image. Verify the actual bytes
  // before creating a collection or saving any of the other selections.
  const image = await response.blob()
  if (image.size > photoPickMaxBytes) throw Error()
  const bitmap = await createImageBitmap(image)
  bitmap.close()
  signal.throwIfAborted()
  const jpeg = new Uint8Array(await image.arrayBuffer())
  return {
    ref_key: 'sample:' + name,
    caption: item.caption || sampleNames[item.index],
    taken_on: item.day,
    jpeg,
  }
}

export function usePhotoImport(open = true) {
  const [sendGroup] = useState(groupDelivery)
  const d = useDevice()
  const active = d.active && open && !d.shared && !!d.appAccess.has('photos')
  const [progress, busy] = useState('')
  const pending = useRef<AbortController | null>(null)
  useLayoutEffect(() => {
    if (!active) busy('')
    return () => {
      pending.current?.abort()
      pending.current = null
    }
  }, [active])

  async function add(
    target: Album | Checked<typeof newPhotoCollection>,
    choices: Selection[] | FileSelection[],
    message: string | undefined,
    done: (id: string) => void,
  ) {
    if (!choices.length || pending.current || !active) return
    const controller = new AbortController()
    pending.current = controller
    busy('Adding…')
    try {
      const picks: Checked<typeof selection>[] = []
      const { signal } = controller
      let skipped = 0
      // Keep at most one original decoded at a time. Samples, unlike user
      // files, are small and must succeed or fail together on a network error.
      if (files(choices)) {
        for (const [i, item] of choices.entries()) {
          if (signal.aborted) return
          busy('Adding ' + (i + 1) + ' of ' + choices.length + '…')
          try {
            picks.push({
              ...(await makePhotoProof(item.file, signal)),
              caption: item.caption?.trim() || undefined,
            })
          } catch {
            skipped++
          }
        }
      } else if (choices[0].library) {
        for (const [i, item] of choices.entries()) {
          if (signal.aborted) return
          busy('Adding ' + (i + 1) + ' of ' + choices.length + '…')
          try {
            const jpeg = await libraryAsset(d, item.index, 'display', signal)
            picks.push({
              ref_key: 'immich:' + samples[item.index],
              caption: sampleNames[item.index],
              taken_on: item.day,
              jpeg,
            })
          } catch {
            skipped++
          }
        }
      } else {
        picks.push(...(await Promise.all(choices.map((item) => proof(item, signal)))))
      }
      if (signal.aborted) return
      if (!picks.length) {
        d.alert(
          'library' in choices[0]
            ? 'Can’t reach the home hub right now. Try again at home.'
            : 'Couldn’t open these photos. Choose a JPEG or PNG and try again.',
        )
        return
      }
      const creating = !('id' in target)
      if (
        !d.home.display(d.index).apps.photos ||
        d.read('device_settings').settings.family_screen ||
        d.read('status').role === 'shared' ||
        (creating && d.read('status').role !== 'grown_up')
      )
        return
      if (!creating) {
        const current = d.read('photo_collection', { collection: target.id })
        if (current.collection.destination !== target.destination) {
          d.alert(changedDestination)
          return
        }
        if (picks.length > photoRoom(current.picks.length)) {
          d.alert('There’s less room now. Choose fewer photos.')
          return
        }
      }
      const actions: Action[] = creating ? [['add_photo_collection', { collection: target }]] : []
      for (const pick of picks)
        actions.push(
          creating
            ? ['add_photo_pick', pick, 'collection']
            : ['add_photo_pick', { ...pick, collection: target.id, destination: target.destination }],
        )
      const added = sendGroup(d, actions, false)
      if (added) {
        const saved = (added.entry?.length ?? 0) - Number(creating)
        const repeated = picks.length - saved
        const summary = saved
          ? message && !repeated && !skipped
            ? message
            : 'Added ' + saved + (saved === 1 ? ' photo.' : ' photos.')
          : repeated === 1
            ? 'That photo is here already'
            : 'Those photos are here already'
        done(creating ? decode(rowId, added.collection) : target.id)
        d.alert(
          [
            summary,
            saved && repeated
              ? repeated + (repeated === 1 ? ' was here already.' : ' were here already.')
              : '',
            skipped
              ? 'library' in choices[0]
                ? 'Can’t reach the home hub right now. Try again at home.'
                : 'Couldn’t open ' + skipped + '.'
              : '',
          ]
            .filter(Boolean)
            .join(' '),
          added.entry,
        )
      }
    } catch {
      if (!controller.signal.aborted) {
        controller.abort()
        d.alert(
          'file' in choices[0]
            ? 'Couldn’t save these photos. Check the collection and try again.'
            : 'Couldn’t open a sample photo. Reconnect to this preview and try again.',
        )
      }
    } finally {
      if (pending.current === controller) {
        pending.current = null
        busy('')
      }
    }
  }
  return { add, adding: !!progress, progress }
}
