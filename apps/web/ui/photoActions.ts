import { maxPicksPerCollection } from './contracts/limits'
import type { Args, Request } from './contracts'
import type { photoCollection, photoPick } from './contracts/records'
import type { Checked } from './decode'
import type { DeviceState } from './deviceContext'
import { saveDelivery } from './saveDelivery'

export type Album = Checked<typeof photoCollection>
export type PhotoPick = Checked<typeof photoPick>
type AlbumValues = Pick<Album, 'title' | 'kind' | 'year' | 'note'>

export const collectionFull =
  'This collection has ' + maxPicksPerCollection + ' photos. Take one out to add another.'
export const photoRoom = (count: number) => Math.max(0, maxPicksPerCollection - count)

export const changedDestination = 'This collection changed. Choose where to add the photos again.'

// Hold on to the version that the person saw, including the selection
// they reviewed before making a collection visible on a Family Screen.
export function albumDelivery(original?: Album) {
  const create = saveDelivery((collection: AlbumValues): Request<'add_photo_collection'> => ({
    op: 'add_photo_collection',
    args: { collection },
  }))
  const edit = saveDelivery(
    (args: Args<'change_photo_collection'>): Request<'change_photo_collection'> => ({
      op: 'change_photo_collection',
      args,
    }),
  )
  return (d: DeviceState, fields: AlbumValues) => {
    if (!original)
      return create(fields, ({ op, args }, token, refused) =>
        d.write(
          op,
          args,
          'Collection added',
          (error) => {
            refused()
            d.alert(error.message)
          },
          token,
        ),
      )?.id

    const { id, revision, title, kind, year, note, external_source } = original
    const change: Args<'change_photo_collection'>['change'] = {}
    for (const key of ['title', 'kind', 'year', 'note'] as const)
      if (fields[key] !== original[key]) change[key] = fields[key]
    if (!Object.keys(change).length) return id
    change.review = { id, before: { title, kind, year, note, external_source }, revision }
    return edit({ collection: id, change }, ({ op, args }, token, refused) =>
      d.write(
        op,
        args,
        'Collection saved',
        (error) => {
          refused()
          d.alert(
            error.code === 'record_changed'
              ? 'This collection changed. Check the latest details before saving.'
              : error.message,
          )
        },
        token,
      ),
    )?.id
  }
}

export function liked(d: DeviceState, p: PhotoPick) {
  return !!d.status.person && p.voters.includes(d.status.person)
}

export function vote(d: DeviceState, p: PhotoPick) {
  if (d.status.person) return d.write('toggle_photo_vote', { pick: p.id, on: !liked(d, p) }, false)
}

export function removePick(d: DeviceState, p: PhotoPick) {
  return d.write('remove_photo_pick', { pick: p.id }, 'Taken out')
}

export function removeAlbum(d: DeviceState, album: Album) {
  return d.write(
    'remove_photo_collection',
    { collection: album.id, revision: album.revision },
    'Collection removed',
  )
}
