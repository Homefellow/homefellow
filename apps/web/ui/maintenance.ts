import {
  arrayOf,
  type Checked,
  decode,
  nonempty,
  oneOf,
  optional,
  partial,
  rowId,
  shape,
  text,
  uint,
} from './decode'
import type { Request as Command, Read, Write } from './contracts'
import type { PendingVisit } from './contracts/serviceDelivery'
import { saved } from './contracts/generated'
import { saveDelivery } from './saveDelivery'
import {
  serviceHistory as history,
  serviceRecord as reviewed,
  serviceReminder as task,
  householdSupply as supply,
  unit,
} from './contracts/records'

export { saved, history }
type MaintenanceRequest = Command<'save_service' | 'restock_supply' | 'remove_service'>
export const maintenancePage = shape({
  page: shape({ service: optional(history), supplies: arrayOf(supply) }),
})
export const serviceSheet = shape({
  name: oneOf('service'),
  id: rowId,
  record: optional(reviewed),
  work: optional(nonempty),
})
export const supplySheet = shape({ name: oneOf('restock'), id: rowId, supply })
export type ReviewedService = Checked<typeof reviewed>
export type Reminder = Checked<typeof task>
export type Supply = Checked<typeof supply>
export type Unit = Checked<typeof unit>
type Visit = {
  id?: never
  work: string[]
  on?: string
  note?: string
  reading?: { odometer: number; unit: Unit }
}
export type MaintenanceAction =
  | { kind: 'log'; entity: string; draft: Visit; complete?: Reminder[] }
  | { kind: 'correct'; entity: string; record: ReviewedService; draft: Visit }
  | { kind: 'remove'; record: ReviewedService }
  | { kind: 'restock'; entity: string; supply: Supply; list: string }

function visit(draft: Visit) {
  const { work, on, reading, note } = draft
  if (draft.id !== undefined || !work.length) throw Error('Check the work selected for this visit.')
  return {
    work: [...decode(arrayOf(nonempty), work)].sort(),
    on: decode(optional(partial), on),
    note: decode(optional(text), note),
    ...(reading === undefined
      ? {}
      : {
          odometer: decode(uint, reading.odometer),
          unit: decode(unit, reading.unit),
        }),
  }
}
export function maintenanceRequest(action: MaintenanceAction): MaintenanceRequest {
  switch (action.kind) {
    case 'log': {
      const entity = decode(rowId, action.entity)
      const complete = decode(optional(arrayOf(task)), action.complete)
      return {
        op: 'save_service',
        args: { entity, service: { ...visit(action.draft), complete } },
      }
    }
    case 'correct': {
      const entity = decode(rowId, action.entity)
      const { id, edit_revision } = decode(reviewed, action.record)
      return {
        op: 'save_service',
        args: { entity, revision: edit_revision, service: { ...visit(action.draft), id } },
      }
    }
    case 'remove': {
      const { id, edit_revision } = decode(reviewed, action.record)
      return { op: 'remove_service', args: { service: id, revision: edit_revision } }
    }
    case 'restock': {
      const { detail, item } = decode(supply, action.supply)
      return {
        op: 'restock_supply',
        args: {
          entity: decode(rowId, action.entity),
          detail,
          item: decode(nonempty, item),
          list: decode(rowId, action.list),
        },
      }
    }
  }
}

export function maintenanceDelivery(track = false) {
  return saveDelivery((action: MaintenanceAction): MaintenanceRequest => {
    const request = maintenanceRequest(action)
    if (track && action.kind === 'log' && request.op === 'save_service')
      return { op: request.op, args: { ...request.args, track_delivery: true } }
    return request
  })
}

export function pendingVisit(read: Read, entity: string) {
  return read('service_delivery', { entity }).pending
}

export function retryVisit(write: Write, item: PendingVisit) {
  if (item.state !== 'uncertain') return
  const { entity, service, delivery } = item
  return write('save_service', { entity, service, track_delivery: true }, false, undefined, delivery)
}

export function resolveVisit(write: Write, entity: string, delivery: string) {
  return write('acknowledge_service', { entity, delivery }, false)?.acknowledged
}
