import { selectedHub } from './hub'
import { useState, useEffect, useRef } from 'react'
import { SquarePen, X, Trash2, MessageSquare, CalendarDays } from 'lucide-react'
import { IconButton } from '../toolbar'
import { Face } from '../faces'
import { SearchBox } from '../formControls'
import { Message, Row } from '../tableRows'
import { useDevice } from '../deviceContext'
import { showsChatDrawer } from '../screenPlacement'
import { inZone, time, format, plus } from '../date'
import { SwipeRemove, useRowMenu } from '../swipe'
import type { Reply } from '../contracts'
import { askPlace, conversation } from './controller'

import { demoDevice } from './playback'
type Chat = Reply<'ask_chats'>['chats'][number] & { when: string }

function searchText(text: string) {
  return text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()
}
function ChatEntry({ chat, select }: { chat: Chat; select: (id: string) => void }) {
  const d = useDevice()
  const talk = conversation(d)
  const current = chat.id === talk.current
  const selected = chat.id === talk.chat
  const remove = () => d.show('deleteChat', { chat: chat.id })
  const menu = useRowMenu(!current, remove)
  const row = (
    <div className={'line chatLine ' + (selected ? 'selected' : '')}>
      <button
        type="button"
        className="grow"
        aria-current={selected || undefined}
        onClick={() => select(chat.id)}
        {...menu}
        onKeyDown={(e) => {
          if (!current && e.key === 'Delete') {
            e.preventDefault()
            remove()
          } else menu.onKeyDown(e)
        }}
      >
        <strong>{chat.title}</strong>
        <small className="chatWhen">
          {chat.about?.map((a) => (
            <Face key={a.entity} size={21} who={d.entity(a.entity) || a} ring={false} />
          ))}
          {chat.days && <CalendarDays aria-hidden />}
          {chat.when}
          {current ? ' · Thinking…' : ''}
        </small>
      </button>
      <IconButton
        label={'Delete chat ' + chat.title}
        icon={Trash2}
        disabled={current}
        onClick={remove}
      />
    </div>
  )
  if (current || d.layout === 'mac') return row
  return (
    <SwipeRemove name={'chat ' + chat.title} remove={remove}>
      {row}
    </SwipeRemove>
  )
}

export function Chats({ drawer = false, desktop = false }: { drawer?: boolean; desktop?: boolean }) {
  const d = useDevice(),
    talk = conversation(d)
  const [q, set] = useState('')
  const column = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (!desktop) return
    d.pageKeys.set(d.route, (key) => {
      if (key !== 'f') return false
      const input = column.current?.querySelector('input')
      input?.select()
      input?.focus()
      return !!input
    })
    return () => {
      d.pageKeys.delete(d.route)
    }
  }, [desktop, d.route])
  const chats = d.read('ask_chats').chats
  const needle = searchText(q.trim())
  const filtered = chats.filter(
    (c) => !needle || [c.title, ...c.questions].some((t) => searchText(t).includes(needle)),
  )
  function select(id?: string) {
    if (id) talk.select(id)
    else talk.newChat(d)
    if (drawer) {
      if (d.route.name === 'askVoice') d.go('ask')
      else d.close()
    }
  }
  const groups: Record<string, Chat[]> = {}
  for (const c of filtered) {
    const wall = inZone(d.household.time_zone, new Date(c.last_at))
    const day = wall.slice(0, 10)
    const group =
      day >= d.today
        ? 'Today'
        : day === plus(d.today, -1)
          ? 'Yesterday'
          : day >= plus(d.today, -6)
            ? 'Earlier this week'
            : 'Earlier'
    const when =
      day >= plus(d.today, -1)
        ? time(wall)
        : day >= plus(d.today, -6)
          ? format(day, { weekday: 'long' })
          : format(day)
    ;(groups[group] ??= []).push({ ...c, when })
  }
  return (
    <div ref={column} className="stack chats">
      {!desktop && (
        <div className="line chatStart">
          <button type="button" className="line startChat grow" onClick={() => select()}>
            <SquarePen />
            New chat
          </button>
          {drawer && showsChatDrawer(d) && <IconButton label="Close" icon={X} onClick={d.close} />}
        </div>
      )}
      {!!chats.length && (
        <div className="wrap chatSearch">
          <SearchBox value={q} change={set} placeholder="Search chats" />
          {!desktop && (
            <button
              type="button"
              className="plain"
              data-empty={!q}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => {
                set('')
                column.current?.querySelector('input')?.blur()
              }}
            >
              Cancel
            </button>
          )}
        </div>
      )}
      <div className="chatHistory">
        {!chats.length ? (
          <div className="emptyCollection stack">
            <MessageSquare />
            No chats yet.
          </div>
        ) : !filtered.length ? (
          <Message>No matching chats.</Message>
        ) : (
          Object.entries(groups).map(([label, items]) => (
            <section key={label}>
              <h3>{label}</h3>
              {items.map((c) => (
                <ChatEntry key={c.id} chat={c} select={select} />
              ))}
            </section>
          ))
        )}
      </div>
      {!desktop && (drawer || talk.chat || demoDevice(d)) && <small>Chats stay on this device.</small>}
      <Row
        title="Ask uses"
        note={selectedHub(d) ? 'Through your home hub' : askPlace(d)}
        onClick={() => d.show('askSettings')}
      />
    </div>
  )
}
