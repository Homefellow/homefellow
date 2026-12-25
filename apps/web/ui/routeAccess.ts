import { type Page as PageRoute } from './destinations'
import { allowedStack, appFor, dropHidden, tabFor } from './navigation'
import { useEffect, useLayoutEffect } from 'react'
import { type DeviceState } from './deviceContext'
import type { PageStack } from './pageStack'
import type { Feedback } from './deviceNotices'
/** Reject stale layers even in an inactive pane. Keep unaffected paths and their saved drafts. */
export function useRouteAccess(d: DeviceState, stack: PageStack, apps: string[], { say }: Feedback) {
  const { entities, shared, entity, route, settings, filter, home, setFilter, go } = d
  const { parked, paths, nav, modal, lastApp, sheets } = stack
  const mac = d.layout === 'mac'
  // Deleting an entry on any device also removes its links from back stacks.
  // Retain the other route objects so a search or area reopens where it was.
  const knownItems = entities.map((p) => p.id).join(' ')
  useLayoutEffect(() => {
    if (shared) return
    const exists = (r: PageRoute) => !['entity', 'comingUp'].includes(r.name) || !!entity(r.id)
    for (const [place, stack] of parked) {
      if (stack.every(exists)) continue
      const kept = stack.filter(exists)
      if (kept.length) parked.set(place, kept)
      else parked.delete(place)
    }
    if (!paths.every(exists)) {
      const kept = paths.filter(exists)
      nav(kept.length ? kept : [{ name: 'home' }])
      if (!exists(route)) modal([])
    }
  }, [knownItems, shared])
  const appKeys = apps.join(' ')
  const currentPlace = tabFor(paths)
  useLayoutEffect(() => {
    if (shared) {
      lastApp.current = undefined
      parked.clear()
      return
    }
    const app = appFor(currentPlace)
    if (app && apps.includes(app)) lastApp.current = app
    else if (currentPlace === 'apps' || (lastApp.current && !apps.includes(lastApp.current)))
      lastApp.current = undefined
    dropHidden(parked, apps)
    const kept = allowedStack(paths, apps)
    const next: PageRoute[] = kept.length ? kept : [{ name: 'apps' }]
    parked.delete(tabFor(next))
    if (next !== paths) nav(next)
  }, [paths, appKeys, shared])
  const access = appFor(route.name)
  // Turning off calendar edits leaves Week, Month and Day available.
  // Remove the draft and keypad while keeping that date mounted.
  const blockedEvent =
    shared &&
    settings.events_edit === 'off' &&
    sheets.some(({ name }) => ['editEvent', 'newEvent', 'removeEvent'].includes(name))
  useLayoutEffect(() => {
    if (blockedEvent) {
      say(undefined)
      modal([])
    }
  }, [blockedEvent])
  // Another phone can withdraw an app while its sheet is still open
  // over Today. Stop rendering that sheet before it can read the now
  // unavailable data, even when the underlying route stays accessible.
  const blockedSheet = sheets.some(({ name }) => {
    if (
      [
        'item',
        'itemMenu',
        'type',
        'listen',
        'shareList',
        'addList',
        'editList',
        'listMore',
        'removeList',
      ].includes(name)
    )
      return !apps.includes('lists')
    if (
      [
        'editCollection',
        'addPhotos',
        'pickedPhotos',
        'sampleFiles',
        'photoSources',
        'photoFilter',
        'curate',
        'collectionMenu',
        'shot',
        'hubPhoto',
        'removeCollection',
        'cardKit',
      ].includes(name)
    )
      return !apps.includes('photos')
    if (
      [
        'editContact',
        'removeContact',
        'contactMenu',
        'bookMenu',
        'addressCopy',
        'importCsv',
        'exportCsv',
      ].includes(name)
    )
      return !apps.includes('contacts')
    if (
      [
        'give',
        'reached',
        'takeStar',
        'chore',
        'reward',
        'plusChore',
        'choreMenu',
        'rewardMenu',
      ].includes(name)
    )
      return !apps.includes('chores')
    return shared && !settings.todos && name === 'who'
  })
  const unavailable =
    blockedSheet ||
    (shared &&
      ![
        'today',
        'calendar',
        'week',
        'day',
        'month',
        'lists',
        'list',
        'chores',
        'apps',
        'night',
        'rest',
        'todos',
      ].includes(route.name)) ||
    (!!access && !apps.includes(access)) ||
    (shared && route.name === 'todos' && !settings.todos)
  useEffect(() => {
    if (unavailable) {
      say(undefined)
      const kept = allowedStack(paths, apps)
      if (!shared && kept.length) {
        if (kept !== paths) nav(kept)
        modal([])
      } else go('today')
      setFilter('')
    }
  }, [!!unavailable])
  useEffect(() => {
    if (!filter) return
    const person = entity(filter)
    if (
      !person ||
      person.left ||
      person.lives_here === false ||
      (mac && route.name === 'today' && person.entity_type !== 'person')
    )
      setFilter('')
  }, [filter, home.revision, mac, route])
  return { unavailable, blockedEvent, currentPlace }
}
