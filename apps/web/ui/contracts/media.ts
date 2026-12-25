import * as d from '../decode'
import * as r from './records'
import { read, save } from './operation'
import { picture, proof } from './selectedPhotos'

export const mode = d.oneOf('example', 'albums', 'unavailable')
export const origin = d.shape({ device: d.rowId, mode, today: d.fullDate })
const library = d.variants('read', {
  catalog: d.shape({}),
  feed: d.shape({ album: d.optional(d.text) }),
  search: d.shape({ filter: r.hubPhotoSearchQuery }),
})
export const catalog = d.shape({ albums: d.arrayOf(r.hubPhotoAlbum), filters: r.hubPhotoPeopleReply })
export const asset = d.shape({ type: d.oneOf('image/jpeg'), jpeg: proof })
const frame = d.variants('read', {
  albums: d.shape({}),
  slides: d.shape({ album: d.nonempty }),
  display: d.both(
    d.shape({ key: d.nonempty, jpeg: proof }),
    d.either(
      d.shape({ album: d.nonempty, collection: d.absent }),
      d.shape({ collection: d.rowId, album: d.absent }),
    ),
  ),
})
export const albums = d.shape({ albums: d.arrayOf(d.shape({ id: d.nonempty, name: d.text })) })
export const slides = d.shape({ slides: d.arrayOf(d.nonempty) })
export const mediaOperations = {
  set_photo: save(d.both(d.shape({ entity: d.rowId, revision: d.optional(d.revision) }), picture)),
  hub_library_demo: read(
    d.both(origin, library),
    d.either(catalog, d.either(r.hubPhotoSearchReply, r.hubPhotoFeed)),
  ),
  hub_asset_demo: read(
    d.both(
      origin,
      d.shape({ jpeg: proof, key: d.nonempty, size: d.oneOf('thumb', 'display', 'original') }),
    ),
    asset,
  ),
  hub_frame_demo: read(d.both(origin, frame), d.either(albums, d.either(slides, asset))),
}
