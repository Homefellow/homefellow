import type { DeviceState } from './deviceContext'

type View = Pick<DeviceState, 'status' | 'shared'>
export type DeviceAccess = View & Pick<DeviceState, 'home' | 'index'>

// In-memory drafts may follow a person back from the wall. An edit, result,
// proposal or Undo still needs the original access revision.
export function personalOwner({ status, shared }: View) {
  if (
    !shared &&
    status.state === 'member' &&
    status.person &&
    !status.person_needed &&
    (status.role === 'grown_up' || status.role === 'child')
  )
    return JSON.stringify([status.device, status.person, status.role])
}

export function listDraftKey(d: View, list: string) {
  const owner = personalOwner(d)
  return d.status.device + '/' + JSON.stringify([owner ?? d.status.access_revision, list])
}

export function currentPersonal(d: DeviceAccess) {
  try {
    const owner = personalOwner(d)
    if (!owner || !d.status.access_revision) return false
    const status = d.home.read(d.index, 'status')
    return (
      status.access_revision === d.status.access_revision &&
      personalOwner({ status, shared: false }) === owner &&
      !d.home.read(d.index, 'device_settings').settings.family_screen
    )
  } catch {
    // The local copy can be gone before a worker or a subscribed view exits.
    return false
  }
}

export const canAsk = (d: DeviceAccess) => !d.home.error && currentPersonal(d)
