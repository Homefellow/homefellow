import { object } from './decode'
import type { Change, Payload, Result } from './contracts'
import { type DeviceState } from './deviceContext'
import { Refusal } from './core'
import type { DeviceReading } from './deviceReading'
/** Issue an action on behalf of the device and access that opened the editor. */
export function deviceWriter(reading: DeviceReading, alert: DeviceState['alert']): DeviceState['write'] {
  const { home, index, status, shared } = reading
  function write<K extends Change>(
    op: K,
    ...input: Payload<
      NoInfer<K>,
      [message?: string | false, onRefusal?: (r: Refusal) => void, token?: string]
    >
  ): Result<K> | undefined
  function write(op: Change, ...input: unknown[]): Result<Change> | undefined {
    const [args, message, onRefusal, token] = input
    if (args !== undefined && !object(args)) throw Error('Choose the fields for this change.')
    if (message !== undefined && typeof message !== 'string' && message !== false)
      throw Error('Invalid save message.')
    if (token !== undefined && typeof token !== 'string') throw Error('Invalid save token.')
    try {
      const r = home.write(index, op, args, token, status.access_revision ?? undefined)
      if (!r || (op === 'sync' && home.syncError)) return
      if (message !== false) {
        // On a screen, event additions and recent chore ticks provide their
        // own Undo actions. Editing an event or saving the board must not
        // offer a generic personal Undo.
        alert(
          message || 'Saved',
          (shared && op !== 'add_list_items') || !('entry' in r) ? undefined : (r.entry ?? undefined),
        )
      }
      return r
    } catch (e) {
      if (typeof onRefusal === 'function' && e instanceof Refusal) {
        onRefusal(e)
        return
      }
      alert(
        e instanceof Refusal
          ? e.message
          : e instanceof Error
            ? 'Couldn’t save. ' + e.message
            : 'Couldn’t save.',
      )
    }
  }
  return write
}
