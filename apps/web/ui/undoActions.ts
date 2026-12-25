import type { DeviceState } from './deviceContext'

// A personal tablet in Family Screen still writes as its owner. The core
// checks visibility and the age of the offer for either type of screen.
export function undoEntries(d: DeviceState, entries: string | string[]) {
  if (Array.isArray(entries)) {
    if (d.shared || !entries.length) return
    return d.write(
      'group',
      {
        actions: entries
          .slice()
          .reverse()
          .map((entry) => ['undo', { entry }]),
      },
      false,
    )
  }
  return d.write(d.status.role === 'shared' ? 'undo_on_screen' : 'undo', { entry: entries }, false)
}
