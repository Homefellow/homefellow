import type { Layer } from './sheets'
import { useRef, useLayoutEffect } from 'react'

// Menus can also be opened from a temporary scenario without a pointer.
const menuTargets: Record<string, string> = {
  listMore: '.shopping .pageHeader button[aria-label="More"]',
  dayAdd: '.calendar .addDate',
  todoMenu: '.todoRow:focus-within .grow',
  noteMenu: '.pageNotes .pageNote:focus',
  factMenu: '.factGrid button:focus',
  addToPage: '.entityPage button[aria-label="Add to page"]',
  bookMenu: 'button[aria-label="Address book options"]',
  collectionMenu: '.photoCollection .pageHeader button[aria-label="More"]',
  photoSources: '.photoCollection .pageHeader .solid',
}
export const isMacMenu = (name: string) => Object.hasOwn(menuTargets, name)

// The Mac shell keeps the same detail mounted when crossing 1200 pt.
// Measure in viewport coordinates so a scaled preview still anchors to its row.
export function useDetailPopover(trigger: HTMLElement | undefined, visible: boolean, detail?: Layer) {
  const host = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const frame = host.current
    const sheet = frame?.querySelector<HTMLElement>('.sheet')
    if (!frame || !sheet || !visible) return
    // Direct links have no click target. A detail of a row in the current
    // device can still use the same anchor as opening it from the board.
    const key = detail?.name === 'forecast' ? 'forecast' : detail?.name + ':' + detail?.id
    const selector =
      detail?.name === 'picker'
        ? detail.library
          ? '.appLibrary .pageHeader .pill'
          : 'nav [data-place="apps"]'
        : detail?.name === 'create'
          ? '.boardHeader button[aria-label="Add"]'
          : detail?.name === 'addList'
            ? '.newListButton'
            : detail && isMacMenu(detail.name)
              ? menuTargets[detail.name]
              : '[data-origin="' + CSS.escape(key) + '"]'
    const device = frame.closest('.device')
    let anchor: HTMLElement | null | undefined
    const place = () => {
      const bounds = frame.getBoundingClientRect()
      if (!bounds.width) return
      // The board gets its final columns after measuring the available width.
      // A direct link may open before its row exists, or the row may move to
      // another column while this popover is open.
      const current =
        detail?.name !== 'addList' && trigger?.isConnected
          ? trigger
          : device?.querySelector<HTMLElement>(selector)
      if (current !== anchor) {
        if (anchor) observer.unobserve(anchor)
        anchor = current
        if (anchor) observer.observe(anchor)
      }
      const scale = frame.offsetWidth / bounds.width
      const margin = 14
      const width = sheet.offsetWidth,
        height = sheet.offsetHeight
      let left = (frame.clientWidth - width) / 2,
        top = (frame.clientHeight - height) / 2
      if (
        anchor &&
        anchor.isConnected &&
        frame.closest('.device')?.contains(anchor) &&
        anchor.getClientRects().length
      ) {
        const target = anchor.getBoundingClientRect()
        const start = (target.left - bounds.left) * scale,
          end = (target.right - bounds.left) * scale
        const y = (target.top - bounds.top) * scale
        if (detail?.name === 'picker') {
          const toolbar = !!anchor.closest('.appLibrary')
          frame.toggleAttribute('data-library', toolbar)
          const horizontal = toolbar || !!anchor.closest('.dock')
          top = toolbar
            ? y + target.height * scale + 14
            : horizontal
              ? y - height - 16
              : y + (target.height * scale - height) / 2
          frame.toggleAttribute('data-overlap', toolbar && top + height + margin > frame.clientHeight)
          left = horizontal ? (start + end - width) / 2 : end + 18
          if (frame.closest('[data-android-frame]')) {
            // Compose anchors to the icon inside the tab. Prefer below
            // it on the rail, and leave the tapped item in the dock visible.
            left = (start + end) / 2 - (horizontal ? width - 14 : 14)
            top = horizontal ? y - height - 4 : y + 37
            if (!horizontal && top + height + margin > frame.clientHeight) top = y - height
          }
          const edge = horizontal ? (start + end) / 2 : y + (target.height * scale) / 2
          frame.style.setProperty('--anchor', edge + 'px')
        } else if (
          detail &&
          (detail.name === 'create' || (isMacMenu(detail.name) && detail.name !== 'listMore'))
        ) {
          left = detail.name === 'create' || detail.open ? start : end - width
          top = y + target.height * scale + 5
          if (top + height + margin > frame.clientHeight && y > height + margin) top = y - height - 5
        } else if (detail?.name === 'addList' || detail?.name === 'listMore') {
          const centre = (start + end) / 2
          left = Math.max(margin, Math.min(frame.clientWidth - width - margin, centre - width / 2))
          top = y + target.height * scale + 10
          if (top + height + margin > frame.clientHeight && y > height + margin) top = y - height - 10
          if (detail.name === 'addList') {
            // Keep the pointer on the + when clamping the panel near a window edge.
            const tip = Math.max(18, Math.min(width - 18, centre - left))
            frame.style.setProperty('--list-pointer-x', left + tip + 'px')
            frame.style.setProperty('--list-pointer-y', top - 7 + 'px')
            frame.toggleAttribute('data-pointer', top + height + margin <= frame.clientHeight && top > y)
          }
        } else if (detail?.name === 'forecast') {
          left = (start + end - width) / 2
          top = y + target.height * scale + 6
        } else {
          if (end + width + 2 * margin < frame.clientWidth) left = end + margin
          else if (start > width + 2 * margin) left = start - width - margin
          else left = (start + end - width) / 2
          top = y + (target.height * scale - height) / 2
        }
      }
      left = Math.max(margin, Math.min(frame.clientWidth - width - margin, left))
      top = Math.max(margin, Math.min(frame.clientHeight - height - margin, top))
      sheet.style.left = left + 'px'
      sheet.style.top = top + 'px'
      if (detail?.name === 'picker') {
        frame.style.setProperty('--panel-left', left + 'px')
        frame.style.setProperty('--panel-top', top + 'px')
        frame.style.setProperty('--panel-right', left + width + 'px')
        frame.style.setProperty('--panel-bottom', top + height + 'px')
      }
    }
    const observer = new ResizeObserver(place)
    observer.observe(frame)
    observer.observe(sheet)
    const content = device?.querySelector('.content')
    const moves = new MutationObserver(place)
    if (content) moves.observe(content, { childList: true, subtree: true })
    place()
    return () => {
      moves.disconnect()
      observer.disconnect()
      sheet.style.removeProperty('left')
      sheet.style.removeProperty('top')
    }
  }, [trigger, visible, detail])
  return host
}
