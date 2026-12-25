// Generated from crates/commands/contract.json by scripts/contracts/clients.py --write.
import * as d from '../decode'
import { backupBytes } from './storage'

export const preparedBackup = d.shape({
  written: d.yes,
  position: d.natural,
  unconfirmed: d.natural,
  omitted: d.natural,
  gaps: d.natural,
  waiting: d.flag,
  ready: d.flag,
})
export type PreparedBackup = d.Checked<typeof preparedBackup>

export const exportedBackup = d.shape({
  written: d.yes,
  position: d.natural,
  unconfirmed: d.natural,
  omitted: d.natural,
  gaps: d.natural,
  waiting: d.flag,
  ready: d.flag,
  backup: backupBytes,
})
export type ExportedBackup = d.Checked<typeof exportedBackup>
