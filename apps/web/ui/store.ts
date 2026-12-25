import { householdTime, previewTime, scenario } from './browserMode'
export { scenario } from './browserMode'
import { slots, type Slot, type TabletChanges } from './slots'
import type { Args, Query, Change, Payload, Result } from './contracts'
import { individual } from './contracts/operations'
import { open, type Core } from './client'
import { Refusal } from './core'
import { inZone } from './date'
import { type TabletPhoto } from './contracts/storage'
import { preference } from './contracts/preferences'
import { natural, rowId, type Check } from './decode'
import { automaticBackup } from './backupActions'
import { deliver } from './delivery'

export const resumeSync = 'Resume sync in Preview to continue.'
export type { Slot } from './slots'
export type { TabletPhoto } from './contracts/storage'
const { read, readTablet, replace } = slots(!scenario)
export const prefix = scenario ? 'hf:sandbox:' : 'hf:demo:'
// Some embedded views allow IndexedDB while disabling key-value storage.
// Preferences and the onboarding draft can stay in this tab. They are never
// allowed to prevent a typed household change from reaching IndexedDB.
const preferenceFallback = new Map<string, unknown>()
export const preferenceWarning = 'hf-preference-unavailable'
let warned = false
function storageDenied() {
  if (warned) return
  warned = true
  window.dispatchEvent(new Event(preferenceWarning))
}
export function load<T>(key: string, fallback: T, check?: Check<T>): T {
  try {
    const raw: unknown = preferenceFallback.has(key)
      ? preferenceFallback.get(key)
      : JSON.parse(localStorage.getItem(prefix + key) ?? 'null')
    return preference(key, raw, fallback, check)
  } catch {
    return fallback
  }
}
export function save(key: string, value: unknown) {
  if (scenario) return
  try {
    localStorage.setItem(prefix + key, JSON.stringify(value))
    preferenceFallback.delete(key)
  } catch {
    preferenceFallback.set(key, value)
    storageDenied()
  }
}
// For these edits it is safe to display the last local copy while pending
// deliveries finish. Anything else, notably a role, privacy or app change,
// and snapshots from older clients must go through the foreground check.
const routine = new Set([
  'add_list_items',
  'tick_list_item',
  'edit_list_item',
  'remove_list_item',
  'clear_ticked',
  'tick_chore',
  'add_todo',
  'tick',
  'skip',
  'add_event',
  'add_entity',
  'save_service',
])
export async function savedSlot(slot: Slot) {
  await inFlight.get(slot)
  return read(slot)
}
export async function hasSavedHousehold() {
  return !!(await read('new'))?.image
}
// IndexedDB commits asynchronously. Keep a new launch from reopening an older
// image, and never announce a successful save before the browser commits it.
const inFlight = new Map<Slot, Promise<void>>()
function forgetPreferences(scope: string) {
  for (const k of preferenceFallback.keys()) if (k.startsWith(scope)) preferenceFallback.delete(k)
  if (scenario) return
  try {
    for (const k of Object.keys(localStorage))
      if (k.startsWith(prefix + scope)) localStorage.removeItem(k)
  } catch {
    storageDenied()
  }
}

export class FailedCopy extends Error {
  readonly update: boolean
  readonly index?: number
  private readonly device?: string
  constructor(
    readonly slot: Slot,
    private readonly version: string,
    readonly count: number,
    refusal: Refusal,
  ) {
    super('Homefellow couldn’t open your home.')
    this.update = ['rules_version_lower', 'schema_too_new', 'needs_unknown_rules'].includes(refusal.code)
    const index = refusal.detail?.device_index
    const device = refusal.detail?.device
    if (
      ['damaged_store', 'damaged_keys'].includes(refusal.code) &&
      natural(index) &&
      index < count &&
      (device == null || rowId(device))
    ) {
      this.index = index
      this.device = device ?? undefined
    }
  }

  async reset() {
    if (this.index === undefined) throw Error('This copy can’t be reset.')
    await clearCopy(this.slot, this.version, this.count, this.index, this.device, this.count === 1)
  }
}

// Both the failed-open recovery screen and Mac testing reset a whole local
// store. Neither changes a household record or revokes membership elsewhere.
async function clearCopy(
  slot: Slot,
  version: string,
  count: number,
  index: number,
  clear: string | undefined,
  only: boolean,
) {
  if (scenario || !Number.isInteger(index) || index < 0 || index >= count)
    throw Error('This copy can’t be reset.')
  await inFlight.get(slot)
  const record = await read(slot)
  if (record?.version !== version || record.image?.count !== count)
    throw Error('Another tab changed this demo. Try again to open the saved copy.')
  if (only) {
    await replace(slot, version)
    forgetPreferences(slot + ':')
    return
  }
  // Make this index in an isolated WASI instance. Preserve every other
  // file byte for byte, even if another device also fails on the next open.
  const blank = await open({ count: index + 1, files: [] })
  const status = blank.call('status', {}, index)
  if (status.state !== 'not_set_up') throw Error('Couldn’t reset this copy.')
  const local = (name: string) =>
    name.startsWith('device-' + index + '.') ||
    name.startsWith('journal-' + index + '.') ||
    name.startsWith('key-' + index + '-') ||
    name.startsWith('calendar-' + index + '-')
  const files = [
    ...record.image.files.filter(([name]) => !local(name)),
    ...blank.snapshot().files.filter(([name]) => local(name)),
  ]
  await replace(
    slot,
    version,
    {
      ...record,
      version: crypto.randomUUID(),
      image: { count, files },
      routineOnly: false,
    },
    clear ? new Map([[clear, null]]) : undefined,
  )
  if (clear) forgetPreferences(slot + ':' + clear + ':')
}

addEventListener('beforeunload', (e) => {
  if (inFlight.size) {
    e.preventDefault()
    e.returnValue = true
  }
})

// Setup, joining and already open homes can all run out of space. Keep
// their callers waiting for the original save while the user frees space.
export const storageFull =
  'This browser is out of space. Your latest changes are only in this tab. Free up space and try again.'
const retries = new Set<() => void>()
const watchers = new Set<() => void>()
export const spaceNeeded = {
  first: () => retries.values().next().value,
  subscribe(f: () => void) {
    watchers.add(f)
    return () => {
      watchers.delete(f)
    }
  },
}
function waitForSpace() {
  return new Promise<void>((resolve) => {
    function retry() {
      retries.delete(retry)
      watchers.forEach((f) => f())
      resolve()
    }
    retries.add(retry)
    watchers.forEach((f) => f())
  })
}

export class Household {
  recentItem = new Map<string, { access: string | null; id: string }>()
  areaAddition = new Map<string, { access: string | null; area: string; id: string }>()
  listDrafts = new Map<string, string>()
  frameGuides = new Set<string>()
  replacements = new Map<string, string>()
  peopleBeforeCopy = new Map<string, string>()
  mergeNotices = new Map<string, { access: string; person: string; message: string; entry: string }>()
  private cache = new Map<string, Result<Query>>()
  private listeners = new Set<() => void>()
  revision = 0
  error = ''
  paused = false
  get lastSync() {
    return this.lastSyncAt ? new Date(this.lastSyncAt).toLocaleTimeString() : ''
  }
  syncError = ''
  backupIssue = ''
  catchingUp = false
  private round?: AbortController
  private routineOnly = true
  private tablets = new Map<string, TabletPhoto[]>()
  private changedTablets = new Map<string, TabletChanges>()
  private changedCodes = new Set<string>()
  frameLocks = new Map<string, number>()
  pending = false
  private saves = 0
  private retriedThrough = 0
  saving: Promise<void> = Promise.resolve()
  constructor(
    public slot: Slot,
    private core: Core,
    private version?: string,
    private clockOffset = 0,
    public lastSyncAt?: number,
  ) {}
  instant() {
    return householdTime(this.clockOffset)
  }
  now(tz: string) {
    return previewTime ?? inZone(tz, new Date(this.instant()))
  }
  get count() {
    return this.core.count
  }
  picture(i: number, id: string) {
    return this.core.picture(i, id)
  }
  private frameDevice(i: number): string | undefined {
    const status = this.read(i, 'status')
    if (status.state !== 'member' || status.role === 'node') return
    if (status.role === 'shared' || this.read(i, 'device_settings').settings.family_screen)
      return status.device
  }
  tabletPhotos(i: number) {
    const device = this.frameDevice(i)
    return device ? this.tablets.get(device) : undefined
  }
  async loadTablet(i: number, signal: AbortSignal) {
    const device = this.frameDevice(i)
    if (!device || this.tablets.has(device)) return
    const items = await readTablet(this.slot, device)
    if (signal.aborted || device !== this.frameDevice(i) || this.tablets.has(device)) return
    this.tablets.set(device, items)
    this.redraw()
  }
  saveTablet(i: number, items: TabletPhoto[]) {
    const device = this.frameDevice(i)
    if (!device || this.error || items.length > 200) return false
    const before = this.tablets.get(device)
    if (!before) return false
    const changes = new Map(this.changedTablets.get(device))
    let order = before.at(-1)?.order ?? 0
    const next = items.map((item) => {
      if (item.order) return item
      const added = { ...item, order: ++order }
      changes.set(item.id, added)
      return added
    })
    for (const item of before) if (!items.includes(item)) changes.set(item.id, null)
    this.tablets.set(device, next)
    if (!scenario) this.changedTablets.set(device, changes)
    this.persist()
    this.redraw()
    return true
  }
  subscribe = (fn: () => void) => {
    this.listeners.add(fn)
    return () => {
      this.listeners.delete(fn)
    }
  }
  snapshot = () => this.revision
  redraw = () => {
    this.cache.clear()
    this.revision++
    this.listeners.forEach((f) => f())
  }
  read<K extends Query>(i: number, op: K, ...args: Payload<NoInfer<K>>): Result<K>
  read(i: number, op: Query, args: Args<Query> = {}): Result<Query> {
    if (
      (op === 'hub_frame_demo' && 'read' in args && args.read === 'display') ||
      [
        'contacts_preview_csv',
        'hub_asset_demo',
        'hub_ask_demo',
        'ask_describe',
        'preview_backup_demo',
        'scan_invite_demo',
        'inspect_invite_demo',
      ].includes(op)
    )
      return this.core.call(op, args, i)
    const k = JSON.stringify([i, op, args])
    if (!this.cache.has(k)) {
      this.cache.set(k, this.core.call(op, args, i))
    }
    return this.cache.get(k)!
  }
  // Local display values while carrying on without the very first copy.
  // Keep the null household in the cache. Only an explicit edit may set it.
  display(i: number) {
    const { household: row, apps, app_access, can_manage_apps } = this.read(i, 'household')
    return {
      ...row,
      name: row?.name ?? '',
      address: row?.address,
      weather_place: row?.weather_place,
      weather_unit: row?.weather_unit,
      new_events_calendar: row?.new_events_calendar,
      apps: row?.apps ?? apps ?? {},
      app_access: row?.app_access ?? app_access ?? {},
      can_manage_apps: row?.can_manage_apps ?? can_manage_apps ?? false,
      time_zone: row?.time_zone || Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC',
      week_starts: row?.week_starts || 'monday',
      awaiting_copy: !row && this.read(i, 'status').copy_state === 'gap',
    }
  }
  // The native foreground interval is 20 hours. A rotated key needs a
  // usable copy straight away, even when both changes share a clock tick.
  backUpIfDue(i: number, committing = false) {
    if (this.error || this.round) return
    try {
      if (!automaticBackup(this.core.call, i, this.instant())) return
      this.backupIssue = ''
      if (!committing) this.persist()
    } catch {
      this.backupIssue = 'Couldn’t refresh the automatic backup. Open the app again to retry.'
    }
    if (!committing) this.redraw()
  }
  private received(report: Result<'sync'>) {
    const pending = report.stopped?.[0]
    for (const device of this.changedCodes)
      this.frameLocks.set(device, (this.frameLocks.get(device) ?? 0) + 1)
    if (!pending) this.changedCodes.clear()
    this.routineOnly = !pending
    if (pending) {
      this.syncError =
        pending.stop?.reason === 'waiting_for_copy'
          ? 'Waiting for a household copy.'
          : pending.failure?.detail?.error === 'unknown_household'
            ? 'The local mailbox can’t find this household.'
            : 'Some changes haven’t reached every device.'
    } else {
      this.syncError = ''
      this.lastSyncAt = Date.now()
    }
  }
  cancelDelivery() {
    this.round?.abort()
    this.round = undefined
    this.catchingUp = false
  }
  async resumeDelivery() {
    this.cancelDelivery()
    const job = (this.round = new AbortController())
    const slow = setTimeout(() => {
      if (this.round === job) {
        this.catchingUp = true
        this.redraw()
      }
    }, 2000)
    const limit = setTimeout(() => job.abort(), 30000)
    const result = await deliver(this.core, () => this.instant(), job.signal).catch(() => undefined)
    clearTimeout(slow)
    clearTimeout(limit)
    if (this.round !== job) return
    this.cancelDelivery()
    if (this.paused) {
      this.redraw()
      return
    }
    if (!result) {
      this.write(0, 'sync')
      return
    }
    this.core = result.core
    this.received(result.report)
    this.backUpIfDue(0, true)
    this.persist()
    this.redraw()
  }
  persist() {
    if (scenario) return
    const number = ++this.saves
    const previous = this.version
    const version = (this.version = crypto.randomUUID())
    this.pending = true
    const attempt = () =>
      replace(
        this.slot,
        previous,
        {
          image: this.core.snapshot(),
          version: this.version!,
          clockOffset: this.clockOffset,
          lastSyncAt: this.lastSyncAt,
          routineOnly: this.routineOnly,
        },
        new Map(this.changedTablets),
      ).catch((e: Error) => e)
    // Issue immediately, handle results in order. If a save runs out of
    // space, later queued saves refer to a head that never existed. Retry
    // the latest image against the last durable head, without reapplying
    // the edits. A newer head from another tab still wins.
    const started = attempt()
    const committed = this.saving
      .then(async () => {
        let failure = await started
        if (!failure || this.error || number <= this.retriedThrough) return
        while (failure && failure.name === 'QuotaExceededError') {
          this.retriedThrough = this.saves
          this.error = storageFull
          this.redraw()
          await waitForSpace()
          failure = await attempt()
        }
        this.error = failure ? failure.message || 'Could not save in this browser.' : ''
      })
      .finally(() => {
        if (inFlight.get(this.slot) === committed) inFlight.delete(this.slot)
        if (this.version === version) {
          if (!this.error) this.changedTablets.clear()
          this.pending = false
          this.listeners.forEach((f) => f())
        }
      })
    this.saving = committed
    inFlight.set(this.slot, committed)
  }
  write<K extends Change>(
    i: number,
    op: K,
    ...args: Payload<NoInfer<K>, [token?: string, access?: string]>
  ): Result<K> | (K extends 'sync' ? undefined : never)
  write(
    i: number,
    op: Change,
    args: Args<Change> = {},
    token?: string,
    access?: string,
  ): Result<Change> | undefined {
    if (this.error) throw Error(this.error)
    // A side-by-side refill has two existing endpoints. Only those two
    // visit the local mailbox. Do not wake other devices or count a join.
    const refill = op === 'near_refill_start_demo' || op === 'near_refill_confirm_demo'
    // A write or pairing can change state that is absent from the worker’s
    // snapshot. Stop that round and deliver on the current devices first.
    if (this.round) {
      this.cancelDelivery()
      if (!this.paused && op !== 'sync' && !refill) this.write(0, 'sync')
    }
    if (
      (this.paused || this.syncError) &&
      [
        'pair',
        'recover_demo',
        'issue_invite_demo',
        'accept_invite_demo',
        'near_start_demo',
        'near_confirm_demo',
        'new_recovery_demo',
        'remove',
      ].includes(op)
    )
      throw Error(this.syncError || resumeSync)
    if (['near_start_demo', 'near_scan_demo', 'near_cancel_demo'].includes(op))
      return this.core.call(op, args, i, token, access)
    const clearing = op === 'forget_removed' ? this.read(i, 'status').device : undefined
    // An interrupted manual sync has no report. If the local change was
    // saved, keep its own receipt even when delivery is interrupted.
    let result: Result<Change> | undefined
    try {
      if (op !== 'sync') result = this.core.call(op, args, i, token, access)
    } catch (error) {
      if (
        op === 'set_household' &&
        error instanceof Refusal &&
        error.code === 'door_refused' &&
        individual.set_household.args(args) &&
        !args.change.name &&
        this.display(i).awaiting_copy
      )
        throw new Refusal(
          error.code,
          'Enter a household name in Settings or wait for a copy before changing this.',
          op,
        )
      // An incorrect attempt still updates the code retry limit on this copy.
      if (op === 'save_service' && 'track_delivery' in args && args.track_delivery) {
        this.routineOnly = false
        this.persist()
        this.redraw()
      } else if (refill) {
        // A refusal after a membership refresh still has to keep that refresh.
        this.routineOnly = false
        this.persist()
        this.redraw()
      } else if (error instanceof Refusal && ['wrong_code', 'code_wait'].includes(error.code))
        this.persist()
      throw error
    }
    try {
      if (clearing) {
        this.tablets.delete(clearing)
        this.changedTablets.set(clearing, null)
        this.recentItem.delete(clearing)
        this.areaAddition.delete(clearing)
        this.peopleBeforeCopy.delete(clearing)
        this.mergeNotices.delete(clearing)
        for (const k of this.listDrafts.keys())
          if (k.startsWith(clearing + '/')) this.listDrafts.delete(k)
        forgetPreferences(this.slot + ':' + clearing + ':')
      }
      if (op === 'set_screen_code' && individual.set_screen_code.args(args))
        this.changedCodes.add(args.device)
      if (op === 'ask_tool' && individual.ask_tool.reply(result) && !result.applied) return result
      const localOnly =
        !!clearing ||
        [
          'acknowledge_service',
          'backup_demo',
          'export_backup_demo',
          'recovery_change_seen_demo',
          'recovery_shown_demo',
        ].includes(op) ||
        (op.startsWith('ask_') &&
          !['ask_confirm_proposal', 'ask_undo_proposal', 'ask_tool'].includes(op))
      if (!localOnly && !routine.has(op)) this.routineOnly = false
      if (op === 'sync' || (!localOnly && !refill && !this.paused && this.count > 1)) {
        const report = this.core.call(
          'sync',
          {
            after_edit: ![
              'sync',
              'group',
              'pair',
              'accept_invite_demo',
              'near_confirm_demo',
              'issue_invite_demo',
              'recover_demo',
              'remove',
              'load_demo',
              'load_daily_demo',
              'load_file_demo',
              'new_recovery_demo',
            ].includes(op),
          },
          i,
        )
        if (op === 'sync') result = report
        this.received(report)
      }
    } catch (e) {
      this.routineOnly = false
      this.syncError = e instanceof Error ? 'Sync interrupted. ' + e.message : 'Sync interrupted.'
    }
    const paired = op === 'pair' || op === 'near_confirm_demo'
    if (paired && 'shared' in args && args.shared) {
      const id = this.read(this.count - 1, 'status').device
      this.frameGuides.add(id)
      save(this.slot + ':' + id + ':showGuide', true)
    }
    if (
      (op === 'recover_demo' || (paired && 'own' in args && args.own)) &&
      individual.status.reply(result)
    ) {
      const id = result.device
      const offer = op === 'recover_demo' ? 'recovered' : 'paired'
      this.replacements.set(id, offer)
      save(this.slot + ':' + id + ':replacement', offer)
    }
    if (['new_recovery_demo', 'remove', 'sync'].includes(op)) this.backUpIfDue(i, true)
    this.persist()
    this.redraw()
    return result
  }
  onlyCopy(index: number) {
    // Already cleared indexes still occupy slots. Never delete an offline,
    // restored or removed copy that someone could still read.
    for (let i = 0; i < this.count; i++)
      if (i !== index && this.read(i, 'status').state !== 'not_set_up') return false
    return true
  }
  async resetLocal(index: number, device: string, only: boolean) {
    const status = this.read(index, 'status')
    if (
      this.slot !== 'new' ||
      !this.version ||
      this.pending ||
      this.catchingUp ||
      this.error ||
      status.state !== 'member' ||
      !device ||
      status.device !== device ||
      ['shared', 'node'].includes(status.role) ||
      this.frameDevice(index) ||
      this.onlyCopy(index) !== only
    )
      throw Error('This copy changed. Check the device and try again.')
    this.cancelDelivery()
    await clearCopy(this.slot, this.version, this.count, index, device, only)
  }
  async erase() {
    this.cancelDelivery()
    await this.saving
    await replace(this.slot, this.version)
    forgetPreferences(this.slot + ':')
  }
}
