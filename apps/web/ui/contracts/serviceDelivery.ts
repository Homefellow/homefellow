import * as d from '../decode'
import { serviceDraft } from './records'

// A missing pending key is unreadable. Explicit null means there is no
// unresolved delivery on this copy for this access and item.
const state = d.either(
  d.shape({ state: d.oneOf('committed'), receipt: d.shape({ id: d.rowId, entry: d.rowId }) }),
  d.either(
    d.shape({ state: d.oneOf('refused'), reason: d.nonempty }),
    d.shape({ state: d.oneOf('uncertain') }),
  ),
)
export const serviceDelivery = d.shape({
  pending: d.nullable(
    d.both(
      d.shape({
        entity: d.rowId,
        access_revision: d.revision,
        delivery: d.refine(d.text, (v) => /^[a-zA-Z0-9_-]{1,64}$/.test(v)),
        service: d.refine(serviceDraft, (draft) => draft.id === undefined),
      }),
      state,
    ),
  ),
})
export type PendingVisit = NonNullable<d.Checked<typeof serviceDelivery>['pending']>
