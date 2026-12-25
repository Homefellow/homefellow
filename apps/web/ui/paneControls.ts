import { isBuiltInApp } from './builtInApps'
import { useNavigationSwipe } from './swipe'
import { conversation } from './ask/controller'
import { keys } from './appAccess'
import React, { useEffect, useLayoutEffect } from 'react'
import { type DeviceState } from './deviceContext'
import { showsChatColumn, showsChatDrawer } from './screenPlacement'
import { isMacMenu, useDetailPopover } from './detailPopover'
import { pageActions } from './pageActions'
import type { PageStack } from './pageStack'
import type { PaneLayout } from './paneLayout'
import type { Feedback } from './deviceNotices'
import type { DeviceTabs } from './deviceTabs'
/** Back, swipe, focus and commands are local to the pane that owns the gesture. */
export function usePaneControls(
  d: DeviceState,
  stack: PageStack,
  pane: PaneLayout,
  tabs: DeviceTabs,
  { toast }: Feedback,
  openTab: ReturnType<typeof pageActions>['openTab'],
  undo: () => void,
  ownsShortcuts: boolean,
) {
  const {
    route,
    sheet,
    close,
    active,
    shared,
    show,
    back,
    pageKeys,
    filter,
    setFilter,
    go,
    layout,
    push,
    write,
  } = d
  const { paths, openers, dismiss, scrollPage } = stack
  const { mac, phone, inspect, android, androidFrame, canFold, detail } = pane
  const { destinations, main, foldNav, selected, apps, navigate } = tabs
  const drawer = showsChatDrawer(d)
  const chatColumn = route.name === 'ask' && showsChatColumn(d)
  useLayoutEffect(() => {
    if (chatColumn && sheet?.name === 'chats') close()
  }, [chatColumn, sheet])
  const openHistory = route.name === 'ask' && !chatColumn
  const gesture = useNavigationSwipe(
    !active || shared || mac
      ? undefined
      : drawer
        ? 'close'
        : sheet
          ? undefined
          : openHistory
            ? 'open'
            : (phone || !d.wide) &&
                paths.length > 1 &&
                !d.itemDraft &&
                [
                  'entity',
                  'comingUp',
                  'area',
                  'contacts',
                  'photos',
                  'list',
                  'lists',
                  'chores',
                  'todos',
                  'day',
                ].includes(route.name)
              ? 'back'
              : undefined,
    () => (openHistory && !drawer ? show('chats') : back()),
  )
  const popover =
    mac &&
    !inspect &&
    !!sheet &&
    (isMacMenu(sheet.name) ||
      ['event', 'todo', 'addList'].includes(sheet.name) ||
      (sheet.name === 'forecast' && !sheet.fromSettings))
  const anchorMenu =
    popover ||
    (!phone && sheet?.name === 'picker') ||
    (android && sheet?.name === 'create') ||
    sheet?.name === 'noteMenu' ||
    sheet?.name === 'factMenu' ||
    sheet?.name === 'addToPage'
  const detailHost = useDetailPopover(sheet && openers.current.get(sheet), anchorMenu, sheet)
  function escape() {
    if (sheet) return dismiss(android)
    if (pageKeys.get(route)?.('escape')) return
    if (androidFrame && paths.length === 1) {
      if (filter) return setFilter('')
      if (!['today', 'rest', 'night'].includes(route.name)) go('today')
      return
    }
    if (android) {
      // The visible controls also own the index selection when a wide
      // Photos or Address book window folds over to a compact screen.
      const local = scrollPage.current?.querySelector<HTMLButtonElement>(
        d.itemDraft ? '.editListRow button[aria-label="Cancel"]' : 'button.back.icon',
      )
      if (local && local.getClientRects().length && !local.closest('[inert]')) return local.click()
      if (paths.length === 1 && route.name !== 'today') return openTab('today', true)
    }
    back()
  }
  function keyboard(e: React.KeyboardEvent | KeyboardEvent) {
    if (e.defaultPrevented || ('nativeEvent' in e ? e.nativeEvent.isComposing : e.isComposing)) return
    if (e.key === 'Escape') {
      e.preventDefault()
      escape()
      return
    }
    if (
      (e.key === 'ArrowDown' || e.key === 'ArrowUp') &&
      d.wide &&
      !shared &&
      (!sheet || inspect) &&
      !e.altKey &&
      !e.shiftKey &&
      !e.metaKey &&
      !e.ctrlKey &&
      e.target instanceof HTMLElement
    ) {
      const origin = e.target.matches('[data-origin]')
        ? e.target
        : inspect && sheet && e.target.matches('.inspector .sheet')
          ? openers.current.get(sheet)
          : null
      const scroll = scrollPage.current
      if (origin && scroll?.contains(origin)) {
        const rows = Array.from(
          scroll.querySelectorAll<HTMLElement>('button[data-origin]:enabled'),
        ).filter((b) => b.getClientRects().length)
        const at = rows.indexOf(origin)
        const next = rows[at + (e.key === 'ArrowDown' ? 1 : -1)]
        if (at >= 0 && next) {
          e.preventDefault()
          next.focus({ preventScroll: true })
          next.scrollIntoView({ block: 'nearest', inline: 'nearest' })
          if (inspect || next.closest('.taskSplit')) next.click()
          return
        }
      }
    }
    if (!(e.ctrlKey || e.metaKey)) return
    const key = e.key.toLowerCase()
    const catchUp = key === 'r' && e.metaKey && !e.ctrlKey && !e.shiftKey && !e.altKey
    const fixed = shared ? destinations : [...main, ...keys]
    // A modal owns the keyboard. Let its editor handle Save and text editing,
    // and let Back consult its discard guard before removing anything.
    if (sheet && detail === 'sheet' && !drawer) {
      if (key === '[' && mac) {
        e.preventDefault()
        back()
        return
      }
      const stop = key === '.' && mac && !shared && sheet.name === 'askAbout'
      if (!stop && key !== 'z') {
        if (
          ['k', 'n', 'f', ','].includes(key) ||
          fixed[+key - 1] ||
          (e.shiftKey && key === 'e') ||
          ((e.shiftKey || e.altKey) && key === 't') ||
          catchUp
        )
          e.preventDefault()
        return
      }
    }
    if (
      (!sheet || (inspect && layout === 'tablet' && key === 'f')) &&
      !e.altKey &&
      !e.shiftKey &&
      (['f', '[', ']'].includes(key) || !(e.target as HTMLElement).matches('input,textarea,select')) &&
      pageKeys.get(route)?.(key)
    ) {
      e.preventDefault()
      return
    }
    if (key === 's' && e.ctrlKey && e.metaKey && canFold) foldNav()
    else if (e.shiftKey && key === 'e' && !shared) show('newEvent')
    else if (e.shiftKey && key === 't' && !shared) show('newTodo')
    else if (e.altKey && key === 't' && !shared) mac ? go('todos') : push('todos')
    else if (catchUp && !shared) write('sync', {}, 'Local copies synced')
    else if (
      key === '.' &&
      mac &&
      !shared &&
      (sheet?.name === 'askAbout' || (!sheet && route.name === 'ask'))
    ) {
      const chat = conversation(d)
      if (chat.controller && chat.current === chat.chat) chat.stop()
      else if (!chat.chat && !chat.anchor && chat.hub.working) chat.hub.stop()
      else return
    } else if (
      key === '[' &&
      mac &&
      (sheet || paths.length > 1 || ['entity', 'settings', 'todos'].includes(route.name))
    )
      back()
    else if (key === 'k' && !shared) {
      if (mac && route.name === 'today' && !sheet) show('askAbout', { fromToday: true })
      else openTab('ask')
    } else if (key === 'n' && !shared && route.name === 'ask') {
      conversation(d).newChat(d)
      if (drawer) close()
    } else if (key === 'n' && !shared)
      show(selected === 'home' ? 'add' : e.shiftKey ? 'newTodo' : 'newEvent')
    else if (key === 'f' && !shared) show('search')
    else if (key === ',' && !shared && route.name !== 'settings') push('settings')
    else if (
      +key &&
      fixed[+key - 1] &&
      (!isBuiltInApp(fixed[+key - 1]) || apps.some((app) => app === fixed[+key - 1]))
    )
      navigate(fixed[+key - 1])
    else if (key === 'z' && toast?.entry && !(e.target as HTMLElement).matches('input,textarea')) undo()
    else return
    e.preventDefault()
  }
  useEffect(() => {
    const shortcuts = (e: KeyboardEvent) => {
      if (e.target !== document.body && e.target !== document.documentElement) return
      // Pushing a page can remove its focused button. Keep keyboard commands
      // with the pane that opened it, even while focus is back on the body.
      if (active && ownsShortcuts) keyboard(e)
    }
    window.addEventListener('keydown', shortcuts)
    return () => window.removeEventListener('keydown', shortcuts)
  })
  return { drawer, gesture, popover, anchorMenu, detailHost, escape, keyboard }
}
