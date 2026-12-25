import type { Call } from './client'
import { samples, sampleNames } from './sampleLibrary'

export function seedPhotos(call: Call, year: string, date: (n: number) => string) {
  for (const [title, kind, keys] of [
    [year + ' holiday cards', 'holiday_card', [2, 3, 1, 0, 4, 5]],
    ['Kitchen frame', 'frame', [8, 10, 9, 6, 7]],
    ['Summer at the lake', 'collection', [1, 0]],
  ] as const) {
    const collection = call('add_photo_collection', {
      collection: {
        title,
        kind,
        note: kind === 'holiday_card' ? 'Pick by December 1' : undefined,
        year: kind === 'frame' ? undefined : kind === 'collection' ? String(+year - 1) : year,
      },
    }).collection
    for (const key of keys) {
      const pick = call('add_photo_pick', {
        collection,
        ref_key: 'sample:' + samples[key],
        taken_on:
          kind === 'collection'
            ? String(+year - 1) + '-07-' + (key === 1 ? '20' : '19')
            : date(-key * 17 - 4),
        caption: sampleNames[key],
      }).pick
      if (kind === 'frame' ? key === 8 : kind === 'holiday_card' && (key === 2 || key % 2))
        call('toggle_photo_vote', { pick })
    }
  }
}

export function sampleLikes(call: Call) {
  const card = call('photo_collections', { kind: 'holiday_card' }, 1).collections[0]
  for (const p of call('photo_collection', { collection: card.id }, 1).picks.slice(0, 4))
    call('toggle_photo_vote', { pick: p.id }, 1)
}
