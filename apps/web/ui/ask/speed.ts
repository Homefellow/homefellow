import { sampleEvent } from '../eventActions'
import type { Checked } from '../decode'
import type { kindFields } from '../contracts/records'
import { open, type Call } from '../client'
import { plus } from '../date'
import type { LocalRuntime } from './controller'
import { markRunning } from './device'
import { watchTurn } from './turn'

// The calendar, page and search workloads in core/ask/speed.rs, using a
// small fixed Rivera fixture. Never open the active household or its image.
const questions = [
  "What's on tomorrow?",
  "Who's the dog's vet and what's their number?",
  "When is Eli's dentist appointment?",
]
export async function sample(today: string, module?: WebAssembly.Module) {
  const { call } = await open(undefined, module, Date.parse(today + 'T12:00:00Z'))
  const zone = 'America/Chicago'
  call('start', { name: 'Sam', label: 'Speed check', household: 'The Riveras', week: 'sunday', zone })
  const add = (name: string, fields: Checked<typeof kindFields>) =>
    call('add_entity', { entity: { name, fields } }).id
  add('Jo', { type: 'person', role: 'adult' })
  add('Eli', { type: 'person', role: 'child' })
  add('Nora', { type: 'person', role: 'child' })
  const dog = add('Biscuit', { type: 'animal', kind: 'dog' })
  const vet = add('Paws & Claws', { type: 'provider', does: 'vet', phone: '(312) 555-0142' })
  call('add_use', { entity: dog, provider: vet, job: 'vet' })
  function event(title: string, n: number, from: string, to: string) {
    const day = plus(today, n)
    return sampleEvent(call, {
      title,
      starts: day + 'T' + from,
      ends: day + 'T' + to,
      all_day: false,
      time_zone: zone,
    }).event
  }
  event('Nora swim practice', 1, '16:00', '17:00')
  event('Bins out', 1, '19:00', '19:15')
  const dentist = event('Eli dentist cleaning', 3, '15:30', '16:30')
  event('Biscuit vet checkup', 5, '09:30', '10:00')
  call('set_event_note', { event: dentist, note: 'Bring the insurance card.' })
  return call
}
type Candidate = { name: string; small: boolean; engine: LocalRuntime }
type Measurement = {
  model: string
  asShipped: boolean
  thinking: string
  number: number
  firstText?: number
  elapsed: number
  lookups: number
  rounds: number
  prompt: number
  generated: number
  reused: number
  answered: boolean
}
export class SpeedCheck {
  controller?: AbortController
  results: Measurement[] = []
  total = 0
  message = ''
  constructor(private refresh: () => void) {}
  stop() {
    this.controller?.abort('user')
  }
  async run(today: string, candidates: Candidate[]) {
    if (this.controller || !candidates.length) return
    const controller = (this.controller = new AbortController())
    this.total = questions.length * 2 * candidates.length
    this.results = []
    this.message = ''
    this.refresh()
    try {
      for (const candidate of candidates) {
        const { engine, small } = candidate
        controller.signal.throwIfAborted()
        if (engine.modelState() === 'new') await engine.checkModel()
        if (engine.modelState() === 'new') throw Error()
        markRunning(small ? 'compact' : 'standard')
        try {
          for (const asShipped of [true, false]) {
            controller.signal.throwIfAborted()
            await engine.releaseSession()
            const call = await sample(today)
            for (const [i, question] of questions.entries()) {
              controller.signal.throwIfAborted()
              const row = await this.measure(
                controller.signal,
                call,
                candidate,
                today,
                asShipped,
                i + 1,
                question,
              )
              controller.signal.throwIfAborted()
              this.results.push(row)
              this.refresh()
            }
          }
        } finally {
          await engine.releaseSession()
        }
      }
      const n = this.results.filter((r) => r.answered).length
      this.message = 'Finished. ' + n + ' of ' + this.total + ' answered. Timings are in the Ask log.'
    } catch {
      this.message = controller.signal.aborted
        ? 'Speed check stopped.'
        : 'Couldn’t run the speed check. Check the model download and try again.'
    } finally {
      markRunning()
      this.controller = undefined
      this.refresh()
    }
  }
  private async measure(
    signal: AbortSignal,
    call: Call,
    { name, small, engine }: Candidate,
    today: string,
    asShipped: boolean,
    number: number,
    input: string,
  ) {
    const { chat, turn: turnId, question } = call('ask_begin', { question: input })
    const thinking = asShipped && !small ? 'short' : 'off'
    const desc = { ...call('ask_describe', { today }), thinking }
    const row: Measurement = {
      model: name,
      asShipped,
      thinking,
      number,
      elapsed: 0,
      lookups: 0,
      rounds: 0,
      prompt: 0,
      generated: 0,
      reused: 0,
      answered: false,
    }
    const started = performance.now()
    const elapsed = () => Math.round(performance.now() - started)
    const turn = new AbortController()
    const stop = () => turn.abort()
    signal.addEventListener('abort', stop, { once: true })
    const watch = watchTurn(turn)
    try {
      const text = await engine.ask(
        desc,
        question,
        turn.signal,
        watch.progress,
        (tool, args) => {
          row.lookups++
          watch.progress()
          return call('ask_tool', { today, chat, turn: turnId, name: tool, arguments: args })
        },
        (t) => {
          watch.progress()
          if (t) row.firstText ??= elapsed()
        },
        undefined,
        (n) => {
          row.rounds = n
        },
        ({ prompt_n, predicted_n, cache_n }) => {
          row.prompt += prompt_n
          row.generated += predicted_n
          row.reused += cache_n
        },
      )
      call('ask_answer', { chat, turn: turnId, text })
      row.answered = !!text.trim()
    } catch {
      call('ask_stop', { chat, turn: turnId })
    } finally {
      signal.removeEventListener('abort', stop)
      watch.stop()
      row.elapsed = elapsed()
    }
    return row
  }
}
