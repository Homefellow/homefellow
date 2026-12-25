import care from '../../../assets/lists/appliance-care.json'

export const filterSizes = care.filterSizes
export const needsService = care.reminderKinds
export const filterIntervals = care.firstMonths.thisMonth
const filterPlaces = new Map(Object.entries(care.filterPlaces))

export function filterMonths(kind?: string) {
  return kind === 'fridge' ? care.waterMonths : care.airMonths
}

export function applianceOptions(id: string, kind: string) {
  if (id === 'filter_size') return filterSizes
  if (id === 'location')
    return care.places.find((group) => group.kinds.includes(kind))?.choices ?? care.defaultPlaces
  return filterPlaces.get(id) ?? []
}
