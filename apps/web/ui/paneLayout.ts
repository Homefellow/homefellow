import { type Layout, type DeviceState } from './deviceContext'
import { detailPlacement } from './screenPlacement'
import { androidLayout, androidBrowser } from './browserLayout'
import type { PageStack } from './pageStack'
export type PaneSize = { layout: Layout; width: number; height: number; largeType: boolean }

export function paneLayout(
  { layout, width, height, largeType }: PaneSize,
  shared: boolean,
  stack: PageStack,
  pref: DeviceState['pref'],
) {
  const { route, sheet } = stack
  const mac = layout === 'mac',
    phone = layout === 'phone'
  const rail = mac || (!phone && width > height)
  const canFold = mac || (rail && !shared && width >= 1100)
  const foldKey = mac ? 'macFolded' : 'tabletFolded'
  const folded = !canFold || pref(foldKey, !mac)
  const android = androidLayout(layout)
  const androidFrame = androidBrowser && shared
  const pageWidth = width - (rail ? (folded ? 84 : 220) : 0)
  // WindowTier chooses an index width. PageLayout checks both panes
  // against the space left by the actual rail, including on a foldable.
  const indexWidth = width < 840 ? pageWidth / 2 : width < 1200 ? 360 : 412
  const wideFor = (name: string) => {
    if (
      layout === 'tablet' &&
      !shared &&
      !android &&
      ['lists', 'list', 'contacts', 'photos'].includes(name)
    )
      return true
    if (phone || largeType) return false
    if (!android) return width >= 760
    if (['settings', 'lists', 'list', 'photos', 'contacts', 'todos'].includes(name))
      return (
        (width >= 840 || !['photos', 'contacts', 'todos'].includes(name)) &&
        Math.min(indexWidth, pageWidth - indexWidth) >= 300
      )
    return width >= 760
  }
  const wide = wideFor(route.name)
  const tabletSettings = android && !phone && route.name === 'settings'

  const detail = detailPlacement({ android, layout, route, sheet, width, pageWidth, wide })
  const inspect = detail === 'inspector'
  return {
    mac,
    phone,
    rail,
    canFold,
    foldKey,
    folded,
    android,
    androidFrame,
    pageWidth,
    indexWidth,
    wideFor,
    wide,
    tabletSettings,
    detail,
    inspect,
    fullDetail: detail === 'pane',
  }
}
export type PaneLayout = ReturnType<typeof paneLayout>
