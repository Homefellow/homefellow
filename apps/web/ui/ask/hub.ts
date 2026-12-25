import { maxHubAskHistory } from '../contracts/limits'
import { canAsk } from '../deviceAccess'
import { decode, type Checked } from '../decode'
import { type hub, jobState, lookup, prepared } from '../contracts/ask'
import { useEffect } from 'react'
import { address, homeHub } from '../hubAccess'
import type { DeviceState } from '../deviceContext'
import type { HubLine } from './trail'
import type { LocalRuntime } from './controller'
import { watchTurn } from './turn'

export const throughHub = 'hub.ask.enabled'
export function offeredHub(d: DeviceState): string | undefined {
  const node = homeHub(d)?.device
  if (node && address(d, node)) return node
}
export function selectedHub(d: DeviceState) {
  if (d.pref(throughHub, false)) return offeredHub(d)
}

type Turn = { id: string; question: string; answer: string; tools: string[] }
type Pending = { id: string; node: string; question: string; since: number }
const timeout = 'That took your home hub too long. Try again.'
const failed = 'Your home hub couldn’t get an answer. Try again in a moment.'

// A preview household and its member devices live only in this tab. Keep
// the pending id and the last twenty replies with the asking device. Never
// put preview questions in localStorage or in the phone's saved chats.
export class HubChat {
  private scope = Symbol()
  private exchanges: Turn[] = []
  private pending?: Pending
  private timer?: number
  private viewer?: DeviceState
  private polls = 0
  private controller?: AbortController
  unsent = ''
  problem = ''
  quiet = false
  slow = false
  constructor(
    private refresh: () => void,
    private input = '',
  ) {}
  get draft() {
    return this.input
  }
  set draft(value: string) {
    this.input = value
    this.refresh()
  }
  get question() {
    return this.pending?.question || this.unsent
  }
  get working() {
    return !!this.pending && !this.problem
  }
  get running() {
    return !!this.controller
  }
  get waiting() {
    return !!this.pending
  }
  get lines() {
    const lines: HubLine[] = []
    for (const e of this.exchanges) {
      lines.push({
        id: 'q' + e.id,
        text: e.question,
        speaker: 'person',
        hub: true,
        looked_up: [],
        ending: null,
      })
      lines.push({
        id: 'a' + e.id,
        text: e.answer,
        speaker: 'homefellow',
        hub: true,
        ending: 'answered',
        looked_up: e.tools.map((lookup) => ({ lookup, found: true, hub: true })),
      })
    }
    if (this.question)
      lines.push({
        id: 'open',
        text: this.question,
        speaker: 'person',
        hub: true,
        looked_up: [],
        ending: null,
      })
    return lines
  }

  private request(d: DeviceState, node: string, request: Checked<typeof hub>) {
    if (!canAsk(d)) throw Error(failed)
    const mode = address(d, node)
    if (!mode) throw Error(failed)
    return d.home.read(d.index, 'hub_ask_demo', {
      device: node,
      today: d.today,
      mode,
      ...request,
    })
  }

  private pause() {
    clearTimeout(this.timer)
    this.timer = undefined
  }

  connect(d: DeviceState) {
    this.viewer = d
    const visible = () => {
      if (document.hidden) this.pause()
      else this.resume()
    }
    document.addEventListener('visibilitychange', visible)
    visible()
    return () => {
      document.removeEventListener('visibilitychange', visible)
      if (this.viewer === d) {
        this.viewer = undefined
        this.pause()
      }
    }
  }

  resume() {
    this.pause()
    this.polls = 0
    if (this.pending && this.viewer && !document.hidden) {
      this.problem = ''
      this.poll()
    }
  }

  private poll() {
    this.pause()
    const p = this.pending,
      d = this.viewer
    if (!p || !d || document.hidden) return
    if (!canAsk(d) || p.node !== selectedHub(d)) {
      this.clear()
      return
    }
    const age = Date.now() - p.since
    if (age >= 900_000) {
      this.giveUp(timeout)
      return
    }
    let reply
    try {
      reply = decode(jobState, this.request(d, p.node, { read: 'poll', job_id: p.id }))
      if (reply.job_id !== p.id) throw Error(failed)
    } catch {
      this.problem = 'Can’t reach your home hub right now. Your question is still with it.'
      this.quiet = true
      this.refresh()
      return
    }
    if (reply.status === 'running') {
      this.slow = age >= 20_000
      this.timer = window.setTimeout(() => this.poll(), ++this.polls < 10 ? 1000 : 2000)
    } else if (reply.status === 'done' && reply.answer?.trim()) {
      this.exchanges = [
        ...this.exchanges,
        { id: p.id, question: p.question, answer: reply.answer, tools: reply.tools_used ?? [] },
      ].slice(-20)
      this.pending = undefined
    } else {
      this.giveUp(reply.error_code === 'ask_too_slow' ? timeout : failed)
      return
    }
    this.refresh()
  }

  private giveUp(words: string, quiet = false) {
    this.pause()
    this.unsent = this.question
    this.pending = undefined
    this.problem = words
    this.quiet = quiet
    this.refresh()
  }

  stop() {
    if (this.pending) this.giveUp('Stopped waiting for this one.', true)
    // The preview uses a single shared worker. Release it for the next turn.
    this.controller?.abort('user')
  }

  clear() {
    this.scope = Symbol()
    this.pause()
    this.controller?.abort('away')
    this.exchanges = []
    this.pending = undefined
    this.unsent = this.problem = this.input = ''
    this.refresh()
  }

  async send(d: DeviceState, node: string, input: string, runtime: LocalRuntime) {
    const question = input.trim()
    if (!question || this.running || !canAsk(d) || selectedHub(d) !== node) return
    this.pause()
    this.slow = false
    this.unsent = this.problem = ''
    this.input = ''
    this.pending = undefined
    let id: string
    try {
      id = decode(
        jobState,
        this.request(d, node, {
          read: 'start',
          question,
          history: this.exchanges
            .slice(-maxHubAskHistory)
            .map(({ question, answer }) => ({ question, answer })),
        }),
      ).job_id
    } catch {
      this.unsent = question
      this.giveUp('Can’t reach your home hub right now. Try again in a moment.', true)
      return
    }
    const pending = (this.pending = { id, question, node, since: Date.now() })
    const controller = (this.controller = new AbortController())
    const watch = watchTurn(controller)
    const away = () => controller.abort('away')
    const off = d.home.subscribe(() => {
      if (!canAsk(d) || homeHub(d)?.device !== node) this.clear()
    })
    window.addEventListener('pagehide', away)
    this.resume()
    this.refresh()
    try {
      const desc = decode(prepared, this.request(d, node, { read: 'prepare', job_id: id }))
      const text = await runtime.ask(
        { ...desc, scope: this.scope },
        desc.question,
        controller.signal,
        watch.progress,
        (name, args) =>
          decode(lookup, this.request(d, node, { read: 'lookup', job_id: id, name, arguments: args })),
        watch.progress,
      )
      controller.signal.throwIfAborted()
      this.request(d, node, { read: 'answer', job_id: id, answer: text })
    } catch {
      try {
        this.request(d, node, { read: 'failed', job_id: id })
      } catch {
        /* The device no longer has access. */
      }
    } finally {
      this.controller = undefined
      watch.stop()
      off()
      window.removeEventListener('pagehide', away)
    }
    // Reading a response (even for Voice) must go through the actual poll.
    if (this.pending === pending && !this.problem) this.poll()
    const last = this.exchanges.at(-1)
    if (last?.id === id) return last.answer
  }
}

export function useHub(d: DeviceState, hub: HubChat, personal: boolean, inChat = false) {
  const node = personal ? undefined : selectedHub(d)
  const mode = node && address(d, node)
  useEffect(() => {
    if (node && d.active && !inChat) return hub.connect(d)
  }, [d.active, d.home, d.index, node, mode, hub, inChat])
  return node
}
