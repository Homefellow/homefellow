import type { Args, Request } from './contracts'
import { csvImported, type csvPreview } from './contracts/records'
import type { Checked } from './decode'
import type { DeviceState } from './deviceContext'
import { isColumn, type Contact } from './contactBook'
import { checkedDelivery } from './saveDelivery'

type Options = Omit<Args<'contacts_preview_csv'>, 'revision'>
export type ImportReview = {
  args: Options
  preview: Checked<typeof csvPreview>
  contacts: Map<string, Contact>
}

export function inspectFile(d: DeviceState, args: Options): { current?: ImportReview; notice?: string } {
  if (!args.csv.trim()) return {}
  try {
    const { preview } = d.read('contacts_preview_csv', args)
    const contacts = new Map(d.read('contacts_list').contacts.map((c) => [c.id, c]))
    return { current: { args, preview, contacts } }
  } catch (e) {
    return { notice: e instanceof Error ? e.message : 'Could not read the preview.' }
  }
}

export function compareFile(before?: ImportReview, current?: ImportReview) {
  if (!before || !current) return { changed: [], needsReview: false }
  const changed = current.preview.rows.filter((row) => {
    if (row.status !== 'update' || !row.id) return false
    const old = before.contacts.get(row.id)
    const now = current.contacts.get(row.id)
    return now && (!old || row.changes.some((key) => isColumn(key) && old[key] !== now[key]))
  })
  const drift = before.args === current.args && before.preview.revision !== current.preview.revision
  return { changed, needsReview: drift || changed.length > 0 }
}

export function importDelivery() {
  const deliver = checkedDelivery(
    ({ args, preview }: ImportReview): Request<'contacts_import_csv'> => ({
      op: 'contacts_import_csv',
      args: { ...args, revision: preview.revision },
    }),
    csvImported,
  )
  return (d: DeviceState, seen: ImportReview) =>
    deliver(seen, ({ op, args }, token, refused) =>
      d.write(
        op,
        args,
        'Import finished',
        (error) => {
          refused()
          d.alert(
            error.code === 'record_changed'
              ? 'The address book changed. Check the latest preview before importing.'
              : error.message,
          )
        },
        token,
      ),
    )
}
