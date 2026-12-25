import { useState } from 'react'
import {
  BookUser,
  CalendarDays,
  ClockArrowDown,
  History,
  FileText,
  ListChecks,
  Search,
  ShoppingBasket,
} from 'lucide-react'
import { Face } from '../faces'
import { useDevice, type DeviceState } from '../deviceContext'
import { trailItems, type TrailItem } from './trail'

const icons: Record<string, typeof FileText> = {
  whats_on: CalendarDays,
  events_between: CalendarDays,
  todos: ListChecks,
  last_done: ClockArrowDown,
  history: History,
  lists: ShoppingBasket,
  address_book: BookUser,
  search: Search,
}

function destination(d: DeviceState, row: TrailItem, target?: ReturnType<DeviceState['entity']>) {
  if (!row.found) return
  const date = row.from
  if (date) return () => d.push('day', { date })
  if (row.entity) return target && !target.left ? () => d.push('entity', { id: target.id }) : undefined
  if (row.lookup === 'todos') return () => d.push('todos')
  if (row.hub) return
  if (row.lookup === 'lists' && d.appAccess.has('lists')) return () => d.push('lists')
  if (row.lookup === 'address_book' && d.appAccess.has('contacts')) return () => d.push('contacts')
}

export function Trail({ items, active = false }: { items: TrailItem[]; active?: boolean }) {
  const d = useDevice()
  const [more, expand] = useState(false)
  const chips = trailItems(items, d.today, d.pref('testing.askShowNothing', true))
  if (!chips.length) return null
  const folded = !more && chips.length > 5
  return (
    <div className="stack smallGap">
      <small>{active ? 'Looking' : 'Looked at'}</small>
      <div className="wrap trail">
        {chips.slice(0, folded ? 4 : undefined).map(({ title, row, key }) => {
          // An old chip never opens a different person with the same name.
          const target = row.entity ? d.entity(row.entity) : undefined
          const Glyph = icons[row.lookup] || FileText
          const open = destination(d, row, target)
          const content = (
            <>
              {target ? <Face who={target} size={20} /> : <Glyph aria-hidden />}
              {title}
            </>
          )
          return (
            <button
              type="button"
              key={key}
              className={'chip' + (row.found ? '' : ' missed')}
              disabled={!open}
              onClick={open}
            >
              {content}
            </button>
          )
        })}
        {folded && (
          <button type="button" className="chip" onClick={() => expand(true)}>
            +{chips.length - 4}
          </button>
        )}
      </div>
    </div>
  )
}
