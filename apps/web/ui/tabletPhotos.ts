import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import type { Household, TabletPhoto } from './store'

const none: TabletPhoto[] = []
export function usePhotoURLs(source: TabletPhoto[]) {
  const [images, set] = useState<{ source: TabletPhoto[]; urls: Map<string, string> }>()
  const current = useRef(new Map<string, string>())
  useLayoutEffect(
    () => () => {
      current.current.forEach((url) => URL.revokeObjectURL(url))
      current.current.clear()
    },
    [],
  )
  useLayoutEffect(() => {
    const urls = new Map<string, string>()
    for (const { id, jpeg } of source) {
      urls.set(
        id,
        current.current.get(id) ?? URL.createObjectURL(new Blob([jpeg], { type: 'image/jpeg' })),
      )
    }
    current.current.forEach((url, id) => {
      if (!urls.has(id)) URL.revokeObjectURL(url)
    })
    current.current = urls
    set(source.length ? { source, urls } : undefined)
  }, [source])
  return source === images?.source ? images.urls : undefined
}

// A frame can show only its own files. Never reuse URLs from a previous
// device or leave them alive while a personal tablet is back in the app.
export function useTabletPhotos(home: Household, index: number, enabled: boolean) {
  const [failed, error] = useState(false)
  const images = enabled ? home.tabletPhotos(index) : undefined
  useEffect(() => {
    if (!enabled || images) return
    const controller = new AbortController()
    error(false)
    home.loadTablet(index, controller.signal).catch(() => {
      if (!controller.signal.aborted) error(true)
    })
    return () => controller.abort()
  }, [home, index, enabled, images])
  const urls = usePhotoURLs(images ?? none)
  return { images: images ?? none, urls, ready: !!images && (!images.length || !!urls), failed }
}
