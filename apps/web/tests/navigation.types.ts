import type { NavigatePage, Page, Tab } from '../ui/destinations'

declare const open: NavigatePage
declare const visit: (route: Page) => void
declare const choose: (tab: Tab) => void
open('day', { date: '2026-12-14' })
open('entity', { id: '10000000000000000000000000000001' })
choose('home')
// @ts-expect-error page names are closed
open('homme')
// @ts-expect-error a visit to a record needs its identity
open('entity')
// @ts-expect-error a day needs a complete date
open('day', { date: 12 })
// @ts-expect-error a list cannot stand in for the list index
visit({ name: 'lists', id: 'silent fallback' })
// @ts-expect-error a detail does not own a tab
choose('entity')

import type { Layer, Show } from '../ui/sheets'
declare const show: Show
declare const openLayer: (layer: Layer) => void
show('newTodo')
show('service', { id: '1'.repeat(32) })
// @ts-expect-error unknown editor name
show('servcie', { id: '1'.repeat(32) })
// @ts-expect-error a work suggestion alone has no target
show('service', { work: 'oil' })
// @ts-expect-error restocking needs the reviewed supply
show('restock', { id: '1'.repeat(32) })
// @ts-expect-error an edit needs the visible to-do and its due state
show('editTodo', { todo: { id: '1'.repeat(32) } })
// @ts-expect-error applying task links takes a list of ids
show('taskAbout', { chosen: [], apply: (id: string) => id })
// @ts-expect-error a saved layer carries the right identity
openLayer({ name: 'removeCollection', contact: '1'.repeat(32) })
