import { isBuiltInApp } from './builtInApps'
import { page, type Page as Route, type Tab } from './destinations'

// A personal window retains each destination's stack. Switching between
// a compact dock and a sidebar doesn't replace a route or its local draft.
type Stacks = Map<string, Route[]>
export const personalPlaces = ['today', 'calendar', 'ask', 'home', 'apps']

export function appFor(name: string) {
  return name === 'list' ? 'lists' : isBuiltInApp(name) ? name : undefined
}
export function tabFor(pages: Route[]) {
  const first = pages[0].name
  if (first === 'apps' && pages.length > 1) return appFor(pages[1].name) ?? first
  if (first === 'entity' || first === 'area') return 'home'
  if (first === 'askVoice') return 'ask'
  if (['month', 'week', 'day'].includes(first)) return 'calendar'
  if (first === 'todos') return 'today'
  return appFor(first) ?? first
}

// Tiles, list links and external entries use the same Back path. Reuse the
// library when entering from a result, so Back also restores the query.
export function appPath(target: Route, library: Route = { name: 'apps' }): Route[] {
  const app = appFor(target.name)!
  const detail =
    target.name === 'list' || target.library || (target.id && (app === 'photos' || app === 'contacts'))
  return detail ? [library, page.make(app), target] : [library, target]
}

export function allowedStack(pages: Route[], enabled: string[]) {
  if (!pages.every(page.valid)) return []
  const firstHidden = pages.findIndex((page) => {
    const app = appFor(page.name)
    return app && !enabled.includes(app)
  })
  if (firstHidden < 0) return pages
  const kept = pages.slice(0, firstHidden)
  // Settings can be opened over an app and turn that app off. Keep the
  // settings page and drop only its now inaccessible return destination.
  const current = pages.at(-1)
  if (current?.name === 'settings') kept.push(current)
  return kept
}

export function dropHidden(stacks: Stacks, enabled: string[]) {
  for (const [name, stack] of stacks) {
    const kept = allowedStack(stack, enabled)
    if (!kept.length || tabFor(kept) !== name) stacks.delete(name)
    else if (kept !== stack) stacks.set(name, kept)
  }
}

export function switchTab(
  stacks: Stacks,
  path: Route[],
  name: Tab,
  root = false,
  target?: Route,
): Route[] {
  const previous = tabFor(path)
  const same = name === previous
  if (!same) stacks.set(previous, path)
  const saved = stacks.get(name)
  stacks.delete(name)
  if (name === 'ask' && root && target?.name === 'askVoice') return [{ name: 'ask' }, target]
  // Today's shortcuts replace Planner's detail, keeping the calendar's
  // selected segment and dates underneath the to-do list.
  if (name === 'calendar' && root) {
    const first = (same ? path : saved)?.[0]
    const calendar: Route = first?.name === 'calendar' ? first : { name: 'calendar' }
    return target?.name === 'todos' ? [calendar, target] : [calendar]
  }
  if (name === 'today' && root && target?.name === 'todos') {
    const board = (same ? path : saved)?.[0]
    return [board?.name === 'today' ? board : { name: 'today' }, target]
  }
  if (name === 'apps' && (same || appFor(previous))) return [{ name: 'apps' }]
  if (!root && !same && saved?.length) return saved
  if (appFor(name))
    return appPath(target ?? page.make(name), path[0].name === 'apps' ? path[0] : undefined)
  if (!root && same && path[0].name === name && name !== 'home') return [path[0]]
  return [page.make(name)]
}
