import { type Action, checkedReceipt } from './contracts/edits'
import type { DeviceState } from './deviceContext'

// Reopening a picker can render the same JPEG into a new buffer. Compare
// those bytes only when the last save has no receipt. Keep them out of
// stringified request keys, browser storage and the device shell.
function step([op, args, link]: Action) {
  if ('jpeg' in args) {
    const { jpeg, ...fields } = args
    return { value: JSON.stringify([op, fields, link]), jpeg }
  }
  return { value: JSON.stringify([op, args, link]), jpeg: undefined }
}

type Step = ReturnType<typeof step>

function same(one: Step[], two: Step[]) {
  return (
    one.length === two.length &&
    one.every(({ value, jpeg }, index) => {
      const next = two[index]
      if (value !== next.value) return false
      if (!jpeg || !next.jpeg) return jpeg === next.jpeg
      const bytes = next.jpeg
      return jpeg.length === bytes.length && jpeg.every((byte, i) => byte === bytes[i])
    })
  )
}

/** One editor's logical save, including links to the first receipt. */
export function groupDelivery() {
  let pending: { steps: Step[]; token: string; access: string | null | undefined } | undefined
  return (d: DeviceState, actions: Action[], message: string | false) => {
    if (!actions.length) return
    const steps = actions.map(step)
    const access = d.status.access_revision
    const token =
      pending && pending.access === access && same(pending.steps, steps)
        ? pending.token
        : crypto.randomUUID()
    let settled = false
    try {
      const answer = d.write(
        'group',
        { actions },
        message,
        (error) => {
          settled = error.code !== 'storage'
          d.alert(error.message)
        },
        token,
      )
      if (!answer) return
      const receipt = checkedReceipt(actions[0], answer)
      settled = true
      return receipt
    } finally {
      pending = settled ? undefined : { steps: structuredClone(steps), token, access }
    }
  }
}
