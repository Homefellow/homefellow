// Compose the checks for commands that combine multiple Rust values or have
// platform-specific envelopes. Only a write can yield a normal Done receipt.
import type { Check } from '../decode'
import { saved } from './generated'

export const read = <A extends object, R extends object>(args: Check<A>, reply: Check<R>) => ({
  write: false as const,
  args,
  reply,
})
export const write = <A extends object, R extends object>(args: Check<A>, reply: Check<R>) => ({
  write: true as const,
  args,
  reply,
})
export const save = <A extends object>(args: Check<A>) => write(args, saved)
