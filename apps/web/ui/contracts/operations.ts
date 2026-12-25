import { wire } from './wire'
import { object } from '../decode'
import { generatedOperations } from './generated'
import { familyOperations } from './family'
import { sessionOperations } from './session'
import { planningOperations } from './planning'
import { mediaOperations } from './media'
import { householdOperations } from './household'
import { askOperations } from './ask'

export const individual = {
  ...generatedOperations,
  ...familyOperations,
  ...sessionOperations,
  ...planningOperations,
  ...mediaOperations,
  ...householdOperations,
  ...askOperations,
}

// The transport preserves V1 refusal order. The core checks who may act
// before reading an undated tick (device clock) or rejecting a list add
// with no items or a missing entity. The typed client rejects incomplete
// forms before delivery. These exceptions apply to the legacy ABI alone.
export function readsV1Input(op: string, args: Record<string, unknown>) {
  if (op === 'tick') return args.on == null
  if (op === 'add_entity') return !Object.hasOwn(args, 'entity')
  return op === 'add_list_items' && !Object.hasOwn(args, 'text') && !Object.hasOwn(args, 'texts')
}

export function acceptsOne(op: keyof typeof individual, args: unknown): boolean {
  if (!wire[op].args(args)) return false
  if (op === 'save_service') {
    return (
      individual[op].args(args) &&
      (args.service.id === undefined) === (args.revision === undefined) &&
      (!args.track_delivery || args.service.id === undefined)
    )
  }
  return individual[op].args(args)
}

// Check relationships before displaying a page, announcing a save or offering Undo.
export function matchesAnswer(op: keyof typeof individual, args: unknown, reply: unknown) {
  if (op === 'service_delivery') {
    const operation = individual.service_delivery
    return (
      operation.args(args) &&
      operation.reply(reply) &&
      (reply.pending === null || reply.pending.entity === args.entity)
    )
  }
  if (op === 'entity_page' || op === 'removed_page') {
    if (
      !individual[op].args(args) ||
      !object(reply) ||
      !object(reply.page) ||
      reply.page.id !== args.entity
    )
      return false
    const next = reply.page.next_birthday
    return next === undefined || (object(next) && typeof next.day === 'string' && next.day >= args.today)
  }
  if (op === 'save_service') {
    const operation = individual.save_service
    return (
      operation.args(args) &&
      operation.reply(reply) &&
      (args.service.id === undefined || args.service.id === reply.id)
    )
  }
  if (op === 'remove_service') {
    const operation = individual.remove_service
    return operation.args(args) && operation.reply(reply) && args.service === reply.id
  }
  if (op === 'set_device_person') {
    const operation = individual.set_device_person
    return (
      operation.args(args) &&
      operation.reply(reply) &&
      (args.person === undefined || reply.id === args.person)
    )
  }
  if (op === 'merge_people') {
    const operation = individual.merge_people
    return operation.args(args) && operation.reply(reply) && reply.id === args.into
  }
  if (op === 'edit_entity') {
    const operation = individual.edit_entity
    return operation.args(args) && operation.reply(reply) && reply.id === args.entity
  }
  if (op === 'undo') {
    const operation = individual.undo
    return (
      operation.args(args) &&
      operation.reply(reply) &&
      reply.undoes === args.entry &&
      reply.entry !== reply.undoes
    )
  }
  if (op === 'add_uses') {
    const { add_uses: operation } = individual
    return operation.args(args) && operation.reply(reply) && reply.id === args.provider
  }
  if (op !== 'answer_question') return true
  const { answer_question: operation } = individual
  if (!operation.args(args) || !operation.reply(reply)) return false
  const { answer } = args
  switch (answer.answer) {
    case 'provider':
      return reply.id !== 'household' && (answer.existing == null || reply.id === answer.existing)
    case 'complete_list':
      return reply.id === 'household'
    case 'none':
    case 'skip':
      return reply.id !== 'household'
    case 'names':
      return true
  }
}

type Table = typeof individual
export type IndividualSave = {
  [K in keyof Table]: Table[K]['write'] extends true ? K : never
}[keyof Table]
