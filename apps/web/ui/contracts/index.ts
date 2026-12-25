import type { Refusal } from '../core'
import { jobState } from './ask'
import { wire, type WireKey } from './wire'
import { object, text, type Checked } from '../decode'
import { group } from './edits'
import { individual, acceptsOne, type IndividualSave } from './operations'

const operations = { ...individual, group } satisfies Record<Exclude<WireKey, 'open'>, unknown>
type Operations = typeof operations
export type Operation = keyof Operations
export type Args<K extends Operation> = Checked<Operations[K]['args']>
export type Reply<K extends Operation> = Checked<Operations[K]['reply']>
export type Request<K extends Operation> = { [P in K]: { op: P; args: Args<P> } }[K]
export type Save = IndividualSave | 'group'

export function known(op: unknown): op is Operation {
  return text(op) && Object.hasOwn(operations, op)
}

export function accepts(op: Operation, args: unknown): boolean {
  return op === 'group' ? wire.group.args(args) && group.args(args) : acceptsOne(op, args)
}

// WASI replies may omit ok. A hub job has its own nullable error field
// inside a successful read. An outer refusal still takes precedence.
export function success(op: string, result: Record<string, unknown>) {
  return (
    (!Object.hasOwn(result, 'ok') || result.ok === true) &&
    (!Object.hasOwn(result, 'error') || (op === 'hub_ask_demo' && jobState(result)))
  )
}

export function returns<K extends Operation>(op: K, result: unknown): result is Reply<K> {
  if (!object(result) || !success(op, result)) return false
  const check = wire[op].reply
  const projected = operations[op].reply
  return check(result) && (projected === check || projected(result))
}

export type Query = Exclude<Operation, Save>
export type Change = Save
export type Command = Operation
export type Result<K extends Command> = Reply<K>
export type Payload<K extends Command, T extends unknown[] = []> =
  {} extends Args<K> ? [args?: Args<K>, ...T] : [args: Args<K>, ...T]
export type Read = <K extends Query>(op: K, ...args: Payload<NoInfer<K>>) => Result<K>
export type Write = <K extends Change>(
  op: K,
  ...args: Payload<
    NoInfer<K>,
    [message?: string | false, onRefusal?: (r: Refusal) => void, token?: string]
  >
) => Result<K> | undefined
export type Call = <K extends Command>(
  op: K,
  ...args: Payload<NoInfer<K>, [index?: number, token?: string, access?: string]>
) => Result<K>
