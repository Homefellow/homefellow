import type { AreaGuide } from './contracts/areas'
import type { InstalledApps } from './appAccess'
import type { Read, Write, Reply } from './contracts'
import type { Layer, Show } from './sheets'
import type { Page, NavigatePage, Tab } from './destinations'
import type { useKeepAwake } from './keepAwake'
import type { useTabletPhotos } from './tabletPhotos'
import { createContext, useContext, type ReactNode } from 'react'
import type { Household } from './store'

export type Layout = 'phone' | 'tablet' | 'mac' | 'frame'
export const personalDevices: [string, string][] = [
  ['phone', 'Phone'],
  ['tablet', 'Tablet'],
  ['computer', 'Computer'],
]
export function deviceKind(layout: Layout) {
  return layout === 'mac' ? 'computer' : layout === 'phone' ? 'phone' : 'tablet'
}

export type Entity = Reply<'home_lists'>['lists']['people'][number]
export type EntityGroups = Record<
  'people' | 'animals' | 'vehicles' | 'appliances' | 'providers' | 'gone',
  Entity[]
>
export type Route = Page | Layer
export type ItemDraft = { list: string; id: string; original: string; text: string }
export type AddedItem = { id: string; day: string } | { id: string; day?: string; todo: true }
export type DateTask = { title: string; day: string; about: string }
export type DeviceState = {
  active: boolean
  canOpenMenu: boolean
  notice?: ReactNode
  serviceFeedback?: ReactNode
  savedVisit: (message: string, entry: string) => void
  syncNote?: ReactNode
  pageKeys: WeakMap<Route, (key: string) => boolean>
  dismissals: WeakMap<Route, (back?: boolean) => void>
  embedded?: boolean
  home: Household
  recentChores: Map<string, number>
  index: number
  layout: Layout
  android: boolean
  androidFrame: boolean
  pageWidth: number
  largeType: boolean
  width: number
  wide: boolean
  shared: boolean
  tabletPhotos: ReturnType<typeof useTabletPhotos>
  awake: ReturnType<typeof useKeepAwake>
  touched: () => void
  adult: boolean
  me?: Entity
  status: Reply<'status'>
  appAccess: InstalledApps
  household: ReturnType<Household['display']>
  settings: Reply<'device_settings'>['settings']
  groups: EntityGroups & { vehicles_list: 'unknown' | 'none' | 'complete'; guide?: AreaGuide }
  family: Entity[]
  entities: Entity[]
  entity: (id: string | null | undefined) => Entity | undefined
  today: string
  wall: string
  read: Read
  write: Write
  finish: () => void
  route: Page
  itemDraft?: ItemDraft | null
  editItem: (draft: ItemDraft | null) => void
  listActivity: (list: string, message: string, entry?: string) => void
  recentItem?: { list: string; message: string; undo?: () => void }
  sheet?: Layer
  picker?: { extra: string[]; selection: string }
  go: NavigatePage
  openTab: (name: Tab, root?: boolean, target?: Page) => void
  push: NavigatePage
  show: Show
  back: () => void
  close: () => void
  added?: AddedItem
  arrived?: ReadonlySet<string>
  alert: (message: string, entry?: string | string[], added?: AddedItem, task?: DateTask) => void
  savedInArea: (message: string, id: string, entry?: string | string[]) => void
  clearNotice: () => void
  filter: string
  setFilter: (id: string) => void
  pref: <T>(key: string, fallback: T) => T
  setPref: (key: string, value: unknown) => void
  exit: () => void
  reset: () => void
  resetLocal?: (only: boolean) => void
  switchDevice: (i: number) => void
}
export const Current = createContext<DeviceState>(null!)
export const useDevice = () => useContext(Current)
