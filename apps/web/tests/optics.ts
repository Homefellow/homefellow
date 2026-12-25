import { readFile } from 'node:fs/promises'
import { prepareZXingModule, writeBarcode } from 'zxing-wasm/writer'
import { expect, type Page } from '@playwright/test'

export async function barcode(format: 'Code128' | 'Code39' | 'QRCode' | 'DataMatrix', text: string) {
  const path = 'node_modules/zxing-wasm/dist/writer/zxing_writer.wasm'
  const wasmBinary = Uint8Array.from(await readFile(path)).buffer
  prepareZXingModule({ overrides: { wasmBinary, locateFile: () => path } })
  const { image, error } = await writeBarcode(text, { format, scale: 5 })
  expect(error).toBe('')
  return Buffer.from(await image!.arrayBuffer())
}

export async function video(p: Page, image: Buffer, multiple = false) {
  await p.addInitScript(
    ({ png, multiple }) => {
      const tracks: MediaStreamTrack[] = []
      const cameras: string[] = []
      Object.assign(window, { scanTracks: tracks, cameras })
      Object.defineProperty(MediaDevices.prototype, 'enumerateDevices', {
        value: async () => {
          if (!tracks.some((track) => track.readyState === 'live'))
            throw Error('Enumerated before permission')
          const devices = [
            { kind: 'audioinput', deviceId: 'audio' },
            { kind: 'videoinput', deviceId: 'back' },
          ]
          if (multiple) devices.push({ kind: 'videoinput', deviceId: 'front' })
          return devices
        },
      })
      Object.defineProperty(MediaDevices.prototype, 'getUserMedia', {
        value: async (constraints: MediaStreamConstraints) => {
          if (!constraints.video || constraints.audio) throw Error('Unexpected permissions')
          const frame = new Image()
          frame.src = 'data:image/png;base64,' + png
          await frame.decode()
          const canvas = document.createElement('canvas')
          canvas.width = frame.naturalWidth
          canvas.height = frame.naturalHeight
          const ctx = canvas.getContext('2d')!
          const draw = () => ctx.drawImage(frame, 0, 0)
          draw()
          const stream = canvas.captureStream(10)
          const track = stream.getVideoTracks()[0]
          const video = constraints.video as MediaTrackConstraints
          const device = (video.deviceId as ConstrainDOMStringParameters)?.exact ?? 'back'
          if (typeof device !== 'string' || tracks.some((prior) => prior.readyState === 'live'))
            throw Error('Opened two streams')
          cameras.push(device)
          Object.defineProperty(track, 'getSettings', { value: () => ({ deviceId: device }) })
          tracks.push(track)
          const clock = setInterval(
            () => (track.readyState === 'ended' ? clearInterval(clock) : draw()),
            80,
          )
          return stream
        },
      })
    },
    { png: image.toString('base64'), multiple },
  )
}
export const tracks = (p: Page) =>
  p.evaluate(() => (window as any).scanTracks.map((track: MediaStreamTrack) => track.readyState))
