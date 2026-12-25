import * as d from './decode'

// Each branch owns its parameters. An absent property reads as undefined in
// shared navigation chrome. It cannot be supplied on the wrong branch.
type Registry = Record<string, d.Check<object>>
type Keys<R extends Registry> = { [N in keyof R]: keyof d.Checked<R[N]> }[keyof R]
export type Destination<R extends Registry> = {
  [N in keyof R]: { name: N } & d.Checked<R[N]> & {
      [P in Exclude<Keys<R>, 'name' | keyof d.Checked<R[N]>>]?: never
    }
}[keyof R]
export type Navigate<R extends Registry> = <N extends keyof R>(
  name: N,
  ...args: {} extends d.Checked<R[N]> ? [args?: d.Checked<R[N]>] : [args: d.Checked<R[N]>]
) => void

export function destination<R extends Registry>(registry: R) {
  const known = (name: string): name is keyof R & string => Object.hasOwn(registry, name)
  const valid = (v: unknown): v is Destination<R> =>
    d.object(v) && d.text(v.name) && known(v.name) && registry[v.name](v)
  function make(name: string, args: object = {}): Destination<R> {
    const route = { ...args, name }
    if (!valid(route)) throw Error('Unknown destination or missing details.')
    return route
  }
  return { known, valid, make }
}

const none = d.shape({})
const yes = d.optional(d.flag)
const word = d.optional(d.text)
const launch = (v: unknown): v is symbol => typeof v === 'symbol'
export const comingUp = d.shape({
  id: d.rowId,
  completion: d.optional(
    d.shape({
      id: d.rowId,
      tick: d.rowId,
      day: d.fullDate,
      due: d.optional(d.nullable(d.fullDate)),
      week: d.optional(d.nullable(d.fullDate)),
    }),
  ),
})
export const plannerView = d.oneOf('day', 'month', 'week', 'agenda')
export type PlannerView = d.Checked<typeof plannerView>
const pages = {
  today: d.shape({ filter: word, dim: yes, query: word, customize: yes, origin: word, typing: yes }),
  rest: d.shape({ example: yes }),
  night: d.shape({ example: yes }),
  week: none,
  day: d.shape({ date: d.fullDate, source: d.optional(d.oneOf('week', 'today')), asList: yes }),
  lists: d.shape({ mode: d.optional(d.oneOf('index')) }),
  list: d.shape({
    id: d.rowId,
    drawer: yes,
    reveal: word,
    typing: yes,
    itemDraft: d.optional(d.shape({ list: d.rowId, id: d.rowId, original: d.text, text: d.text })),
  }),
  chores: d.shape({ origin: word }),
  calendar: d.shape({
    mode: d.optional(plannerView),
    later: yes,
    date: d.optional(d.fullDate),
    origin: word,
  }),
  month: none,
  todos: d.shape({ chosen: word, planner: yes }),
  settings: d.shape({ section: word }),
  apps: none,
  area: d.shape({ id: d.nonempty }),
  home: d.shape({ revealGone: yes, query: word, area: word, origin: word }),
  entity: d.shape({ id: d.rowId, origin: word }),
  comingUp,
  contacts: d.shape({ incomplete: yes, id: word, year: word, card: yes }),
  photos: d.shape({ library: yes, selecting: yes, id: word, groups: yes }),
  ask: none,
  askVoice: d.shape({ direct: yes, start: d.optional(launch) }),
}
export const page = destination(pages)
export type Page = Destination<typeof pages> & { jump?: number }
export type NavigatePage = Navigate<typeof pages>
export type Tab = {
  [N in keyof typeof pages]: {} extends d.Checked<(typeof pages)[N]> ? N : never
}[keyof typeof pages]
export function isTab(name: string): name is Tab {
  return page.known(name) && pages[name]({})
}
