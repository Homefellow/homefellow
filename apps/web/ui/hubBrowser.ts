import {
  defaultHubPhotoSearchLimit,
  maxHubPhotoSearchQuery,
  maxHubPhotoSearchPage,
} from './contracts/limits'
import { decode, type Checked } from './decode'
import { catalog as mediaCatalog, type origin as libraryOrigin } from './contracts/media'
import { hubPhotoFeed, hubPhotoSearchReply } from './contracts/records'
import type { Read } from './contracts'
import { samples } from './sampleLibrary'

// The filters and limit belong to one browser pane. The example hub supplies
// the album IDs and search permission on every read.
export const take = 6
export type Filters = { album: string; who: string[]; year: string; favorites: boolean; words: string }
export const clear: Filters = { album: '', who: [], year: '', favorites: false, words: '' }

export function readLibrary(
  read: Read,
  origin: Checked<typeof libraryOrigin>,
  filter: Filters,
  limit: number,
) {
  const catalog = decode(mediaCatalog, read('hub_library_demo', { ...origin, read: 'catalog' }))
  const searchable = origin.mode === 'example' && !!catalog.filters.library_search_enabled
  const words = searchable ? filter.words.trim() : ''
  const who = searchable ? filter.who : []
  const filtering = !!(words || who.length || filter.year || filter.favorites)
  const album = filter.album ? catalog.albums.find(({ id }) => id === filter.album)?.id : undefined
  if (filter.album && !album) throw Error('This album is unavailable.')
  let reply: { assets: Checked<typeof hubPhotoFeed>['assets']; has_more?: boolean }
  const tooLong = Array.from(words).length > maxHubPhotoSearchQuery
  if (tooLong) reply = { assets: [] }
  else if (filtering) {
    // Search uses the native page size. Keep the smaller Show more
    // step for browsing all eleven examples in the unfiltered gallery.
    const search = (page: number) => {
      const response = decode(
        hubPhotoSearchReply,
        read('hub_library_demo', {
          ...origin,
          read: 'search',
          filter: {
            people: who,
            year: filter.year || undefined,
            favorites: filter.favorites,
            query: words,
            album_id: album,
            page,
            limit: defaultHubPhotoSearchLimit,
          },
        }),
      )
      if (response.page !== page) throw Error('The library page changed.')
      return response
    }
    reply = search(1)
    for (let page = 2; reply.has_more && reply.assets.length < limit; page++) {
      const next = search(page)
      reply = {
        ...next,
        assets: [...reply.assets, ...next.assets],
        has_more: next.has_more && next.assets.length > 0 && page < maxHubPhotoSearchPage,
      }
      if (!next.assets.length) break
    }
  } else {
    const feed = decode(hubPhotoFeed, read('hub_library_demo', { ...origin, read: 'feed', album }))
    if ((feed.album || undefined) !== album) throw Error('The library album changed.')
    reply = feed
  }
  const albums = [{ id: '', name: 'All photos', asset_count: 0 }, ...catalog.albums]
  const people = catalog.filters.people
  const visible = reply.assets
    .map((asset) => ({
      i: samples.indexOf(asset.asset_id),
      favorite: asset.is_favorite,
      day: asset.taken_at?.slice(0, 10),
    }))
    .filter((m) => m.i >= 0)
  const shown = filtering || album ? visible : visible.slice(0, limit)
  const nextLimit = reply.has_more
    ? visible.length + defaultHubPhotoSearchLimit
    : shown.length < visible.length
      ? limit + take
      : undefined
  return {
    albums,
    people,
    searchable,
    filtering,
    tooLong,
    shown,
    visibleCount: visible.length,
    nextLimit,
  }
}
