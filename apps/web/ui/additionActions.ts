import { decode, rowId } from './decode'
import type { Args } from './contracts'
import type { Action } from './contracts/edits'
import { generatedOperations } from './contracts/generated'
import type { DeviceState } from './deviceContext'
import { groupDelivery } from './groupDelivery'
import { checkedDelivery } from './saveDelivery'

type Addition = Args<'add_entity'>
type Links = Args<'add_uses'>
type Scoped<T> = { args: T; access?: string | null }

// Keep one delivery per editor. A picture and a colour are linked to the
// created row in one transaction. A provider can also be picked from a form.
export function additionDelivery() {
  const sendGroup = groupDelivery()
  const create = checkedDelivery((r: Scoped<Addition>) => r, generatedOperations.add_entity.reply)
  const link = checkedDelivery((r: Scoped<Links>) => r, generatedOperations.add_uses.reply)

  return {
    create(d: DeviceState, args: Addition) {
      return create({ args, access: d.status.access_revision }, (request, token, refused) =>
        d.write(
          'add_entity',
          request.args,
          false,
          (error) => {
            if (error.code !== 'storage') refused()
            d.alert(error.message)
          },
          token,
        ),
      )
    },

    save(d: DeviceState, entity: Addition, jpeg?: Uint8Array<ArrayBuffer>, colour?: string) {
      const review = entity.with?.appliance
      if (review) {
        // The preview clock can lag behind the household at midnight.
        const today = d.home.now(d.home.display(d.index).time_zone).slice(0, 10)
        const appliance = { ...review, choices: { ...review.choices, today } }
        entity = { ...entity, with: { ...entity.with, appliance } }
      }
      const steps: Action[] = [['add_entity', entity]]
      if (jpeg) steps.push(['set_photo', { jpeg }, 'entity'])
      if (colour) steps.push(['set_colour', { colour }, 'entity'])
      const receipt = sendGroup(d, steps, false)
      return receipt && { ...receipt, id: decode(rowId, receipt.id) }
    },

    link(
      d: DeviceState,
      provider: string,
      job: string,
      targets: string[],
      message: string | false = false,
    ) {
      const entities = targets.map((id) => (id === 'all' ? null : id))
      const args = { provider, job, entities }
      return link({ args, access: d.status.access_revision }, (request, token, refused) =>
        d.write(
          'add_uses',
          request.args,
          message,
          (error) => {
            if (error.code !== 'storage') refused()
            d.alert(error.message)
          },
          token,
        ),
      )
    },
  }
}
