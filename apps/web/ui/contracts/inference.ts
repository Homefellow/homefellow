// Inference is an untrusted producer of structured data. Chunks can
// contain just one piece of a name or JSON document. Only validate a
// tool's arguments after the entire call has arrived.
import * as d from '../decode'

export const modelFiles = d.shape({ available: d.flag, compact: d.optional(d.flag) })
const word = d.optional(d.nullable(d.text))
const part = d.shape({
  index: d.natural,
  id: word,
  function: d.optional(d.nullable(d.shape({ name: word, arguments: word }))),
})
const delta = d.shape({
  content: word,
  reasoning_content: word,
  tool_calls: d.optional(d.nullable(d.arrayOf(part))),
})
const elapsed = (v: unknown): v is number => typeof v === 'number' && Number.isFinite(v) && v >= 0
// Missing telemetry is fine. Only report counters of the advertised type.
export const timings = d.shape({
  cache_n: d.natural,
  prompt_n: d.natural,
  predicted_n: d.natural,
  prompt_ms: elapsed,
  predicted_ms: elapsed,
})
export const prompt = d.shape({ cache: d.natural, total: d.natural, processed: d.natural })
export const chunk = d.shape({
  choices: d.optional(d.arrayOf(d.shape({ finish_reason: word, delta: d.optional(d.nullable(delta)) }))),
})

const call = d.shape({
  type: d.oneOf('function'),
  id: d.text,
  function: d.shape({ name: d.nonempty, arguments: d.text }),
})
export const toolCalls = d.arrayOf(call)
// V1 also accepts scalar values and a fields object for built-in updates.
// Rust owns tool-specific arguments, date rules, permissions and prompts.
export const toolInput = d.dictionary(d.value)
type Tool = (name: string, args: d.Checked<typeof toolInput>) => unknown

export async function runTools(
  input: unknown,
  known: ReadonlySet<string>,
  remaining: number,
  signal: AbortSignal,
  invoke: Tool,
) {
  signal.throwIfAborted()
  const invalid = () => Error('Ask couldn’t complete that request. Try a simpler change.')
  if (!toolCalls(input) || input.length > remaining || !input.length) throw invalid()
  const calls = input.map(({ id, function: { name, arguments: raw } }) => {
    if (!known.has(name)) throw invalid()
    let args: unknown
    try {
      args = JSON.parse(raw || '{}')
    } catch {
      throw invalid()
    }
    if (!toolInput(args)) throw invalid()
    return { name, id, args }
  })
  // Preflight the whole batch before dispatching even its first call.
  // Check cancellation again between calls and before emitting a reply.
  const messages = []
  let drafts = 0
  for (const { name, id, args } of calls) {
    signal.throwIfAborted()
    const result = await invoke(name, args)
    signal.throwIfAborted()
    if (
      !d.object(result) ||
      !d.text(result.text) ||
      (result.draft !== undefined && !d.flag(result.draft))
    )
      throw invalid()
    if (result.draft) drafts++
    messages.push({ role: 'tool', tool_call_id: id, content: result.text })
  }
  return { messages, drafts }
}
