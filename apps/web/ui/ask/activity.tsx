import { CircleCheck, CircleMinus } from 'lucide-react'
import { useDevice } from '../deviceContext'
import type { Source, toolResult } from '../contracts/ask'
import type { toolInput } from '../contracts/inference'
import type { Checked } from '../decode'

type Step = {
  title: string
  detail?: string
  lookup: boolean
  missed?: boolean
  highlight?: Source['highlight']
}
export type Timing = {
  cache_n: number
  prompt_n: number
  prompt_ms: number
  predicted_n: number
  predicted_ms: number
}
export type Run = {
  steps: Step[]
  results: Source[]
  model?: string
  elapsed?: number
  recorded?: number[]
  timings?: Timing[]
}

const actions: Record<string, string> = {
  lists: 'Checked shared lists',
  todos: 'Checked to-dos',
  whats_on: 'Checked the family calendar',
  last_done: 'Checked completed tasks',
  history: 'Checked household history',
  address_book: 'Checked contacts',
}

// Keep only a short description of each actual tool event. A recording can
// point to a relevant row, but the value must come from the current store.
export function stepFor(
  name: string,
  args: Checked<typeof toolInput>,
  result: Checked<typeof toolResult>,
  records?: Source['records'],
  reference?: Source['records'],
): Step {
  if (!result.lookup) {
    if (result.draft)
      return {
        title: 'Prepared a change for approval',
        detail: typeof args.list === 'string' ? args.list : undefined,
        lookup: false,
      }
    if (result.applied) return { title: 'Applied an addition automatically', lookup: false }
    return { title: 'No change made', lookup: false, missed: true }
  }
  const title =
    name === 'search' && typeof args.words === 'string' && args.words
      ? 'Searched for “' + args.words + '”'
      : name === 'entity_page' && typeof args.name === 'string' && args.name
        ? 'Looked up ' + args.name
        : actions[name] || 'Checked family records'
  if (!result.lookup.found) return { title, detail: 'No matching records', lookup: true, missed: true }
  const todo = records?.todos?.find(
    (row) => row.title === reference?.todos?.[0]?.title && row.due === reference?.todos?.[0]?.due,
  )
  const event = records?.events?.find(
    (row) => row.title === reference?.events?.[0]?.title && row.day === reference?.events?.[0]?.day,
  )
  // One provider may have several roles. A recording points at a role
  // only when the current result includes it. Live turns can show both.
  const providers = records?.providers ?? []
  const detail =
    todo?.title ||
    (event && [event.title, event.place].filter(Boolean).join(' · ')) ||
    providers.find((provider: string) => reference?.providers?.includes(provider)) ||
    providers.slice(0, 3).join(' · ') ||
    records?.details?.Phone ||
    records?.list
  return {
    title,
    detail: typeof detail === 'string' ? detail : undefined,
    lookup: true,
    highlight: todo || event,
  }
}

export function Activity({ run }: { run?: Run }) {
  const d = useDevice()
  // Wider layouts already show interactive lookup chips and record cards.
  const showNothing = d.pref('testing.askShowNothing', true)
  const steps = run?.steps.filter(
    (step) => !step.lookup || (d.layout === 'phone' && (!step.missed || showNothing)),
  )
  if (!steps?.length || d.shared) return null
  return (
    <ol className="askSteps" aria-label="Ask activity" aria-live="polite">
      {steps.map(({ title, detail, missed }, i) => (
        <li key={i}>
          {missed ? <CircleMinus aria-hidden /> : <CircleCheck aria-hidden />}
          <span>
            {title}
            {detail && <small>{detail}</small>}
          </span>
        </li>
      ))}
    </ol>
  )
}
