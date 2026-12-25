import { useId, useLayoutEffect, useRef, useState, type KeyboardEvent, type ReactNode } from 'react'
import { createPortal } from 'react-dom'

export function MacPicker({
  label,
  title = label,
  value,
  side = false,
  openOnMount = false,
  className,
  children,
  content,
}: {
  label: string
  title?: string
  value?: string
  side?: boolean
  openOnMount?: boolean
  className: string
  children: ReactNode
  content: (dismiss: () => void) => ReactNode
}) {
  const trigger = useRef<HTMLButtonElement>(null)
  const popup = useRef<HTMLDivElement>(null)
  const [sheet, present] = useState<HTMLElement | null>(null)
  const id = useId()
  useLayoutEffect(() => {
    if (openOnMount) present(trigger.current?.closest<HTMLElement>('.sheet') ?? null)
  }, [openOnMount])
  function dismiss() {
    if (sheet) sheet.inert = false
    present(null)
    trigger.current?.focus({ preventScroll: true })
  }

  // The sheet has a scrolling form and can itself be scaled to fit a preview.
  // Mount outside the form and measure in device points, including on resize.
  useLayoutEffect(() => {
    const panel = popup.current,
      field = trigger.current,
      overlay = sheet?.parentElement
    if (!panel || !field || !overlay || !sheet) return
    sheet.inert = true
    if (!panel.contains(document.activeElement))
      panel.querySelector<HTMLElement>('button:enabled')?.focus({ preventScroll: true })
    function place() {
      if (!panel || !field || !overlay || !sheet) return
      const frame = overlay.getBoundingClientRect(),
        button = field.getBoundingClientRect()
      const scale = frame.width / overlay.offsetWidth
      if (!scale) return
      const left = (button.left - frame.left) / scale
      const top = (button.top - frame.top) / scale
      const width = overlay.offsetWidth,
        height = overlay.offsetHeight
      const below = top + field.offsetHeight + 6
      const above = top - panel.offsetHeight - 6
      const right = left + field.offsetWidth + 6
      const across = side && (right + panel.offsetWidth + 8 <= width || left - panel.offsetWidth >= 14)
      const x = across
        ? right + panel.offsetWidth + 8 <= width
          ? right
          : left - panel.offsetWidth - 6
        : left
      const y = across
        ? top - (panel.offsetHeight - field.offsetHeight) / 2
        : below + panel.offsetHeight + 8 > height && above >= 8
          ? above
          : below
      panel.style.top = Math.max(8, Math.min(height - panel.offsetHeight - 8, y)) + 'px'
      panel.style.left = Math.max(8, Math.min(width - panel.offsetWidth - 8, x)) + 'px'
    }
    place()
    const resize = new ResizeObserver(place)
    for (const el of [overlay, sheet, field, panel]) resize.observe(el)
    overlay.addEventListener('scroll', place, true)
    sheet.addEventListener('animationend', place)
    return () => {
      sheet.inert = false
      resize.disconnect()
      overlay.removeEventListener('scroll', place, true)
      sheet.removeEventListener('animationend', place)
    }
  }, [sheet, side])

  function key(e: KeyboardEvent<HTMLDivElement>) {
    e.stopPropagation()
    if (e.key === 'Escape') {
      e.preventDefault()
      dismiss()
    } else if (e.key === 'Tab') {
      e.preventDefault()
      const enabled = Array.from(
        e.currentTarget.querySelectorAll<HTMLButtonElement>('button:enabled'),
      ).filter((el) => el.tabIndex >= 0)
      const at = enabled.findIndex((el) => el === document.activeElement)
      enabled[(at + (e.shiftKey ? -1 : 1) + enabled.length) % enabled.length]?.focus()
    }
  }
  return (
    <>
      <button
        type="button"
        ref={trigger}
        aria-label={label}
        aria-haspopup="dialog"
        aria-expanded={!!sheet}
        aria-controls={sheet ? id : undefined}
        value={value}
        onClick={(e) => present(e.currentTarget.closest<HTMLElement>('.sheet'))}
      >
        {children}
      </button>
      {sheet?.parentElement &&
        createPortal(
          <div
            className="macPickerLayer"
            onClick={(e) => {
              if (e.target === e.currentTarget) dismiss()
            }}
          >
            <div
              className={'macPicker ' + className}
              ref={popup}
              id={id}
              role="dialog"
              aria-modal="true"
              aria-label={title}
              onKeyDown={key}
            >
              {content(dismiss)}
            </div>
          </div>,
          sheet.parentElement,
        )}
    </>
  )
}
