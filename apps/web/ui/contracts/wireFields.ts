// Shared atoms and structural operators for the generated transport guards.
// Richer domain checks (a matching delivery ID, grouped edits and turn
// ownership) are applied separately at the command boundary.
import * as d from '../decode'

export const nonempty = d.refine(d.text, (v) => v.length > 0)
export const positive = d.refine(d.natural, (v) => v > 0)
export const no = (v: unknown): v is false => v === false
export const nil = (v: unknown): v is null => v === null
export const diagnostic = (v: unknown): v is NonNullable<unknown> => v !== undefined && v !== null
export const unit = d.oneOf('km', 'mi')
export const hour = d.refine(d.natural, (v) => v < 24)
export const minute = d.refine(d.natural, (v) => v < 60)
export const partial = d.either(d.partial, d.birthday)
export const token = d.refine(d.text, (v) => /^[a-zA-Z0-9_-]{1,64}$/.test(v))
export const matrix = d.refine(d.text, (v) => /^[01]{1089}$/.test(v))
export const empty = (v: unknown): v is [] => Array.isArray(v) && v.length === 0
// The grouped editor also checks every allowed command, payload and link
// before staging. This outer check has no dependency on the command table.
type Step = [string, object] | [string, object, string]
export const actions = d.arrayOf(
  (v: unknown): v is Step =>
    Array.isArray(v) &&
    d.text(v[0]) &&
    d.object(v[1]) &&
    (v.length === 2 || (v.length === 3 && d.text(v[2]))),
)
export const emptyObject = d.closedFields(undefined, {})

export function anyOf<T extends d.Check<unknown>[]>(...checks: T): d.Check<d.Checked<T[number]>> {
  return (v): v is d.Checked<T[number]> => checks.some((check) => check(v))
}

export function legacy<A, B>(key: string, current: d.Check<A>, older: d.Check<B>): d.Check<A | B> {
  return (v): v is A | B => d.object(v) && (Object.hasOwn(v, key) ? current(v) : older(v))
}

export function select<T extends object>(
  check: d.Check<T>,
  names: (keyof T)[],
  reset: boolean,
): d.Check<T> {
  return d.refine(check, (value) => {
    const count = names.filter((key) => Object.hasOwn(value, key) && value[key] != null).length
    return count === 1 || (reset && count === 0)
  })
}
