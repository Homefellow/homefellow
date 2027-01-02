import { FrameMeter } from './testing'
import { AndroidBack } from './androidBack'
import { useKeepAwake } from './keepAwake'
import { useTabletPhotos } from './tabletPhotos'
import { PullToRefresh } from './swipe'
import { receiveFiles } from './handoff'
import { isNight, useRest } from './frameDisplay'
import React, { useEffect, useRef } from 'react'
import { PanelLeft, SlidersHorizontal } from 'lucide-react'
import { Current, type Layout, type DeviceState } from './deviceContext'
import { Face } from './faces'
import { IconButton } from './toolbar'
import { scenario, type Household } from './store'
import { useArrivals } from './arrivals'
import { Page } from './pages'
import { Overlay } from './overlay'
import { isMacMenu } from './detailPopover'
import { useDeviceReading } from './deviceReading'
import { deviceWriter } from './deviceSave'
import { useDevicePreferences } from './devicePreferences'
import {
  useFeedback,
  undoNotice,
  useDeviceAnnouncements,
  useScreenGuide,
  useNotice,
  pageFeedback,
} from './deviceNotices'
import { usePageStack, type PageStack } from './pageStack'
import { paneLayout, type PaneLayout } from './paneLayout'
import { pageActions } from './pageActions'
import { useRouteAccess } from './routeAccess'
import { useDeviceTabs } from './deviceTabs'
import { usePaneControls } from './paneControls'
// The shell supplies the initial navigation request. A device can route
// or reject it without importing a tour, seed or capture controller.
export type DeviceEntry = {
  number: number
  scene: string
  open(
    d: DeviceState,
    stack: PageStack,
    pane: PaneLayout,
    prefs: React.RefObject<Record<string, unknown>>,
  ): void
}
export function Device({
  ownsShortcuts,
  largeType,
  active,
  home,
  index,
  layout,
  width,
  height,
  jump,
  exit,
  reset,
  resetLocal,
  switchDevice,
}: {
  ownsShortcuts: boolean
  largeType: boolean
  active: boolean
  home: Household
  index: number
  layout: Layout
  width: number
  height: number
  revision: number
  jump: DeviceEntry | null
  exit: () => void
  reset: () => void
  resetLocal: (i: number, id: string, only: boolean) => void
  switchDevice: (i: number) => void
}) {
  const reading = useDeviceReading(home, index)
  const {
    read,
    status,
    household,
    settings,

    shared,
    groups,
    wall,
    today,
    family,
    entities,
    entity,
    me,
  } = reading
  const recentChores = useRef(new Map<string, number>()).current
  const feedback = useFeedback(reading)
  const { toast, alert } = feedback
  const { prefs, pref, setPref } = useDevicePreferences(home, status.device)
  const stack = usePageStack(shared, active, jump?.scene === 'ask' ? jump.number : undefined, toast)
  const {
    filter,
    setFilter,
    paths,
    sheets,
    modal,
    clicked,
    close,
    dismiss,
    pageKeys,
    dismissals,
    route,
    sheet,
    behindDay,
    board,
    scrollPage,
    previousScroll,
    reveal,
    itemDraft,
    editItem,
  } = stack
  const pane = paneLayout({ layout, width, height, largeType }, shared, stack, pref)
  const {
    mac,
    phone,
    rail,
    canFold,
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
    fullDetail,
  } = pane
  const actions = pageActions(reading, stack, pane, feedback)
  const { apps, back, go, push, show, openTab } = actions
  const write = deviceWriter(reading, alert)
  const awake = useKeepAwake(active && shared)
  const tabletPhotos = useTabletPhotos(home, index, active && shared && route.name !== 'night')
  const notices = pageFeedback(reading, route, sheet, feedback, undo)
  const { serviceFeedback } = notices
  const d: DeviceState = {
    tabletPhotos,
    ...notices,
    itemDraft,
    editItem,
    awake,
    touched: () => resetRest(),
    pageKeys,
    added: reveal,
    arrived: useArrivals(
      home,
      index,
      active && !shared && ['today', 'todos', 'calendar', 'day', 'week', 'month'].includes(route.name),
      today,
      toast?.added?.id,
    ),
    active,
    canOpenMenu: active && !sheet,
    dismissals,

    finish: () => modal([]),
    home,
    recentChores,
    index,
    layout,
    android,
    androidFrame,
    pageWidth,
    width,
    largeType,
    wide,
    shared,
    appAccess: reading.appAccess,
    adult: !shared && status.role === 'grown_up',
    me,
    status,
    household,
    settings,
    groups,
    family,
    entities,
    entity,
    today,
    wall: shared && (route.dim || (route.name === 'night' && route.example)) ? today + 'T22:13' : wall,
    read,
    write,
    route,
    sheet,
    go,
    openTab,
    push,
    show,
    back,
    close,
    alert,

    filter,
    setFilter,
    pref,
    setPref,
    exit,
    reset,
    resetLocal:
      mac && active && !scenario && !shared && home.slot === 'new' && pref('testing.unlocked', false)
        ? (only) => void resetLocal(index, status.device, only)
        : undefined,
    switchDevice,
  }
  useEffect(() => jump?.open(d, stack, pane, prefs), [jump?.number])
  const waitingForReminderChoice = useDeviceAnnouncements(d, feedback)
  useScreenGuide(d, jump?.scene)
  const resetRest = useRest(d)
  const { unavailable, blockedEvent, currentPlace } = useRouteAccess(d, stack, apps, feedback)
  const dim = shared && (isNight(wall, settings) || route.dim)
  const tabs = useDeviceTabs(d, stack, pane, actions, currentPlace, height)
  const { favorites, foldNav, navigate, expanded, destinations, tab, extra, actual } = tabs
  const { escape, gesture, keyboard, drawer, anchorMenu, detailHost, popover } = usePaneControls(
    d,
    stack,
    pane,
    tabs,
    feedback,
    openTab,
    undo,
    ownsShortcuts,
  )
  function undo() {
    undoNotice(d, feedback)
  }
  const { reminders, inlineNotice, notice } = useNotice(d, feedback, undo, {
    blocked: !!unavailable || !!jump?.scene,
    behindDay,
    waitingForReminderChoice,
    wideFor,
  })
  return (
    <Current.Provider value={d}>
      {(android || (androidFrame && !['rest', 'night'].includes(route.name))) &&
        ownsShortcuts &&
        !unavailable && (
          <AndroidBack
            nested={
              paths.length > 1 ||
              (androidFrame
                ? !!filter || route.name !== 'today'
                : route.name !== 'today' && route.jump !== 0)
            }
            back={escape}
          />
        )}
      {reminders.system}
      <div
        ref={gesture}
        style={android ? ({ '--index-width': indexWidth + 'px' } as React.CSSProperties) : undefined}
        onClickCapture={(e) => {
          // WebKit doesn't focus a tapped button. Keep its identity through
          // bubbling, even when the browser runs microtasks between listeners.
          const source =
            e.target instanceof Element ? e.target.closest<HTMLElement>('button,[role="button"]') : null
          clicked.current = source
          setTimeout(() => {
            if (clicked.current === source) clicked.current = null
          }, 0)
        }}
        onClick={() => {
          clicked.current = null
        }}
        onDragOver={(e) => {
          if (e.dataTransfer.types.includes('Files')) e.preventDefault()
        }}
        onDrop={(e) => receiveFiles(e, d)}
        onPaste={(e) => receiveFiles(e, d)}
        className={
          'device ' +
          (rail ? 'side' : 'bottom') +
          (folded ? ' folded' : '') +
          (inspect ? ' inspecting' : '') +
          (dim ? ' dimmed' : '')
        }
        onKeyDown={(e) => {
          resetRest()
          keyboard(e)
        }}
        onWheel={resetRest}
        onTouchStart={resetRest}
        tabIndex={-1}
        onPointerDown={(e) => {
          resetRest()
          if (!e.currentTarget.contains(document.activeElement))
            e.currentTarget.focus({ preventScroll: true })
        }}
      >
        {!unavailable && active && !shared && pref('testing.frameMeter', false) && <FrameMeter />}
        {unavailable ? null : ['rest', 'night'].includes(route.name) ? (
          <Page />
        ) : (
          <>
            {(route.name !== 'settings' || tabletSettings) && (
              <nav
                inert={!!behindDay || (!!sheet && detail === 'sheet' && !drawer)}
                aria-hidden={behindDay ? true : undefined}
                className={rail ? 'rail' : 'dock'}
                aria-label="Main"
              >
                {mac && (
                  <>
                    <div className="sideTop">
                      <button onClick={() => push('settings')}>
                        <Face who={me} size={34} />
                        <span>
                          <strong>{household.name}</strong>
                          <small>{me?.name}</small>
                        </span>
                      </button>
                      {!folded && (
                        <IconButton icon={PanelLeft} label="Toggle sidebar" onClick={foldNav} />
                      )}
                    </div>
                    <small>Family</small>
                  </>
                )}
                {rail && !mac && !shared && (
                  <button
                    className="household"
                    aria-label={household.name || 'Household'}
                    title="Opens Settings"
                    onClick={() => navigate('settings')}
                  >
                    <span />
                    {expanded && (
                      <div>
                        <strong>{household.name}</strong>
                        <small>
                          {me?.name || 'You'}, on this {d.android ? 'tablet' : 'iPad'}
                        </small>
                        {home.catchingUp ? (
                          <small>Catching up…</small>
                        ) : (
                          reading.offline && reading.waiting && <small>Sync paused</small>
                        )}
                      </div>
                    )}
                  </button>
                )}
                {destinations.map(tab)}
                {shared && status.role !== 'shared' && (
                  <button
                    onClick={() => {
                      if (
                        write(
                          'set_device_settings',
                          { device: status.device, change: { family_screen: false } },
                          false,
                        )
                      )
                        go('today')
                    }}
                  >
                    <PanelLeft />
                    <span>Back to the app</span>
                  </button>
                )}
                {expanded &&
                  apps.length > 0 &&
                  (mac ? (
                    <>
                      <div className="line appHeading">
                        <small>Household apps</small>
                        {apps.length > 1 && (
                          <IconButton
                            icon={SlidersHorizontal}
                            label="Edit shortcuts"
                            onClick={() => show('picker', { edit: true })}
                          />
                        )}
                      </div>
                      {favorites.map(tab)}
                    </>
                  ) : (
                    <>
                      <div className="railDivider" />
                      <div className="tabletApps">{favorites.map(tab)}</div>
                    </>
                  ))}
                {rail && <div className="grow" />}
                {mac && folded && (
                  <IconButton icon={PanelLeft} label="Toggle sidebar" onClick={foldNav} />
                )}
                {!shared && !phone && canFold && !mac && (
                  <IconButton
                    icon={PanelLeft}
                    label={folded ? 'Expand sidebar' : 'Collapse sidebar'}
                    onClick={foldNav}
                  />
                )}
                {!shared && !phone && tab('settings')}
              </nav>
            )}
            <div
              className="content"
              aria-hidden={behindDay ? true : undefined}
              inert={!!behindDay || (!!sheet && !inspect)}
            >
              <div
                className="scroll"
                ref={behindDay ? undefined : scrollPage}
                onScroll={(e) => previousScroll.set(board, e.currentTarget.scrollTop)}
                key={
                  // Zero is the initial link, distinct from the momentary
                  // Today displayed before the preset resolves. A list
                  // selection replaces only the Mac detail. Keep the
                  // directory mounted for keyboard focus and scroll position.
                  mac && (board.name === 'lists' || board.name === 'list')
                    ? 'macLists' + (board.jump ?? '')
                    : board.name +
                      board.id +
                      (board.library ? 'library' : '') +
                      (board.mode || '') +
                      (board.jump ?? '') +
                      (board.date || '')
                }
              >
                {route.name === 'home' && d.syncNote}
                <Current.Provider
                  value={
                    behindDay
                      ? { ...d, route: board, active: false, sheet: undefined, canOpenMenu: false }
                      : d
                  }
                >
                  <Page />
                </Current.Provider>
              </div>
              {active &&
                !shared &&
                !mac &&
                !behindDay &&
                !sheet &&
                !home.error &&
                ['lists', 'list', 'chores', 'contacts', 'photos', 'todos'].includes(route.name) && (
                  <PullToRefresh
                    page={scrollPage}
                    route={route}
                    refresh={() => write('sync', {}, 'Local copies synced')}
                  />
                )}
              {!sheet && inlineNotice && !serviceFeedback && notice}
            </div>
            {behindDay && (
              <div
                className="sharedDayLayer"
                role="region"
                aria-label="Day"
                tabIndex={-1}
                ref={scrollPage}
                inert={!!sheet && !inspect}
                onClick={(e) => {
                  if (e.target === e.currentTarget) back()
                }}
              >
                <Page />
              </div>
            )}
            {!unavailable &&
              !blockedEvent &&
              sheets.map((layer, i) => (
                <Current.Provider
                  value={{
                    ...d,
                    sheet: layer,
                    picker: layer.name === 'picker' ? { extra, selection: actual } : undefined,
                    active: d.active && layer === sheet,
                    canOpenMenu: d.active && layer === sheet,
                    notice: layer === sheet ? notice : undefined,
                  }}
                  key={layer.name + i + (route.jump ?? '') + (layer.id || '')}
                >
                  <div
                    ref={anchorMenu && layer === sheet ? detailHost : undefined}
                    data-detail={layer.name}
                    className={
                      inspect
                        ? 'inspector'
                        : fullDetail
                          ? 'overlay fullDetail'
                          : popover
                            ? 'overlay detailPopover' + (isMacMenu(layer.name) ? ' quickMenu' : '')
                            : [
                                  'create',
                                  'dayMenu',
                                  'dayAdd',
                                  'noteMenu',
                                  'factMenu',
                                  'addToPage',
                                ].includes(layer.name)
                              ? 'overlay quickMenu'
                              : layer.name === 'itemMenu'
                                ? 'overlay quickMenu itemMenu'
                                : layer.name === 'picker'
                                  ? 'overlay picker'
                                  : layer.name === 'chats'
                                    ? 'overlay drawer' + (drawer ? ' overChat' : '')
                                    : 'overlay'
                    }
                    style={layer !== sheet ? { display: 'none' } : undefined}
                    inert={layer !== sheet}
                    onClick={(e) => {
                      if (!fullDetail && e.target === e.currentTarget) dismiss()
                    }}
                  >
                    <Overlay />
                  </div>
                </Current.Provider>
              ))}
            {!sheet && !inlineNotice && !serviceFeedback && notice}
          </>
        )}
      </div>
    </Current.Provider>
  )
}
