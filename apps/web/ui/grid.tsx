import { useLayoutEffect, useRef, useState, type CSSProperties, type ReactNode } from 'react'
import { useDevice } from './deviceContext'
import type { BoardWidget } from './todayReading'

// Match TodayGrid.swift and MacTodayBento.swift. The placements are the
// store’s, independent of a rotation, keyboard or the open inspector.
function arrange(cards: BoardWidget[], width: number, height: number, mac: boolean, wall: boolean) {
  const gap = mac || width >= 1020 ? 16 : 12
  const stack = width < 620 || height < (mac ? 340 : 330)
  const landscape = !stack && (mac || (width >= 820 && width > height))
  const lead = landscape ? cards.find((w) => w.size === '6x2') : undefined
  const tight = mac && width < 840
  const columns = landscape && !lead ? 12 : 6
  const limit =
    tight && lead
      ? 1
      : Math.min(columns / 3, Math.max(1, Math.floor((width * (lead ? 0.56 : 1)) / (mac ? 176 : 216))))
  const weight = (w: BoardWidget) =>
    landscape ? +w.size.split('x')[0] : ['6x2', '12x1', '8x1'].includes(w.size) ? 6 : 3
  const rows: BoardWidget[][] = []
  let used = 0
  for (const w of cards) {
    if (w === lead) continue
    const cols = weight(w)
    if (!rows.length || used + cols > columns || rows.at(-1)!.length >= limit) {
      rows.push([])
      used = 0
    }
    rows.at(-1)!.push(w)
    used += cols
  }
  const rowHeight = (height + gap) / Math.max(1, rows.length) - gap
  const least = mac ? 160 : wall ? 224 : 190
  const rowSize =
    tight && lead
      ? Math.max(240, (height - gap) / 2) + 'px'
      : rowHeight < least
        ? '260px'
        : 'minmax(0,1fr)'
  return { gap, stack, lead, rows, tight, weight, rowSize }
}

// A tile can change parents when the board changes rows. Preserve the caret
// in the same text field only. The note and list own their drafts.
function keepSelection(board: HTMLElement, entry: HTMLInputElement | HTMLTextAreaElement) {
  const key = entry.dataset.boardEntry
  return () => {
    if (entry.isConnected || document.activeElement !== document.body || !key) return
    const target = Array.from(
      board.querySelectorAll<HTMLInputElement | HTMLTextAreaElement>('[data-board-entry]'),
    ).find((el) => el.dataset.boardEntry === key && el.tagName === entry.tagName)
    if (!target || target.value !== entry.value) return
    target.focus({ preventScroll: true })
    target.setSelectionRange(
      entry.selectionStart,
      entry.selectionEnd,
      entry.selectionDirection ?? undefined,
    )
  }
}

export function Grid({
  cards,
  name,
  render,
  customizing,
}: {
  cards: BoardWidget[]
  name: (w: BoardWidget) => string
  render: (w: BoardWidget) => ReactNode
  customizing: boolean
}) {
  const d = useDevice()
  const ref = useRef<HTMLDivElement>(null)
  const restore = useRef<(() => void) | undefined>(undefined)
  const [space, resize] = useState({ width: 0, height: 0 })
  // Closing the Mac drawer can move a card to a new row. Measure before
  // paint so a new field cannot take focus and then be replaced as the
  // first ResizeObserver callback arrives.
  useLayoutEffect(() => {
    const el = ref.current!
    const measure = () => {
      const { clientWidth: width, clientHeight: height } = el
      resize((old) => {
        if (
          width === old.width &&
          (height === old.height ||
            (height < old.height &&
              el.contains(document.activeElement) &&
              document.activeElement?.matches('input,textarea')))
        )
          return old
        return { width, height }
      })
    }
    const observe = () => {
      // A reparent can itself send focusout before layout effects run.
      // Remeasure on blur without losing the pending resize selection.
      const entry = document.activeElement
      restore.current =
        el.contains(entry) && (entry instanceof HTMLInputElement || entry instanceof HTMLTextAreaElement)
          ? keepSelection(el, entry)
          : undefined
      measure()
    }
    const watcher = new ResizeObserver(observe)
    observe()
    watcher.observe(el)
    el.addEventListener('focusout', measure)
    return () => {
      restore.current = undefined
      watcher.disconnect()
      el.removeEventListener('focusout', measure)
    }
  }, [customizing, d.home, d.index, d.status.access_revision, d.shared])
  useLayoutEffect(() => {
    const resume = restore.current
    restore.current = undefined
    resume?.()
  }, [space])
  const {
    gap,
    stack: compact,
    lead,
    rows,
    tight,
    weight,
    rowSize,
  } = arrange(cards, space.width, space.height, d.layout === 'mac', d.shared)
  // At larger text sizes the whole board scrolls, without nested tile scrollers.
  const stack = compact || d.largeType
  const tile = (w: BoardWidget) => (
    <section
      key={w.id}
      data-origin={'today:' + w.id}
      aria-label={customizing ? name(w) + ' preview' : name(w)}
      className={'card widget ' + w.id + ' size' + w.size}
    >
      {render(w)}
    </section>
  )
  const style: CSSProperties = {
    gap,
    gridTemplateColumns: lead && rows.length ? (tight ? '1fr 1fr' : '44fr 56fr') : 'minmax(0,1fr)',
  }
  return (
    <div className={'board ' + (stack ? 'stacked' : 'fitted')} style={style} ref={ref}>
      {stack ? (
        cards.map(tile)
      ) : (
        <>
          {lead && tile(lead)}
          {!!rows.length && (
            <div
              className={'boardRows' + (tight && lead ? ' tight' : '')}
              style={{ gap, gridTemplateRows: 'repeat(' + rows.length + ',' + rowSize + ')' }}
            >
              {rows.map((row, i) => (
                <div
                  className="boardBand"
                  key={i}
                  style={{ gap, gridTemplateColumns: row.map((w) => weight(w) + 'fr').join(' ') }}
                >
                  {row.map(tile)}
                </div>
              ))}
            </div>
          )}
        </>
      )}
    </div>
  )
}
