import { androidBrowser } from './browserLayout'
export { androidBrowser, androidLayout } from './browserLayout'
import { setupDraft } from './contracts/preferences'
import type { Layout } from './deviceContext'
import { params, scenario, fixture } from './browserMode'
import { load, type Slot } from './store'
import { blank, type Draft } from './setupMembers'
import { incomingInvite } from './invitations'
import { scenes } from './previewScreens'

const requested = params.get('scene') || ''
const askLinks = ['tryAsk', 'askDemo', 'askUntagged']
const entry = scenario ? '' : askLinks.includes(requested) ? 'ask' : requested
const scene = fixture || (scenes(false).includes(entry) || scenes(true).includes(entry) ? entry : '')
// Once the visitor explicitly changes households, reloading should respect
// that choice rather than following the original link again.
export function clearEntry() {
  if (!entry) return
  const url = new URL(location.href)
  for (const key of ['scene', 'example', 'inspect']) url.searchParams.delete(key)
  history.replaceState(history.state, '', url)
}
// Only gallery scenarios carry a return fragment. Keep the same pair even
// after exploring further or rotating, with no household state in the URL.
export const comparison =
  scene &&
  /^#(?:phone(?:Wide|Large)?|compact|large|tablet|wide|mac|desk|laptop|kitchen|wall)-[a-zA-Z][a-zA-Z0-9]{0,48}$/.test(
    location.hash,
  )
    ? location.hash
    : ''
export type LayoutChoice = 'auto' | Layout
export const layouts: readonly LayoutChoice[] = ['auto', 'phone', 'tablet', 'mac', 'frame']
export const appearances = ['system', 'light', 'dark'] as const
export const textSizes = ['standard', 'large', 'largest'] as const

export function choice<T extends string>(options: readonly T[], value: string | null) {
  return options.find((option) => option === value)
}

export const initialLayout = choice(layouts, params.get('layout')) ?? 'auto'
export const isFrame = initialLayout === 'frame'
export const disconnected = scene === 'removed' || scene === 'restored'
export const labels: Record<string, string> = {
  auto: 'Auto',
  phone: androidBrowser ? 'Android phone' : 'iPhone',
  tablet: androidBrowser ? 'Android tablet' : 'iPad',
  mac: 'Mac',
  frame: 'Family Screen',
}
const windowSize = params.get('size')
export const fixedMac =
  windowSize === 'desk'
    ? [1240, 800]
    : windowSize === 'laptop'
      ? [900, 640]
      : windowSize === 'mac'
        ? [1520, 920]
        : null
export const sizes: Record<Layout, number[]> = {
  phone: params.get('size') === 'compact' ? [375, 667] : [402, 874],
  tablet: [834, 1210],
  mac: fixedMac ?? [1440, 900],
  frame: [1280, 800],
}
const setupScenes = [
  'welcome',
  'naming',
  'meetEmpty',
  'typingName',
  'meet',
  'familySetup',
  'parentPicture',
  'childPicture',
  'petPicture',
  'familyWeek',
  'familyCalendars',
  'calendarReview',
  'familyInvite',
  'firstWeek',
  'invite',
  'join',
  'recover',
  'joinFrame',
  'calendars',
]
// Setup consumes its own links. Keep the original gallery comparison, but
// only queue a device destination when opening a household directly.
const opensSetup = scenario ? setupScenes.includes(scene) : entry === 'welcome'
export const deviceScene = opensSetup ? '' : scene

// Start with the same busy state as launch(). A saved copy or gallery
// link must never briefly expose the editable Welcome underneath it.
export function initialSlot(): Slot | null {
  if (opensSetup) return null
  if (scenario) return scene === 'emptyToday' ? 'new' : 'riveras'
  if (scene) return 'riveras'
  const saved = load<Slot | null>('active', null)
  return saved === 'new' || saved === 'riveras' ? saved : null
}
export const openingMessage = (slot: Slot) =>
  slot === 'new' ? 'Opening your household…' : 'Opening the Riveras…'
export const startDraft = (): Draft => {
  if (!scenario) {
    const saved = load('draft', blank, setupDraft)
    if (incomingInvite() && saved.step === 'welcome') return { ...saved, step: 'join' }
    if (saved.step !== 'meet') return saved
    // Earlier drafts could have a child before the person setting up.
    // Keep the first grown-up first even if that child's role changes.
    const first = saved.members.find((m) => m.group === 'adult')
    const ordered = first ? [first, ...saved.members.filter((m) => m !== first)] : saved.members
    return {
      ...saved,
      members: ordered.map((m) => (m.draftId ? m : { ...m, draftId: crypto.randomUUID() })),
    }
  }
  if (!opensSetup || scene === 'welcome') return blank
  if (scene === 'naming') return { ...blank, name: 'The Riveras' }
  if (scene === 'meetEmpty' || scene === 'typingName')
    return {
      ...blank,
      name: 'The Riveras',
      step: 'meet',
      ...(scene === 'typingName' ? { adding: 'adult', text: 'Sam' } : {}),
    }
  if (
    [
      'familySetup',
      'parentPicture',
      'childPicture',
      'petPicture',
      'familyWeek',
      'familyCalendars',
      'calendarReview',
      'familyInvite',
    ].includes(scene)
  )
    return {
      ...blank,
      name: 'The Riveras',
      step:
        scene === 'familyWeek'
          ? 'week'
          : scene === 'familyCalendars'
            ? 'calendars'
            : scene === 'calendarReview'
              ? 'review'
              : scene === 'familyInvite'
                ? 'invite'
                : 'meet',
      members: [
        { name: 'Sam', group: 'adult', type: 'person', colour: 'teal', picture: 'person-04' },
        { name: 'Jo', group: 'adult', type: 'person', colour: 'violet', picture: 'person-07' },
        { name: 'Eli', group: 'child', type: 'person', colour: 'orange', picture: 'person-01' },
        { name: 'Nora', group: 'child', type: 'person', colour: 'blue' },
        {
          name: 'Biscuit',
          group: 'animal',
          type: 'animal',
          colour: 'rose',
          kind: 'dog',
          picture: 'animal-01',
        },
      ],
      ...(scene === 'calendarReview' || scene === 'familyCalendars'
        ? {
            calendars: { 'sample-family': 'everything', 'sample-work': 'busy_only' },
          }
        : {}),
    }
  return {
    ...blank,
    step: scene === 'firstWeek' ? 'week' : scene,
    name: 'The Riveras',
    members: [{ name: 'Sam', group: 'adult', colour: 'teal', type: 'person' }],
  }
}
