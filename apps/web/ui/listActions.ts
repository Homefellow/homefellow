import type { DeviceState } from './deviceContext'
import type { Args, Call, Request } from './contracts'
import type { listView } from './contracts/records'
import type { Checked } from './decode'
import { saveDelivery } from './saveDelivery'

type Form = Args<'save_list'>['form']
type List = Checked<typeof listView>

export function listForm(
  current: List | undefined,
  name: string,
  icon: string,
  hidden: boolean,
): Form | undefined {
  name = name.trim()
  if (!current) return { action: 'create', name, icon, private: hidden }
  const change: Extract<Form, { action: 'change' }> = { action: 'change', list: current.id }
  if (name !== current.name) change.name = name
  if (icon !== (current.icon || 'list')) change.icon = icon
  if (!current.groceries && hidden !== current.private) change.private = hidden
  if (change.name === undefined && change.icon === undefined && change.private === undefined) return
  return change
}

export function listDelivery() {
  return saveDelivery((form: Form): Request<'save_list'> => ({ op: 'save_list', args: { form } }))
}

/** Hold a delivery while a personal editor is waiting for a definitive
 * acknowledgement. A fresh tap after confirmation gets a fresh token. */
export function itemDelivery() {
  const deliver = saveDelivery((args: Args<'add_list_items'>): Request<'add_list_items'> => ({
    op: 'add_list_items',
    args,
  }))
  return (d: DeviceState, list: string, words: string | string[], message: string | false = false) =>
    deliver(
      typeof words === 'string' ? { list, text: words } : { list, texts: words },
      ({ op, args }, token, refused) =>
        d.write(
          op,
          args,
          message,
          (error) => {
            refused()
            d.alert(error.message)
          },
          token,
        ),
    )
}

export function tickItem(d: DeviceState, item: string, ticked: boolean) {
  return d.write('tick_list_item', { item, ticked }, false)
}

export function editItem(d: DeviceState, item: string, text: string) {
  return d.write('edit_list_item', { item, text }, false)
}

export function removeItem(d: DeviceState, item: string) {
  return d.write('remove_list_item', { item }, 'Item removed')
}

export function clearItems(d: DeviceState, list: string, message: string) {
  return d.write('clear_ticked', { list }, message)
}

export function removeList(d: DeviceState, list: string) {
  return d.write('remove_list', { list }, 'List deleted')
}

export function shareList(d: DeviceState, list: string, hidden: boolean) {
  return d.write('save_list', { form: { action: 'change', list, private: hidden } }, 'Sharing changed')
}

export function sampleItems(call: Call, args: Args<'add_list_items'>, index?: number) {
  return call('add_list_items', args, index)
}

export function sampleTick(call: Call, item: string) {
  return call('tick_list_item', { item, ticked: true })
}
