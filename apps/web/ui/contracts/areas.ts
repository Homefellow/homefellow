import catalog from '../../../../assets/lists/household.json'
import * as d from '../decode'
import { homeLists } from './records'

// Personal reads carry an additive projection. Never let an ID point
// outside the visible groups returned in that same snapshot.
const areaPrompt = d.variants('action', {
  vehicle: d.shape({ kind: d.oneOf(...catalog.vehicles) }),
  appliance: d.shape({ kind: d.nonempty }),
  coverage: d.shape({ kind: d.nonempty }),
  provider: d.shape({ kind: d.nonempty, subject: d.nullable(d.rowId) }),
})
const distinctRows = d.refine(d.arrayOf(d.rowId), (ids) => new Set(ids).size === ids.length)
const panel = d.shape({ visible: d.flag, rows: distinctRows, suggestions: d.arrayOf(areaPrompt) })
const areaGuide = d.shape({
  areas: d.dictionary(panel),
  filter_units: distinctRows,
  bookmark_areas: d.refine(d.dictionary(d.nonempty), (marks) => Object.keys(marks).every(d.rowId)),
})
export type AreaGuide = d.Checked<typeof areaGuide>
export const personalLists = d.refine(
  d.both(homeLists, d.shape({ guide: d.optional(areaGuide) })),
  (lists) => {
    const { guide } = lists
    if (!guide) return true
    const ids = (rows: { id: string }[]) => rows.map((r) => r.id)
    const equipment = new Set(ids(lists.appliances))
    const rows = new Set([
      ...equipment,
      ...ids(lists.vehicles),
      ...ids(lists.animals),
      ...ids(lists.providers),
    ])
    const subjects = new Set([...ids(lists.people), ...ids(lists.animals), ...ids(lists.vehicles)])
    return (
      guide.filter_units.every((id) => equipment.has(id)) &&
      Object.entries(guide.bookmark_areas).every(
        ([id, area]) =>
          rows.has(id) && Object.hasOwn(guide.areas, area) && guide.areas[area].rows.includes(id),
      ) &&
      Object.values(guide.areas).every(
        (area) =>
          area.rows.every((id) => rows.has(id)) &&
          area.suggestions.every((p) => !p.subject || subjects.has(p.subject)),
      )
    )
  },
)
