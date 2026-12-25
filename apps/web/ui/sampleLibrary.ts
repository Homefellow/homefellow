// The keys are saved in existing collections and frame preferences. Keep
// them stable across upgrades, independent of the photographs' filenames.
import library from './sampleLibrary.json' with { type: 'json' }
export const { albums, people } = library
const { photos } = library

export const samples = photos.map((p) => p.key)
export const sampleNames = photos.map((p) => p.title)
export const media = photos.map((p, i) => ({ ...p, i })).sort((a, b) => a.days - b.days)

export function sampleUrl(key: string) {
  const photo = photos.find((p) => p.key === key)
  if (!photo) throw Error('This sample isn’t available.')
  return '/art/album/' + photo.file + '.jpg'
}
