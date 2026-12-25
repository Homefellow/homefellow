// One oi-kit state machine per turn, regardless of where model replies
// come from. No weights, provider URLs or household handles enter this WASM.
import * as d from '../decode'
import { runTools, toolCalls } from '../contracts/inference'
import type { description } from '../contracts/ask'

type Adapter = (json: string) => Promise<string>
interface Agent {
  default(): Promise<unknown>
  runTurn(guide: string, question: string, generate: Adapter, dispatch: Adapter): Promise<string>
}

const path = '/agent/oi-kit.js'
let loading: Promise<Agent> | undefined
async function load(): Promise<Agent> {
  const agent: Agent = await import(path)
  await agent.default()
  return agent
}

const request = d.shape({
  round: d.uint,
  messages: d.arrayOf(
    d.shape({
      role: d.oneOf('system', 'user', 'assistant', 'tool'),
      content: d.text,
      tool_calls: d.optional(toolCalls),
      tool_call_id: d.optional(d.text),
    }),
  ),
})
const dispatch = d.shape({ calls: toolCalls, remaining: d.uint })
const reply = d.shape({ content: d.text, tool_calls: d.optional(toolCalls) })

export async function runAgent(
  guide: d.Checked<typeof description>,
  question: string,
  signal: AbortSignal,
  generate: (input: d.Checked<typeof request>) => Promise<d.Checked<typeof reply>>,
  tool: Parameters<typeof runTools>[4],
) {
  signal.throwIfAborted()
  const agent = await (loading ??= load().catch(() => {
    loading = undefined
    throw Error('Ask couldn’t load the agent. Refresh the page and try again.')
  }))
  signal.throwIfAborted()
  const known = new Set(guide.tools.map((t) => t.function.name))
  // Register the actual active schemas with oi-kit. Wllama still receives
  // the original ordered definitions for its verified prompt cache.
  const tools = guide.tools.map(({ function: f }) => ({
    name: f.name,
    description: f.description,
    inputSchema: f.parameters,
  }))
  let failure: unknown
  function adapter<T>(check: d.Check<T>, handle: (input: T) => Promise<unknown>): Adapter {
    return async (json) => {
      try {
        signal.throwIfAborted()
        const output = await handle(d.decode(check, JSON.parse(json)))
        signal.throwIfAborted()
        return JSON.stringify(output)
      } catch (error) {
        // Preserve Wllama, cancellation and household refusal error types.
        failure = error
        throw error
      }
    }
  }
  try {
    const text = await agent.runTurn(
      JSON.stringify({ ...guide, tools }),
      question,
      adapter(request, async (input) => d.decode(reply, await generate(input))),
      adapter(dispatch, ({ calls, remaining }) => runTools(calls, known, remaining, signal, tool)),
    )
    signal.throwIfAborted()
    return text
  } catch (error) {
    signal.throwIfAborted()
    throw failure ?? error
  }
}
