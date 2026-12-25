import { demoBackupLimit, image as validImage, picturePath, type Image } from './contracts/storage'
import { object, natural, decode } from './decode'
import { failure, refusalCode } from './contracts/refusals'
import { calendarRows } from './contracts/planning'
import { actions as validActions, checkedReceipt, type Action } from './contracts/edits'
import { wire } from './contracts/wire'
import { accepts, known, returns, success } from './contracts'
import { generatedOperations } from './contracts/generated'
import { readsV1Input } from './contracts/operations'
import { proof } from './contracts/selectedPhotos'
import { localCalendars } from './calendarSource'
import { WASI, Directory, File, OpenFile, ConsoleStdout } from '@bjorn3/browser_wasi_shim'
import { DatabaseDirectory, restoreFiles } from './sqliteFiles'

type WireObject = Record<string, unknown>
const enc = new TextEncoder()

export function commandBytes(
  op: string,
  args: WireObject,
  index: number,
  token?: string,
  access?: string,
) {
  return enc.encode(JSON.stringify({ op, args, index, id: token, if_access: access }))
}

export type Call = (
  op: string,
  args?: WireObject,
  index?: number,
  token?: string,
  access?: string,
) => WireObject
export type { Image } from './contracts/storage'
type API = {
  _initialize?: () => unknown
  memory: WebAssembly.Memory
  reserve: (n: number) => number
  execute: () => number
  result_len: () => number
}
function hasCore(engine: WebAssembly.Instance): engine is WebAssembly.Instance & { exports: API } {
  const api = engine.exports
  return (
    api.memory instanceof WebAssembly.Memory &&
    (api._initialize === undefined || typeof api._initialize === 'function') &&
    typeof api.reserve === 'function' &&
    typeof api.execute === 'function' &&
    typeof api.result_len === 'function'
  )
}
function readCalendar(bytes: Uint8Array) {
  try {
    return decode(calendarRows, JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(bytes)))
  } catch {
    throw Error('Couldn’t read this saved calendar. This copy has been left untouched.')
  }
}
let compiled: Promise<WebAssembly.Module> | undefined

function waitSeconds(detail?: WireObject) {
  const n = detail?.seconds
  return natural(n) && n > 0 ? n : 60
}

export class Refusal extends Error {
  get reason() {
    return refusalCode(this.code)
  }
  get waitSeconds() {
    return waitSeconds(this.detail)
  }
  constructor(
    public code: string,
    message: string,
    public operation: string,
    public detail?: WireObject,
  ) {
    super(message)
  }
}

export class CoreUnavailable extends Error {
  constructor() {
    super(
      'Couldn’t load Homefellow’s local engine. Check your connection to this preview and try again.',
    )
  }
}

export function compileCore() {
  if (!globalThis.WebAssembly?.compileStreaming)
    return Promise.reject(new Error('Homefellow needs a browser with WebAssembly support.'))
  return (compiled ??= WebAssembly.compileStreaming(fetch('/core.wasm')).catch((e) => {
    compiled = undefined
    if (e instanceof WebAssembly.CompileError)
      throw new Error(
        'This browser couldn’t open Homefellow’s WebAssembly engine. Reload or update your browser.',
      )
    throw new CoreUnavailable()
  }))
}
export async function open(
  image?: Image,
  module?: WebAssembly.Module,
  at?: number | (() => number),
  ownership: 'copy' | 'take' = 'copy',
) {
  if (image !== undefined && !validImage(image))
    throw Error('Couldn’t read the saved device files. This copy has been left untouched.')
  const bin = module ?? (await compileCore())
  const dir = new DatabaseDirectory('/tmp', new Map())
  const root = dir.dir.contents
  const restore = restoreFiles(ownership)
  // Old snapshots contain only top-level files. Keep the real device
  // folders separate, including while a picture waits for sync offline.
  for (const [name, bytes] of image?.files ?? []) {
    if (/^calendar-\d+-.*\.json$/.test(name)) readCalendar(bytes)
    const nested = picturePath.exec(name)
    if (nested) {
      const folder = root.get(nested[1]) ?? new Directory([])
      if (!(folder instanceof Directory)) throw Error('Invalid picture folder.')
      root.set(nested[1], folder)
      folder.contents.set(nested[3], restore(bytes))
    } else if (!name.includes('/')) root.set(name, restore(bytes))
  }
  const wasi = new WASI(
    [],
    [],
    [
      new OpenFile(new File([])),
      ConsoleStdout.lineBuffered(console.info),
      ConsoleStdout.lineBuffered(console.warn),
      dir,
    ],
    { debug: false },
  )
  // The demo household and previews can supply their own wall clock.
  // WASI's monotonic clock still advances normally for timeouts.
  if (at !== undefined) {
    const clock = wasi.wasiImport.clock_time_get
    wasi.wasiImport.clock_time_get = (id: number, precision: bigint, pointer: number) => {
      if (id !== 0) return clock(id, precision, pointer)
      new DataView(api.memory.buffer).setBigUint64(
        pointer,
        BigInt(typeof at === 'function' ? at() : at) * 1000000n,
        true,
      )
      return 0
    }
  }
  const instance = await WebAssembly.instantiate(bin, { wasi_snapshot_preview1: wasi.wasiImport })
  if (!hasCore(instance)) throw new CoreUnavailable()
  const api = instance.exports
  wasi.initialize(instance)
  const dec = new TextDecoder()
  let count = image?.count ?? 1
  const deliveries = new WeakMap<Action[], string>()
  // Keep the whole form synchronous. Only temporary, private file names
  // cross the WASI boundary. A failure also discards new unreferenced files.
  function group(actions: unknown, index: number, token?: string, access?: string): WireObject {
    if (!validActions(actions)) throw new Refusal('bad_argument', 'Choose the changes to save.', 'group')
    const id = token ?? deliveries.get(actions) ?? crypto.randomUUID()
    deliveries.set(actions, id)
    const staged: string[] = []
    const dirName = 'device-' + index + '.files'
    const folder = root.get(dirName)
    const before = folder instanceof Directory ? new Map(folder.contents) : undefined
    try {
      const steps = actions.map(([op, fields, link], i) => {
        const { jpeg, ...args }: Record<string, unknown> = fields
        if (jpeg === undefined) return { op, args, link }
        const bytes = checkedPhoto(jpeg, op)
        const name = 'group-' + i + '.jpg'
        staged.push(name)
        root.set(name, new File(bytes))
        return { op, args, link, photo: true }
      })
      const result = run('apply_edits', { steps }, index, id, access)
      return checkedReceipt(actions[0], result.entry === null ? { ...result, entry: undefined } : result)
    } catch (error) {
      if (staged.length && error instanceof Refusal && error.code !== 'storage') {
        const current = root.get(dirName)
        if (current instanceof Directory) {
          for (const name of current.contents.keys())
            if (!before?.has(name)) current.contents.delete(name)
        }
      }
      throw error
    } finally {
      for (const name of staged) root.delete(name)
      root.delete('picked.jpg')
    }
  }
  function checkedPhoto(jpeg: unknown, op: string) {
    if (!proof(jpeg)) throw new Refusal('unreadable', 'Choose a sample picture.', op)
    return jpeg
  }
  function run(
    op: string,
    args: WireObject = {},
    index = 0,
    token?: string,
    access?: string,
  ): WireObject {
    if (op === 'group') return group(args.actions, index, token, access)
    if ((op === 'hub_asset_demo' || op === 'hub_frame_demo') && args.jpeg !== undefined) {
      const { jpeg, ...fields } = args
      if (!proof(jpeg)) throw new Refusal('unreadable', 'This example photo couldn’t be opened.', op)
      root.set('library-input.jpg', new File(jpeg))
      try {
        const result = run(op, fields, index, token, access)
        const opened = root.get('library-output.jpg')
        if (!(opened instanceof File) || result.type !== 'image/jpeg')
          throw new Refusal('unreadable', 'This example photo couldn’t be opened.', op)
        return { ...result, jpeg: opened.data.slice() }
      } finally {
        root.delete('library-input.jpg')
        root.delete('library-output.jpg')
      }
    }
    if (
      ['preview_backup_demo', 'load_file_demo', 'recover_demo'].includes(op) &&
      args.backup !== undefined
    ) {
      const { backup, ...fields } = args
      if (!(backup instanceof Uint8Array) || backup.length > demoBackupLimit)
        throw new Refusal('unreadable', 'Choose a demo backup up to 32 MB.', op)
      root.set('selected.hfbackup', new File(backup))
      try {
        return run(op, { ...fields, attach_backup: true }, index, token, access)
      } finally {
        root.delete('selected.hfbackup')
      }
    }
    // Validate the caller's selection before replacing the bytes with
    // our temporary WASI path. No caller may supply that path itself.
    const photo = op === 'set_photo' || op === 'add_photo_pick'
    if (photo && 'path' in args)
      throw new Refusal('bad_argument', 'Choose a sample from this device.', op)
    const picked = photo && args.jpeg !== undefined ? checkedPhoto(args.jpeg, op) : undefined
    if (
      Object.hasOwn(generatedOperations, op) &&
      known(op) &&
      !readsV1Input(op, args) &&
      !accepts(op, args)
    )
      throw new Refusal('bad_argument', 'Check this change and reopen the latest copy.', op)
    if (picked) {
      const { jpeg: _, ...fields } = args
      root.set('picked.jpg', new File(picked))
      try {
        return execute(op, { ...fields, path: '/tmp/picked.jpg' }, index, token, access)
      } finally {
        root.delete('picked.jpg')
      }
    }
    return execute(op, args, index, token, access)
  }
  function execute(
    op: string,
    args: WireObject,
    index: number,
    token?: string,
    access?: string,
  ): WireObject {
    if (op === 'open' && !wire.open.args(args)) throw new CoreUnavailable()
    const b = commandBytes(op, args, index, token, access)
    const p = api.reserve(b.length)
    new Uint8Array(api.memory.buffer, p, b.length).set(b)
    const result = api.execute()
    const r = decode(
      object,
      JSON.parse(dec.decode(new Uint8Array(api.memory.buffer, result, api.result_len()))),
    )
    if (!success(op, r)) {
      if (!failure(r)) throw new CoreUnavailable()
      const words: Record<string, string> = {
        wrong_code: 'That’s not it. Try again.',
        code_wait: 'Too many tries. Try again in ' + waitSeconds(r.detail) + ' seconds.',
        no_screen_code: 'A grown-up needs to set a code from their phone first.',
        needs_code: 'Enter the grown-up code.',
        chore_origin_unknown:
          'These people are still separate. We couldn’t verify where some chore stars came from. Let your devices catch up, then review the chore chart.',
        record_changed:
          'This record changed. Reopen it to review the latest version before trying again.',
        childs_device: 'A grown-up can make that change on their phone.',
      }
      throw new Refusal(
        r.error,
        Object.hasOwn(words, r.error) ? words[r.error] : r.message,
        op,
        r.detail,
      )
    }
    if (op === 'open' && !wire.open.reply(r)) throw new CoreUnavailable()
    if (Object.hasOwn(generatedOperations, op) && known(op) && !returns(op, r))
      throw Error('Couldn’t read this change. Close it and reopen the latest copy.')
    if (op === 'forget_removed') {
      root.delete('device-' + index + '.files')
      for (const key of dir.dir.contents.keys())
        if (key.startsWith('calendar-' + index + '-')) dir.dir.contents.delete(key)
    }
    if (['pair', 'recover_demo', 'accept_invite_demo', 'near_confirm_demo'].includes(op)) count++
    if (op === 'export_backup_demo' && 'written' in r && r.written === true) {
      const file = root.get(r.ready === false ? 'prepared.hfbackup' : 'demo.hfbackup')
      root.delete('prepared.hfbackup')
      if (file instanceof File) return { ...r, backup: file.data.slice() }
    }
    return r
  }
  run('open', { count })
  const call = localCalendars(
    run,
    (name) => {
      const f = dir.dir.contents.get(name)
      return f instanceof File ? readCalendar(f.data) : []
    },
    (name, rows) => {
      dir.dir.contents.set(name, new File(enc.encode(JSON.stringify(decode(calendarRows, rows)))))
    },
  )
  function snapshot(): Image {
    const files: [string, Uint8Array][] = []
    for (const [name, file] of root) {
      // An unconfirmed pairing has no place in a saved household.
      if (
        name.startsWith('key-' + count + '-') ||
        name === 'prepared.hfbackup' ||
        name === 'library-input.jpg' ||
        name === 'library-output.jpg' ||
        name.startsWith('device-' + count + '.') ||
        name.startsWith('journal-' + count + '.')
      )
        continue
      if (file instanceof File) files.push([name, file.data.slice()])
      if (file instanceof Directory && /^device-\d+\.files$/.test(name))
        for (const [id, child] of file.contents)
          if (child instanceof File && /^[\da-f]{32}$/.test(id))
            files.push([name + '/' + id, child.data.slice()])
    }
    return { count, files }
  }
  // Resolve content ids against this device's own files. No ids in URLs,
  // no cross-device fallback if its copy has not arrived yet.
  const images = new WeakMap<File, string>()
  function picture(index: number, id: string) {
    const folder = root.get('device-' + index + '.files')
    const file = folder instanceof Directory && folder.contents.get(id)
    if (!(file instanceof File)) return
    if (!images.has(file)) {
      let text = ''
      for (let i = 0; i < file.data.length; i += 8192)
        text += String.fromCharCode(...file.data.subarray(i, i + 8192))
      images.set(file, 'data:image/jpeg;base64,' + btoa(text))
    }
    return images.get(file)
  }
  return {
    call,
    snapshot,
    picture,
    get count() {
      return count
    },
  }
}
