// Local counterpart of a phone's calendar writer. The calendar itself is a
// per-device example file in the demo filesystem. Only acknowledge an intent
// to the real core after the corresponding record has been written there.
import type { Call } from './core'
import { accepts, returns, type Args, type Reply } from './contracts'
import { planningOperations, type calendarRow, type calendarRows } from './contracts/planning'
import { decode, type Checked } from './decode'
import { moment, plus } from './date'
import { reading } from './examples'

const enabled = new Set(['seed-family', 'seed-kids', 'sample-family', 'sample-work'])
type Row = Checked<typeof calendarRow>
type Rows = Checked<typeof calendarRows>
type Calendar = Reply<'calendars'>['calendars'][number]
type CalendarReading = Args<'take_calendar_reading'>['reading']
type Edited = NonNullable<Args<'save_example_event'>['change']>
type SourceEvent = Reply<'events'>['events'][number] | Reply<'calendar_writes'>['writes'][number]

function complete(event: SourceEvent): event is SourceEvent & Edited {
  return !!(event.title && event.starts && event.ends && event.time_zone && event.all_day != null)
}

function sampleRow(source_id: string, event: Edited, notes?: string | null, link?: string | null): Row {
  const { title, starts, ends, place, all_day, repeats, time_zone } = event
  const at = (wall: string) => moment(wall.length === 10 ? wall + 'T00:00' : wall, time_zone)
  return {
    source_id,
    title,
    starts,
    ends,
    place,
    all_day,
    repeats,
    time_zone,
    notes,
    link,
    starts_at: at(starts),
    ends_at: at(ends),
  }
}

// Rebuild an example file only from this device's fully visible sources. A
// sender handoff must not resurrect a deleted sample or revert an edited one.
function reconcile(current: Rows, calendar: Calendar, events: Reply<'events'>['events']) {
  const rows = new Map(current.map((e) => [e.source_id, e]))
  for (const event of events) {
    const source = event.sources.find(
      (s) =>
        s.calendar === calendar.id &&
        (s.source_id.startsWith('local-') || s.source_id.startsWith(calendar.key + '-')),
    )
    if (!source) continue
    const id = source.source_id
    if (event.gone || source.gone || event.status === 'gone_from_its_calendar') {
      rows.set(id, { source_id: id, removed: true })
      continue
    }
    if (!complete(event)) continue
    const row = rows.get(id)
    const previous = row?.removed ? undefined : row
    // A calendar reading shares at most 4,000 characters. Only the actual
    // source on this copy can have the rest. Never replace it with a prefix.
    const full =
      event.calendar_notes_cut &&
      event.calendar_notes != null &&
      previous?.notes?.startsWith(event.calendar_notes) &&
      [...previous.notes].length > 4000
    const notes = full ? previous?.notes : event.calendar_notes
    rows.set(id, {
      ...sampleRow(id, event, notes, previous?.link),
      ...(event.calendar_notes_cut && !full ? { partial: true } : {}),
    })
  }
  return Array.from(rows.values())
}

function withLocalRows(source: CalendarReading, rows: Rows): CalendarReading {
  const all = new Map((source.events ?? []).map((r) => [r.source_id, r]))
  for (const row of rows) {
    if (row.removed) all.delete(row.source_id)
    else {
      const { partial, ...entry } = row
      if (partial) delete entry.notes
      all.set(row.source_id, entry)
    }
  }
  return { ...source, events: Array.from(all.values()) }
}

export function localCalendars(
  send: Call,
  read: (name: string) => Rows,
  store: (name: string, rows: Rows) => void,
): Call {
  return (op, args = {}, index = 0, token, access) => {
    // Include the editor's scope in every step, including the actual calendar reading.
    const run: Call = (op, args, i, id) => send(op, args, i, id, access)
    // Both an individual event and an older group can commit an outbox
    // row. A retry drains only pending rows, just like the first delivery.
    if (token !== undefined && op !== 'group' && op !== 'add_event') return run(op, args, index, token)
    // Connector requests run inside the ABI adapter, below the typed client.
    // Check each result before rebuilding a file or sending an acknowledgement.
    type Step =
      | 'status'
      | 'device_settings'
      | 'calendars'
      | 'events'
      | 'event'
      | 'take_calendar_reading'
      | 'calendar_writes'
      | 'event_written'
    function step<K extends Step>(name: K, fields: Args<K>): Reply<K> {
      if (!accepts(name, fields)) throw Error('Check the local calendar change.')
      const result: unknown = run(name, fields, index)
      if (!returns(name, result)) throw Error('Couldn’t read this local calendar.')
      return result
    }
    const file = (key: string) => 'calendar-' + index + '-' + key + '.json'
    const calendarFor = (key: string) => step('calendars', {}).calendars.find((c) => c.key === key)
    const rowsFor = (key: string, calendar: Calendar) =>
      reconcile(read(file(key)), calendar, step('events', {}).events)

    function editor(event: string) {
      const status = step('status', {})
      if (
        status.state !== 'member' ||
        status.person_needed ||
        !['grown_up', 'child'].includes(status.role) ||
        step('device_settings', {}).settings.family_screen
      )
        return
      const view = step('event', { event }).event
      if (
        !view?.can_change ||
        !view.calendar_key ||
        !enabled.has(view.calendar_key) ||
        !view.item.title ||
        view.item.gone ||
        view.item.status === 'gone_from_its_calendar'
      )
        return
      const key = view.calendar_key
      const calendar = calendarFor(key)
      if (!calendar?.sent_here || calendar.shown_as !== 'everything' || calendar.name == null) return
      const rows = rowsFor(key, calendar)
      const row = rows.find((r) => r.source_id === view.source_id)
      if (!row || row.removed) return
      return { source: { calendar: calendar.id, key, name: calendar.name, row }, rows, calendar }
    }

    // Equivalent to opening a local calendar editor. Household changes
    // still arrive through a complete, validated core calendar reading.
    if (op === 'example_event') {
      const { event } = decode(planningOperations.example_event.args, args)
      return { source: editor(event)?.source }
    }
    if (op === 'save_example_event') {
      const edit = decode(planningOperations.save_example_event.args, args)
      const opened = editor(edit.event)
      if (!opened || JSON.stringify(edit.before) !== JSON.stringify(opened.source))
        throw Error('The calendar changed. Close this editor and open the event again.')
      const {
        source: { key, row },
        rows,
        calendar,
      } = opened
      const updated: Rows[number] = edit.remove
        ? { source_id: row.source_id, removed: true }
        : {
            ...sampleRow(
              row.source_id,
              edit.change,
              row.partial ? row.notes : edit.change.notes,
              row.link,
            ),
            ...(row.partial ? { partial: true } : {}),
          }
      const next = rows.map((e) => (e === row ? updated : e))
      const from = calendar.read_from ? plus(calendar.read_from, 7) : row.starts.slice(0, 10)
      const sample = reading(key, from, row.time_zone)
      // A removal is judged only inside the covered interval. The complete
      // example file includes events a person added outside the sample week.
      if (
        edit.remove &&
        (row.starts.slice(0, 10) < sample.from || row.starts.slice(0, 10) > sample.to)
      ) {
        sample.from = row.starts.slice(0, 10)
        sample.to = plus(sample.from, 1)
        sample.from_at = moment(sample.from + 'T00:00', row.time_zone)
        sample.to_at = moment(plus(sample.to, 1) + 'T00:00', row.time_zone)
      }
      const result = step('take_calendar_reading', { reading: withLocalRows(sample, next) })
      if (!result.taken) throw Error('This device no longer sends that calendar.')
      store(file(key), next)
      return result
    }
    // Keep only information this copy already has. When changing privacy,
    // save the visible calendar before the core removes the shared titles.
    if (
      (op === 'take_over_calendar' || op === 'set_shown_as') &&
      planningOperations[op].args(args) &&
      enabled.has(args.key)
    ) {
      const calendar = calendarFor(args.key)
      const rows =
        calendar?.shown_as === 'everything' &&
        (calendar.sent_here || op === 'take_over_calendar') &&
        rowsFor(args.key, calendar)
      const result = run(op, args, index)
      if (rows) store(file(args.key), rows)
      return result
    }
    if (op === 'take_calendar_reading' && planningOperations.take_calendar_reading.args(args)) {
      const source = args.reading
      const key = source.calendar.key
      if (enabled.has(key)) args = { ...args, reading: withLocalRows(source, read(file(key))) }
    }
    const result = run(op, args, index, token)
    if (
      ((op === 'add_event' || op === 'group') && result.write) ||
      op === 'ask_confirm_proposal' ||
      (op === 'ask_tool' && result.applied)
    ) {
      for (const intent of step('calendar_writes', {}).writes) {
        const { calendar_key: key, link, event } = intent
        if (!enabled.has(key) || !complete(intent)) continue
        const path = file(key)
        const source_id = 'local-' + event
        const row = sampleRow(source_id, intent, null, link)
        store(path, [...read(path).filter((e) => e.source_id !== source_id), row])
        const receipt = step('event_written', { event, source_id })
        if (receipt.event !== event || receipt.source_id !== source_id)
          throw Error('Couldn’t match this local calendar change.')
      }
    }
    return result
  }
}
