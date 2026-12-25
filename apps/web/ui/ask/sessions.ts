import { currentPersonal, personalOwner, type DeviceAccess } from '../deviceAccess'
import type { Household } from '../store'

export type Unsent = { drafts: ReadonlyMap<string, string>; hubDraft: string }
type Chat = {
  drafts: ReadonlyMap<string, string>
  hub: { readonly draft: string }
  retire(reason: 'away' | 'removed'): void
}
type Slot<T> = { owner: string; access: string; active?: T; saved?: Unsent }

// Device indices are positions in a particular local copy. Only restore
// unsent text, never a streaming answer, tool result, chat selection or job.
export class ChatSessions<T extends Chat> {
  private readonly homes = new WeakMap<Household, Map<number, Slot<T>>>()
  constructor(private create: (draft?: Unsent) => T) {}

  get(d: DeviceAccess): T {
    const owner = personalOwner(d)
    const access = d.status.access_revision
    // A callback from an unmounted view cannot replace the current chat.
    if (!owner || !access || !currentPersonal(d)) return this.create()
    let devices = this.homes.get(d.home)
    if (!devices) this.homes.set(d.home, (devices = new Map()))
    const old = devices.get(d.index)
    if (old?.active && old.owner === owner && old.access === access) return old.active
    if (old) this.close(old, 'removed')
    const active = this.create(old?.owner === owner ? old.saved : undefined)
    devices.set(d.index, { owner, access, active })
    return active
  }

  // Run before redrawing the panes, including hidden ones.
  reconcile(home: Household) {
    this.homes.get(home)?.forEach((slot, index) => {
      try {
        const status = home.read(index, 'status')
        if (personalOwner({ status, shared: false }) !== slot.owner) {
          this.forget(home, index)
          return
        }
        if (status.access_revision === slot.access) return
      } catch {
        // A reset can remove this device altogether.
        this.forget(home, index)
        return
      }
      this.close(slot, 'removed')
    })
  }

  forget(home: Household, index: number) {
    const devices = this.homes.get(home)
    const slot = devices?.get(index)
    devices?.delete(index)
    slot?.active?.retire('removed')
  }

  leave(home?: Household) {
    if (home) this.homes.get(home)?.forEach((slot) => this.close(slot, 'away'))
  }

  private close(slot: Slot<T>, reason: 'away' | 'removed') {
    const talk = slot.active
    if (!talk) return
    slot.active = undefined
    slot.saved = { drafts: new Map(talk.drafts), hubDraft: talk.hub.draft }
    talk.retire(reason)
  }
}
