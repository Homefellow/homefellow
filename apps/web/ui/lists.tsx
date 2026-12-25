import { usePersonalSplit } from './personalSplit'
import { VoiceEntry } from './voice/controls'
import { FrameBar } from './frameDisplay'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import {
  Keyboard,
  Undo2,
  X,
  Ellipsis,
  EllipsisVertical,
  Check,
  Lock,
  Plus,
  Trash2,
  Pencil,
  Mic,
  ChevronDown,
  ChevronUp,
  ChevronRight,
  CheckCheck,
  Share,
  Copy,
  Download,
} from 'lucide-react'
import { Field, Toggle } from './formControls'
import { Header, IndexAdd, IconButton, More } from './toolbar'
import { Sheet, Confirm } from './actionSheet'
import { Row, Message } from './tableRows'
import { Face } from './faces'
import { SymbolIcon } from './places'
import { useDevice, type ItemDraft } from './deviceContext'
import { useMacCommands } from './pageState'
import { dayName, time, inZone } from './date'
import {
  listDelivery,
  listForm,
  itemDelivery,
  editItem,
  removeItem,
  clearItems,
  removeList,
  shareList,
} from './listActions'
import { type Summary, Preview, type List, type Item, ListRow, AddItem } from './listRows'
import { PictureChoices } from './pictureChoices'
import { listCount, toGet, tickedOff } from './listTerms'

type DirectoryProps = { lists: Summary[]; chosen?: string; close?: () => void }
function listSummary(lists: Summary[]) {
  const amount = lists.reduce((n, l) => n + l.to_get, 0)
  return listCount(lists.length) + ' · ' + toGet(amount)
}
function MacListIndex({ lists, chosen }: DirectoryProps) {
  const d = useDevice()
  const column = useRef<HTMLDivElement>(null)
  const add = () => d.show('addList')
  useMacCommands((key) => {
    if (key !== 'n' || !d.adult) return false
    column.current?.querySelector<HTMLButtonElement>('.newListButton')?.click()
    return true
  })
  useLayoutEffect(() => {
    const el = column.current
    if (!el) return
    const reveal = () =>
      el
        .querySelector('.indexRow[aria-pressed=true]')
        ?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    const observer = new ResizeObserver(reveal)
    observer.observe(el)
    reveal()
    return () => observer.disconnect()
  }, [chosen, lists.length])
  return (
    <div ref={column} className="stack listIndex">
      <Header title="Lists" subtitle={listSummary(lists)}>
        {d.adult && (
          <button
            type="button"
            className="solid newListButton"
            aria-label="New list"
            title="New list"
            onClick={add}
          >
            <Plus />
            <span>New list</span>
          </button>
        )}
      </Header>
      <div className="listDirectory">
        {lists.map((l, i) => {
          const active = chosen === l.id
          const owners: string[] = l.added_by.filter((p: string) => p !== d.me?.id).slice(0, 3)
          const canManage = d.adult && l.made
          const more = () => d.show('listMore', { id: l.id })
          return (
            <div className={'line listChoice' + (active ? ' selected' : '')} key={l.id}>
              <button
                type="button"
                className="line indexRow grow"
                aria-pressed={active}
                onClick={() => {
                  if (!active) d.go('list', { id: l.id })
                }}
                onContextMenu={(e) => {
                  if (!canManage) return
                  e.preventDefault()
                  e.currentTarget.focus({ preventScroll: true })
                  more()
                }}
                onKeyDown={(e) => {
                  if (canManage && ((e.shiftKey && e.key === 'F10') || e.key === 'ContextMenu')) {
                    e.preventDefault()
                    more()
                    return
                  }
                  const at = ['ArrowDown', 'ArrowRight'].includes(e.key)
                    ? i + 1
                    : ['ArrowUp', 'ArrowLeft'].includes(e.key)
                      ? i - 1
                      : e.key === 'Home'
                        ? 0
                        : e.key === 'End'
                          ? lists.length - 1
                          : undefined
                  if (at == null || e.metaKey || e.altKey || e.ctrlKey || e.shiftKey) return
                  e.preventDefault()
                  const next = column.current?.querySelectorAll<HTMLButtonElement>('.indexRow')[at]
                  next?.focus({ preventScroll: true })
                  next?.click()
                }}
              >
                <span className="tileIcon">
                  <SymbolIcon name={l.icon || 'list'} />
                </span>
                <span className="grow">
                  {l.name}
                  <small>{toGet(l.to_get)}</small>
                </span>
                {l.private && (
                  <>
                    <Lock />
                    <span className="srOnly">Private</span>
                  </>
                )}
                {!!owners.length && (
                  <span className="contributors">
                    {owners.map((id) => (
                      <Face key={id} who={d.entity(id)} size={20} ring={false} />
                    ))}
                  </span>
                )}
              </button>
              {canManage && (
                <IconButton
                  icon={Ellipsis}
                  label={'Manage ' + l.name}
                  className="manageList"
                  onClick={more}
                />
              )}
            </div>
          )
        })}
      </div>
    </div>
  )
}
function ListIndex({ lists, chosen, close }: DirectoryProps) {
  const d = useDevice()
  const index = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    if (d.layout === 'tablet' && !d.android)
      index.current
        ?.querySelector('.indexRow[aria-pressed=true]')
        ?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  }, [chosen, d.layout, d.android])
  if (d.layout === 'mac') return <MacListIndex lists={lists} chosen={chosen} />
  const compact = d.android && d.wide
  return (
    <div ref={index} className="stack listIndex">
      {!d.shared && (
        <Header title="Lists" back={d.android || !d.wide} subtitle={d.android && listSummary(lists)}>
          {d.adult && <IndexAdd label="New list" onClick={() => d.show('addList')} />}
        </Header>
      )}
      <section className="card">
        {lists.map((l) => {
          const choose = () => {
            close?.()
            if (close && l.id === chosen) return
            if (d.route.name === 'list') d.go('list', { id: l.id })
            else d.push('list', { id: l.id })
          }
          if (d.shared)
            return (
              <button key={l.id} className="indexRow" aria-pressed={l.id === chosen} onClick={choose}>
                <span className="tileIcon">
                  <SymbolIcon name={l.icon ?? 'star'} />
                </span>
                <strong className="grow">{l.name}</strong>
                <span>{l.to_get}</span>
              </button>
            )
          const items = compact ? [] : d.read('list', { list: l.id }).list.to_get
          return (
            <button key={l.id} className="row indexRow" aria-pressed={l.id === chosen} onClick={choose}>
              <span className="tileIcon">
                <SymbolIcon name={l.icon ?? 'star'} />
              </span>
              <span className="grow">
                {l.name}
                {!compact && (
                  <>
                    <small>{toGet(l.to_get)}</small>
                    <Preview items={d.android ? items.slice(0, 3) : items} />
                  </>
                )}
              </span>
              {l.private && <Lock />}
              {compact && (
                <span className="indexCount" aria-label={l.to_get + ' to get'}>
                  {l.to_get}
                </span>
              )}
              <span className="contributors">
                {l.added_by
                  .filter((id: string) => id !== d.me?.id)
                  .slice(0, 3)
                  .map((id: string) => (
                    <Face key={id} who={d.entity(id)} size={22} ring={false} />
                  ))}
              </span>
              {d.android && !compact && <ChevronRight className="arrow" />}
            </button>
          )
        })}
      </section>
      {d.shared && <small>Removing things and new lists are for a phone.</small>}
    </div>
  )
}
function EditItem({ draft, finish }: { draft: ItemDraft; finish: (id: string) => void }) {
  const d = useDevice()
  const input = useRef<HTMLInputElement>(null)
  const [text, change] = useState(draft.text)
  useLayoutEffect(() => {
    const field = input.current
    if (!field || !d.active || field.closest('[inert]')) return
    const other = document.activeElement?.closest('.device')
    if (other && !other.contains(field)) return
    field.focus({ preventScroll: true })
    field.select()
    // The enclosing page restores its position and the checked drawer
    // measures its height after this row mounts. Reveal the complete row
    // once both are known, including when opening a list in landscape.
    const frame = requestAnimationFrame(() => {
      if (document.activeElement === field)
        field
          .closest('form')
          ?.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: 'instant' })
    })
    return () => cancelAnimationFrame(frame)
  }, [draft])
  function cancel() {
    d.editItem(null)
    finish(draft.id)
  }
  function save() {
    const words = text.trim()
    if (!words || !d.adult) return
    if (words === draft.original) return cancel()
    const result = editItem(d, draft.id, words)
    if (!result) return
    d.listActivity(draft.list, 'Item changed', result.entry ?? undefined)
    d.editItem(null)
    finish(result.id)
  }
  return (
    <form
      className="editListRow line"
      aria-label="Edit item"
      onSubmit={(e) => {
        e.preventDefault()
        save()
      }}
      onKeyDown={(e) => {
        if (e.nativeEvent.isComposing) return
        if (e.key === 'Escape') {
          e.preventDefault()
          cancel()
        } else if ((e.metaKey || e.ctrlKey) && e.key === 'Enter') {
          e.preventDefault()
          save()
        }
      }}
    >
      <input
        aria-label="Item"
        className="grow"
        ref={input}
        placeholder="Name"
        autoComplete="off"
        enterKeyHint="done"
        value={text}
        onChange={(e) => {
          draft.text = e.target.value
          change(draft.text)
        }}
      />
      <div className="line">
        <IconButton label="Cancel" icon={X} onClick={cancel} />
        <button type="submit" className="icon" aria-label="Save" disabled={!text.trim()}>
          <Check />
        </button>
      </div>
    </form>
  )
}
// Keep the core ranking. A tap on an existing row already checks or restores it.
function ShoppingList({ list, wide }: { list: List; wide: boolean }) {
  const [deliverItem] = useState(itemDelivery)
  const d = useDevice()
  const mac = d.layout === 'mac'
  const [showTicks, expand] = useState(!!d.route.drawer)
  const draft = d.adult && !d.shared && d.itemDraft?.list === list.id ? d.itemDraft : undefined
  const editingTicked = draft && list.ticked.some((item: Item) => item.id === draft.id)
  const done = mac || showTicks
  const shareInMenu = d.android && d.adult && list.made && d.width < 1200
  useLayoutEffect(() => {
    if (editingTicked) expand(true)
  }, [draft, editingTicked])
  const chips = list.suggestions
  const activity = d.recentItem?.list === list.id ? d.recentItem : undefined
  const [fresh, mark] = useState('')
  const [striking, strike] = useState<{ item: Item; index: number }>()
  const host = useRef<HTMLDivElement>(null)
  const drawer = useRef<HTMLElement>(null)
  // A remote tick should carry the editor into the checked rows with its
  // text intact. A replacement or removal must not recreate the old item.
  useLayoutEffect(() => {
    if (!draft) return
    const current = [...list.to_get, ...list.ticked].find((item) => item.id === draft.id)
    if (current && current.text === draft.original) return
    d.editItem(null)
    d.alert('This item changed on another device. Check the list before editing again.')
  }, [draft, list])
  const finishEdit = (id: string) => {
    requestAnimationFrame(() => {
      const row = host.current?.querySelector<HTMLElement>('[data-list-item="' + CSS.escape(id) + '"]')
      row?.focus({ preventScroll: true })
      row?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    })
  }
  useLayoutEffect(() => {
    if (!mac || !d.route.drawer) return
    const rows = drawer.current?.querySelector<HTMLElement>('.checkedRows')
    if (rows) rows.scrollTop = rows.scrollHeight
  }, [mac, d.route.drawer])
  useLayoutEffect(() => {
    const el = drawer.current,
      device = el?.closest<HTMLElement>('.device')
    if (!el || !device) return
    const measure = () => device.style.setProperty('--drawer-height', el.offsetHeight + 'px')
    const observer = new ResizeObserver(measure)
    observer.observe(el)
    measure()
    return () => {
      observer.disconnect()
      device.style.removeProperty('--drawer-height')
    }
  }, [!!list.ticked.length])
  useEffect(() => {
    if (!fresh) return
    const timer = setTimeout(() => mark(''), 1600)
    host.current?.querySelector('.fresh')?.scrollIntoView({ block: 'nearest', behavior: 'instant' })
    return () => clearTimeout(timer)
  }, [fresh])
  useEffect(() => {
    if (!striking) return
    const timer = setTimeout(
      () => strike(undefined),
      matchMedia('(prefers-reduced-motion: reduce)').matches ? 100 : 320,
    )
    return () => clearTimeout(timer)
  }, [striking])
  const clear = () => {
    if (clearItems(d, list.id, 'Cleared. They’re still among the chips.')) expand(false)
  }
  const count = toGet(list.to_get.length)
  const cleared = !!(list.ticked.length || list.chips.length)
  const active = list.to_get.map((item: Item, index: number) =>
    draft && draft.id === item.id ? (
      <EditItem
        key={item.id}
        draft={draft}
        finish={(id) => {
          finishEdit(id)
          if (id !== draft.id) mark(id)
        }}
      />
    ) : (
      <ListRow
        item={item}
        list={list}
        full
        flash={fresh === item.id}
        onTick={() => {
          if (!d.shared) strike({ item, index })
        }}
        key={item.id}
      />
    ),
  )
  if (striking && !list.to_get.some((i: Item) => i.id === striking.item.id))
    active.splice(
      striking.index,
      0,
      <div key="strike" className="line listRow striking" aria-hidden="true">
        <Check />
        <span>{striking.item.text}</span>
      </div>,
    )

  return (
    <div ref={host} className="stack shopping">
      {d.shared ? (
        <div className="line frameListHeading">
          <h2 className="grow">{list.name}</h2>
          <IconButton
            icon={Keyboard}
            label="Type it"
            className="chip"
            onClick={() => d.show('type', { id: list.id })}
          />
          <button
            className="solid"
            aria-label="Say it with voice entry"
            onClick={() => d.show('listen', { id: list.id })}
          >
            <Mic />
            Say it
          </button>
        </div>
      ) : (
        <Header
          title={
            mac ? (
              <>
                <span className="tileIcon">
                  <SymbolIcon name={list.icon || 'list'} />
                </span>
                {list.name}
              </>
            ) : (
              list.name
            )
          }
          back={!wide}
          subtitle={
            count + (!d.android && list.ticked.length ? ' · ' + tickedOff(list.ticked.length) : '')
          }
        >
          <span className="srOnly" aria-live="polite" role={activity && 'status'}>
            {activity?.message}
          </span>
          {activity?.undo && (
            <IconButton icon={Undo2} className="pill" label="Undo" onClick={activity.undo} />
          )}
          {!d.shared && !list.private && !shareInMenu && (
            <IconButton
              className="pill"
              icon={Share}
              label="Share"
              onClick={() => d.show('shareList', { id: list.id })}
            />
          )}
          {list.private && <Lock />}
          {d.adult &&
            list.made &&
            (d.android ? (
              <IconButton
                icon={EllipsisVertical}
                label="List options"
                onClick={() => d.show('listMore', { id: list.id, shareInMenu })}
              />
            ) : (
              <More onClick={() => d.show('listMore', { id: list.id })} />
            ))}
        </Header>
      )}
      {!d.shared && <AddItem list={list} added={mark} onFocus={() => expand(false)} />}
      {!!chips.length && (
        <div className="line regulars" role="group" aria-label="Add again">
          {d.shared && <span>Often</span>}
          {mac && <small>Add again</small>}
          {chips.map((text: string) => (
            <button
              className="chip"
              aria-label={'Add ' + text}
              key={text}
              onFocus={(e) => e.currentTarget.scrollIntoView({ block: 'nearest', inline: 'nearest' })}
              onClick={() => {
                const r = deliverItem(d, list.id, text)
                if (!r) return
                mark(r.id)
                if (d.shared) d.alert('Added ' + text, r.entry ?? undefined)
                else
                  d.listActivity(
                    list.id,
                    'Added ' + text,
                    d.status.role === 'child' ? undefined : (r.entry ?? undefined),
                  )
              }}
            >
              <Plus />
              {text}
            </button>
          ))}
        </div>
      )}
      {(mac || d.android) && (
        <div className="line rulesHeader">
          <strong>To get</strong>
          <span>{list.to_get.length}</span>
          {mac && !!active.length && <small>Click one to tick it off</small>}
          {d.android && d.adult && !!list.to_get.length && !d.largeType && (
            <small>Swipe for options</small>
          )}
        </div>
      )}
      <section
        className="card ruled"
        onFocusCapture={(e) => {
          if (drawer.current && e.target.matches(':focus-visible')) {
            // Sticky content is outside normal scrollIntoView calculations in
            // some engines. Only move this list, never an adjacent pane.
            const el = e.target
            const scroller = wide ? host.current : host.current?.closest<HTMLElement>('.scroll')
            if (!scroller) return
            const bounds = el.getBoundingClientRect()
            const floor = drawer.current.getBoundingClientRect().top - 6
            const top = scroller.getBoundingClientRect().top + 6
            if (bounds.bottom > floor) scroller.scrollTop += bounds.bottom - floor
            else if (bounds.top < top) scroller.scrollTop -= top - bounds.top
          }
        }}
      >
        {active}
        {mac && !active.length && (
          <div className="line listEmpty">
            {cleared ? <CheckCheck /> : <SymbolIcon name={list.icon || 'list'} />}
            <div>
              <strong>{cleared ? 'All clear' : 'Nothing on this list yet'}</strong>
              <small>
                {chips.length
                  ? 'Type above, or add something again with one click.'
                  : cleared
                    ? 'Type above to add the next thing.'
                    : 'Type above to add the first thing.'}
              </small>
            </div>
          </div>
        )}
        {!mac && !active.length && (d.android || list.ticked.length > 0 || d.layout !== 'phone') && (
          <Message>
            {d.shared
              ? 'Nothing on ' + list.name.toLowerCase() + '. Tap the keyboard to add an item.'
              : list.ticked.length
                ? 'All caught up.'
                : 'Nothing to get.'}
          </Message>
        )}
      </section>
      {!!list.ticked.length && (
        <section
          className={d.shared ? 'frameTicked' : 'tickedDrawer'}
          ref={d.shared ? undefined : drawer}
        >
          <div className="line">
            {mac ? (
              <div className="line rulesHeader grow">
                <strong>Ticked off</strong>
                <span>{list.ticked.length}</span>
              </div>
            ) : (
              <button
                className="disclosure line grow"
                aria-expanded={done}
                onClick={() => expand(!done)}
              >
                {d.android ? (
                  <>
                    Ticked off <span className="indexCount">{list.ticked.length}</span>
                    {done ? <ChevronDown /> : <ChevronRight />}
                  </>
                ) : (
                  <>
                    {!d.shared && (done ? <ChevronDown /> : <ChevronUp />)}
                    {tickedOff(list.ticked.length)}
                    {d.shared && (done ? <ChevronUp /> : <ChevronDown />)}
                  </>
                )}
              </button>
            )}
            {d.adult && (d.android ? list.made : done && (!mac || list.made)) && (
              <button className="strong" onClick={clear}>
                Clear
              </button>
            )}
          </div>
          {done && (
            <section className="checkedRows">
              {list.ticked.map((item: Item) =>
                draft && draft.id === item.id ? (
                  <EditItem key={item.id} draft={draft} finish={finishEdit} />
                ) : (
                  <ListRow full item={item} list={list} key={item.id} onRestore={() => mark(item.id)} />
                ),
              )}
            </section>
          )}
        </section>
      )}
    </div>
  )
}
export function Lists() {
  const d = useDevice()
  const pane = usePersonalSplit('Lists')
  const lists: Summary[] = d.read('lists').lists
  const wide = d.shared || d.layout === 'mac' || (d.wide && d.route.mode !== 'index')
  const target = lists.find((l) => l.id === d.route.id)
  const gone = d.layout === 'mac' && d.route.name === 'list' && !!d.route.id && !target
  const editing = d.adult && d.itemDraft && lists.find((l) => l.id === d.itemDraft!.list)
  const selected = target || editing || (wide && !gone ? lists[0] : undefined)
  const list = selected && d.read('list', { list: selected.id }).list
  // On Android the first list is a real selection. Keep it open when
  // folding the device, even if its only interaction was typing a draft.
  useLayoutEffect(() => {
    if (d.android && wide && !target && selected) d.go('list', { id: selected.id })
  }, [d.android, wide, target?.id, selected?.id])
  return (
    <>
      {d.shared && <FrameBar title="Lists" />}
      <div
        className={d.shared ? 'frameLists card' : wide ? 'masterDetail listsSplit' : 'stack'}
        {...pane.panes}
      >
        {pane.toggle}
        {pane.index && (wide || !list) && (
          <ListIndex
            lists={lists}
            chosen={selected?.id}
            close={pane.browsing ? pane.reveal : undefined}
          />
        )}
        {gone && <Message>This list is no longer available. Choose another list.</Message>}
        {list && <ShoppingList key={list.id} list={list} wide={wide} />}
      </div>
    </>
  )
}
function ListForm({ list: current }: { list?: List }) {
  const [list] = useState(current)
  const d = useDevice()
  const [v, set] = useState<string>(list?.name || '')
  const [icon, choose] = useState<string>(list?.icon || 'list')
  const [hidden, hide] = useState(!!list?.private)
  const [deliver] = useState(listDelivery)
  const save = () => {
    const form = listForm(list, v, icon, hidden)
    if (!form) return d.finish()
    const result = deliver(form, ({ op, args }, token, refused) =>
      d.write(
        op,
        args,
        list ? 'List saved' : 'List added',
        (error) => {
          refused()
          d.alert(error.message)
        },
        token,
      ),
    )
    if (!result) return
    if (list) d.finish()
    else d.push('list', { id: result.id })
  }
  return (
    <Sheet
      title={list ? 'Edit list' : 'New list'}
      submit={save}
      label={list ? 'Save' : !v.trim() && d.layout !== 'mac' ? 'Give it a name' : 'Add list'}
      actionsBelow={d.layout === 'mac'}
      disabled={!v.trim()}
    >
      <Field label="Name" value={v} change={set} placeholder="Costco" required focus />
      <PictureChoices selected={icon} choose={choose} />
      {!list?.groceries && (
        <Toggle label="Private" note="Never shown on a Family Screen." on={hidden} change={hide} />
      )}
    </Sheet>
  )
}
function ShareList({ list }: { list: List }) {
  const d = useDevice()
  const text = [list.name, ...list.to_get.map((item: Item) => '• ' + item.text)].join('\n')
  const field = useRef<HTMLTextAreaElement>(null)
  async function copy() {
    try {
      await navigator.clipboard.writeText(text)
      d.alert('Copied')
      d.close()
    } catch {
      field.current?.focus()
      field.current?.select()
      d.alert('Use Copy to keep the selected text.')
    }
  }
  function download() {
    const url = URL.createObjectURL(new Blob([text], { type: 'text/plain;charset=utf-8' }))
    const a = document.createElement('a')
    a.download = 'shopping-list.txt'
    a.href = url
    a.click()
    setTimeout(() => URL.revokeObjectURL(url), 3000)
  }
  return (
    <Sheet title="Share list">
      <p>Only the things left to get. Copy the list or save it on this device.</p>
      <textarea ref={field} rows={8} readOnly aria-label="List to share" value={text} />
      <button className="solid" type="button" onClick={copy}>
        <Copy />
        Copy list
      </button>
      <button className="soft" type="button" onClick={download}>
        <Download />
        Save as text
      </button>
    </Sheet>
  )
}

function ItemSheet({ item }: { item: Item }) {
  const d = useDevice(),
    s = d.sheet!
  const [text, set] = useState<string>(item.text)
  const wall = item.added?.at ? inZone(d.household.time_zone, new Date(item.added.at)) : null
  const owner = item.added?.screen || d.entity(item.added?.person)?.name || 'the household'
  const source = useRef<HTMLElement>(null)
  // Position from the rendered row so a saved scenario, a rotation and an
  // actual tap all use the same target, including under preview scaling.
  useLayoutEffect(() => {
    const frame = source.current?.closest<HTMLElement>('.itemMenu')
    const device = frame?.closest('.device')
    if (!frame || !device || !d.active) return
    const target = device.querySelector<HTMLElement>('[data-list-item="' + CSS.escape(item.id) + '"]')
    if (!target) return
    const place = () => {
      const bounds = frame.getBoundingClientRect()
      const box = target.getBoundingClientRect()
      if (!bounds.width || !box.width) return
      frame.style.setProperty(
        '--target-x',
        (100 * (box.left + box.width / 2 - bounds.left)) / bounds.width + '%',
      )
      frame.style.setProperty('--target-y', (100 * (box.top - bounds.top)) / bounds.height + '%')
    }
    const observer = new ResizeObserver(place)
    observer.observe(frame)
    observer.observe(target)
    place()
    return () => observer.disconnect()
  }, [item.id, d.active, d.layout, d.width])
  const origin = (
    <small ref={source} className="itemSource">
      Added {item.added?.screen ? 'on' : 'by'} {owner}
      {wall && (
        <time>
          {dayName(wall.slice(0, 10), d.today)} · {time(wall)}
        </time>
      )}
    </small>
  )
  const save = () => {
    const changed = editItem(d, item.id, text.trim())
    if (!changed) return
    if (s.id && ['list', 'lists'].includes(d.route.name))
      d.listActivity(s.id, 'Item changed', changed.entry ?? undefined)
    else d.alert('Item changed', changed.entry ?? undefined)
    d.finish()
  }
  const remove = () => {
    if (removeItem(d, item.id)) d.close()
  }
  if (s.name === 'itemMenu' && d.adult)
    return (
      <Sheet title={item.text}>
        {origin}
        <section className="card">
          <Row
            icon={<Pencil />}
            title="Edit"
            onClick={() => {
              if (d.layout !== 'mac' && ['list', 'lists'].includes(d.route.name)) {
                d.editItem({ list: s.id!, id: item.id, original: item.text, text: item.text })
                d.close()
              } else d.show('item', { id: s.id, itemId: item.id })
            }}
          />
          <Row icon={<Trash2 />} title="Remove" className="danger" onClick={remove} />
        </section>
      </Sheet>
    )
  return (
    <Sheet
      title={d.adult ? 'Edit item' : 'List item'}
      submit={d.adult ? save : undefined}
      disabled={!text.trim() || text.trim() === item.text}
    >
      {d.adult ? <Field label="Item" value={text} change={set} focus /> : <h2>{item.text}</h2>}
      {origin}
    </Sheet>
  )
}
function TypeItem({ list }: { list: List }) {
  const [deliverItem] = useState(itemDelivery)
  const d = useDevice()
  const [value, change] = useState('')
  const [added, remember] = useState<string[]>([])
  const input = useRef<HTMLInputElement>(null)
  function add() {
    const text = value.trim()
    if (!text) return
    if (deliverItem(d, list.id, text)) {
      remember((rows) => [text, ...rows])
      change('')
      input.current?.focus()
    }
  }
  const title = 'Add to ' + list.name.toLowerCase()
  return (
    <Sheet title={title}>
      <div className="line">
        <input
          className="grow"
          autoFocus
          ref={input}
          aria-label={title}
          placeholder="Peanut butter"
          value={value}
          onChange={(e) => change(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && !e.nativeEvent.isComposing) {
              e.preventDefault()
              add()
            }
          }}
        />
        <button className="solid" type="button" disabled={!value.trim()} onClick={add}>
          Add
        </button>
      </div>
      <small>Each item stays here while you add the next.</small>
      <section className="stack" aria-live="polite">
        {added.map((text, i) => (
          <div className="line" key={added.length - i}>
            <Check />
            {text}
          </div>
        ))}
      </section>
    </Sheet>
  )
}
export function ListSheet() {
  const d = useDevice(),
    s = d.sheet!
  if (s.name === 'addList') return <ListForm />
  const id = s.id
  if (!id || !d.read('lists').lists.some((v: Summary) => v.id === id))
    return (
      <Sheet title="Lists">
        <Message>This list is no longer available here.</Message>
      </Sheet>
    )
  const l = d.read('list', { list: id }).list
  if (s.name === 'item' || s.name === 'itemMenu') {
    const item = [...l.to_get, ...l.ticked].find((i) => i.id === s.itemId)
    return item ? (
      <ItemSheet item={item} />
    ) : (
      <Sheet title="List item">
        <Message>This item is no longer on the list.</Message>
      </Sheet>
    )
  }
  if (s.name === 'shareList')
    return !l.private && !d.shared ? (
      <ShareList list={l} />
    ) : (
      <Sheet title="List">
        <Message>This list can’t be shared.</Message>
      </Sheet>
    )
  if (s.name === 'type') return <TypeItem key={l.id} list={l} />
  if (s.name === 'listen') return <VoiceEntry key={l.id} list={l.id} name={l.name} />
  if (s.name === 'editList') return <ListForm list={l} />
  if (s.name === 'removeList')
    return (
      <Confirm
        title={'Delete ' + l.name + '?'}
        cancelLabel={d.layout === 'mac' ? 'Cancel' : undefined}
        label={d.layout === 'mac' ? 'Delete ' + l.name : 'Delete'}
        text="This removes this list and its items from everyone’s devices."
        action={() => {
          if (removeList(d, id)) {
            if (d.layout === 'mac' && d.route.id && d.route.id !== id) d.finish()
            else d.go('lists')
          }
        }}
      />
    )
  return (
    <Sheet title={l.name}>
      <section className="card">
        {d.android && s.shareInMenu && !l.private && d.adult && l.made && (
          <Row title="Share" icon={<Share />} onClick={() => d.show('shareList', { id })} />
        )}
        {l.ticked.length > 0 ? (
          <Row
            title="Clear ticked off"
            icon={<CheckCheck />}
            onClick={() => {
              if (clearItems(d, id, 'Cleared. Regulars still appear above the list.')) d.close()
            }}
          />
        ) : (
          <Message>Nothing ticked off.</Message>
        )}
        <Row title="Edit list" icon={<Pencil />} onClick={() => d.show('editList', { id })} />
        {!l.groceries && (
          <>
            <Row
              title={l.private ? 'Show on family screens' : 'Keep off family screens'}
              icon={<Lock />}
              onClick={() => {
                if (shareList(d, id, !l.private)) d.close()
              }}
            />
            <Row
              title="Delete list"
              className="danger"
              icon={<Trash2 />}
              onClick={() => d.show('removeList', { id })}
            />
          </>
        )}
      </section>
    </Sheet>
  )
}
