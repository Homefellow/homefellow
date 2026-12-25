import type { Source } from '../contracts/ask'
import type { Reply } from '../contracts'
import { format, plus } from '../date'

export type TrailItem = Source['lookup'] & { hub?: true }
type SavedLine = Reply<'ask_chat'>['lines'][number]
// Hub turns stay in this tab. They have no stored time or actionable proposals.
export type HubLine = Pick<SavedLine, 'id' | 'speaker' | 'text'> & {
  hub: true
  looked_up: TrailItem[]
  ending: 'answered' | null
  proposals?: never
  timings?: never
}
export type ChatLine = (SavedLine & { hub?: false }) | HubLine

// Labels always come from the lookup's structured target and result. The
// person's question and the model's answer are never inputs to navigation.
function calendarSpan(row: TrailItem, today: string) {
  const asked = row.asked?.trim()
  if (asked && !/\p{N}/u.test(asked)) return asked[0].toUpperCase() + asked.slice(1)
  const { from } = row
  if (!from) return asked || 'The calendar'
  const to = row.to ?? from
  if (from !== to)
    return (
      format(from) + ' to ' + (from.slice(0, 7) === to.slice(0, 7) ? Number(to.slice(8)) : format(to))
    )
  if (today === from) return 'Today'
  if (from === plus(today, 1)) return 'Tomorrow'
  return format(from, { weekday: 'long', month: 'long', day: 'numeric' })
}

export function trailLabel(row: TrailItem, today: string): string {
  const { name, asked, found, lookup } = row
  const quoted = '“' + asked + '”'
  switch (lookup) {
    case 'whats_on':
    case 'events_between': {
      const days: string = calendarSpan(row, today)
      const relative = /^(Today|Tomorrow|This|Next)\b/.test(days)
      const mid = relative ? days[0].toLowerCase() + days.slice(1) : days
      if (!found) return name ? 'Nothing for ' + name : (relative ? 'Nothing ' : 'Nothing on ') + mid
      return name ? name + ', ' + mid : days
    }
    case 'entity_page':
    case 'find_entity':
      return found ? name || asked || 'A page' : asked ? 'No page for ' + quoted : 'No page'
    case 'todos':
      return (found ? 'To-dos' : 'No to-dos') + (name ? ' about ' + name : '')
    case 'last_done': {
      if (!found) return asked ? 'Nothing on ' + quoted : 'Nothing on when it was done'
      const title = row.matched?.split(' → ').at(-1)
      if (title && title !== row.matched && title !== 'nothing') return title
      return asked ? 'When ' + asked + ' was done' : 'When it was done'
    }
    case 'search':
      return found ? (asked ? quoted : 'Search') : asked ? 'Nothing about ' + quoted : 'Nothing found'
    case 'address_book':
      return found ? 'The address book' : 'Nothing in the address book'
    case 'history': {
      const subject = name || asked
      if (!found) return 'Nothing found'
      return subject ? subject + (subject.endsWith('s') ? '’' : '’s') + ' history' : 'History'
    }
    case 'lists':
      if (row.hub) return 'Your home'
      return found ? name || asked || 'Lists' : 'No matching lists'
    default:
      return found ? name || asked || 'Your home' : 'Nothing found'
  }
}

export function trailItems(rows: TrailItem[], today: string, showNothing = true) {
  const seen = new Set<string>()
  const items = []
  for (const row of rows) {
    if (!row.found && !showNothing) continue
    const title = trailLabel(row, today)
    const key = JSON.stringify(
      row.found
        ? row.from
          ? ['days', row.from, row.to, row.entity]
          : row.entity
            ? // When something was done is not its page: keep both chips for one record.
              row.lookup === 'last_done'
              ? ['last_done', row.entity, title]
              : ['entity', row.entity]
            : ['words', title]
        : ['none', title],
    )
    if (seen.has(key)) continue
    seen.add(key)
    items.push({ key, title, row })
  }
  return items
}
