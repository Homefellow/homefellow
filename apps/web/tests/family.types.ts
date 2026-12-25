// The public command type must not admit malformed targets or payloads.
import type { Request, Reply } from '../ui/contracts'

type Edit = Request<'add_list_items' | 'tick_chore' | 'add_reward'>
declare const edit: (request: Edit) => void
declare const one: Reply<'list'>
const name: string = one.list.name
edit({ op: 'add_list_items', args: { text: name } })
edit({ op: 'add_list_items', args: { list: one.list.id, texts: [name] } })
// @ts-expect-error only omitted targets use the default
edit({ op: 'add_list_items', args: { list: null, text: name } })
// @ts-expect-error adding one and adding several are separate forms
edit({ op: 'add_list_items', args: { texts: [name], text: name } })
// @ts-expect-error malformed nested reward
edit({ op: 'add_reward', args: { reward: { title: name } } })
// @ts-expect-error a tick needs a child, a chore and a day
edit({ op: 'tick_chore', args: { chore: '1' } })
// @ts-expect-error list projection contains full items
one.list.to_get[0].missing
