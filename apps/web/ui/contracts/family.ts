import * as d from '../decode'
import * as r from './records'
import { read, save } from './operation'

const by = d.optional(d.rowId)
const revision = d.optional(d.revision)

// Groceries is the default only when the caller omits list. Asking for a
// non-existent or private list must keep the original identity and refusal.
export const familyOperations = {
  lists: read(d.shape({}), d.shape({ lists: d.arrayOf(r.listSummary) })),
  list: read(d.shape({ list: d.optional(d.rowId) }), d.shape({ list: r.listView })),
  add_list: save(d.shape({ name: d.text, icon: d.optional(d.text), by })),
  change_list: save(d.shape({ list: d.rowId, name: d.optional(d.text), icon: d.optional(d.text), by })),
  chores: read(d.shape({ on: d.fullDate }), d.shape({ chores: r.choresDay })),
  add_chore: save(d.shape({ chore: r.newChore, by })),
  change_chore: save(d.shape({ chore: d.rowId, change: r.choreChange, revision, by })),
  remove_chore: save(d.shape({ chore: d.rowId, revision, by })),
  add_reward: save(d.shape({ reward: r.newReward, previous: d.optional(d.nullable(d.revision)), by })),
  change_reward: save(
    d.shape({
      reward: d.rowId,
      revision,
      title: d.optional(d.text),
      icon: d.optional(d.text),
      stars: d.optional(d.integer),
      by,
    }),
  ),
  remove_reward: save(d.shape({ reward: d.rowId, revision, by })),
}
