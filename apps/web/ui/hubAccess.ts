import { mode } from './contracts/media'
import type { DeviceState } from './deviceContext'
import { hubExample, params } from './browserMode'

// Only the temporary Riveras example has a hub. The member, role and
// permissions are real. Its photo and Ask endpoints are local examples.
// A device has to choose an address for itself, even on the same browser.
export function homeHub(d: DeviceState) {
  if (!hubExample || d.home.slot !== 'riveras' || d.shared) return
  return d.read('devices').devices.find((p) => p.node && !p.removed_at)
}
export function address(d: DeviceState, device: string) {
  const initial =
    d.index === 0 &&
    ['hubReady', 'hubPhotos', 'hubLibrary', 'hubSelection', 'hubPhoto'].includes(
      params.get('scene') || '',
    )
  const value = d.pref<string>('library.' + device, initial ? 'example' : '')
  return mode(value) ? value : ('' as const)
}
export function libraryOn(d: DeviceState) {
  const hub = homeHub(d)
  return hub && address(d, hub.device)
}
