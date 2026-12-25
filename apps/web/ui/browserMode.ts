import { inZone } from './date'

export const params = new URLSearchParams(location.search)
// A demo link chooses an initial screen. Only an explicit developer preview
// can run a fixture, change the seed or bypass the saved household.
const requested = params.get('scene') || ''
export const scenario = !!requested && params.get('preview') === '1'
export const fixture = scenario ? requested : ''
const hubScenarios = [
  'hubFrame',
  'hubFrameStart',
  'hubStart',
  'hubReady',
  'hub',
  'hubSettings',
  'hubPhotos',
  'hubLibrary',
  'hubSelection',
  'hubPhoto',
]
export const hubExample = hubScenarios.includes(fixture)
export const previewTime = scenario ? '2026-12-14T12:58' : null
export const reviewInstant = Date.parse('2026-12-14T18:58:00Z')
export const householdTime = (offset: number) => (scenario ? reviewInstant : Date.now() + offset)
export const now = (tz: string) => previewTime ?? inZone(tz)
