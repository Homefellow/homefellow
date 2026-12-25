import type { Args, Call, Request } from './contracts'
import type { DeviceState } from './deviceContext'
import type { CardYear, Contact } from './contactBook'
import { saveDelivery } from './saveDelivery'

type NewContact = Args<'add_contact'>['contact']
type ContactChange = Args<'change_contact'>['change']
type Field = Exclude<keyof NewContact, 'tags'>
export type ContactDraft = Partial<Pick<NewContact, Field>>

const optional = [
  'greeting',
  'members',
  'person',
  'street1',
  'street2',
  'city',
  'region',
  'postal_code',
  'country',
  'phone',
  'email',
  'notes',
  'verified_on',
] as const satisfies readonly Exclude<Field, 'label'>[]

function form(values: ContactDraft, tags: string[]): NewContact {
  const typed: NewContact = { label: values.label?.trim() ?? '', tags }
  for (const key of optional) typed[key] = values[key]?.trim() || null
  return typed
}

/** Capture the row the sheet opened with. Rust compares touched fields and
 * merges selected tags inside the transaction, even after a sync. */
export function contactDelivery(original?: Contact) {
  const create = saveDelivery((contact: NewContact): Request<'add_contact'> => ({
    op: 'add_contact',
    args: { contact },
  }))
  const edit = saveDelivery((args: Args<'change_contact'>): Request<'change_contact'> => ({
    op: 'change_contact',
    args,
  }))
  return (d: DeviceState, values: ContactDraft, tags: string[]) => {
    const typed = form(values, tags)
    if (!original)
      return create(typed, ({ op, args }, token, refused) =>
        d.write(
          op,
          args,
          'Household added',
          (error) => {
            refused()
            d.alert(error.message)
          },
          token,
        ),
      )?.id
    const before = form(original, original.tags)
    const change: ContactChange = {}
    for (const key of ['label', ...optional] as const)
      if (typed[key] !== before[key]) change[key] = typed[key]
    if (
      !Object.keys(change).length &&
      tags.length === original.tags.length &&
      tags.every((tag) => original.tags.includes(tag))
    )
      return original.id
    change.review = { id: original.id, before, tags }
    return edit({ contact: original.id, change }, ({ op, args }, token, refused) =>
      d.write(
        op,
        args,
        'Household saved',
        (error) => {
          refused()
          d.alert(
            error.code === 'record_changed'
              ? 'This household changed. Check the address book before saving these details.'
              : error.message,
          )
        },
        token,
      ),
    )?.id
  }
}

export type CardSwitch = Exclude<keyof CardYear, 'year'>

export function setCard(
  d: DeviceState,
  contact: string,
  year: string,
  current: CardYear | undefined,
  key: CardSwitch,
  on: boolean,
) {
  const args: Args<'set_card_year'> = { contact, year }
  if (key === 'include') args.include = on
  else {
    args[key] = on ? d.today : null
    if (on && key === 'sent_on' && !current?.include) args.include = true
  }
  return d.write('set_card_year', args, 'Card list updated')
}

export function removeContact(d: DeviceState, contact: string) {
  return d.write('remove_contact', { contact }, 'Household removed')
}

export function sampleContact(call: Call, contact: NewContact) {
  return call('add_contact', { contact }).contact
}

export function sampleCard(call: Call, args: Args<'set_card_year'>) {
  call('set_card_year', args)
}
