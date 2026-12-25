import { automaticBackupHours } from './contracts/limits'
import type { Call } from './client'
import { personalOwner } from './deviceAccess'

// One automatic browser copy per demo household. A change of code or
// removal of the device that made it retires even a recent copy.
export function automaticBackup(call: Call, index: number, now: number) {
  const status = call('status', {}, index)
  if (
    status.role !== 'grown_up' ||
    !status.access_revision ||
    status.copy_state !== 'filled' ||
    status.unsent > 0 ||
    !personalOwner({ status, shared: false }) ||
    call('device_settings', {}, index).settings.family_screen
  )
    return false
  const { kept, daily, backup_wanted } = call('recovery_info', {}, index)
  if (!kept) return false
  if (!backup_wanted && daily?.ready && daily.current && daily.maker_belongs && daily.signed) {
    const age = now - Date.parse(daily.at)
    if (age >= 0 && age < automaticBackupHours * 3600000) return false
  }
  return call('backup_daily_demo', {}, index, undefined, status.access_revision).written
}
