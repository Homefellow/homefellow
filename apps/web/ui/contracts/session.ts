// The demo admits a local device before it can claim an identity. Status is
// authoritative after joining, choosing a person, removal and restoration.
import * as d from '../decode'
import { wire } from './wire'
import { preparedBackup, exportedBackup, type PreparedBackup } from './backupReceipt'
import * as r from './records'
import { read, write, save } from './operation'
import { backupBytes, syncReport } from './storage'

const empty = d.shape({})
const maybe = d.optional(d.flag)
const nullable = d.nullable(d.text)
const date = d.nullable(d.moment)
const deviceId = d.rowId
const person = d.nullable(d.rowId)
const deviceStatus = d.shape({
  state: d.oneOf('member', 'removed', 'needs_invite', 'not_set_up'),
  access_revision: d.nullable(d.nonempty),
  can_browse: d.flag,
  role: d.oneOf('grown_up', 'child', 'shared', 'node'),
  person_needed: d.flag,
  person,
  device: deviceId,
  unsent: d.natural,
  files_owed: d.natural,
  waiting: d.flag,
  copy_state: d.oneOf('filled', 'waiting', 'gap'),
  waiting_since: date,
  copy_too_large: d.flag,
  copies_refused: d.natural,
  gap_before: date,
  backup_loaded: maybe,
  copy_loaded: maybe,
  settings_saved: maybe,
  files_received: d.optional(d.natural),
  via: d.optional(d.oneOf('mailbox', 'nearby')),
})
export const status = d.refine(deviceStatus, (s) => {
  const member = s.state === 'member'
  const personal = s.role === 'grown_up' || s.role === 'child'
  return (
    member === (s.access_revision !== null) &&
    s.person_needed === (member && personal && s.person === null) &&
    (!s.can_browse || s.state === 'removed')
  )
})
const admitted = d.refine(status, (s) => s.state === 'member')
export const member = d.shape({
  device: deviceId,
  this_device: d.flag,
  name: nullable,
  person,
  adult: d.flag,
  device_type: r.deviceType,
  shared: d.flag,
  family_screen: d.flag,
  node: d.flag,
  node_writes: r.nodeWrites,
  joined_at: d.natural,
  removed_at: d.nullable(d.natural),
  last_entry_at: date,
})
const extra = d.shape({ hub_device: d.optional(deviceId) })
const settings = (v: unknown): v is d.Checked<typeof r.deviceSettings> & d.Checked<typeof extra> =>
  r.deviceSettings(v) && extra(v)
const kind = { tablet: maybe, computer: maybe }
const oneKind = (k: { tablet?: boolean; computer?: boolean }) => !(k.tablet && k.computer)
const label = { ...kind, name: d.text }
const who = {
  ...label,
  person: d.optional(d.rowId),
  person_later: maybe,
  shared: maybe,
  adult: maybe,
  own: maybe,
}
const pairing = d.shape({ ...who, hub: maybe, without_copy: maybe })
const hasTarget = (v: d.Checked<typeof pairing>) =>
  oneKind(v) && [!!v.person, !!v.person_later, !!v.shared, !!v.hub].filter(Boolean).length === 1
const identity = { change: maybe, device_kind: d.optional(d.text) }
const invited = { id: d.rowId, adult: d.flag, expires: d.natural }
const qr = d.refine(d.text, (v) => /^[01]{1089}$/.test(v))
const invite = d.shape(invited)
const nearby = d.shape({ id: d.rowId, code: d.nonempty, matrix: qr })
const confirmation = { id: d.rowId, confirmation: d.nonempty, matches: d.flag }
const device = d.shape({ device: deviceId })
const attachment = d.shape({ backup: backupBytes })
const backup = d.shape({
  position: d.optional(d.natural),
  ready: d.optional(d.nullable(d.flag)),
  at: d.moment,
  current: d.flag,
  maker_belongs: d.flag,
  signed: d.flag,
  size: d.natural,
})
export const recovery = d.shape({
  has_code: d.flag,
  backup_wanted: d.optional(d.flag),
  version: d.nullable(d.natural),
  kept: d.flag,
  pending: d.flag,
  waiting: d.flag,
  changed: d.flag,
  cause: d.nullable(d.shape({ removed: d.flag, name: nullable })),
  made: d.nullable(d.shape({ at: d.moment, by: nullable, person: nullable })),
  backup: d.nullable(backup),
  daily: d.nullable(backup),
})
function consistent(value: PreparedBackup) {
  return !value.ready || (!value.waiting && !value.gaps && !value.unconfirmed && !value.omitted)
}
const written = d.refine(preparedBackup, (value) => value.ready && consistent(value))
const loaded = d.shape({ added: d.natural })
export const sessionOperations = {
  start: write(
    d.refine(
      d.shape({
        ...kind,
        name: d.text,
        label: d.text,
        household: d.text,
        zone: d.text,
        week: d.text,
        setup_children: maybe,
      }),
      oneKind,
    ),
    d.both(admitted, d.shape({ person: d.rowId })),
  ),
  status: read(empty, status),
  devices: read(empty, d.shape({ devices: d.arrayOf(member) })),
  set_device_person: write(
    d.either(
      d.shape({ ...identity, person: d.rowId, name: d.absent }),
      d.shape({ ...identity, person: d.absent, name: d.text }),
    ),
    d.refine(
      d.shape({
        status: admitted,
        id: d.rowId,
        entry: d.nullable(d.rowId),
        existing: d.flag,
        repeated: maybe,
      }),
      (r) => r.status.person === r.id && (r.status.role === 'grown_up' || r.status.role === 'child'),
    ),
  ),
  device_settings: read(d.shape({ device: d.optional(deviceId) }), d.shape({ settings })),
  set_device_settings: save(d.shape({ device: deviceId, change: r.deviceSettingsChange })),
  set_node_settings: save(d.shape({ device: deviceId, change: r.nodeSettingsChange })),
  set_screen_calendar: save(d.shape({ device: deviceId, calendar: d.rowId, shown_as: nullable })),
  set_screen_code: save(d.shape({ device: deviceId, code: nullable })),
  check_screen_code: write(wire.check_screen_code.args, wire.check_screen_code.reply),
  pair: write(d.refine(pairing, hasTarget), admitted),
  remove: write(device, status),
  forget_removed: write(
    d.shape({ confirmed: d.yes }),
    d.refine(status, (s) => s.state === 'not_set_up'),
  ),
  issue_invite_demo: write(d.shape({ adult: d.flag }), d.shape({ ...invited, matrix: qr })),
  inspect_invite_demo: read(d.shape({ id: d.rowId }), invite),
  scan_invite_demo: read(d.shape({ matrix: qr }), invite),
  accept_invite_demo: write(
    d.refine(d.shape({ ...label, id: d.rowId, person: d.absent, adult: d.absent }), oneKind),
    admitted,
  ),
  near_start_demo: write(d.shape({ name: d.text }), nearby),
  near_refill_start_demo: write(d.shape({ device: deviceId, name: d.text }), nearby),
  near_scan_demo: write(
    d.either(
      d.shape({ id: d.rowId, code: d.nonempty, matrix: d.absent }),
      d.shape({ id: d.rowId, matrix: qr, code: d.absent }),
    ),
    d.shape({ id: d.rowId, name: d.text, sender: d.nonempty, receiver: d.nonempty }),
  ),
  near_confirm_demo: write(
    d.refine(d.shape({ ...who, ...confirmation, adult: d.flag }), hasTarget),
    admitted,
  ),
  near_refill_confirm_demo: write(d.shape(confirmation), status),
  near_cancel_demo: write(d.shape({ id: d.rowId }), empty),
  carry_on_without_copy: write(empty, status),
  recovery_info: read(empty, recovery),
  recover_demo: write(
    d.refine(
      d.shape({ ...who, adult: d.flag, backup: d.optional(backupBytes) }),
      (v) => hasTarget(v) && v.adult && !v.shared,
    ),
    admitted,
  ),
  new_recovery_demo: write(empty, d.shape({ made: d.flag })),
  recovery_shown_demo: write(empty, d.shape({ kept: d.flag })),
  recovery_change_seen_demo: write(empty, d.shape({ changed: d.flag })),
  backup_demo: write(empty, written),
  backup_daily_demo: write(empty, written),
  export_backup_demo: write(
    empty,
    d.refine(exportedBackup, (value) => consistent(value)),
  ),
  preview_backup_demo: read(
    attachment,
    d.refine(backup, (info) => info.current && info.signed && info.maker_belongs && info.size > 0),
  ),
  load_demo: write(empty, loaded),
  load_daily_demo: write(empty, loaded),
  load_file_demo: write(attachment, loaded),
  sync: write(d.shape({ after_edit: maybe }), syncReport),
  sync_local: write(
    empty,
    d.shape({
      events: d.arrayOf(d.shape({ type: d.nonempty })),
      stop: d.nullable(d.shape({ reason: d.nonempty })),
    }),
  ),
}
