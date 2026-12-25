// The V1 to-do handler projects one saved row plus due state and tick history.
// Opening an editor requires a visible occurrence, even though an old detail
// can still load after the row no longer has one.
import * as d from '../decode'
import { wire } from './wire'
import * as r from './records'
import { calendarWrite } from './events'
import { read, write, save } from './operation'

export const todoTiming = d.refine(
  r.timing,
  (v) => (v.way !== 'before_todo' && v.way !== 'before_event') || v.days_before !== undefined,
)
const tick = d.shape({ id: d.rowId, on: d.fullDate, by: d.nullable(d.rowId), skipped: d.flag })
const todoFields = {
  edit_revision: d.revision,
  id: d.rowId,
  title: d.text,
  note: d.nullable(d.text),
  who: d.nullable(d.rowId),
  status: d.nullable(d.text),
  shows_before: d.nullable(d.cycle),
  private: d.flag,
  gone: d.flag,
  timing: todoTiming,
  appointment: d.nullable(d.rowId),
  about: d.arrayOf(d.rowId),
  added_by: d.nullable(d.rowId),
  ticks: d.arrayOf(tick),
}
export const todo = d.shape({ ...todoFields, due: d.nullable(r.dueTodo) })
export const editableTodo = d.shape({ ...todoFields, due: r.dueTodo })

const notes = d.optional(d.nullable(d.text))
export const calendarRow = d.shape({
  source_id: d.nonempty,
  removed: d.absent,
  title: d.text,
  starts: d.eventStart,
  ends: d.eventStart,
  all_day: d.flag,
  place: notes,
  repeats: notes,
  time_zone: d.text,
  notes,
  link: notes,
  partial: d.optional(d.flag),
  starts_at: d.moment,
  ends_at: d.moment,
})
const removed = d.shape({ source_id: d.nonempty, removed: d.yes })
export const calendarRows = d.refine(
  d.arrayOf(d.either(calendarRow, removed)),
  (rows) => new Set(rows.map((row) => row.source_id)).size === rows.length,
)
export const exampleSource = d.shape({
  calendar: d.rowId,
  key: d.nonempty,
  name: d.text,
  row: calendarRow,
})

const empty = d.shape({})
const optId = d.optional(d.nullable(d.rowId))
const occurrence = d.optional(d.nullable(d.eventStart))
const event = d.shape({ event: d.rowId, occurrence })
const byId = d.shape({ todo: d.rowId })
const key = d.shape({ key: d.nonempty, calendar: d.rowId })
const entry = d.shape({ entry: d.nullable(d.rowId), repeated: d.optional(d.flag) })
const code = d.optional(d.text)
const ids = d.arrayOf(d.rowId)
const reading = d.shape({
  calendar: d.nullable(d.rowId),
  new_calendar: d.flag,
  taken: d.flag,
  judged: d.flag,
  entries: ids,
  events: d.arrayOf(r.eventMatch),
  gone: ids,
  repeated: d.flag,
  skips_not_judged: d.arrayOf(r.skipsNotJudged),
})
export const eventRecord = d.shape({
  id: d.rowId,
  title: d.nullable(d.text),
  place: d.nullable(d.text),
  note: d.nullable(d.text),
  calendar: d.nullable(d.rowId),
  starts: d.nullable(d.eventStart),
  ends: d.nullable(d.eventStart),
  time_zone: d.nullable(d.text),
  all_day: d.nullable(d.flag),
  status: d.nullable(d.text),
  made_by: d.nullable(d.text),
  kind: d.nullable(d.text),
  gone: d.flag,
  repeats: d.nullable(d.text),
  calendar_notes: d.nullable(d.text),
  calendar_notes_cut: d.nullable(d.flag),
  for: ids,
  sources: d.arrayOf(
    d.shape({ id: d.rowId, calendar: d.rowId, event: d.rowId, source_id: d.text, gone: d.flag }),
  ),
  changes: d.arrayOf(d.shape({ id: d.rowId, event: d.rowId, original_start: d.eventStart })),
  write: d.optional(d.shape({ state: d.text, source_id: d.nullable(d.text) })),
})
const revision = d.optional(d.revision)
const exampleEdit = d.shape({
  title: d.text,
  starts: d.eventStart,
  ends: d.eventStart,
  all_day: d.flag,
  time_zone: d.nonempty,
  notes,
  place: notes,
  repeats: notes,
})
// A pure calendar projection has no revision. A device plan always includes
// the review fields needed for an action on this particular round.
export const plannedNotification = d.both(r.notification, r.reminder)
const devicePlan = d.both(r.notifyPlan, d.shape({ schedule: d.arrayOf(plannedNotification) }))

export const planningOperations = {
  due: read(d.shape({ today: d.fullDate }), d.shape({ todos: d.arrayOf(r.dueTodo) })),
  today: read(
    d.shape({ today: d.fullDate, everyone: d.optional(d.flag) }),
    d.shape({ todos: d.arrayOf(r.dueTodo) }),
  ),
  todo: read(
    d.shape({ todo: d.rowId, today: d.fullDate, reminder: d.optional(r.reminder) }),
    d.shape({ todo }),
  ),
  set_todo_about: save(d.shape({ todo: d.rowId, about: ids })),
  set_timing: save(wire.set_timing.args),
  tie_appointment: save(wire.tie_appointment.args),
  take_back_tick: save(d.shape({ tick: d.rowId })),
  not_needed: save(byId),
  reopen: save(byId),
  events: read(
    empty,
    d.shape({
      events: d.arrayOf(eventRecord),
      calendars: d.arrayOf(d.shape({ id: d.rowId, name: notes, key: notes })),
    }),
  ),
  event: read(event, d.shape({ event: d.nullable(r.eventView) })),
  event_todos: read(
    d.shape({ event: d.rowId, occurrence, today: d.fullDate }),
    d.shape({ todos: d.arrayOf(r.eventTodo) }),
  ),
  change_own_event: save(
    d.shape({ event: d.rowId, change: r.ownEventChange, for: d.optional(ids), code, revision }),
  ),
  remove_own_event: save(d.shape({ event: d.rowId, code, revision })),
  set_event_note: save(d.shape({ event: d.rowId, note: notes, revision })),
  set_event_whom: save(d.shape({ event: d.rowId, for: ids, code, revision })),
  example_event: read(d.shape({ event: d.rowId }), d.shape({ source: d.optional(exampleSource) })),
  save_example_event: write(
    d.both(
      d.shape({ event: d.rowId, before: exampleSource }),
      d.either(
        d.shape({ remove: d.yes, change: d.optional(exampleEdit) }),
        d.shape({ remove: d.optional(d.flag), change: exampleEdit }),
      ),
    ),
    reading,
  ),
  calendars: read(empty, d.shape({ calendars: d.arrayOf(r.calendarInfo) })),
  likely_calendar_matches: read(
    d.shape({ local: d.arrayOf(r.localCalendar) }),
    d.shape({ matches: d.arrayOf(r.calendarMatch) }),
  ),
  link_local_calendar: write(key, key),
  unlink_local_calendar: write(d.shape({ calendar: d.rowId }), d.shape({ calendar: d.rowId })),
  take_over_calendar: write(d.both(key, d.shape({ restore_from: d.optional(d.rowId) })), entry),
  set_new_events_calendar: write(d.shape({ calendar: d.nullable(d.rowId) }), entry),
  set_calendar_whose: write(d.shape({ calendar: d.rowId, whose: d.nullable(d.rowId) }), entry),
  set_shown_as: write(d.shape({ key: d.nonempty, shown_as: r.shownAs }), entry),
  take_calendar_reading: write(d.shape({ reading: r.calendarReading }), reading),
  calendar_writes: read(empty, d.shape({ writes: d.arrayOf(calendarWrite) })),
  event_written: write(
    d.shape({ event: d.rowId, source_id: d.nonempty }),
    d.shape({ event: d.rowId, source_id: d.nonempty, state: d.oneOf('written') }),
  ),
  today_board: read(d.shape({ device: optId }), d.shape({ board: r.resolvedTodayBoard })),
  set_today_board: save(
    d.refine(
      d.shape({ device: optId, board: d.optional(r.todayBoard), preset: d.optional(d.text), code }),
      (v) => !v.board || v.preset === undefined,
    ),
  ),
  notification_plan: read(
    d.shape({ now: d.wallTime, hour: d.natural, minute: d.natural }),
    d.shape({ plan: devicePlan }),
  ),
}
