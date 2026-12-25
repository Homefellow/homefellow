// Simulate late worker callbacks independently of a model download and React.
import assert from 'node:assert/strict'
import { build } from 'esbuild'
await build({
  entryPoints: ['ui/ask/sessions.ts', 'ui/deviceAccess.ts', 'ui/slots.ts'],
  format: 'esm',
  bundle: true,
  outdir: '.build/session-check',
})
const { canAsk, listDraftKey } = await import('../.build/session-check/deviceAccess.js')
const { ChatSessions } = await import('../.build/session-check/ask/sessions.js')
const sessions = new ChatSessions((saved) => ({
  drafts: new Map(saved?.drafts),
  hub: { draft: saved?.hubDraft ?? '' },
  retire(reason) {
    this.reason = reason
    this.drafts.clear()
  },
}))
const initial = {
  state: 'member',
  device: 'tablet',
  person: 'Jo',
  role: 'grown_up',
  person_needed: false,
  access_revision: 'first',
}
let status = initial
let shared = false
const home = {
  read(index, op) {
    assert.equal(index, 0)
    if (!status) throw Error('No copy left')
    if (op === 'status') return status
    assert.equal(op, 'device_settings')
    return { settings: { family_screen: shared } }
  },
}
const view = () => ({ status, shared, home, index: 0 })
const before = view()
const first = sessions.get(before)
const key = listDraftKey(before, 'gifts')
first.drafts.set('', 'A surprise')
first.hub.draft = 'A second surprise'
first.answer = 'A personal answer'
assert(canAsk(before))
assert.equal(sessions.get(before), first)
shared = true
assert(!canAsk(before))
status = { ...initial, access_revision: 'wall' }
sessions.reconcile(home)
assert.equal(first.reason, 'removed')
assert.equal(sessions.get(view()).drafts.size, 0)
assert.equal(sessions.get(view()).hub.draft, '')
assert.notEqual(listDraftKey(view(), 'gifts'), key)
shared = false
status = { ...initial, access_revision: 'back' }
const back = sessions.get(view())
assert(canAsk(view()))
assert(!canAsk(before))
assert.equal(sessions.get(before).drafts.size, 0)
assert.equal(sessions.get(view()), back)
assert.equal(back.answer, undefined)
assert.equal(back.drafts.get(''), 'A surprise')
assert.equal(back.hub.draft, 'A second surprise')
assert.equal(listDraftKey(view(), 'gifts'), key)
assert.notEqual(listDraftKey(view(), 'weekly'), key)
status = { ...initial, access_revision: 'roundTrip' }
sessions.reconcile(home)
assert.equal(back.reason, 'removed')
const after = sessions.get(view())
assert.notEqual(after, back)
assert.equal(after.drafts.get(''), 'A surprise')
for (const change of [
  { role: 'child' },
  { person: 'Sam' },
  { device: 'replacement' },
  { role: 'node' },
  { role: 'shared' },
  { state: 'removed' },
  { person_needed: true },
  { access_revision: null },
]) {
  const old = view()
  status = { ...initial, ...change }
  assert(!canAsk(old))
  assert.equal(sessions.get(view()).drafts.size, 0)
  assert.notEqual(sessions.get(view()), after)
  if (change.person || change.device || change.role) assert.notEqual(listDraftKey(view(), 'gifts'), key)
  sessions.reconcile(home)
}
status = initial
assert.equal(sessions.get(view()).drafts.size, 0)
const active = sessions.get(view())
sessions.leave(home)
assert.equal(active.reason, 'away')
const reopened = sessions.get(view())
status = undefined
sessions.reconcile(home)
assert.equal(reopened.reason, 'removed')
assert(!canAsk(before))
console.log('PASS personal drafts, hub isolation, callback expiry, actor changes and retired copies')

// Force late callbacks which real engines normally turn into an abort.
// A refused open must release only its own handle, never the next attempt.
const { slots, StorageBlocked } = await import('../.build/session-check/slots.js')
const db = slots(true)
const original = Object.getOwnPropertyDescriptor(globalThis, 'indexedDB')
const requests = []
let closed = 0
const database = {
  close() {
    closed++
  },
  transaction() {
    return {
      objectStore: () => ({
        get() {
          const result = {}
          queueMicrotask(() => result.onsuccess())
          return result
        },
      }),
    }
  },
}
try {
  Object.defineProperty(globalThis, 'indexedDB', {
    configurable: true,
    get() {
      throw new Error('Storage denied')
    },
  })
  await assert.rejects(db.read('new'), /Storage denied/)
  assert.equal(await slots(false).read('new'), undefined)
  Object.defineProperty(globalThis, 'indexedDB', {
    configurable: true,
    value: {
      open() {
        const request = { result: { ...database } }
        requests.push(request)
        return request
      },
    },
  })
  const first = db.read('new')
  requests[0].onblocked()
  await assert.rejects(first, StorageBlocked)
  const second = db.read('new')
  requests[1].error = new Error('Unavailable')
  requests[1].onerror()
  await assert.rejects(second, /Unavailable/)
  const active = [db.read('new'), db.read('riveras')]
  assert.equal(requests.length, 3)
  requests[2].onsuccess()
  requests[0].onsuccess()
  assert.equal(closed, 1)
  await Promise.all(active)
  await db.read('new')
  assert.equal(requests.length, 3)
  requests[2].result.onversionchange()
  assert.equal(closed, 2)
  const reopened = db.read('riveras')
  requests[3].onsuccess()
  requests[2].result.onclose()
  await reopened
  await db.read('new')
  assert.equal(requests.length, 4)
  requests[3].result.onclose()
  const last = db.read('new')
  requests[4].onsuccess()
  await last
} finally {
  if (original) Object.defineProperty(globalThis, 'indexedDB', original)
  else delete globalThis.indexedDB
}
console.log('PASS storage refusal, late success, forced close, single open and retry isolation')
