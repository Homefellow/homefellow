import { appKeys, isBuiltInApp, type BuiltInApp } from './builtInApps'
import type { Tab } from './destinations'
import type { DeviceState } from './deviceContext'

/** The installed views. A browser build can leave a destination unsupported.
 * The role of the current copy comes from Rust with the household. */
export const keys = ['lists', 'chores', 'contacts', 'photos'] as const satisfies readonly (BuiltInApp &
  Tab)[]
const boards = ['chores', 'lists'] as const satisfies readonly (BuiltInApp & Tab)[]

type Access = {
  apps: Record<string, boolean>
  app_access: Record<string, string>
  can_manage_apps: boolean
}

export function resolveApps<K extends string>(
  catalog: readonly K[],
  installed: readonly K[],
  source: Access,
  screen: boolean,
  adult: boolean,
) {
  const supported = installed.filter((key) => catalog.includes(key))
  const surface = screen ? 'board' : 'personal'
  const permitted = supported.filter((key) => source.app_access[key] === surface)
  const manage = adult && !screen && source.can_manage_apps === true
  const available = permitted.filter((key) => source.apps[key] === true)
  const discoverable = manage ? permitted.filter((key) => source.apps[key] === false) : []
  return { supported, permitted, available, manage, discoverable }
}

export function installedApps(source: Access, shared: boolean, adult: boolean) {
  const apps = resolveApps(appKeys, shared ? boards : keys, source, shared, adult)
  return {
    ...apps,
    // A slideshow reads frame picks. It does not register a Photos editor.
    frames: shared && source.app_access.photos === 'frame' && source.apps.photos === true,
    has: (app: BuiltInApp) => apps.available.includes(app),
    settings: Object.keys(source.apps)
      .filter(isBuiltInApp)
      .filter((k) => apps.permitted.includes(k)),
  }
}
export type InstalledApps = ReturnType<typeof installedApps>

export function shortcutOrder(d: DeviceState) {
  const apps = d.appAccess.available
  if (d.shared) return apps
  const pins = d
    .pref<string[]>('pins', [])
    .filter(isBuiltInApp)
    .filter((key) => apps.includes(key))
  return [...new Set([...pins, ...apps])]
}
