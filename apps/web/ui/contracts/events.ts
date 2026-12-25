// The V1 add_event envelope uses "for" and flat local calendar times.
import * as d from '../decode'

const notes = d.optional(d.nullable(d.text))
export const eventCreation = d.shape({
  booking: d.optional(d.shape({ todo: d.rowId, revision: d.revision })),
  title: d.text,
  place: notes,
  note: notes,
  kind: notes,
  starts: d.eventStart,
  ends: d.eventStart,
  all_day: d.optional(d.flag),
  time_zone: d.optional(d.nullable(d.nonempty)),
  repeats: notes,
  for: d.optional(d.arrayOf(d.rowId)),
  code: d.optional(d.text),
})
export const calendarWrite = d.shape({
  event: d.rowId,
  calendar: d.rowId,
  calendar_key: d.nonempty,
  link: d.nonempty,
  title: d.nullable(d.text),
  starts: d.nullable(d.eventStart),
  ends: d.nullable(d.eventStart),
  all_day: d.nullable(d.flag),
  time_zone: d.nullable(d.text),
  repeats: d.nullable(d.text),
  place: d.nullable(d.text),
})
export const eventAdded = d.refine(
  d.shape({
    entry: d.rowId,
    event: d.rowId,
    repeated: d.optional(d.flag),
    write: d.nullable(calendarWrite),
  }),
  (v) => !v.write || v.write.event === v.event,
)
