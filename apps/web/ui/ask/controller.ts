import { canAsk, type DeviceAccess } from '../deviceAccess'
import { ChatSessions, type Unsent } from './sessions'
import { modelFiles } from '../contracts/inference'
import { playback, recordings, matches, type Recording } from './playback'
import { stepFor, type Run, type Timing } from './activity'
import { useEffect, useSyncExternalStore } from 'react'
import type { DeviceState } from '../deviceContext'
import type { LimitedNetwork } from '../network'
import type { Checked } from '../decode'
import {
  source,
  shown,
  type description as turnDescription,
  type toolResult,
  type Source,
} from '../contracts/ask'
import type { toolInput } from '../contracts/inference'
import type { Household } from '../store'
import standard from './release.json'
import compact from './compact.json'
import { appleMobile, interruptedModel, markRunning } from './device'
import { watchTurn } from './turn'
import { HubChat, selectedHub } from './hub'
import { SpeedCheck } from './speed'
import { pageQuestion, topicName } from './subject'
import { usingComputer } from './computer'

// Keep the inference bundle off the ordinary client path. HTTP only serves the
// immutable model and runtime. The worker never receives a mailbox or a URL to it.
export interface LocalRuntime {
  checkModel(): Promise<void>
  hasLocalFile(hash: string): Promise<boolean>
  modelState(): 'ready' | 'stored' | 'memory' | 'new'
  extraBytes(): number
  warmWeights(): Promise<void>
  engineReady(): boolean
  releaseSession(): Promise<void>
  unload(): Promise<void>
  savedProgress(): number
  canSave(): boolean
  canStartAutomatically(): boolean
  allowAutomatic(on: boolean): void
  connectionBlocked(once?: LimitedNetwork): boolean
  prepareModel(
    c: AbortController,
    automatic: boolean,
    update: (done: number, total: number, verify: boolean) => void,
    temporary?: boolean,
    once?: LimitedNetwork,
  ): Promise<void>
  removeModel(): Promise<void>
  ask(
    description: Checked<typeof turnDescription> & { thinking?: string; scope?: symbol },
    question: string,
    signal: AbortSignal,
    progress: (s: string) => void,
    tool: (name: string, args: Checked<typeof toolInput>) => Checked<typeof toolResult>,
    onText: (text: string) => void,
    trial?: undefined,
    onRound?: (round: number) => void,
    onTiming?: (timing: Timing) => void,
  ): Promise<string>
}
let revision = 0
const listeners = new Set<() => void>()
const subscribe = (f: () => void) => {
  listeners.add(f)
  return () => {
    listeners.delete(f)
  }
}
const snapshot = () => revision
const refresh = () => {
  revision++
  listeners.forEach((fn) => fn())
}
const runtimeURL = '/ask/model.js'
const compactURL = '/ask/compact.js'
let runtime: LocalRuntime
const engines = new Map<typeof standard, LocalRuntime>()
let loading: Promise<void> | undefined
const modelKey = 'hf:ask:preferred'
const keepKey = 'hf:ask:keep-ready'
// Browsers can disclose a rounded, capped estimate or no estimate at all.
const memory = (navigator as Navigator & { deviceMemory?: number }).deviceMemory
const reported = memory && Number.isFinite(memory) && memory > 0 ? memory : undefined
const touch = navigator.maxTouchPoints > 0 || matchMedia('(pointer: coarse)').matches
const preferCompact = appleMobile || touch || (reported ?? 8) <= 4
const wifiKey = () => 'hf:ask:wifi:' + library.release.sha256
function waiting() {
  try {
    return localStorage.getItem(wifiKey()) === 'true'
  } catch {
    return false
  }
}
const library = {
  checked: false,
  interrupted: undefined as ReturnType<typeof interruptedModel>,
  savedStandard: false,
  release: standard,
  standard: false,
  compact: false,
  switching: false,
  hot: false,
  warming: false,
  keepReady: true,
  putAway: false,
  queued: undefined as Conversation | undefined,
  available: false,
  ready: false,
  temporary: false,
  offerTab: false,
  storage: false,
  blocked: false,
  waiting: false,
  extra: 0,
  progress: 0,
  total: standard.bytes,
  checking: false,
  status: '',
  controller: undefined as AbortController | undefined,
  speaking: undefined as Conversation | undefined,
}
function state() {
  if (library.release === standard) library.savedStandard = runtime.modelState() === 'stored'
  library.storage = runtime.canSave()
  library.hot = runtime.engineReady()
  library.available = library.release === compact ? library.compact : library.standard
  library.ready = runtime.modelState() !== 'new'
  library.temporary = runtime.modelState() === 'memory'
  library.extra = runtime.extraBytes()
  library.progress = runtime.savedProgress()
  library.total = library.release.bytes
  library.checking = false
  library.blocked = runtime.connectionBlocked()
}
function wifi(on: boolean) {
  runtime?.allowAutomatic(on)
  library.waiting = on
  try {
    localStorage.setItem(wifiKey(), String(on))
  } catch {}
  refresh()
}
async function warm() {
  if (
    !library.ready ||
    !library.keepReady ||
    library.putAway ||
    library.controller ||
    library.warming ||
    library.speaking ||
    library.switching ||
    runtime.engineReady()
  )
    return
  const current = runtime
  library.warming = true
  refresh()
  try {
    await current.warmWeights()
  } finally {
    if (runtime === current) {
      library.warming = false
      library.hot = current.engineReady()
      refresh()
    }
  }
}

// Releasing a session keeps the verified file, prefix and OPFS checkpoint.
// Only switching or removing a model discards a temporary download.
function idleModel() {
  return !!runtime && !library.switching && !library.controller && !library.queued && !library.speaking
}
async function releaseEngine() {
  if (!library.ready || !idleModel()) return
  library.switching = true
  library.putAway = true
  refresh()
  try {
    await runtime.releaseSession()
  } catch {
    library.putAway = false
    library.status = 'Couldn’t close Ask. Stop the question and try again.'
  } finally {
    library.switching = false
    state()
    refresh()
  }
}
function keep(on: boolean) {
  if (!library.ready || !idleModel()) return
  library.keepReady = on
  try {
    localStorage.setItem(keepKey, String(on))
  } catch {}
  if (on) {
    library.putAway = false
    refresh()
    void warm()
  } else void releaseEngine()
}
// Keep exclusive access until the worker has exited. This covers personal
// questions, hub questions and the local computer connection check.
async function finishSession() {
  if (!runtime) return
  if (runtime.engineReady()) {
    library.putAway = false
    if (!library.keepReady) {
      try {
        await runtime.releaseSession()
      } catch {
        library.status = 'Couldn’t close Ask. Try again in For testing.'
      }
    }
  }
  state()
}
async function choose(small: boolean) {
  if (!library.checked || library.controller || library.speaking || library.switching || library.queued)
    return
  if ((library.release === compact) === small) return
  library.switching = true
  refresh()
  try {
    const next: LocalRuntime = await import(small ? compactURL : runtimeURL)
    await next.checkModel()
    engines.set(small ? compact : standard, next)
    await runtime.unload()
    library.interrupted = undefined
    wifi(false)
    runtime = next
    library.putAway = false
    library.release = small ? compact : standard
    library.waiting = false
    library.offerTab = false
    library.status = ''
    library.warming = false
    try {
      localStorage.setItem(modelKey, library.release.sha256)
    } catch {}
    state()
  } catch {
    library.status = 'Couldn’t switch models. Try again.'
  } finally {
    library.switching = false
    refresh()
    void warm()
  }
}

async function init() {
  try {
    runtime = await import(runtimeURL)
    await runtime.checkModel()
    engines.set(standard, runtime)
    const files: unknown = await fetch('/ask/available.json', { cache: 'no-store', redirect: 'error' })
      .then((res) => (res.ok ? res.json() : undefined))
      .catch(() => undefined)
    library.standard = modelFiles(files) && files.available
    library.compact = modelFiles(files) && files.compact === true
    let preference
    try {
      preference = localStorage.getItem(modelKey)
      library.keepReady = localStorage.getItem(keepKey) !== 'false'
    } catch {}
    library.interrupted = interruptedModel()
    library.savedStandard = runtime.modelState() === 'stored'
    // The original preview only offered Standard. Its saved file is not an
    // explicit choice on iOS. Keep it available without auto-opening it again.
    if (
      library.compact ||
      preference === compact.sha256 ||
      appleMobile ||
      (await runtime.hasLocalFile(compact.sha256))
    ) {
      const small: LocalRuntime = await import(compactURL)
      await small.checkModel()
      engines.set(compact, small)
      const explicit = preference === compact.sha256 && (library.compact || small.modelState() !== 'new')
      const standardChosen =
        runtime.savedProgress() || waiting() || (preference === standard.sha256 && library.standard)
      const suggestSmall =
        library.compact && (small.savedProgress() || preferCompact || !library.standard)
      const saferDefault =
        appleMobile &&
        (library.compact || small.modelState() !== 'new') &&
        (preference !== standard.sha256 || !!library.interrupted)
      const onlySaved =
        !library.standard && runtime.modelState() === 'new' && small.modelState() !== 'new'
      if (saferDefault || explicit || onlySaved || (!standardChosen && suggestSmall)) {
        if (library.interrupted && preference === standard.sha256) {
          try {
            localStorage.setItem(modelKey, compact.sha256)
          } catch {}
        }
        runtime = small
        library.release = compact
      }
    }
    library.waiting = waiting()
    if (library.interrupted && library.waiting) wifi(false)
    state()
  } catch {
    library.status = 'Ask could not open on this browser.'
    loading = undefined
  } finally {
    library.checked = true
    refresh()
  }
}
type Download =
  | { automatic: true; temporary?: never; once?: never }
  | { automatic?: false; temporary?: boolean; once?: LimitedNetwork }
async function download({ automatic = false, temporary = false, once }: Download = {}) {
  if (
    !runtime ||
    !library.available ||
    library.switching ||
    library.controller ||
    library.speaking ||
    (library.ready && !library.extra)
  )
    return
  if (runtime.connectionBlocked(once)) {
    library.blocked = true
    refresh()
    return
  }
  const controller = (library.controller = new AbortController())
  library.status = ''
  library.offerTab = false
  // Remember this choice even when made by the device heuristic. A cached
  // compact model is then discoverable without an availability response.
  try {
    localStorage.setItem(modelKey, library.release.sha256)
  } catch {}
  refresh()
  try {
    await runtime.prepareModel(
      controller,
      automatic,
      (done, total, checking) => {
        Object.assign(library, { progress: done, total, checking })
        refresh()
      },
      temporary,
      once,
    )
    wifi(false)
  } catch (e) {
    const reason = controller.signal.reason
    library.offerTab =
      !library.ready && (temporary || (!reason && (e as Error).name === 'QuotaExceededError'))
    library.status =
      reason === 'network'
        ? 'The connection changed. Download paused.'
        : reason
          ? 'Download paused.'
          : (e as Error).message
    if (!reason) wifi(false)
  } finally {
    state()
    library.controller = undefined
    const pending = library.queued
    if (pending) pending.finishDownload(library.ready && !controller.signal.aborted)
    refresh()
    if (!controller.signal.aborted) void warm()
  }
}
function stopDownload() {
  wifi(false)
  library.controller?.abort('user')
}
async function remove(hash: string) {
  // The two demo panes share a model, but own their confirmation sheets.
  if (!idleModel() || library.release.sha256 !== hash || !(library.ready || library.progress)) return
  library.switching = true
  refresh()
  try {
    await runtime.removeModel()
    library.putAway = false
    library.offerTab = false
    wifi(false)
    library.status = 'Local model removed.'
  } catch {
    await runtime.checkModel()
    library.status = 'Couldn’t remove the model. Close other tabs using it and try again.'
  } finally {
    library.switching = false
    state()
    refresh()
  }
}
export function askPlace(d: DeviceState) {
  return usingComputer(d, library.release.model) ? 'A computer at home · Example' : 'On this browser'
}
export function useModel() {
  useSyncExternalStore(subscribe, snapshot)
  useEffect(() => {
    const connection = (navigator as Navigator & { connection?: EventTarget }).connection
    let here = true
    const checkNetwork = () => {
      if (!runtime || !here || library.switching) return
      library.blocked = runtime.connectionBlocked()
      if (!library.ready && library.waiting && runtime.canStartAutomatically())
        void download({ automatic: true })
      refresh()
    }
    void (loading ??= init()).then(() => {
      checkNetwork()
      if (here && runtime) void warm()
    })
    connection?.addEventListener('change', checkNetwork)
    window.addEventListener('online', checkNetwork)
    window.addEventListener('offline', checkNetwork)
    document.addEventListener('visibilitychange', checkNetwork)
    return () => {
      here = false
      connection?.removeEventListener('change', checkNetwork)
      window.removeEventListener('online', checkNetwork)
      window.removeEventListener('offline', checkNetwork)
      document.removeEventListener('visibilitychange', checkNetwork)
    }
  }, [])
  // When offline there is no server catalog. Preserve both saved sizes
  // in the picker. Download controls still depend on server availability.
  const installed = Array.from(engines)
    .filter(([, engine]) => engine.modelState() !== 'new')
    .map(([m]) => m.model)
  const hasSmall = library.compact || installed.includes(compact.model)
  const hasStandard = library.standard || installed.includes(standard.model)
  return {
    ...library,
    compact: hasSmall,
    standard: hasStandard,
    installed,
    choose,
    reported,
    preferCompact: hasSmall && (preferCompact || !hasStandard),
    canRelease: library.ready && idleModel(),
    canRemove: (library.ready || library.progress > 0) && idleModel(),
    releaseEngine,
    keep,
    small: library.release === compact,
    download,
    stopDownload,
    remove,
    wifi: (on: boolean) => {
      wifi(on)
      if (on && runtime.canStartAutomatically()) void download({ automatic: true })
    },
  }
}

class Conversation {
  readonly hub: HubChat
  readonly drafts: Map<string, string>
  private readonly scope = Symbol()
  private retired = false
  constructor(saved?: Unsent) {
    this.drafts = new Map(saved?.drafts)
    this.hub = new HubChat(refresh, saved?.hubDraft)
  }

  retire(reason: 'away' | 'removed') {
    this.retired = true
    this.finishDownload()
    this.controller?.abort(reason)
    this.hub.clear()
    this.speed.stop()
    this.drafts.clear()
    this.topics.clear()
    this.runs.clear()
    this.context = this.run = undefined
    this.selected = this.anchor = this.streaming = this.unread = ''
    this.tools = []
  }

  readonly speed = new SpeedCheck(refresh)
  async measure(d: DeviceState) {
    if (
      !library.checked ||
      library.controller ||
      library.speaking ||
      library.switching ||
      library.queued ||
      this.retired ||
      !canAsk(d)
    )
      return
    const candidates = Array.from(engines)
      .filter(([, engine]) => engine.modelState() !== 'new')
      .map(([m, engine]) => ({ engine, small: m === compact, name: m.model }))
    if (!candidates.length) return
    library.speaking = this
    const cancel = () => this.speed.stop()
    const off = d.home.subscribe(() => {
      if (!canAsk(d)) cancel()
    })
    window.addEventListener('pagehide', cancel)
    try {
      await this.speed.run(
        d.today,
        candidates.sort((a, b) => Number(b.engine === runtime) - Number(a.engine === runtime)),
      )
    } finally {
      off()
      window.removeEventListener('pagehide', cancel)
      library.speaking = undefined
      state()
      refresh()
    }
  }
  selected = ''
  anchor = ''
  topics = new Map<string, string>()
  controller?: AbortController
  current = ''
  phase = ''
  streaming = ''
  error = ''
  slow = false
  tools: Source['lookup'][] = []
  run?: Run
  readonly runs = new Map<string, Run>()
  remember(id: string, run: Run) {
    this.runs.set(id, run)
    if (this.runs.size > 20) this.runs.delete(this.runs.keys().next().value!)
  }
  unread = ''
  context?: { page: string; id?: string; date?: string }
  setup = false
  outOfMemory = false
  private resume?: (ready: boolean) => void
  get queued() {
    return library.queued === this
  }
  openSetup(on: boolean) {
    this.setup = on
    refresh()
  }
  finishDownload(ready = false) {
    const resume = this.resume
    this.resume = undefined
    if (this.queued) library.queued = undefined
    resume?.(ready)
    refresh()
  }
  queue(d: DeviceState, temporary = false, started?: (reply?: Promise<string | undefined>) => void) {
    if (
      !runtime ||
      library.ready ||
      library.queued ||
      library.speaking ||
      library.switching ||
      !library.available ||
      // Sending when a transfer already has consent starts no new download.
      (!library.controller && runtime.connectionBlocked()) ||
      !this.draft.trim()
    )
      return
    const { home } = d
    const key = this.draftKey
    const question = this.draft
    const allowed = () => !this.retired && canAsk(d)
    if (!allowed()) return
    this.setup = true
    library.queued = this
    const cancel = () => this.finishDownload()
    const off = home.subscribe(() => {
      if (!allowed()) cancel()
    })
    window.addEventListener('pagehide', cancel)
    this.resume = (ready) => {
      off()
      window.removeEventListener('pagehide', cancel)
      if (ready && allowed() && this.draftKey === key && this.draft === question) {
        this.setup = false
        const reply = this.send(d, question)
        started?.(reply)
      } else started?.()
    }
    if (!library.controller) void download({ temporary })
    if (!library.controller) cancel()
    refresh()
    return true
  }
  seen(chat = this.chat) {
    if (this.unread && this.unread === chat) {
      this.unread = ''
      refresh()
    }
  }
  get chat() {
    return this.selected
  }
  get about() {
    return this.topics.get(this.draftKey)
  }
  removeTopic() {
    // Keep using this page's draft even when the next question no longer
    // names the page. The main Ask composer can have its own unsent text.
    this.topics.delete(this.draftKey)
    refresh()
  }
  repeat(question: string) {
    // Chat history contains the entire submitted question, including any
    // topic. Use those words as entered without attaching a second topic.
    this.topics.delete(this.draftKey)
    this.draft = question
  }
  // The untitled question on a Home page belongs to that page. Keep a
  // separate draft when stepping from the general composer into Ask about.
  get draftKey() {
    return this.chat || (this.anchor ? 'about:' + this.anchor : '')
  }
  get draft() {
    return this.drafts.get(this.draftKey) || ''
  }
  set draft(value: string) {
    if (this.queued) this.finishDownload()
    this.setup = false
    this.drafts.set(this.draftKey, value)
    refresh()
  }
  newChat(d: DeviceState) {
    if (selectedHub(d)) this.hub.clear()
    else if (!this.chat && !this.anchor) this.drafts.delete('')
    this.select()
  }
  select(id = '', about = '') {
    if (this.queued) this.finishDownload()
    this.setup = false
    this.outOfMemory = false
    this.selected = id
    this.anchor = about
    if (!id && about && !this.draft) this.topics.set(this.draftKey, about)
    this.error = ''
    refresh()
  }
  stop() {
    this.phase = 'Stopping…'
    this.controller?.abort('user')
    refresh()
  }
  play(d: DeviceState, id: Recording) {
    if (this.chat || this.about || this.controller || !matches(d, id)) return
    return this.send(d, recordings[id].question, id)
  }
  async throughHub(d: DeviceState, node: string, question: string) {
    if (
      library.queued ||
      library.controller ||
      library.switching ||
      library.speaking ||
      this.retired ||
      !canAsk(d)
    )
      return
    library.speaking = this
    try {
      if (library.ready) markRunning(library.release === compact ? 'compact' : 'standard')
      return await this.hub.send(d, node, question, runtime)
    } finally {
      markRunning()
      await finishSession()
      library.speaking = undefined
      refresh()
    }
  }
  // Match Asker::start_test. Never start a household turn or load a
  // household description for a connectivity test.
  async testComputer(c: AbortController) {
    if (
      !runtime ||
      !library.ready ||
      library.speaking ||
      library.queued ||
      library.switching ||
      library.controller
    )
      throw Error('Ask is busy.')
    library.speaking = this
    refresh()
    const start = performance.now()
    const exit = () => c.abort('away')
    const timer = window.setTimeout(() => c.abort('timeout'), 150000)
    window.addEventListener('pagehide', exit)
    try {
      await runtime.ask(
        {
          system: 'Answer in one word.',
          tools: [],
          max_calls: 1,
          max_lookups: 0,
          max_per_round: 0,
          thinking: 'off',
        },
        'Say OK.',
        c.signal,
        () => {},
        () => {
          throw Error('No tools during a test.')
        },
        () => {},
      )
      c.signal.throwIfAborted()
      return (performance.now() - start) / 1000
    } finally {
      clearTimeout(timer)
      window.removeEventListener('pagehide', exit)
      await finishSession()
      library.speaking = undefined
      refresh()
    }
  }
  async send(d: DeviceState, question: string, id?: Recording) {
    if (
      (!id && (!runtime || !library.ready)) ||
      (id && !!library.queued) ||
      library.switching ||
      library.speaking ||
      library.controller ||
      !question.trim() ||
      this.retired ||
      !canAsk(d)
    )
      return
    const { home, index, today } = d
    const access = d.status.access_revision
    if (!access) return
    const choice = d.pref<string>('askThinking', 'short')
    const computer = !id && usingComputer(d, library.release.model)
    const thinking =
      library.release === compact || id || computer
        ? 'off'
        : choice === 'full' || choice === 'off'
          ? choice
          : 'short'
    const { about } = this
    this.setup = false
    this.outOfMemory = false
    // Same explicit subject as AskAbout.question on Apple devices. Store
    // it in the user's turn so the topic survives reload and chat search.
    const subject = topicName(d, about)
    this.error = ''
    this.streaming = ''
    this.tools = []
    this.slow = false
    const controller = (this.controller = new AbortController())
    const signal = controller.signal
    const slow = setTimeout(() => {
      this.slow = true
      refresh()
    }, 20000)
    const watch = watchTurn(controller)
    const checkAccess = () => {
      if (!canAsk(d)) controller.abort('removed')
    }
    // Commit an interrupted turn before a reset or household switch can
    // reopen the old image. Inference may take longer to release its worker.
    let turn: string | undefined
    const interrupted = () => {
      if (!this.current || !turn) return
      if (signal.reason !== 'removed' && !home.error) {
        try {
          home.write(index, 'ask_stop', { chat: this.current, turn }, undefined, access)
        } catch (e) {
          this.error = (e as Error).message
        }
      }
    }
    signal.addEventListener('abort', interrupted, { once: true })
    const off = home.subscribe(checkAccess)
    const stop = () => controller.abort('away')
    const clearMarker = () => {
      if (!id) markRunning()
    }
    signal.addEventListener('abort', clearMarker, { once: true })
    window.addEventListener('pagehide', stop)
    library.speaking = this
    try {
      this.phase = 'Opening Ask…'
      const desc = home.read(index, 'ask_describe', { today, computer })
      const r = home.write(
        index,
        'ask_begin',
        {
          question: pageQuestion(question, subject),
          chat: this.chat || undefined,
        },
        undefined,
        access,
      )
      if (!id) this.drafts.delete(this.draftKey)
      turn = r.turn
      const chat = (this.current = this.selected = r.chat)
      if (about) this.topics.set(chat, about)
      refresh()
      const started = performance.now()
      const timings: Timing[] = []
      let round = 0
      const run: Run = {
        steps: [],
        results: [],
        timings,
        model: id
          ? standard.model + ' · recorded'
          : library.release.model + ' · ' + (computer ? 'computer example' : thinking),
        recorded: id ? recordings[id].run.calls : undefined,
      }
      this.run = run
      if (!id) {
        library.interrupted = undefined
        markRunning(library.release === compact ? 'compact' : 'standard')
      }
      const ask = id ? playback(d, id) : runtime.ask
      const answer = await ask(
        id ? desc : { ...desc, thinking, scope: this.scope },
        r.question,
        signal,
        (phase) => {
          if (!signal.aborted && phase !== this.phase) {
            watch.progress()
            this.phase = phase
            refresh()
          }
        },
        (name, args) => {
          signal.throwIfAborted()
          const result = home.write(
            index,
            'ask_tool',
            { chat, turn, name, today, arguments: args },
            undefined,
            access,
          )
          watch.progress()
          if (result.lookup) this.tools.push(result.lookup)
          const records = result.lookup?.found ? source(result.text) : undefined
          const sample = id && recordings[id].run.steps[run.steps.length]?.result
          const reference = shown(sample) ? sample : undefined
          const step = stepFor(name, args, result, records, reference)
          run.steps.push(step)
          if (records && result.lookup)
            run.results.push({ lookup: result.lookup, records, highlight: step.highlight })
          this.phase = result.draft ? 'Preparing your changes…' : 'Reading the results…'
          refresh()
          return result
        },
        (text) => {
          if (!signal.aborted && text !== this.streaming) {
            watch.progress()
            this.streaming = text
            refresh()
          }
        },
        undefined,
        (n) => {
          round = n
        },
        ({ cache_n, prompt_n, prompt_ms, predicted_n, predicted_ms }) => {
          // Keep only counters, even if a runtime includes other fields.
          if (
            round &&
            [cache_n, prompt_n, prompt_ms, predicted_n, predicted_ms].every(Number.isFinite)
          ) {
            timings[round - 1] = { cache_n, prompt_n, prompt_ms, predicted_n, predicted_ms }
          }
        },
      )
      signal.throwIfAborted()
      run.timings = timings.filter(Boolean)
      run.elapsed = Math.round(performance.now() - started)
      const { line } = home.write(index, 'ask_answer', { chat, turn, text: answer }, undefined, access)
      if (line) this.remember(line.id, run)
      this.unread = chat
      return answer
    } catch (e) {
      if (this.current && turn && !signal.aborted) {
        try {
          home.write(
            index,
            'ask_answer',
            { chat: this.current, turn, text: '', failed: true },
            undefined,
            access,
          )
        } catch {}
      }
      this.outOfMemory = !signal.aborted && (e as Error).name === 'QuotaExceededError'
      if (!signal.aborted && this.current) this.unread = this.current
      this.error = signal.aborted
        ? signal.reason === 'timeout'
          ? 'Ask stopped after fifteen minutes. Try a shorter question.'
          : signal.reason === 'idle'
            ? 'Ask made no progress for six minutes. Close other apps and try again.'
            : ''
        : (e as Error).message
      if (!id) state()
    } finally {
      clearMarker()
      signal.removeEventListener('abort', clearMarker)
      signal.removeEventListener('abort', interrupted)
      clearTimeout(slow)
      watch.stop()
      off()
      window.removeEventListener('pagehide', stop)
      if (!id) await finishSession()
      this.run = undefined
      this.phase = ''
      this.tools = []
      this.streaming = ''
      this.controller = undefined
      this.current = ''
      library.speaking = undefined
      refresh()
    }
  }
}
export const firstSuggestion = 'What’s on this weekend?'
const sessions = new ChatSessions((saved) => new Conversation(saved))
export const conversation = (d: DeviceAccess) => sessions.get(d)
export const checkConversations = (home: Household) => sessions.reconcile(home)
export const forgetConversation = (home: Household, index: number) => sessions.forget(home, index)
export const leaveHousehold = (home?: Household) => sessions.leave(home)
// A navigation badge must never cause Ask or the inference runtime to load.
export function useAskActivity(talk: Conversation) {
  const activity = () =>
    talk.controller || talk.queued || talk.hub.running ? 'working' : talk.unread ? 'ready' : ''
  return useSyncExternalStore(subscribe, activity)
}
