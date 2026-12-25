import React, { useEffect, useRef, useState, useLayoutEffect, type ReactNode } from 'react'
import { ChevronLeft, X } from 'lucide-react'
import { useDevice } from './deviceContext'
import { detailPlacement, showsChatDrawer } from './screenPlacement'
import { IconButton } from './toolbar'

// Only the grip owns drag gestures. A scroll in a long note, picker or editor
// stays with that control and never closes the sheet.
export function SheetGrip({
  expanded = false,
  resize,
  dismiss,
  canExpand = false,
}: {
  expanded?: boolean
  resize?: (expanded: boolean) => void
  dismiss: () => void
  canExpand?: boolean
}) {
  const drag = useRef<
    { id: number; top: number; start: number; height: number; scale: number } | undefined
  >(undefined)
  const moved = useRef(false)
  function finish(e: React.PointerEvent<HTMLButtonElement>, cancelled = false) {
    const gesture = drag.current
    if (!gesture || gesture.id !== e.pointerId) return
    drag.current = undefined
    const host = e.currentTarget.parentElement!
    const travel = e.clientY - gesture.top
    const distance = travel / gesture.scale
    const expand = canExpand && distance < -32
    const down =
      distance > Math.min(104, gesture.height * 0.23) ||
      (distance > 36 && distance / Math.max(e.timeStamp - gesture.start, 1) > 0.55)
    host.style.removeProperty('translate')
    // Commit the new resting position before releasing the grip. Otherwise
    // the last drag offset can carry over to the other sheet height.
    if (!cancelled && (expand || down)) host.getBoundingClientRect()
    delete host.dataset.dragging
    if (cancelled || Math.abs(travel) < 6) return
    moved.current = true
    if (expand) resize?.(true)
    else if (down) {
      if (expanded && distance < gesture.height * 0.45) resize?.(false)
      else dismiss()
    }
  }
  const pointer = {
    onPointerDown: (e: React.PointerEvent<HTMLButtonElement>) => {
      if (!e.isPrimary || e.button !== 0 || drag.current) return
      const host = e.currentTarget.parentElement!
      const scale = host.getBoundingClientRect().height / host.offsetHeight
      drag.current = {
        id: e.pointerId,
        top: e.clientY,
        start: e.timeStamp,
        height: host.offsetHeight,
        scale: scale || 1,
      }
      moved.current = false
      e.currentTarget.setPointerCapture(e.pointerId)
    },
    onPointerMove: (e: React.PointerEvent<HTMLButtonElement>) => {
      const gesture = drag.current
      if (!gesture || gesture.id !== e.pointerId) return
      const host = e.currentTarget.parentElement!
      const distance = (e.clientY - gesture.top) / gesture.scale
      if (Math.abs(distance) > 5) moved.current = true
      host.dataset.dragging = 'true'
      host.style.translate = '0 ' + (distance >= 0 ? distance : -Math.min(24, -distance * 0.14)) + 'px'
    },
    onPointerUp: (e: React.PointerEvent<HTMLButtonElement>) => finish(e),
    onPointerCancel: (e: React.PointerEvent<HTMLButtonElement>) => finish(e, true),
    onLostPointerCapture: (e: React.PointerEvent<HTMLButtonElement>) => finish(e, true),
  }
  return (
    <button
      type="button"
      className="handle sheetGrip"
      aria-expanded={canExpand ? expanded : undefined}
      aria-label={canExpand ? (expanded ? 'Collapse sheet' : 'Expand sheet') : 'Dismiss sheet'}
      {...pointer}
      onClick={(e) => {
        if (e.detail && moved.current) return
        if (canExpand) resize?.(!expanded)
        else dismiss()
      }}
    />
  )
}
export function Sheet({
  reading = false,
  actionsBelow = false,
  footer,
  bottomAction,
  mainButton = false,
  trailing,
  center = false,
  title,
  children,
  submit,
  label = 'Save',
  disabled = false,
  close,
  back = false,
  search,
  dismiss,
  closeLabel,
  discard,
  backWithinDraft = false,
}: {
  reading?: boolean
  actionsBelow?: boolean
  footer?: ReactNode
  bottomAction?: ReactNode
  mainButton?: boolean
  trailing?: ReactNode
  discard?: string
  backWithinDraft?: boolean
  search?: ReactNode
  dismiss?: () => void
  closeLabel?: string
  center?: boolean
  title: string
  children: ReactNode
  submit?: () => void
  label?: string
  disabled?: boolean
  close?: () => void
  back?: boolean
}) {
  const d = useDevice()
  const ref = useRef<HTMLDivElement>(null)
  const [request, ask] = useState<false | 'close' | 'dismiss'>(
    discard && d?.sheet?.confirmDiscard ? 'close' : false,
  )
  const confirm = !!request
  const closeStep = close ?? (() => d.close())
  const dismissSheet = dismiss ?? closeStep
  function requestClose(action: 'close' | 'dismiss') {
    if (confirm) ask(false)
    else if (discard && !(action === 'close' && backWithinDraft)) {
      ref.current?.focus({ preventScroll: true })
      ask(action)
    } else (action === 'dismiss' ? dismissSheet : closeStep)()
  }
  const cancel = () => requestClose('close')
  if (discard || confirm) dismiss = () => requestClose('dismiss')
  useLayoutEffect(() => {
    const layer = d?.sheet
    if (!layer || (!dismiss && !(d.android && back))) return
    // Platform Back walks the steps of a wizard. Tapping outside it
    // still dismisses the entire sheet and consults the discard prompt.
    d.dismissals.set(layer, (step) => (step && back ? cancel() : (dismiss ?? d.close)()))
    return () => {
      d.dismissals.delete(layer)
    }
  }, [d?.sheet, dismiss, back, cancel])
  const [expanded, resize] = useState(false)
  const inPane = d && detailPlacement(d) !== 'sheet'
  const drawer = d && showsChatDrawer(d)
  const setting =
    d &&
    !d.wide &&
    d.route.name === 'settings' &&
    [
      'devices',
      'settingsDevice',
      'about',
      'calendars',
      'appSettings',
      'recovery',
      'pair',
      'movingOut',
      'askSettings',
      'reminders',
      'weather',
      'household',
      'people',
    ].includes(d.sheet?.name || '')
  const showChevron = setting && !submit && !closeLabel
  const grip =
    d?.layout === 'phone' &&
    !confirm &&
    !center &&
    ![
      'picker',
      'create',
      'dayMenu',
      'dayAdd',
      'itemMenu',
      'noteMenu',
      'factMenu',
      'addToPage',
      'chats',
    ].includes(d.sheet?.name || '')
  const canExpand = !!trailing && title === 'Event' && !d.largeType && !d.android
  const macEditor =
    d?.layout === 'mac' &&
    !!submit &&
    !center &&
    !inPane &&
    !search &&
    !trailing &&
    !actionsBelow &&
    d.sheet?.name !== 'add'
  const creating = !!submit && (mainButton || title === 'New event' || title === 'New to-do')
  const plannerForm =
    creating &&
    d?.android &&
    ['newEvent', 'editEvent', 'newTodo', 'editTodo'].includes(d.sheet?.name || '')
  const phoneTitle = plannerForm && d.layout === 'phone'
  const saveInBar = plannerForm && d.layout === 'tablet'
  useEffect(() => {
    const el = ref.current
    if (el && !el.contains(document.activeElement)) el.focus({ preventScroll: true })
  }, [confirm])
  if (d?.embedded)
    return (
      <form
        className="inlineSetting stack"
        aria-label={title}
        onSubmit={(e) => {
          e.preventDefault()
          if (!disabled) submit?.()
        }}
      >
        {children}
        {submit && (
          <button className="solid" disabled={disabled}>
            {label}
          </button>
        )}
      </form>
    )
  return (
    <div
      className={
        macEditor
          ? 'sheet macEditor'
          : center
            ? 'sheet centerCard'
            : actionsBelow
              ? 'sheet bottomActions'
              : creating
                ? plannerForm
                  ? 'sheet creating androidPlannerForm'
                  : 'sheet creating'
                : 'sheet'
      }
      tabIndex={-1}
      ref={ref}
      role="dialog"
      aria-label={confirm ? discard : title}
      data-confirming={confirm || undefined}
      aria-modal={!inPane && !drawer}
      data-setting={setting && !confirm ? true : undefined}
      data-detent={
        grip && !d.android && title === 'Event' && trailing
          ? d.largeType || expanded
            ? 'full'
            : 'medium'
          : undefined
      }
      onKeyDown={(e) => {
        if (
          ['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(e.key) &&
          !e.altKey &&
          !e.ctrlKey &&
          !e.metaKey &&
          !e.shiftKey &&
          !e.nativeEvent.isComposing &&
          e.target instanceof HTMLElement &&
          e.target.matches('button,[role=dialog]') &&
          (e.currentTarget.closest('.quickMenu') || (d?.androidFrame && d.sheet?.name === 'picker'))
        ) {
          const options = Array.from(
            e.currentTarget.querySelectorAll<HTMLButtonElement>('.sheetBody button:enabled'),
          ).filter((b) => b.getClientRects().length)
          if (!options.length) return
          const current = options.findIndex((b) => b === e.target)
          const last = options.length - 1
          const next =
            e.key === 'Home'
              ? 0
              : e.key === 'End'
                ? last
                : e.key === 'ArrowUp'
                  ? current <= 0
                    ? last
                    : current - 1
                  : current === last
                    ? 0
                    : current + 1
          e.preventDefault()
          options[next].focus()
          return
        }
        if (
          macEditor &&
          !confirm &&
          e.key === 'Enter' &&
          !e.nativeEvent.isComposing &&
          (e.target === e.currentTarget || e.metaKey || e.ctrlKey)
        ) {
          e.preventDefault()
          if (!disabled) e.currentTarget.querySelector('form')?.requestSubmit()
          return
        }
        if (e.key !== 'Tab' || inPane || drawer) return
        const buttons = Array.from(
          e.currentTarget.querySelectorAll<HTMLElement>(
            'button:enabled,input:enabled,select:enabled,textarea:enabled,a[href],[tabindex="0"]',
          ),
        ).filter((b) => b.tabIndex >= 0 && !b.closest('[inert]') && b.getClientRects().length)
        if (!buttons?.length) return
        const first = buttons[0],
          last = buttons[buttons.length - 1]
        if (e.shiftKey && (document.activeElement === first || document.activeElement === ref.current)) {
          e.preventDefault()
          last.focus()
        }
        if (!e.shiftKey && document.activeElement === last) {
          e.preventDefault()
          first.focus()
        }
      }}
    >
      {grip ? (
        <SheetGrip
          dismiss={dismiss ?? d.close}
          expanded={expanded}
          resize={resize}
          canExpand={canExpand}
        />
      ) : (
        <div className="handle" />
      )}
      {/* Keep the editor mounted while deciding, including local rows,
            the calendar month, focusable inputs and scroll position. */}
      <form
        inert={confirm}
        aria-hidden={confirm || undefined}
        onSubmit={(e) => {
          e.preventDefault()
          if (!disabled && !confirm) submit?.()
        }}
      >
        {macEditor || (d?.layout === 'mac' && d.sheet?.name === 'askAbout') ? (
          <header className={macEditor ? 'macEditorHead' : 'macEditorHead macAskHead'}>
            {!inPane && <h2>{title}</h2>}
            {trailing}
            <IconButton icon={X} label="Close" onClick={cancel} />
          </header>
        ) : search ? (
          <div className="sheetTop entrySearch">
            {d.android ? (
              <>
                <button type="button" onClick={cancel}>
                  Cancel
                </button>
                <h2>{title}</h2>
                {search}
              </>
            ) : (
              <>
                {search}
                <IconButton icon={X} label="Close" onClick={close ?? d.close} />
              </>
            )}
          </div>
        ) : (
          !center &&
          !drawer &&
          !actionsBelow && (
            <div className={trailing ? 'sheetTop detailToolbar' : 'sheetTop'}>
              {d?.sheet?.name === 'picker' ||
              (d?.androidFrame && d.sheet?.name === 'type') ||
              (d?.shared && d.sheet?.name === 'listen' && !submit) ||
              (d?.android && d.sheet?.name === 'askAbout') ||
              (d?.android && !!trailing && !submit) ||
              (inPane && d.layout === 'tablet' && !submit) ? (
                <IconButton
                  icon={back ? ChevronLeft : X}
                  label={back ? 'Back' : closeLabel || 'Close'}
                  onClick={cancel}
                />
              ) : showChevron ? (
                <button
                  type="button"
                  className="settingBack"
                  title="Back"
                  aria-label={back ? 'Back' : 'Close'}
                  onClick={cancel}
                >
                  <ChevronLeft />
                </button>
              ) : (
                <button type="button" onClick={cancel}>
                  {closeLabel ?? (back ? 'Back' : submit ? 'Cancel' : 'Close')}
                </button>
              )}
              {(creating && !phoneTitle) || !title || trailing ? (
                <span />
              ) : (
                <h2 className="sectionTitle">{title}</h2>
              )}
              {trailing ? (
                <div className="line">{trailing}</div>
              ) : submit && (!creating || saveInBar) ? (
                <button className={saveInBar ? 'solid' : 'strong'} disabled={disabled}>
                  {label}
                </button>
              ) : (
                <span />
              )}
            </div>
          )
        )}
        <div className="sheetBody stack" tabIndex={reading ? 0 : undefined}>
          {!macEditor && !phoneTitle && (creating || actionsBelow) && <h2>{title}</h2>}
          {children}
        </div>
        {bottomAction}
        {macEditor || actionsBelow ? (
          <div className="line actionFooter">
            {footer}
            <button type="button" className="chip" onClick={cancel}>
              {closeLabel ?? (macEditor && back ? 'Back' : 'Cancel')}
            </button>
            <button className="solid" disabled={disabled}>
              {label}
            </button>
          </div>
        ) : (
          creating &&
          !saveInBar && (
            <button className="solid sheetSave" disabled={disabled}>
              {label}
            </button>
          )
        )}
      </form>
      {confirm && (
        <div
          className="discardLayer"
          onClick={(e) => {
            if (e.target === e.currentTarget) ask(false)
          }}
        >
          <div className="discardPrompt">
            <h2>{discard}</h2>
            <button
              type="button"
              className="danger"
              onClick={request === 'dismiss' ? dismissSheet : closeStep}
            >
              Discard
            </button>
            <button type="button" onClick={() => ask(false)}>
              Keep editing
            </button>
          </div>
        </div>
      )}
      {!confirm && d?.notice}
    </div>
  )
}
export function Confirm({
  title,
  text,
  action,
  label = 'Remove',
  blocked,
  cancelLabel,
}: {
  title: string
  text: string
  action: () => void
  label?: string
  blocked?: string
  cancelLabel?: string
}) {
  return (
    <Sheet title={title} closeLabel={cancelLabel}>
      <p>{text}</p>
      {blocked && <small>{blocked}</small>}
      <button type="button" disabled={!!blocked} className="danger solid" onClick={action}>
        {label}
      </button>
    </Sheet>
  )
}
