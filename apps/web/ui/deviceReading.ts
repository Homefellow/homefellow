import { installedApps } from './appAccess'
import type { Read } from './contracts'
import { providerDirectory } from './providers'
import { screenFamily } from './frameDisplay'
import { useState, useEffect } from 'react'
import { type Entity } from './deviceContext'
import { type Household } from './store'

/** Current permitted projections. Each mounted device has its own local wall clock. */
export function useDeviceReading(home: Household, index: number) {
  const read: Read = (op, ...input) => home.read(index, op, ...input)
  const status = read('status')
  const waiting = (home.paused || !!home.syncError) && status.unsent > 0
  const [offline, notify] = useState(false)
  useEffect(() => {
    if (!waiting) {
      notify(false)
      return
    }
    const id = setTimeout(() => notify(true), 30000)
    return () => clearTimeout(id)
  }, [waiting])
  const household = home.display(index)
  const settings = read('device_settings').settings
  const shared = status.role === 'shared' || settings.family_screen
  const appAccess = installedApps(household, shared, status.role === 'grown_up')
  const lists = read('home_lists').lists
  const groups = {
    ...lists,
    providers: lists.providers.length
      ? providerDirectory(
          lists.providers,
          read('choices', { table: 'provider', column: 'does' }).choices,
        )
      : lists.providers,
  }
  const [wall, tick] = useState(() => home.now(household.time_zone))
  const today = wall.slice(0, 10)
  const family: Entity[] = shared
    ? screenFamily(groups, appAccess.has('chores') ? read('chores', { on: today }).chores.children : [])
    : [...groups.people]
        .sort(
          (a, b) =>
            +(a.kind === 'child') - +(b.kind === 'child') ||
            (a.id === status.person ? -1 : b.id === status.person ? 1 : 0),
        )
        .concat(groups.animals)
  const entities: Entity[] = [
    ...family,
    ...groups.vehicles,
    ...groups.appliances,
    ...groups.providers,
    ...groups.gone,
  ]
  const entity = (id: string | null | undefined) => entities.find((p) => p.id === id)
  const me = entity(status.person)
  useEffect(() => {
    const now = () => tick(home.now(household.time_zone))
    now()
    const i = setInterval(now, 15000)
    document.addEventListener('visibilitychange', now)
    return () => {
      clearInterval(i)
      document.removeEventListener('visibilitychange', now)
    }
  }, [home, household.time_zone])
  return {
    home,
    index,
    read,
    status,
    household,
    appAccess,
    settings,
    shared,
    groups,
    wall,
    today,
    family,
    entities,
    entity,
    me,
    offline,
    waiting,
  }
}
export type DeviceReading = ReturnType<typeof useDeviceReading>
