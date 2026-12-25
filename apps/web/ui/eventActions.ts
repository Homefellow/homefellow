import type { Args, Call } from './contracts'
import { eventAdded } from './contracts/events'
import type { Refusal } from './core'
import type { DeviceState } from './deviceContext'
import { checkedDelivery } from './saveDelivery'

type Creation = Args<'add_event'>

export function eventDelivery() {
  const personal = checkedDelivery((form: Creation) => form, eventAdded)
  return (d: DeviceState, draft: Creation, refused?: (r: Refusal) => void) => {
    // Keep screen codes in the short-lived screen action, outside the personal editor.
    if (d.shared) return d.write('add_event', draft, false, refused)
    return personal(draft, (args, token, finish) =>
      d.write(
        'add_event',
        args,
        args.booking ? 'Appointment booked' : false,
        (r) => {
          finish()
          d.alert(
            args.booking && ['record_changed', 'not_there', 'not_repeating'].includes(r.code)
              ? 'This to-do changed. Reopen it before adding the appointment.'
              : r.message,
          )
        },
        token,
      ),
    )
  }
}

export function sampleEvent(call: Call, draft: Creation) {
  return call('add_event', draft)
}
