import { useState } from 'react'
import { type DeviceState, useDevice } from './deviceContext'
import type { Refusal } from './core'
import type { PendingVisit } from './contracts/serviceDelivery'
import {
  maintenanceDelivery,
  pendingVisit,
  resolveVisit,
  retryVisit,
  type MaintenanceAction,
} from './maintenance'

function announce(d: DeviceState, message: string, entry: string | null) {
  if (d.layout !== 'mac' && d.route.name === 'entity') {
    if (entry) d.savedVisit(message, entry)
  } else d.alert(message, entry ?? undefined)
}

// A reopened editor always uses the stored draft. The visit may already
// have advanced a reminder that no longer appears among today's choices.
export function usePendingVisit(entity: string, enabled: boolean) {
  const d = useDevice()
  const pending = enabled ? pendingVisit(d.read, entity) : null
  function finish(item: PendingVisit, review: () => void) {
    if (item.entity !== entity || item.access_revision !== d.status.access_revision) {
      d.alert('Reopen this item to check the visit.')
      return
    }
    const { delivery } = item
    if (item.state === 'refused') {
      if (resolveVisit(d.write, entity, delivery)) review()
      return
    }
    const receipt = item.state === 'committed' ? item.receipt : retryVisit(d.write, item)
    if (!receipt?.entry || !resolveVisit(d.write, entity, delivery)) return
    // The interrupted callback may have bypassed the usual post-save sync.
    if (item.state === 'committed' && !d.home.paused && d.home.count > 1 && d.read('status').unsent)
      d.write('sync', {}, false)
    announce(d, 'Visit saved', receipt.entry)
    d.close()
  }
  return { pending, finish }
}

export function useMaintenance() {
  const d = useDevice()
  const [deliver] = useState(() => maintenanceDelivery(true))
  return (action: MaintenanceAction, message: string | false, onRefusal?: (r: Refusal) => void) => {
    const result = deliver(action, ({ op, args }, token, finish) => {
      const refused = (error: Refusal) => {
        if (onRefusal) onRefusal(error)
        else d.alert(error.message)
        if (action.kind === 'log') {
          const held = pendingVisit(d.read, action.entity)
          if (held) {
            if (held.delivery !== token || held.state !== 'refused') return
            if (!resolveVisit(d.write, action.entity, token)) return
          }
        }
        finish()
      }
      const saved = d.write(op, args, false, refused, token)
      if (action.kind === 'log' && (!saved?.entry || !resolveVisit(d.write, action.entity, token)))
        return
      return saved
    })
    if (result && message) announce(d, message, result.entry)
    return result
  }
}
