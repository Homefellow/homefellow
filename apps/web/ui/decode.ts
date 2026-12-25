// Small composable checks at JSON boundaries. Preserve added fields for a newer
// producer. Never include a household value in a decoding error.
export type Check<T> = (value: unknown) => value is T
export type Checked<C> = C extends Check<infer T> ? T : never

export const text = (v: unknown): v is string => typeof v === 'string'
export const nonempty = (v: unknown): v is string => text(v) && !!v.trim()
export const rowId = (v: unknown): v is string => text(v) && /^[0-9a-f]{32}$/.test(v)
export const revision = (v: unknown): v is string => text(v) && /^[0-9a-f]{64}$/.test(v)
export const yes = (v: unknown): v is true => v === true
export const flag = (v: unknown): v is boolean => typeof v === 'boolean'
export const natural = (v: unknown): v is number =>
  typeof v === 'number' && Number.isSafeInteger(v) && v >= 0
export const object = (v: unknown): v is Record<string, unknown> =>
  v !== null && typeof v === 'object' && !Array.isArray(v)
export function nullable<T>(check: Check<T>): Check<T | null> {
  return (v): v is T | null => v === null || check(v)
}
export function optional<T>(check: Check<T>): Check<T | undefined> {
  return (v): v is T | undefined => v === undefined || check(v)
}
export function arrayOf<T>(check: Check<T>): Check<T[]> {
  return (v): v is T[] => {
    if (!Array.isArray(v)) return false
    for (let i = 0; i < v.length; i++) if (!Object.hasOwn(v, i) || !check(v[i])) return false
    return true
  }
}
export function oneOf<const T extends readonly string[]>(...values: T): Check<T[number]> {
  return (v): v is T[number] => text(v) && values.includes(v)
}
type Shape = Record<string, Check<unknown>>
type Member<S extends Shape, K extends keyof S> = Checked<S[K]>
type RecordOf<S extends Shape> = {
  [K in keyof S as undefined extends Member<S, K> ? never : K]: Member<S, K>
} & {
  [K in keyof S as undefined extends Member<S, K> ? K : never]?: Member<S, K>
}
export function shape<S extends Shape>(fields: S): Check<RecordOf<S>> {
  const members = Object.entries(fields)
  return (v): v is RecordOf<S> =>
    object(v) && members.every(([k, check]) => check(Object.hasOwn(v, k) ? v[k] : undefined))
}
// A tagged input with deny_unknown_fields accepts only its own keys and
// the discriminant. Reply decoders stay open to additive V1 fields.
export function closedFields<S extends Shape>(tag: string | undefined, fields: S): Check<RecordOf<S>> {
  const accepts = shape(fields)
  return (v): v is RecordOf<S> =>
    accepts(v) && Object.keys(v).every((key) => key === tag || Object.hasOwn(fields, key))
}
export function decode<T>(check: Check<T>, value: unknown): T {
  if (!check(value)) throw new Error('Couldn’t read this change. Close it and reopen the latest copy.')
  return value
}

export function refine<T>(base: Check<T>, accept: (value: T) => boolean): Check<T> {
  return (v): v is T => base(v) && accept(v)
}
export function dictionary<T>(item: Check<T>): Check<Record<string, T>> {
  return (v): v is Record<string, T> => object(v) && Object.values(v).every(item)
}
export const integer = (v: unknown): v is number => Number.isSafeInteger(v)
export const uint = refine(natural, (n) => n <= 0xffffffff)
export const scalar = (v: unknown): v is null | number | string | boolean =>
  v === null || text(v) || integer(v) || flag(v)
const group = dictionary(scalar)
export const value = (v: unknown): v is Checked<typeof scalar> | Checked<typeof group> =>
  scalar(v) || group(v)
export const fullDate = refine(text, (s) => {
  if (!/^\d{4}-\d\d-\d\d$/.test(s)) return false
  const date = new Date(s)
  return Number.isFinite(date.getTime()) && date.toISOString().slice(0, 10) === s
})
export const partial = refine(text, (s) => /^\d{4}(-(0[1-9]|1[0-2]))?$/.test(s) || fullDate(s))
// A birthday may omit the year. February 29 is valid in that form.
export const birthday = refine(text, (s) =>
  s.startsWith('--') ? fullDate('2000' + s.slice(1)) : fullDate(s),
)
export const eventStart = refine(text, (s) =>
  s.length === 10
    ? fullDate(s)
    : /^T([01]\d|2[0-3]):[0-5]\d$/.test(s.slice(10)) && fullDate(s.slice(0, 10)),
)
export const cycle = refine(text, (s) => /^P[1-9]\d{0,3}[DWMY]$/.test(s))

export const moment = refine(
  text,
  (s) => /^\d{4}-\d\d-\d\dT([01]\d|2[0-3]):[0-5]\d:[0-5]\d\.\d{3}Z$/.test(s) && fullDate(s.slice(0, 10)),
)

export const absent = (v: unknown): v is undefined => v === undefined
export function either<A, B>(first: Check<A>, second: Check<B>): Check<A | B> {
  return (v): v is A | B => first(v) || second(v)
}

export function both<A, B>(a: Check<A>, b: Check<B>): Check<A & B> {
  return (v): v is A & B => a(v) && b(v)
}

type Options = Record<string, Check<object>>
type VariantKeys<R extends Options> = { [P in keyof R]: keyof Checked<R[P]> }[keyof R]
export type Tagged<Tag extends string, R extends Options> = {
  [N in keyof R]: Record<Tag, N> &
    Checked<R[N]> & {
      [P in Exclude<VariantKeys<R>, Tag | keyof Checked<R[N]>>]?: never
    }
}[keyof R]
export function variants<Tag extends string, R extends Options>(
  tag: Tag,
  options: R,
): Check<Tagged<Tag, R>> {
  return (v): v is Tagged<Tag, R> => {
    if (!object(v) || !Object.hasOwn(v, tag)) return false
    const key = v[tag]
    return text(key) && Object.hasOwn(options, key) && options[key](v)
  }
}
export const wallTime = refine(eventStart, (s) => s.length === 16)
export const eventTime = shape({
  starts: eventStart,
  ends: eventStart,
  all_day: flag,
  time_zone: nonempty,
  repeats: optional(nullable(text)),
})
