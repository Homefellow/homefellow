import { setupHousehold } from './householdActions'
import type { Core } from './client'
import type { Checked } from './decode'
import type { kindFields } from './contracts/records'
import { setupDraft, type draftMember } from './contracts/preferences'
import { type Layout, deviceKind } from './deviceContext'
import { scenario } from './store'
import { zone } from './riveras'
import { localWeekStart } from './date'
import { portraitBytes } from './fitPicture'

export type Member = Checked<typeof draftMember>
export type Draft = Checked<typeof setupDraft>
export const blank: Draft = {
  step: 'welcome',
  name: '',
  members: [],
  adding: '',
  text: '',
  noPets: false,
}
export function startHousehold(core: Core, draft: Draft, layout: Layout) {
  const kind = deviceKind(layout)
  const { call } = core
  if (!setupDraft(draft)) throw Error('Review the household before continuing.')
  const me = draft.members.find((m) => m.group === 'adult')
  if (!me || !draft.name.trim()) throw Error('Review the household before continuing.')
  const id = call('start', {
    name: me.name,
    label: me.name + '’s ' + kind,
    tablet: kind === 'tablet',
    computer: kind === 'computer',
    household: draft.name.trim(),
    zone: scenario ? zone : Intl.DateTimeFormat().resolvedOptions().timeZone || zone,
    week: scenario ? 'sunday' : localWeekStart(),
    setup_children: draft.members.some((m) => m.group === 'child'),
  }).person
  for (const m of draft.members) {
    const fields: Checked<typeof kindFields> =
      m.group === 'animal'
        ? { type: 'animal', kind: m.kind || undefined }
        : { type: 'person', role: m.group, lives_here: true }
    let entity = id
    if (m === me) call('change_entity', { entity: id, change: { picture: m.picture, fields } })
    else entity = call('add_entity', { entity: { name: m.name, picture: m.picture, fields } }).id
    if (m.draftPhoto) call('set_photo', { entity, jpeg: portraitBytes(m.draftPhoto) })
    call('set_colour', { entity, colour: m.colour })
  }
  setupHousehold(call, {
    people_list: 'complete',
    animals_list: draft.noPets
      ? 'none'
      : draft.members.some((m) => m.group === 'animal')
        ? 'complete'
        : 'unknown',
  })
}
