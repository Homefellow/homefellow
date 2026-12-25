// Rust defines the tools, interprets their arguments and applies any
// confirmed change. Neither a model nor a card supplies a command to run.
import * as d from '../decode'
import * as r from './records'
import { toolInput } from './inference'
import { origin } from './media'
import { read, write } from './operation'
import { saved } from './generated'

const empty = d.shape({})
const positive = d.refine(d.uint, (n) => n > 0)
const schema = d.shape({
  type: d.oneOf('function'),
  function: d.shape({
    name: d.nonempty,
    description: d.text,
    parameters: d.shape({
      type: d.oneOf('object'),
      properties: d.dictionary(d.shape({ type: d.oneOf('string'), description: d.text })),
      required: d.arrayOf(d.nonempty),
    }),
  }),
})
const tool = d.refine(schema, ({ function: { parameters: p } }) =>
  p.required.every((k) => Object.hasOwn(p.properties, k)),
)
export const description = d.refine(
  d.shape({
    system: d.text,
    tools: d.arrayOf(tool),
    max_calls: positive,
    max_lookups: positive,
    max_per_round: positive,
  }),
  (v) => v.tools.length > 0 && new Set(v.tools.map((t) => t.function.name)).size === v.tools.length,
)

const args = { name: d.nonempty, arguments: toolInput }
export const toolResult = d.shape({
  text: d.text,
  lookup: d.optional(r.lookedUp),
  draft: d.optional(d.yes),
  applied: d.optional(d.flag),
})
type Key = d.Checked<typeof r.proposalInputKey> | 'last_day'
export type CardEdit = Partial<Record<Exclude<Key, 'items'>, string>> & { items?: string[] }
const itemNames = d.arrayOf(d.nonempty)
const edit: d.Check<CardEdit> = (v): v is CardEdit =>
  d.object(v) &&
  Object.entries(v).every(([key, value]) =>
    key === 'last_day'
      ? d.fullDate(value) && !Object.hasOwn(v, 'ends')
      : r.proposalInputKey(key) &&
        (key === 'items' ? itemNames(value) && value.length > 0 : d.nonempty(value)),
  )
const chat = d.shape({ chat: d.rowId })
const turn = { chat: d.rowId, turn: d.optional(d.rowId) }
export const target = d.shape({ chat: d.rowId, message: d.rowId, proposal: d.nonempty })
const confirmed = d.refine(
  d.shape({ proposal: r.actionProposal, done: saved }),
  ({ proposal, done }) =>
    proposal.status.state === 'applied' &&
    !proposal.status.auto &&
    proposal.status.entry_id === (done.entry ?? ''),
)
const dismissed = d.refine(
  d.shape({ proposal: r.actionProposal }),
  ({ proposal }) => proposal.status.state === 'dismissed',
)
const undone = d.refine(
  d.shape({ proposal: r.actionProposal, undoes: d.rowId }),
  ({ proposal }) => proposal.status.state === 'undone',
)
const cardReply = d.shape({ proposal: d.shape({ id: d.nonempty }) })
export function sameCard(args: unknown, reply: unknown) {
  return target(args) && cardReply(reply) && args.proposal === reply.proposal.id
}
const policy = d.shape({ policy: r.askChangesPolicy })
const line = d.shape({ line: r.chatLine })

// Keep checking older cards on read. Only a field in this pending card's
// editor can supply a value to a control or to the resulting change.
const text = d.optional(d.nullable(d.text))
export const proposal = d.refine(
  d.both(r.actionProposal, d.shape({ payload: d.shape({ title: text, place: text, note: text }) })),
  ({ edit_fields = [], payload }) =>
    new Set(edit_fields.map((field) => field.key)).size === edit_fields.length &&
    edit_fields.every(({ key }) => (key === 'items' ? itemNames(payload[key]) : text(payload[key]))),
)
export const review = d.refine(
  d.shape({ card: proposal, args: target }),
  ({ card, args }) => card.status.state === 'pending' && card.id === args.proposal,
)

const job = { job_id: d.rowId }
export const hub = d.variants('read', {
  start: d.shape({
    question: d.nonempty,
    history: d.arrayOf(d.shape({ question: d.text, answer: d.text })),
  }),
  poll: d.shape(job),
  prepare: d.shape(job),
  lookup: d.shape({ ...job, ...args }),
  answer: d.shape({ ...job, answer: d.nonempty }),
  failed: d.shape(job),
})
export const jobState = d.both(r.hubAskJob, d.shape(job))
export const prepared = d.both(description, d.shape({ question: d.text }))
export const lookup = d.shape({ text: d.text })
const done = d.refine(empty, (v) => !Object.keys(v).length)
export const askOperations = {
  ask_policy: read(empty, policy),
  ask_set_policy: write(d.shape({ auto: d.flag }), policy),
  ask_chats: read(empty, d.shape({ chats: d.arrayOf(r.chatSummary) })),
  ask_chat: read(chat, d.shape({ lines: d.arrayOf(r.chatLine), active: d.flag })),
  ask_delete_chat: write(chat, empty),
  ask_describe: read(d.shape({ today: d.fullDate, computer: d.optional(d.flag) }), description),
  ask_begin: write(
    d.shape({ question: d.nonempty, chat: d.optional(d.nullable(d.rowId)) }),
    d.shape({ chat: d.rowId, turn: d.rowId, question: d.text }),
  ),
  ask_stop: write(d.shape(turn), d.shape({ line: d.nullable(r.chatLine) })),
  ask_tool: write(d.shape({ ...args, ...turn, today: d.fullDate }), toolResult),
  ask_answer: write(d.shape({ ...turn, text: d.text, failed: d.optional(d.flag) }), line),
  ask_confirm_proposal: write(
    d.both(target, d.shape({ today: d.fullDate, edit: d.optional(edit) })),
    confirmed,
  ),
  ask_dismiss_proposal: write(target, dismissed),
  ask_undo_proposal: write(target, undone),
  hub_ask_demo: read(
    d.both(origin, hub),
    d.either(d.either(jobState, prepared), d.either(lookup, done)),
  ),
}

// Only the parts of a Rust lookup that become source cards. The model's
// answer is never parsed. Short or unfamiliar results still have a trail.
const todo = d.shape({ title: d.text, due: d.optional(d.text), who: d.optional(d.text) })
const event = d.shape({
  title: d.text,
  day: d.fullDate,
  time: d.optional(d.text),
  place: d.optional(d.text),
})
const items = d.optional(d.arrayOf(d.text))
export const shown = d.shape({
  todos: d.optional(d.arrayOf(todo)),
  events: d.optional(d.arrayOf(event)),
  providers: d.optional(d.arrayOf(d.text)),
  details: d.optional(d.object),
  list: d.optional(d.text),
  items,
  lists: d.optional(d.arrayOf(d.shape({ name: d.text, items }))),
})
type Shown = d.Checked<typeof shown>
export type Source = {
  lookup: d.Checked<typeof r.lookedUp>
  records: Shown
  highlight?: d.Checked<typeof todo> | d.Checked<typeof event>
}
const answer = d.shape({ result: shown })
export function source(text: string): Shown | undefined {
  try {
    const value: unknown = JSON.parse(text)
    if (answer(value)) return value.result
  } catch {
    /* The tool can return a shortened explanation. */
  }
}
