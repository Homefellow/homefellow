import { decode } from './decode'
import * as frame from './contracts/media'
import { useLayoutEffect, useState } from 'react'
import type { DeviceState } from './deviceContext'
import { address } from './hubAccess'
import { fromHub, sampleInput } from './hubPhotos'
import type { PhotoPick } from './photoActions'
import { samples } from './sampleLibrary'

function origin(d: DeviceState) {
  const device = d.settings.hub_device
  if (!d.shared || !d.active || !d.appAccess.frames || !device) return
  const mode = address(d, device)
  if (mode !== 'example' && mode !== 'albums') return
  return { device, mode, today: d.today } as const
}
type FrameRequest = NonNullable<ReturnType<typeof origin>> & { key: string } & (
    { album: string } | { collection: string }
  )
export type FrameSlide = { file: string; proof?: string; request?: FrameRequest }

export function frameAlbums(d: DeviceState): string[][] {
  const hub = origin(d)
  if (!hub) return []
  try {
    const { albums } = decode(frame.albums, d.read('hub_frame_demo', { ...hub, read: 'albums' }))
    return albums.map(({ id, name }) => ['hub:' + id, name + ' · Home library'])
  } catch {
    return []
  }
}
export function albumSlides(d: DeviceState, album: string): FrameSlide[] {
  const hub = origin(d)
  if (!hub) return []
  try {
    const { slides } = decode(frame.slides, d.read('hub_frame_demo', { ...hub, read: 'slides', album }))
    return slides
      .filter((key: string) => samples.includes(key))
      .map((key: string) => ({ file: key, request: { ...hub, key, album } }))
  } catch {
    return []
  }
}
export function collectionSlide(d: DeviceState, collection: string, pick: PhotoPick): FrameSlide[] {
  if (pick.file && d.home.picture(d.index, pick.file)) return [{ file: pick.file, proof: pick.file }]
  const sample = pick.ref_key?.startsWith('sample:') && pick.ref_key.slice(7)
  if (sample && samples.includes(sample)) return [{ file: sample }]
  const hub = origin(d),
    key = samples[fromHub(pick)]
  return hub && key ? [{ file: key, request: { ...hub, key, collection } }] : []
}

// Fetch only the current photo. Opening the sealed response rechecks
// the frame and source in Rust. Keep the painting until it decodes.
export function useHubSlide(d: DeviceState, request?: FrameRequest) {
  const identity = request ? JSON.stringify([d.status.device, request]) : ''
  const [showing, show] = useState<{ identity: string; url: string }>()
  useLayoutEffect(() => {
    show(undefined)
    if (!request) return
    const controller = new AbortController()
    const { signal } = controller
    let url: string | undefined
    async function display(source: FrameRequest) {
      const jpeg = await sampleInput(source.key, signal)
      const opened = decode(frame.asset, d.read('hub_frame_demo', { ...source, read: 'display', jpeg }))
      const image = new Image()
      url = URL.createObjectURL(new Blob([opened.jpeg], { type: 'image/jpeg' }))
      image.src = url
      await image.decode()
      if (!signal.aborted) show({ identity, url })
    }
    void display(request).catch(() => {
      if (url) URL.revokeObjectURL(url)
    })
    return () => {
      controller.abort()
      if (url) URL.revokeObjectURL(url)
    }
  }, [d.home, identity])
  return showing?.identity === identity ? showing.url : undefined
}
