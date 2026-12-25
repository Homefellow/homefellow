import type { DeviceState } from './deviceContext'
import type { DueTodo } from './todayReading'
import { format, plus } from './date'
import { before, findTodo, lengthLabel, whyStopped } from './todoActions'

function dueLine(d: DeviceState, t: DueTodo) {
  const day = t.due
  if (!day) return 'No date'
  if (t.overdue || day < d.today)
    return 'Was due ' + (day > plus(d.today, -7) ? format(day, { weekday: 'long' }) : format(day))
  if (day === d.today) return 'Due today'
  if (day === plus(d.today, 1)) return 'Due tomorrow'
  // A shared screen only gets its projected row. Fetching a personal
  // sheet here could disclose the name of a linked private task.
  const timing = d.shared ? undefined : findTodo(d, t.id)?.timing
  const linked = timing?.event
    ? d.read('events').events.find((e) => e.id === timing.event && !e.gone)?.title
    : timing?.todo &&
      d.read('due', { today: d.today }).todos.find((other) => other.id === timing.todo)?.title
  if (!linked || timing?.days_before === undefined) return 'By ' + format(day)
  const date = day < plus(d.today, 7) ? format(day, { weekday: 'long' }) : format(day)
  const prefix = before(timing.days_before)
  return date + ', ' + prefix[0].toLowerCase() + prefix.slice(1) + ' ' + linked
}

export function taskCaption(d: DeviceState, t: DueTodo) {
  return t.stopped ? (
    whyStopped(t.stopped)
  ) : t.repeats && !t.overdue && (!t.due || t.due >= d.today) ? (
    <>
      {t.repeats_every ? 'Every ' + lengthLabel(t.repeats_every) + (t.due ? ', next ' : '') : 'Next '}
      {t.target && t.week_of ? (
        <>
          {'the week of ' + format(t.week_of)}
          {t.due && <span className="srOnly">{'. Target date ' + format(t.due)}</span>}
        </>
      ) : (
        t.due && format(t.due)
      )}
    </>
  ) : (
    dueLine(d, t)
  )
}
