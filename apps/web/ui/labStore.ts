// Only the lab prepares examples and routes launches. The device store
// accepts a live checked adapter and does not know about example scenes.
import { setupHousehold } from './householdActions'
import { open, type Core } from './client'
import { compileCore, Refusal, type Image } from './core'
import { prepareRiveras, zone } from './riveras'
import { inZone } from './date'
import { image as validImage } from './contracts/storage'
import { object, text } from './decode'
import { scenario, fixture, params, hubExample, now, householdTime, reviewInstant } from './browserMode'
import { Household, FailedCopy, save, savedSlot, type Slot } from './store'

// Only the new, unsaved example from the worker can enter this branch.
function reviewImage(image: Image): Image {
  if (fixture !== 'restored') return image
  return { ...image, files: image.files.filter(([name]) => !name.startsWith('key-1-')) }
}
async function example(day: string, clock: () => number, progress?: (stage: string) => void) {
  const at = clock()
  const module = await compileCore()
  // In the isolated copy example the existing phones acknowledged all
  // bundles four days ago. The real mailbox drops those bundles after
  // three days. Only this disposable example gets an older seed clock.
  const scene = fixture
  const overdue = ['overdue', 'copyGap', 'copyBackup'].includes(scene)
  const days = overdue ? 32 : ['waiting', 'copyArrived'].includes(scene) ? 4 : 0
  const seededAt = at - days * 86400000
  async function resume(image: Image) {
    if (!overdue) return open(reviewImage(image), module, clock, 'take')
    // Here Jo already had a copy. Leave one of Sam’s encrypted bundles
    // uncollected beyond the mailbox’s retention period. Jo wakes first.
    let sampleTime = seededAt
    const core = await open(image, module, () => sampleTime, 'take')
    core.call('add_list_items', { text: 'Ripe pears' })
    core.call('sync_local')
    core.call('backup_demo')
    sampleTime = at - 65000
    core.call('sync_local', {}, 1)
    if (!core.call('status', {}, 1).waiting)
      throw Error('This device already received the older changes.')
    sampleTime = at
    return core
  }
  const untagged = fixture === 'askUntagged'
  let worker: Worker | undefined
  try {
    worker = new Worker('/prepare.js', { type: 'module' })
    const image = await new Promise<Image>((resolve, reject) => {
      worker!.onerror = () => reject(new Error('Unable to open the example worker.'))
      const invalid = () => reject(Error('Unable to read the example household.'))
      worker!.onmessageerror = invalid
      worker!.onmessage = ({ data }: MessageEvent<unknown>) => {
        if (!object(data)) return invalid()
        if (text(data.error)) reject(new Error(data.error))
        else if (text(data.stage)) progress?.(data.stage)
        else if (validImage(data.image)) resolve(data.image)
        else invalid()
      }
      worker!.postMessage({
        day,
        at: seededAt,
        module,
        untagged,
        large: fixture === 'perfSeed',
      })
    })
    // The file buffers have transferred. Release the seeding WASM instance
    // before mounting the household on the UI thread.
    worker.terminate()
    worker = undefined
    return await resume(image)
  } catch (e) {
    // Some embedded browsers can run WASM but cannot clone a module into
    // a worker. Remain usable there through the same typed seed function.
    if (!(e instanceof DOMException && e.name === 'DataCloneError') && typeof Worker !== 'undefined')
      throw e
    if (fixture === 'perfSeed')
      throw Error('The large test household needs a browser with Web Worker support.')
    const extra = untagged ? (await import('./untagged')).untaggedCalendar : undefined
    const local = await prepareRiveras(module, seededAt, day, progress, extra)
    return resume(local.snapshot())
  } finally {
    worker?.terminate()
  }
}
export async function visit(
  slot: Slot,
  init?: (core: Core) => void,
  progress?: (stage: string) => void,
  mode: 'launch' | 'create' | 'existing' | 'setup' = 'setup',
) {
  const record = await savedSlot(slot)
  if (mode === 'existing' && !record?.image)
    throw Error('This invitation works only in the browser that made it. No local copy was found.')
  if (mode === 'create' && record?.image)
    throw Error('A household was already started in another tab. Go back to Welcome to open it.')
  // Start the fictional family in the week used by the recordings, then
  // advance normally. Existing snapshots and personal households keep their
  // own dates. Persist the offset with the image so every tab agrees.
  const offset =
    !record?.image && slot === 'riveras' && !scenario
      ? reviewInstant - Date.now()
      : (record?.clockOffset ?? 0)
  const clock = () => householdTime(offset)
  const on = inZone(zone, new Date(clock())).slice(0, 10)
  // IndexedDB returned a fresh structured clone. Only the version and
  // metadata are needed here once the core takes the files.
  const core =
    !record?.image && slot === 'riveras'
      ? await example(on, clock, progress)
      : await open(record?.image, undefined, scenario || offset ? clock : undefined, 'take').catch(
          (error) => {
            if (
              mode === 'launch' &&
              record?.image &&
              error instanceof Refusal &&
              error.operation === 'open'
            )
              throw new FailedCopy(slot, record.version, record.image.count, error)
            throw error
          },
        )
  if (!record?.image) {
    if (slot === 'riveras') {
      const scene = fixture
      // Review-only states use the same commands in a temporary, fixed-time store.
      if (scene) {
        if (scene === 'waiting' || scene === 'copyArrived') {
          const joined = core.call('pair', {
            person_later: true,
            adult: true,
            without_copy: true,
            name: 'New phone',
          })
          if (!joined.waiting)
            throw Error('The local invitation already received a copy. Restart the example.')
        }
        if (scene === 'removed') {
          core.call('remove', { device: core.call('status', {}, 1).device })
          core.call('sync')
        }
        if (hubExample) {
          progress?.('Adding a sample home hub…')
          core.call('pair', { hub: true, name: 'Home hub' })
          core.call('sync')
        }
        const presets = new Map([
          ['byPerson', 'nori'],
          ['threeDays', 'skylight'],
          ['basics', 'minimal'],
        ])
        const preset = presets.get(scene)
        if (preset) {
          const device = params.get('layout') === 'frame' ? core.call('status', {}, 2).device : undefined
          core.call('set_today_board', { device, preset })
        }
        const weather = ['threeDays', 'forecast', 'weatherToday', 'weather', 'calendarWeather'].includes(
          scene,
        )
        if (weather)
          setupHousehold(core.call, {
            weather_place: 'Chicago, IL',
            weather_lat: '41.88',
            weather_lon: '-87.63',
            weather_unit: 'f',
          })
        if (scene === 'eventBusy')
          core.call('set_shown_as', { key: 'seed-family', shown_as: 'busy_only' })
        if (preset || weather || scene === 'eventBusy') core.call('sync')
      }
      if (scene && ['code', 'ticked', 'rewardReached', 'give'].includes(scene)) {
        const index = scene === 'rewardReached' && params.get('layout') !== 'frame' ? 0 : 2
        const p = core.call('chores', { on }, index).chores.children.find((p) => p.name === 'Eli')
        if (!p) throw Error('Missing child in this example.')
        const chores = p.chores.filter(
          (c) => c.title === 'Feed Biscuit' || !['ticked', 'code'].includes(scene),
        )
        for (const c of chores)
          core.call(
            'tick_chore',
            { chore: c.chore, on, child: p.child, by: index === 2 ? p.child : undefined },
            index,
          )
        core.call('sync', {}, index)
      }
    } else if (init) init(core)
    else throw Error('Start a household first.')
  }
  const home = new Household(slot, core, record?.version, offset, record?.lastSyncAt)
  // Pausing the simulated connection belongs to this preview session only.
  // Reopening resumes deliveries, including two edits made while disconnected.
  const waiting =
    record?.image &&
    home.count > 1 &&
    Array.from({ length: home.count }, (_, i) => home.read(i, 'status')).some(
      (s) => s.state === 'member' && (s.unsent > 0 || s.files_owed > 0),
    )
  if (waiting && mode === 'launch' && record?.routineOnly && typeof Worker !== 'undefined') {
    void home.resumeDelivery()
    return home
  }
  if (waiting) home.write(0, 'sync')
  if (!record?.image || waiting) {
    if (!waiting) home.persist()
    await home.saving
    if (home.error) throw Error(home.error)
  }
  if (slot === 'new' && !record?.image) {
    const first = home.read(0, 'status').device
    const today = now(home.display(0).time_zone).slice(0, 10)
    save('new:' + first + ':setupDay', today)
  }
  return home
}
