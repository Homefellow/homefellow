import { useState, useSyncExternalStore, useLayoutEffect } from 'react'
import { load, save } from './store'
import { type Layout, useDevice, type Route } from './deviceContext'

// Bind a command to this route and this device. A hidden pane or a
// covered editor cannot inadvertently receive another pane’s shortcut.
export function useMacCommands(run: (key: string) => boolean) {
  usePageCommands('mac', run)
}
export function usePageCommands(target: Layout | null, run: (key: string) => boolean) {
  const { pageKeys, route, layout } = useDevice()
  useLayoutEffect(() => {
    if (layout !== target) return
    pageKeys.set(route, run)
    return () => {
      if (pageKeys.get(route) === run) pageKeys.delete(route)
    }
  }, [layout, target, pageKeys, route, run])
}
// A pushed day should return to the same month. Transient view state
// belongs to that route on that device, never to the URL or the household.
// Both a sheet and its underlying page may be mounted and editing the same
// filter. Subscribe by field so the other controls don't need to re-render.
function routeField<T>(value: T) {
  const listeners = new Set<() => void>()
  return {
    get: () => value,
    subscribe(notify: () => void) {
      listeners.add(notify)
      return () => {
        listeners.delete(notify)
      }
    },
    set(next: T) {
      if (Object.is(value, next)) return
      value = next
      for (const notify of listeners) notify()
    },
  }
}
const pageState = new WeakMap<Route, Map<string, unknown>>()
export function usePageState<T>(key: string, initial: T) {
  const { route } = useDevice()
  let state = pageState.get(route)
  if (!state) {
    state = new Map()
    pageState.set(route, state)
  }
  let field = state.get(key) as ReturnType<typeof routeField<T>> | undefined
  if (!field) {
    field = routeField(initial)
    state.set(key, field)
  }
  return [useSyncExternalStore(field.subscribe, field.get), field.set] as const
}
export function useStored<T>(key: string, initial: T) {
  const [v, set] = useState(() => load(key, initial))
  return [
    v,
    (value: T) => {
      save(key, value)
      set(value)
    },
  ] as const
}
