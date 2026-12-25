// The reference names a pending invitation on this device. It never carries
// a membership ticket. Accept only an exact link to the active local origin.
import type { Slot } from './store'
const prefix = '/?scene=welcome#demo-invite-v1/'
export function localLink(slot: Slot, id: string, origin = location.origin) {
  return origin + prefix + slot + '/' + id
}
export function reference(
  text: string,
  origin = location.origin,
): { slot: Slot; id: string } | undefined {
  const match = /#demo-invite-v1\/(new|riveras)\/([0-9a-f]{32})$/.exec(text)
  if (!match) return
  const [, slot, id] = match
  if ((slot === 'new' || slot === 'riveras') && text === localLink(slot, id, origin)) return { slot, id }
}
