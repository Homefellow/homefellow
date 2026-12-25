// Generated from crates/commands/contract.json by scripts/contracts/clients.py --write.
import * as d from '../decode'

export const serviceReceipt = d.shape({
  id: d.rowId,
  entry: d.nullable(d.rowId),
  repeated: d.optional(d.flag),
  edit_revision: d.optional(d.revision),
})
export type ServiceReceipt = d.Checked<typeof serviceReceipt>
