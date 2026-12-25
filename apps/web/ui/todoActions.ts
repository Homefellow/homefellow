import { decode, type Checked } from './decode'
import { editableTodo, type todo } from './contracts/planning'
import type { DeviceState } from './deviceContext'
import { Refusal } from './core'
import type { DueTodo } from './todayReading'
import type { Args, Call } from './contracts'
import { saveDelivery } from './saveDelivery'
import { format } from './date'

export function findTodo(d: DeviceState, id?: string) {
  if (!id || d.shared) return
  try {
    const t = d.read('todo', { todo: id, today: d.today }).todo
    if (t?.due && !t.gone) return decode(editableTodo, t)
  } catch (error) {
    if (!(error instanceof Refusal) || !['not_there', 'row_not_there', 'private'].includes(error.code))
      throw error
  }
}

export function appointmentDraft(t: Checked<typeof editableTodo>, today: string) {
  const day = t.due.week_of || t.due.due
  return { title: t.title, who: t.about, booking: t, day: day && day > today ? day : today }
}

// Keep an open picker tied to the reviewed round. Rust repeats the check during save.
export function bookingOpen(d: DeviceState, t: Checked<typeof editableTodo>) {
  const current = findTodo(d, t.id)
  return current?.edit_revision === t.edit_revision && current.due.repeats && current.due.open
}

export function bookingFor(t: Checked<typeof editableTodo>) {
  return { todo: t.id, revision: t.edit_revision }
}

export function before(n: number) {
  if (n === 0) return 'The same day as'
  if (n === 1) return 'The day before'
  if (n === 7) return 'A week before'
  return n % 7 === 0 ? n / 7 + ' weeks before' : n + ' days before'
}

export function lengthLabel(length: string) {
  const units: Record<string, string> = { Y: 'year', M: 'month', W: 'week', D: 'day' }
  const unit = units[length.at(-1) ?? '']
  if (!unit) return length
  const n = +length.slice(1, -1)
  return n === 1 ? unit : n + ' ' + unit + 's'
}

// The save reply includes the next occurrence calculated by Rust, including
// target weeks and appointments. Never calculate a replacement due date here.
export function finishTodo(
  d: DeviceState,
  t: Pick<DueTodo, 'id' | 'repeats'>,
  options: { by?: string; on?: string; skip?: boolean; reminder?: Args<'tick'>['reminder'] } = {},
) {
  const { on = d.today, by, skip, reminder } = options
  const result = d.write(skip ? 'skip' : 'tick', { todo: t.id, on, done_by: by, reminder }, false)
  if (!result) return
  const next = result.next
  let summary = skip ? 'Skipped' : 'Done'
  if (t.repeats && next?.due) {
    const label = next.target && next.week_of ? 'the week of ' + format(next.week_of) : format(next.due)
    let interval = ''
    if (skip && next.target && next.repeats_every) {
      const length = lengthLabel(next.repeats_every)
      interval = ', ' + (/^\d/.test(length) ? '' : 'a ') + length + ' from today'
    }
    summary += '. Next is ' + label + interval + '.'
  }
  d.alert(summary, result.entry ?? undefined)
  return { ...result, tick: 'tick' in result ? result.tick : undefined }
}

// A Family Screen completion keeps the screen's own receipt and Undo window.
export function completeOnScreen(d: DeviceState, todo: string, by: string, name: string) {
  return d.write('tick', { todo, on: d.today, done_by: by }, 'Done by ' + name)
}

export function standingTicks(detail: Checked<typeof todo>) {
  if (!detail.due) return []
  return detail.due.repeats ? detail.ticks.slice(0, 1) : detail.ticks.filter((t) => !t.skipped)
}

export function takeBack(d: DeviceState, sheet: ReviewedTodo) {
  if (!standingTicks(sheet).length) return
  return d.write('change_todo', reviewed(sheet, { done_by: null }), 'Taken back')
}

export function correctCredit(d: DeviceState, sheet: ReviewedTodo, person: string) {
  return d.write('change_todo', reviewed(sheet, { done_by: person }), 'Done')
}

export function whyStopped(reason: string) {
  switch (reason) {
    case 'event_cancelled':
      return 'Its event was cancelled'
    case 'event_gone':
      return 'Its event is no longer on the calendar'
    case 'occurrence_skipped':
      return 'That one was skipped on the calendar'
    case 'todo_ended':
      return 'What it was before has ended'
    default:
      return 'The linked date is no longer available'
  }
}

export type ReviewedTodo = Checked<typeof editableTodo>
type Add = Args<'add_todo'>
type Edit = Omit<Args<'change_todo'>['change'], 'revision'>
type Submission = { add: Add } | { sheet: ReviewedTodo; change: Edit }

function reviewed(sheet: ReviewedTodo, change: Edit): Args<'change_todo'> {
  return { todo: sheet.id, change: { ...change, revision: sheet.edit_revision } }
}

export function changeTodo(d: DeviceState, sheet: ReviewedTodo, change: Edit) {
  return d.write('change_todo', reviewed(sheet, change), 'Saved')
}

export function removeTodo(d: DeviceState, sheet: ReviewedTodo) {
  return d.write('remove_todo', { todo: sheet.id, revision: sheet.edit_revision }, 'To-do removed')
}

// An editor retains its retry ID when a reply is lost. The reviewed
// revision ties a date or privacy change to the ticks the person saw.
export function todoDelivery() {
  const deliver = saveDelivery((form: Submission) =>
    'add' in form ? form : { edit: reviewed(form.sheet, form.change) },
  )
  return (d: DeviceState, form: Submission) =>
    deliver(form, (request, token, refused) => {
      const onRefusal = (error: Refusal) => {
        refused()
        d.alert(error.message)
      }
      return 'add' in request
        ? d.write('add_todo', request.add, false, onRefusal, token)
        : d.write('change_todo', request.edit, 'To-do changed', onRefusal, token)
    })
}

export function sampleTodo(call: Call, draft: Add, index?: number) {
  return call('add_todo', draft, index)
}
