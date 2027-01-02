import type { BuiltInApp } from './builtInApps'
import { type Layer } from './sheets'
import { type Page as PageRoute } from './destinations'
import { useState, useEffect, useRef, useLayoutEffect } from 'react'
import { type ItemDraft, type Route, type DeviceState } from './deviceContext'
import type { Feedback } from './deviceNotices'
/** History, draft ownership and focus targets live as long as one device projection. */
export function usePageStack(
  shared: boolean,
  active: boolean,
  askJump: number | undefined,
  toast: Feedback['toast'],
) {
  const [filter, setFilter] = useState('')
  const parked = useRef(new Map<string, PageRoute[]>()).current
  const lastApp = useRef<BuiltInApp | undefined>(undefined)
  // Open Ask directly with the same scroll key the link will resolve to.
  // Replacing a ready composer here loses focus before the first keystroke.
  const [paths, nav] = useState<PageRoute[]>([
    askJump !== undefined && !shared ? { name: 'ask', jump: askJump } : { name: 'today' },
  ])
  const [sheets, modal] = useState<Layer[]>([])
  const previousSheets = useRef<Layer[]>([])
  const openers = useRef(new WeakMap<Route, HTMLElement>())
  const clicked = useRef<HTMLElement | null>(null)
  const dayOpener = useRef<HTMLElement | null>(null)
  const [, update] = useState(0)
  const close = () => modal((items) => items.slice(0, -1))
  const pageKeys = useRef(new WeakMap<Route, (key: string) => boolean>()).current
  const dismissals = useRef(new WeakMap<Route, (back?: boolean) => void>()).current
  const itemDrafts = useRef(new WeakMap<Route, ItemDraft | null>()).current
  const dismiss = (back = false) => {
    const layer = sheets.at(-1)
    if (layer) (dismissals.get(layer) ?? close)(back)
  }

  const route = paths.at(-1)
  if (!route) throw Error('A pane must have an open page.')
  const sheet = sheets.at(-1)
  // Keep the actual board mounted under the Family Screen's full Day sheet.
  // Its filter, calendar selection and nested scroll positions survive Back.
  const behindDay = shared && route.name === 'day' ? paths.at(-2) : undefined
  const board = behindDay ?? route
  const scrollPage = useRef<HTMLDivElement>(null)
  const previousScroll = useRef(new WeakMap<Route, number>()).current
  useLayoutEffect(() => {
    const previous = previousSheets.current
    previousSheets.current = sheets
    if (previous.length <= sheets.length) return
    let trigger = openers.current.get(previous[sheets.length])
    // Saving a first detail can move the same action into a new group.
    // Restore the replacement in this pane, even when another device
    // is displaying the same record.
    if (trigger && !trigger.isConnected && trigger.dataset.origin) {
      const selector = '[data-origin="' + CSS.escape(trigger.dataset.origin) + '"]'
      trigger = scrollPage.current?.querySelector<HTMLElement>(selector) ?? undefined
      trigger?.scrollIntoView({ block: 'nearest' })
    }
    if (trigger?.isConnected && !trigger.closest('[inert]')) trigger.focus({ preventScroll: true })
  }, [sheets])
  useLayoutEffect(() => {
    const el = scrollPage.current
    if (!el) return
    if (dayOpener.current) {
      if (behindDay) el.focus({ preventScroll: true })
      else {
        if (dayOpener.current.isConnected) dayOpener.current.focus({ preventScroll: true })
        dayOpener.current = null
      }
    }
    el.scrollTop = previousScroll.get(route) ?? 0
    if (route.origin && !previousScroll.has(route)) {
      const opener = el.querySelector<HTMLElement>('[data-origin="' + CSS.escape(route.origin) + '"]')
      if (opener && sheets.length) {
        openers.current.set(sheets[0], opener)
        // An unfilled detail is reached from Add a detail. Don't move
        // the page when that row fits in the open pane already.
        const target = opener.getBoundingClientRect()
        const visible = el.getBoundingClientRect()
        if (
          route.origin.startsWith('addDetail:') &&
          target.top >= visible.top &&
          target.bottom <= visible.bottom
        )
          return
      }
      if (!opener) return
      const reveal = () => opener.scrollIntoView({ block: 'center', inline: 'nearest' })
      // The wide Planner folds the date strip into its toolbar once
      // measured. Center the linked event in the resulting agenda.
      if (route.name === 'calendar' && opener.closest('.agendaList')) {
        const next = requestAnimationFrame(reveal)
        return () => cancelAnimationFrame(next)
      }
      reveal()
    }
  }, [route, behindDay])
  // The first dated task can open the reminder offer above a shorter
  // viewport. Reveal the saved row once that sheet has let go of focus.
  const reveal = sheet?.name === 'reminders' ? undefined : toast?.added
  useEffect(() => {
    if (!reveal || !active) return
    const id = requestAnimationFrame(() => {
      const target = scrollPage.current?.querySelector<HTMLElement>('[data-recent]')
      target?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    })
    return () => cancelAnimationFrame(id)
  }, [reveal, active, route])

  const itemDraft = itemDrafts.has(route) ? itemDrafts.get(route) : route.itemDraft
  const editItem: DeviceState['editItem'] = (draft) => {
    itemDrafts.set(route, draft)
    update((n) => n + 1)
  }
  return {
    filter,
    setFilter,
    parked,
    lastApp,
    paths,
    nav,
    sheets,
    modal,
    openers,
    clicked,
    dayOpener,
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
  }
}
export type PageStack = ReturnType<typeof usePageStack>
