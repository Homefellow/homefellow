import { type Check, decode } from './decode'
import { saved } from './contracts/generated'

// Keep the ID until a save is acknowledged, definitively refused, or
// replaced by a different form. Each editor owns one instance.
export function saveDelivery<A, R>(build: (action: A) => R) {
  return checkedDelivery(build, saved)
}

export function checkedDelivery<A, R, T>(build: (action: A) => R, receipt: Check<T>) {
  let pending: { request: string; token: string } | undefined
  return (action: A, send: (request: R, token: string, refused: () => void) => unknown) => {
    const request = build(action)
    const key = JSON.stringify(request)
    if (pending?.request !== key) pending = { request: key, token: crypto.randomUUID() }
    const finish = () => {
      pending = undefined
    }
    const result = send(request, pending.token, finish)
    if (result === undefined) return
    const reply = decode(receipt, result)
    finish()
    return reply
  }
}
