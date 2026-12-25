// tsc checks that the reviewed record is mandatory even when the caller
// passes a variable, and that readings travel as a pair.
import { maintenanceRequest, type ReviewedService } from '../ui/maintenance'

declare const unreviewed: Omit<ReviewedService, 'edit_revision'>
const entity = '10000000000000000000000000000001'
const draft = { work: ['oil_change'], on: '2024' }
const editing = { ...draft, id: entity }
// @ts-expect-error a correction requires a reviewed revision
maintenanceRequest({ kind: 'correct', entity, record: unreviewed, draft })
// @ts-expect-error a removal requires a reviewed revision
maintenanceRequest({ kind: 'remove', record: unreviewed })
// @ts-expect-error a new visit may not target an existing record
maintenanceRequest({ kind: 'log', entity, draft: editing })
// @ts-expect-error a reading including zero needs a unit
maintenanceRequest({ kind: 'log', entity, draft: { ...draft, reading: { odometer: 0 } } })
// @ts-expect-error only known actions can reach the adapter
maintenanceRequest({ kind: 'remov', record: unreviewed })

import type { Args, Reply, Request } from '../ui/contracts'
declare const send: (request: Request<'remove_service' | 'entity_page'>) => void
declare const review: Args<'remove_service'>
declare const loaded: Reply<'entity_page'>
send({ op: 'remove_service', args: review })
send({ op: 'entity_page', args: { entity, today: '2026-12-14' } })
// @ts-expect-error the legacy form without a revision is read by Rust only
send({ op: 'remove_service', args: { service: entity } })
// @ts-expect-error names must exist in the Rust catalog
send({ op: 'entitty_page', args: { entity, today: '2026-12-14' } })
// @ts-expect-error wrong field type for the nested read
send({ op: 'entity_page', args: { entity, today: 20261214 } })
// @ts-expect-error note authors are optional row IDs
loaded.page.notes[0].by.toUpperCase()
// @ts-expect-error a revision of a page cannot stand in for a visit's revision
maintenanceRequest({ kind: 'remove', record: loaded.page })
