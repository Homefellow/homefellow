import { runAgent } from './agent'
import { decode } from '../decode'
import { toolInput } from '../contracts/inference'
import type { DeviceState } from '../deviceContext'
import { fixture } from '../browserMode'
import type { LocalRuntime } from './controller'
import native from './native-examples.json'

const liveExample = fixture === 'askDemo' || fixture === 'askUntagged'
export const recordings = native
export type Recording = keyof typeof recordings

// Only Sam's demo has these starters. Never route free text by its wording.
export function demoDevice(d: DeviceState) {
  return d.home.slot === 'riveras' && !d.shared && d.index === 0 && !liveExample
}

// Check the facts behind each answer before offering it and again during
// playback. The calendar in a regular household follows the current day.
export function matches(d: DeviceState, id: Recording) {
  if (!demoDevice(d)) return false
  if (id === 'food' || id === 'lake') {
    if (!d.appAccess.has('lists')) return false
    const lists = d.read('lists').lists
    if (id === 'lake') {
      const { list, items } = recordings.lake.run.steps[0].result
      const matches = lists.filter((l) => l.name === list && !l.private)
      if (matches.length !== 1 || matches[0].to_get !== items.length) return false
      const rows = d.read('list', { list: matches[0].id }).list.to_get
      return items.every((text) => rows.some((r) => r.text === text))
    }
    const groceries = lists.filter((l) => l.name === 'Groceries')
    if (
      groceries.length !== 1 ||
      !groceries[0].groceries ||
      groceries[0].private ||
      d.read('ask_policy').policy.mode !== 'confirm_all'
    )
      return false
    const rows = d.read('list').list.to_get
    return !rows.some((row) => ['avocados', 'limes', 'cilantro'].includes(row.text.toLowerCase()))
  }
  const name = id === 'vet' ? 'Biscuit' : 'Eli'
  const entities = d.entities.filter((e) => !e.left && e.name === name)
  if (entities.length !== 1) return false
  const page = d.read('entity_page', { entity: entities[0].id, today: d.today }).page
  if (id === 'vet') {
    const vets = page.providers.filter((p) => p.job === 'vet')
    return (
      vets.length === 1 && vets[0].other_name === 'Paws & Claws' && vets[0].phone === '(312) 555-0142'
    )
  }
  const trip = page.events.filter((e) => e.title === 'Eli’s field trip')
  return (
    trip.length === 1 &&
    trip[0].starts === '2026-12-17T09:00' &&
    trip[0].ends === '2026-12-17T15:00' &&
    trip[0].place === 'Science Museum' &&
    page.todos.some((t) => t.title === 'Pack a lunch for Eli' && t.open && t.due === '2026-12-16')
  )
}

function pause(ms: number, signal: AbortSignal) {
  signal.throwIfAborted()
  return new Promise<void>((resolve, reject) => {
    const cancel = () => {
      clearTimeout(timer)
      reject(signal.reason)
    }
    const timer = window.setTimeout(() => {
      signal.removeEventListener('abort', cancel)
      resolve()
    }, ms)
    signal.addEventListener('abort', cancel, { once: true })
  })
}

// Each starter is one native Ask 2B turn. Replay its choices through today's
// tools, including permissions and approval, never a recorded database write.
// The log times whole model calls. Shorten long waits (especially cold start)
// but leave enough time to read each result, even on a fast device.
const callDelay = (ms: number) => Math.max(1600, Math.min(3000, Math.round(ms * 0.65)))

export function playback(d: DeviceState, id: Recording): LocalRuntime['ask'] {
  return async (description, question, signal, phase, tool, stream, _trial, round) => {
    const { run, answer } = recordings[id]
    function check() {
      signal.throwIfAborted()
      if (!matches(d, id)) throw Error('The family’s records changed. Ask a new question to check them.')
    }
    if (run.calls.length > description.max_calls || run.steps.length > description.max_lookups)
      throw Error('This suggestion exceeds the current Ask limits.')
    // Validate even the last recorded step before invoking the first.
    // Each bundled trace uses one tool per round followed by an answer.
    if (
      run.calls.length !== run.steps.length + 1 ||
      run.ends.at(-1) !== answer.length ||
      run.ends.some((n, i) => !Number.isInteger(n) || n <= (run.ends[i - 1] ?? 0))
    )
      throw Error('This suggestion is no longer available.')
    const steps = run.steps.map((step, index) => {
      if (
        step.round !== index + 1 ||
        !description.tools.some((t) => t.function.name === step.name) ||
        (step.name.endsWith('_write') && (id !== 'food' || step.name !== 'list_write'))
      )
        throw Error('This tool is unavailable.')
      return { ...step, args: decode(toolInput, step.args) }
    })
    return runAgent(
      description,
      question,
      signal,
      async ({ round: n }) => {
        round?.(n)
        const step = steps[n - 1]
        if (step) {
          phase(n > 1 ? 'Reviewing the results…' : 'Checking the family records…')
          await pause(callDelay(run.calls[n - 1]), signal)
          check()
          return {
            content: '',
            tool_calls: [
              {
                type: 'function' as const,
                id: String(n),
                function: { name: step.name, arguments: JSON.stringify(step.args) },
              },
            ],
          }
        }
        if (n !== run.calls.length) throw Error('This suggestion is no longer available.')
        // The trace has no token timestamps. Split the final call between
        // reading and streaming, using this answer's own GGUF token boundaries.
        const final = run.calls.at(-1)!
        const review = Math.max(1350, Math.round(final * 0.22))
        await pause(review, signal)
        check()
        const cadence = Math.max(65, Math.min(95, (final * 0.7 - review) / run.ends.length))
        for (const end of run.ends) {
          await pause(cadence, signal)
          stream(answer.slice(0, end))
        }
        check()
        return { content: answer }
      },
      (name, args) => {
        check()
        const result = tool(name, args)
        if (id === 'food' ? !result.draft : !result.lookup?.found)
          throw Error('This suggestion no longer matches the household.')
        return result
      },
    )
  }
}
