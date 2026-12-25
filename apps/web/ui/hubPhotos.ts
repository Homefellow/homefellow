import { address, homeHub } from './hubAccess'
import type { DeviceState } from './deviceContext'
import type { PhotoPick } from './photoActions'
import { samples, sampleUrl } from './sampleLibrary'
import { makePhotoProof } from './photoProof'

// Only the separate local hub has this fixture. Never send a key or
// search string to the static server or accept a supplied photo URL.
export function libraryOrigin(d: DeviceState) {
  if (d.shared || !d.appAccess.has('photos')) return
  const device = homeHub(d)?.device
  if (!device) return
  const mode = address(d, device)
  if (!mode) return
  return { device, mode, today: d.today } as const
}

export function fromHub(pick: PhotoPick) {
  return pick.ref_key?.startsWith('immich:') ? samples.indexOf(pick.ref_key.slice(7)) : -1
}
export function samePicture(pick: PhotoPick, index: number) {
  return pick.ref_key === 'sample:' + samples[index] || fromHub(pick) === index
}

export async function sampleInput(key: string, signal: AbortSignal) {
  const sample = await fetch(sampleUrl(key), { mode: 'same-origin', redirect: 'error', signal })
  if (!sample.ok || !sample.headers.get('content-type')?.startsWith('image/jpeg')) throw Error()
  const jpeg = new Uint8Array(await sample.arrayBuffer())
  signal.throwIfAborted()
  return jpeg
}

export async function libraryAsset(
  d: DeviceState,
  index: number,
  size: 'display' | 'original',
  signal: AbortSignal,
) {
  const origin = libraryOrigin(d)
  if (!origin || origin.mode === 'unavailable') throw Error()
  const key = samples[index]
  const jpeg = await sampleInput(key, signal)
  const opened = d.read('hub_asset_demo', { ...origin, jpeg, key, size }).jpeg
  const file = new File([new Uint8Array(opened)], 'photo.jpg', { type: 'image/jpeg' })
  if (size === 'original') {
    const bitmap = await createImageBitmap(file)
    bitmap.close()
    signal.throwIfAborted()
    return opened
  }
  return (await makePhotoProof(file, signal)).jpeg
}
