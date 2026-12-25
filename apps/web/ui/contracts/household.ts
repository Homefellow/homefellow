import { isBuiltInApp } from '../builtInApps'
// A Family Screen deliberately lacks the personal columns. A member
// waiting for its first copy can see app toggles before the first row.
import * as d from '../decode'
import * as r from './records'
import { personalLists } from './areas'
import { read, save } from './operation'

const text = d.nullable(d.text)
const apps = d.dictionary(d.flag)
const surfaces = d.dictionary(d.oneOf('personal', 'board', 'frame', 'hidden'))
const access = d.shape({ app_access: surfaces, can_manage_apps: d.flag })
const frame = d.shape({
  name: text,
  time_zone: text,
  week_starts: text,
  weather_place: text,
  weather_unit: text,
  apps,
  address: d.absent,
  people_list: d.absent,
  animals_list: d.absent,
  vehicles_list: d.absent,
  new_events_calendar: d.absent,
  weather_lat: d.absent,
  weather_lon: d.absent,
})
const face = d.shape({
  id: d.rowId,
  name: d.text,
  picture: text,
  colour: text,
  entity_type: d.oneOf('person', 'animal'),
  kind: text,
  kind_label: text,
  lives_here: d.nullable(d.flag),
  breed: d.absent,
  year: d.absent,
  make: d.absent,
  model: d.absent,
  location: d.absent,
  jobs: d.absent,
  provider_focus: d.absent,
  left: d.absent,
})
const emptyList = d.refine(d.arrayOf(r.entitySummary), (v) => v.length === 0)
const family = d.shape({
  guide: d.absent,
  people: d.arrayOf(face),
  animals: d.arrayOf(face),
  vehicles: emptyList,
  appliances: emptyList,
  providers: emptyList,
  gone: emptyList,
  people_list: r.listState,
  animals_list: r.listState,
  vehicles_list: r.listState,
})
const household = d.shape({
  household: d.nullable(d.both(d.either(r.household, frame), access)),
  apps: d.optional(apps),
  app_access: d.optional(surfaces),
  can_manage_apps: d.optional(d.flag),
})
const target = d.shape({ entity: d.rowId })
const choices = d.shape({ choices: d.arrayOf(r.choice) })
const line = d.shape({
  table: d.nonempty,
  row: d.either(d.rowId, d.oneOf('household')),
  column: d.nonempty,
})
const history = d.shape({
  entry: d.rowId,
  kind: d.text,
  by: d.nullable(d.rowId),
  device: d.rowId,
  at: d.moment,
  value: d.value,
  standing: d.oneOf('winning', 'lost', 'taken_back', 'ignored', 'waiting'),
})
const note = { note: d.rowId, revision: d.revision }
const empty = d.shape({})
export const privateFields = d.shape({ table: d.oneOf('list', 'todo', 'note'), private: d.flag })
export const colourFields = d.shape({ colour: d.optional(text) })
export const householdOperations = {
  household: read(empty, household),
  home_lists: read(empty, d.shape({ lists: d.either(personalLists, family) })),
  removed_index: read(empty, d.shape({ lists: personalLists })),
  removed_page: read(d.shape({ entity: d.rowId, today: d.fullDate }), d.shape({ page: r.entityPage })),
  choices: read(d.shape({ table: d.nonempty, column: d.nonempty }), choices),
  gone_reasons: read(d.shape({ type: r.entityType }), choices),
  find: read(
    d.shape({ query: d.text, limit: d.optional(d.natural) }),
    d.shape({ found: d.arrayOf(r.found) }),
  ),
  history: read(line, d.shape({ history: d.arrayOf(history) })),
  who_set: read(line, d.shape({ set_by: d.nullable(r.setBy) })),
  set_household_app: save(d.shape({ app: isBuiltInApp, enabled: d.flag })),
  change_entity: save(d.shape({ entity: d.rowId, change: r.entityChange })),
  set_colour: save(d.both(target, colourFields)),
  set_private: save(d.both(privateFields, d.shape({ row: d.rowId }))),
  set_detail: save(d.shape({ entity: d.rowId, key: d.nonempty, value: d.value })),
  mark_gone: save(
    d.shape({ entity: d.rowId, on: d.optional(d.nullable(d.partial)), why: d.optional(text) }),
  ),
  delete_entity: save(target),
  bring_back: save(target),
  add_other_name: save(d.shape({ entity: d.rowId, name: d.text })),
  add_use: save(d.both(d.shape({ provider: d.rowId }), r.newUse)),
  remove_use: save(d.shape({ row: d.rowId })),
  add_note: save(
    d.shape({ entity: d.rowId, text: d.text, on: d.fullDate, private: d.optional(d.flag) }),
  ),
  change_note: save(
    d.shape({
      ...note,
      on: d.optional(d.fullDate),
      text: d.optional(d.text),
      private: d.optional(d.flag),
    }),
  ),
  remove_note: save(d.shape(note)),
}
