import { overlay, type Show } from './sheets'
import { isTab, page, type Page as PageRoute, type NavigatePage } from './destinations'
import { appFor, switchTab, tabFor } from './navigation'
import { conversation } from './ask/controller'
import { isMacMenu } from './detailPopover'
import type { DeviceReading } from './deviceReading'
import type { PageStack } from './pageStack'
import type { PaneLayout } from './paneLayout'
import type { Feedback } from './deviceNotices'
/** All routes go through the checked page and overlay constructors. */
export function pageActions(d: DeviceReading, stack: PageStack, layout: PaneLayout, { say }: Feedback) {
  const { shared } = d
  const {
    sheets,
    dismiss,
    paths,
    nav,
    route,
    setFilter,
    parked,
    modal,
    clicked,
    dayOpener,
    scrollPage,
    previousScroll,
    sheet,
    openers,
    lastApp,
  } = stack
  const { mac, android, wide, tabletSettings, inspect } = layout
  const apps = d.appAccess.available
  const back = () =>
    sheets.length
      ? dismiss()
      : paths.at(-1)?.name === 'askVoice' && paths.at(-1)?.direct
        ? go('ask')
        : (say(undefined),
          nav((items) =>
            android && wide && items[0]?.name === 'apps' && appFor(route.name)
              ? [items[0]]
              : items.length > 1
                ? items.slice(0, -1)
                : [{ name: items[0].name === 'entity' ? 'home' : 'today' }],
          ))
  const go: NavigatePage = (name: string, args?: object) => {
    const app = appFor(name)
    if (app && !apps.includes(app)) return
    if (!shared && app) return openTab(app, true, page.make(name, args))
    // A new place on the wall shows everyone. Opening a day is a push
    // within the same place, so the selected face survives Back.
    if (shared) setFilter('')
    const target = [page.make(name, args)]
    if (!shared) parked.delete(tabFor(target))
    nav(target)
    modal([])
  }
  const push: NavigatePage = (name: string, args?: object) => {
    const target = page.make(name, args)
    if (!shared && name === 'todos' && !mac) {
      // Android opens this subpage inside the current board or planner.
      // Other links (for example, an Ask result) enter it through Today.
      const planner = !android || tabFor(paths) === 'calendar'
      if (planner || route.name !== 'today')
        return openTab(planner ? 'calendar' : 'today', true, page.make(name, { ...args, planner }))
    }
    const app = appFor(name)
    if (app && !apps.includes(app)) return
    if (!shared && app && app !== tabFor(paths)) return openTab(app, true, page.make(name, args))
    if (!shared && name === 'calendar') return openTab(name)
    if (shared && name === 'day') {
      const source = clicked.current ?? document.activeElement
      dayOpener.current = source instanceof HTMLButtonElement ? source : null
    }
    // A scroll event can still be queued when a user immediately opens a row.
    // Record the actual position before React detaches the old scroll container.
    if (scrollPage.current) previousScroll.set(route, scrollPage.current.scrollTop)
    nav((items) => {
      if (target.name === 'entity') {
        const at = items.findIndex((p) => p.name === 'entity' && p.id === target.id)
        if (at >= 0) return items.slice(0, at + 1)
      }
      return [...items, target]
    })
    modal([])
  }
  const show: Show = (name: string, args?: object) => {
    if (sheets.length === 0) say(undefined)
    const route = overlay.make(name, args)
    // Replace a picker with its editor. Preserve the button that
    // opened the picker so it regains focus after the edit.
    if (
      sheet &&
      ([
        'addToPage',
        'factMenu',
        'newFact',
        'dayAdd',
        'todoMenu',
        'choreMenu',
        'rewardMenu',
        'plusChore',
        'eventMenu',
        'bookMenu',
        'contactMenu',
        'collectionMenu',
      ].includes(sheet.name) ||
        sheet.name === 'airFilter' ||
        (sheet.name === 'entityMore' && name === 'newEvent') ||
        (sheet.name === 'moreQuestions' && name === 'add') ||
        (sheet.name === 'add' && ['airFilter', 'fact'].includes(name)) ||
        (mac && isMacMenu(sheet.name)))
    ) {
      const origin = openers.current.get(sheet)
      if (origin) openers.current.set(route, origin)
      modal((items) => [...items.slice(0, -1), route])
      return
    }
    const source = clicked.current ?? document.activeElement
    if (source instanceof HTMLElement) openers.current.set(route, source)
    // Picking another row in the list replaces its inspector. A link
    // followed from inside an inspector keeps a way back to the parent.
    const replace =
      inspect &&
      source instanceof Element &&
      scrollPage.current?.contains(source) &&
      ['event', 'todo', 'askAbout'].includes(name)
    modal((items) => (replace ? [route] : [...items, route]))
  }
  const openTab = (requested: string, root = false, target?: PageRoute): void => {
    if (!isTab(requested)) throw Error('Unknown tab.')
    if (shared) return go(requested)
    const previous = tabFor(paths)
    const name =
      requested === 'apps' &&
      previous !== 'apps' &&
      !appFor(previous) &&
      !root &&
      lastApp.current &&
      apps.includes(lastApp.current)
        ? lastApp.current
        : requested
    if (!isTab(name)) throw Error('Unknown tab.')
    const owner = appFor(name)
    if (owner && !apps.includes(owner)) return
    if (target && appFor(target.name) && appFor(target.name) !== owner) return
    const same = previous === name
    if (name === 'ask') {
      const talk = conversation(d)
      if (!same) talk.context = { page: route.name, id: route.id, date: route.date }
      if (talk.unread || talk.controller || talk.queued) {
        const target = talk.current || talk.unread
        if (target && talk.chat !== target) talk.select(target)
        root = true
      }
    }
    if (scrollPage.current) previousScroll.set(route, scrollPage.current.scrollTop)
    // Settings on an Android tablet keeps the dock/rail. Leave the
    // underlying destination intact when parking it for another tab.
    const stack = tabletSettings && paths.length > 1 ? paths.slice(0, -1) : paths
    const next = switchTab(parked, stack, name, root, target)
    if (same) {
      previousScroll.delete(next[0])
      if (next[0] === route && scrollPage.current) scrollPage.current.scrollTop = 0
    }
    nav(next)
    modal([])
  }

  return { apps, back, go, push, show, openTab }
}
