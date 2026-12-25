// A form may fill one field from the first step's receipt. Rust verifies
// each link again inside the transaction. Validate the whole form here
// before staging even one temporary photo or recording a delivery token.
import * as d from '../decode'
import { wire } from './wire'
import { write } from './operation'
import { grouped } from './grouped'
import { picture, selection } from './selectedPhotos'
import { colourFields, privateFields } from './household'
import { individual, acceptsOne, matchesAnswer } from './operations'

type Edit = (typeof grouped)[number]
const allowed: ReadonlySet<string> = new Set(grouped)
function editable(name: unknown): name is Edit {
  return d.text(name) && allowed.has(name)
}
type Direct = { [K in Edit]: [K, d.Checked<(typeof individual)[K]['args']>] }[Edit]
const appointment = d.shape({ todo: d.rowId })

export type Action =
  | Direct
  | ['set_colour', d.Checked<typeof colourFields>, 'entity']
  | ['set_photo', d.Checked<typeof picture>, 'entity']
  | ['add_photo_pick', d.Checked<typeof selection>, 'collection']
  | ['tie_appointment', d.Checked<typeof appointment>, 'event']
  | ['set_private', d.Checked<typeof privateFields>, 'row']

function valid(step: unknown, first?: Edit): step is Action {
  if (
    !Array.isArray(step) ||
    (step.length !== 2 && step.length !== 3) ||
    !Object.hasOwn(step, 0) ||
    !Object.hasOwn(step, 1)
  )
    return false
  const [op, args, link] = step
  if (!editable(op) || !d.object(args) || 'path' in args) return false
  if ('jpeg' in args && op !== 'set_photo' && op !== 'add_photo_pick') return false
  if (step.length === 2) return acceptsOne(op, args)
  if (!first || !Object.hasOwn(step, 2) || !d.text(link) || link in args) return false
  switch (op) {
    case 'set_colour':
      return first === 'add_entity' && link === 'entity' && colourFields(args)
    case 'set_photo':
      return first === 'add_entity' && link === 'entity' && picture(args)
    case 'add_photo_pick':
      return first === 'add_photo_collection' && link === 'collection' && selection(args)
    case 'tie_appointment':
      return first === 'add_event' && link === 'event' && appointment(args)
    case 'set_private':
      return (
        link === 'row' &&
        privateFields(args) &&
        ((first === 'add_list' && args.table === 'list') ||
          (first === 'add_todo' && args.table === 'todo'))
      )
    default:
      return false
  }
}
export function actions(value: unknown): value is Action[] {
  if (
    !Array.isArray(value) ||
    !value.length ||
    value.length > 256 ||
    !Object.hasOwn(value, 0) ||
    !valid(value[0])
  )
    return false
  for (let i = 1; i < value.length; i++)
    if (!Object.hasOwn(value, i) || !valid(value[i], value[0][0])) return false
  return true
}
const id = d.optional(d.rowId)
const receipt = d.shape({
  entry: d.optional(d.arrayOf(d.rowId)),
  id,
  todo: id,
  event: id,
  collection: id,
  pick: id,
  undoes: id,
  repeated: d.optional(d.flag),
})
// Rust preserves the first step's reply and replaces entry with all
// resulting entries. Check the first step's required fields too.
export function checkedReceipt(first: Action, value: unknown) {
  const invalid = () => Error('Couldn’t read the saved changes. Reopen the latest copy.')
  if (!receipt(value) || value.entry?.length === 0) throw invalid()
  const reply = { ...value, entry: value.entry?.[0] ?? null }
  if (first[0] === 'undo') {
    // An older V1 browser recorded only the resulting entries. The journal
    // already matched the original actions when returning a replay.
    if (value.repeated && !Object.hasOwn(value, 'undoes') && reply.entry) return value
    if (!matchesAnswer(first[0], first[1], reply)) throw invalid()
  } else if (!individual[first[0]].reply(reply)) throw invalid()
  if (!wire[first[0]].reply(reply)) throw invalid()
  return value
}
export const group = write(d.shape({ actions }), receipt)
