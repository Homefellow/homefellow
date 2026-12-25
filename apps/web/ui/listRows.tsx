import { itemDelivery, tickItem, removeItem } from './listActions'
import { listDraftKey } from './deviceAccess'
import { SwipeRemove, useRowMenu } from './swipe'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { KeyboardOff, Ellipsis, Check, Plus, Tv, Mic } from 'lucide-react'
import { Face } from './faces'
import { IconButton } from './toolbar'
import { useDevice } from './deviceContext'
import type { Checked } from './decode'
import type { listView, listSummary as summary, item as listItem } from './contracts/records'

export type List = Checked<typeof listView>
export type Summary = Checked<typeof summary>
export type Item = Checked<typeof listItem>
export function AddItem({
  list,
  added,
  onFocus,
}: {
  list: List
  added?: (id: string) => void
  onFocus?: () => void
}) {
  const d = useDevice()
  const [deliver] = useState(itemDelivery)
  const key = listDraftKey(d, list.id)
  const [v, change] = useState(() => d.home.listDrafts.get(key) || '')
  const input = useRef<HTMLInputElement>(null)
  const [last, announce] = useState<{ id: string; text: string }>()
  useLayoutEffect(() => {
    if (d.route.typing) input.current?.focus({ preventScroll: true })
  }, [d.route])
  function revealEntry() {
    const field = input.current
    if (field && field === document.activeElement && field.closest('.board.stacked'))
      field.form?.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: 'instant' })
  }
  useLayoutEffect(revealEntry, [list.to_get.length])
  useEffect(() => {
    const field = input.current
    const panel = field?.closest<HTMLElement>('.shopping')
    if (d.layout !== 'phone' || !field || !panel) return
    let start: number | undefined
    function begin(e: TouchEvent) {
      start =
        document.activeElement === field && e.touches.length === 1 && e.target !== field
          ? e.touches[0].clientY
          : undefined
    }
    function move(e: TouchEvent) {
      if (start !== undefined && e.touches.length === 1 && Math.abs(e.touches[0].clientY - start) > 12) {
        field?.blur()
        start = undefined
      }
    }
    panel.addEventListener('touchstart', begin, { passive: true })
    panel.addEventListener('touchmove', move, { passive: true })
    return () => {
      panel.removeEventListener('touchstart', begin)
      panel.removeEventListener('touchmove', move)
    }
  }, [d.layout])
  const set = (val: string) => {
    if (val) d.home.listDrafts.set(key, val)
    else d.home.listDrafts.delete(key)
    change(val)
  }
  if (d.shared)
    return (
      <div className="addItem frameAdd line">
        <button
          type="button"
          className="grow"
          aria-label={'Add to ' + list.name}
          onClick={() => d.show('type', { id: list.id })}
        >
          <Plus />
          Add
        </button>
        <IconButton icon={Mic} label="Voice entry" onClick={() => d.show('listen', { id: list.id })} />
      </div>
    )
  return (
    <form
      className="addItem line"
      onSubmit={(e) => {
        e.preventDefault()
        if (!v.trim()) return
        const text = v.trim()
        const result = deliver(d, list.id, text)
        if (result) {
          d.clearNotice()
          announce({ id: result.id, text })
          set('')
          added?.(result.id)
          input.current?.focus({ preventScroll: true })
        }
      }}
    >
      <Plus />
      <input
        ref={input}
        data-board-entry={list.id}
        enterKeyHint="done"
        autoComplete="off"
        onFocus={() => {
          onFocus?.()
          requestAnimationFrame(revealEntry)
        }}
        placeholder={d.largeType || list.name.length > 16 ? 'Add' : 'Add to ' + list.name}
        aria-label={'Add to ' + list.name}
        value={v}
        onChange={(e) => set(e.target.value)}
      />
      {v.trim() && (
        <button className="strong" type="submit" onMouseDown={(e) => e.preventDefault()}>
          Add
        </button>
      )}
      {v.trim() && d.layout === 'phone' ? (
        <IconButton label="Hide keyboard" icon={KeyboardOff} onClick={() => input.current?.blur()} />
      ) : (
        <IconButton icon={Mic} label="Voice entry" onClick={() => d.show('listen', { id: list.id })} />
      )}
      <span className="srOnly" aria-live="polite">
        {last && <span key={last.id}>Added {last.text}</span>}
      </span>
    </form>
  )
}
export function ListRow({
  item,
  list,
  full = false,
  flash = false,
  onTick,
  onRestore,
}: {
  item: Item
  list: List
  full?: boolean
  flash?: boolean
  onTick?: () => void
  onRestore?: () => void
}) {
  const d = useDevice()
  const desktop = full && d.layout === 'mac'
  const remove = () => removeItem(d, item.id)
  const tick = () => {
    const result = tickItem(d, item.id, !item.ticked)
    if (!result) return
    if (item.ticked && !d.shared) {
      d.clearNotice()
      onRestore?.()
      return
    }
    if (!item.ticked) onTick?.()
    const message = item.ticked ? 'Back on the list' : 'Ticked off ' + item.text
    const entry = d.status.role === 'child' ? undefined : (result.entry ?? undefined)
    if (full && !d.shared) d.listActivity(list.id, message, entry)
    else d.alert(message, entry)
  }
  const open = () => d.show(d.adult ? 'itemMenu' : 'item', { id: list.id, itemId: item.id })
  const className = 'listRow line ' + (item.ticked ? 'checked ' : '') + (flash ? 'fresh' : '')
  const menu = useRowMenu(d.canOpenMenu, open)
  const who = d.entity(item.added?.person)
  const source = item.added?.screen
    ? 'Added on ' + item.added.screen
    : who
      ? 'Added by ' + who.name
      : 'Added here'
  const portrait =
    item.added?.screen || (!who && d.shared) ? (
      <Tv />
    ) : who && (d.shared || who.id !== d.me?.id) ? (
      <Face who={who} size={d.shared ? 32 : 22} ring={false} />
    ) : null
  const edit = () => d.editItem({ list: list.id, id: item.id, original: item.text, text: item.text })
  const row = (
    <div className={className}>
      <button
        {...menu}
        className={'line grow ' + (d.shared && full ? 'frameTick' : 'listTick')}
        type="button"
        role="checkbox"
        aria-label={item.text}
        aria-description={source}
        aria-checked={!!item.ticked}
        data-list-item={item.id}
        title={source + (desktop ? ' · Right-click for details' : ' · Hold for details')}
        onClick={tick}
      >
        <span className="tickCircle">{item.ticked && <Check />}</span>
        <span className="grow">{item.text}</span>
        {portrait}
      </button>
      {desktop && d.adult && (
        <IconButton
          icon={Ellipsis}
          className="itemActions"
          label={'Details for ' + item.text}
          onClick={open}
        />
      )}
    </div>
  )
  return full && d.adult && !desktop ? (
    <SwipeRemove name={item.text} edit={edit} remove={remove} revealed={d.route.reveal === item.id}>
      {row}
    </SwipeRemove>
  ) : (
    row
  )
}

export function Preview({ items }: { items: Item[] }) {
  const host = useRef<HTMLSpanElement>(null)
  const texts = items
    .slice(0, 4)
    .map((item: Item) => item.text)
    .join(', ')
  const [label, set] = useState('')
  useLayoutEffect(() => {
    const el = host.current!
    const observer = new ResizeObserver(measure)
    function measure() {
      const ctx = document.createElement('canvas').getContext('2d')
      if (!ctx) return
      const font = getComputedStyle(el)
      ctx.font = [font.fontWeight, font.fontSize, font.fontFamily].join(' ')
      let preview = ''
      for (const item of items.slice(0, 4)) {
        const next = preview ? preview + ', ' + item.text : item.text
        if (ctx.measureText(next).width > el.clientWidth - 2) break
        preview = next
      }
      set(preview)
    }
    measure()
    observer.observe(el)
    void document.fonts.ready.then(measure)
    return () => observer.disconnect()
  }, [texts])
  return (
    <small ref={host} className="listPreview">
      {label}
    </small>
  )
}
