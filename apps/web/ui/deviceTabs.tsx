import { itemsToGet } from './listTerms'
import { PhoneMark } from './phoneTabs'
import { personalPlaces } from './navigation'
import { conversation, useAskActivity } from './ask/controller'
import { shortcutOrder } from './appAccess'
import { type DeviceState } from './deviceContext'
import { places, frameIcon } from './places'
import { pageActions } from './pageActions'
import type { PageStack } from './pageStack'
import type { PaneLayout } from './paneLayout'
export function useDeviceTabs(
  d: DeviceState,
  stack: PageStack,
  pane: PaneLayout,
  { apps, openTab }: ReturnType<typeof pageActions>,
  currentPlace: string,
  height: number,
) {
  const { setPref, shared, width, route, sheet, push, show, read, layout } = d
  const { foldKey, folded, androidFrame, rail, tabletSettings, phone } = pane
  const { paths } = stack
  const favorites = shortcutOrder(d)
  const foldNav = () => setPref(foldKey, !folded)
  // Family Screen only gets its permitted destinations. Personal rails and
  // docks keep the same five places even if every optional app is off.
  const main = shared ? ['today', 'week', 'month'] : personalPlaces
  const capacity = androidFrame
    ? rail
      ? Math.floor((height - 67) / 79)
      : Math.floor((width - 12) / 86)
    : rail
      ? Math.floor((height - 48) / 79)
      : Math.floor((width - 16) / 90)
  const expanded = !folded
  const slots = Math.max(1, capacity - (apps.length || main.length > capacity ? 1 : 0))
  const primary = shared ? main.slice(0, slots) : main
  const extra = main.slice(primary.length)
  const pinned = shared ? favorites.slice(0, Math.min(2, Math.max(0, slots - main.length))) : []
  const destinations = shared
    ? [...primary, ...pinned, ...(apps.length || extra.length ? ['apps'] : [])]
    : main
  const actual = tabletSettings
    ? 'settings'
    : shared && ['calendar', 'week', 'month'].includes(route.name)
      ? route.mode || route.name
      : shared && route.name === 'day'
        ? paths[0].name
        : currentPlace
  const selected =
    (shared && !androidFrame && sheet?.name === 'picker') ||
    (!expanded && !destinations.includes(actual) && actual !== 'settings')
      ? 'apps'
      : actual
  const navigate = (name: string) => {
    if (name === 'settings') {
      if (!tabletSettings) push('settings')
    } else if (name === 'apps' && shared) show('picker')
    else openTab(name)
  }
  const askActivity = useAskActivity(conversation(d))
  const tab = (name: string) => {
    const [label, defaultIcon] = places[name]
    const Icon = androidFrame ? frameIcon(name) : defaultIcon
    const count =
      name === 'lists' && !phone && !shared ? read('lists').lists.reduce((n, l) => n + l.to_get, 0) : 0
    return (
      <button
        key={name}
        title={label}
        data-place={name}
        data-activity={(name === 'ask' && !shared && askActivity) || undefined}
        aria-description={
          name === 'ask' && !shared && askActivity
            ? askActivity === 'working'
              ? 'Working on your question'
              : 'Reply ready'
            : undefined
        }
        aria-current={name === selected ? 'page' : undefined}
        onClick={() => navigate(name)}
      >
        {(phone && !d.android) ||
        (d.android && (name === 'ask' || (name === selected && main.includes(name)))) ? (
          <PhoneMark name={name} />
        ) : (
          <Icon />
        )}
        <span>{layout === 'tablet' && name === 'contacts' && !expanded ? 'Contacts' : label}</span>
        {count > 0 && (
          <span className="badge">
            <span aria-hidden>{count}</span>
            <span className="srOnly">{itemsToGet(count)}</span>
          </span>
        )}
      </button>
    )
  }
  return {
    apps,
    main,
    favorites,
    foldNav,
    expanded,
    extra,
    destinations,
    actual,
    selected,
    navigate,
    tab,
  }
}
export type DeviceTabs = ReturnType<typeof useDeviceTabs>
