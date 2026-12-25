import type { DeviceState } from './deviceContext'

// An Android tablet opens an item over the board when there's no room
// beside it. A pushed Day still uses a dialog, as on a phone.
export function detailPlacement(
  d: Pick<DeviceState, 'layout' | 'sheet' | 'android' | 'route' | 'width' | 'wide' | 'pageWidth'>,
) {
  if (d.sheet?.name === 'askAbout' && d.sheet.fromToday) return 'sheet'
  if (d.android) {
    if (!['event', 'todo'].includes(d.sheet?.name || '') || d.layout !== 'tablet') return 'sheet'
    if (d.route.name === 'day') return 'sheet'
    const planner = ['calendar', 'month', 'week'].includes(d.route.name)
    if (d.wide && d.width >= 840 && (!planner || d.pageWidth >= 920)) return 'inspector'
    return planner || d.route.name === 'today' ? 'pane' : 'sheet'
  }
  return d.wide &&
    (d.layout !== 'mac' || d.width >= 1200) &&
    ['event', 'todo', 'askAbout'].includes(d.sheet?.name || '')
    ? 'inspector'
    : 'sheet'
}

export function showsInspector(d: DeviceState) {
  return detailPlacement(d) === 'inspector'
}

export function showsChatColumn(d: DeviceState) {
  if (d.android) return d.layout === 'tablet' && d.width >= 840 && !d.largeType
  return d.layout === 'mac' ? d.wide : d.layout === 'tablet' && d.width >= 1100
}

export function showsChatDrawer(d: DeviceState) {
  return d.layout !== 'mac' && d.route.name === 'ask' && d.sheet?.name === 'chats' && !showsChatColumn(d)
}
