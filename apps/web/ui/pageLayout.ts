import { useLayoutEffect, useRef, useState } from 'react'
import { useDevice } from './deviceContext'
import { usePageState } from './pageState'

// PageLayout uses the reading width left after the rail or inspector.
// The tablet can have a dock in portrait and a rail in landscape.
export function usePageLayout(lookupFirst: boolean, sideHasContent: boolean) {
  const d = useDevice()
  const root = useRef<HTMLDivElement>(null)
  const [width, setWidth] = useState(d.pageWidth)
  const [position] = usePageState('reading', { side: 0 })
  const mac = d.layout === 'mac'
  const split = d.layout !== 'phone' && !d.largeType && width >= 760 && (!mac || sideHasContent)
  const independent = d.android && split
  const foot = d.android ? !split : d.layout === 'phone'
  const beside = mac || (!d.android && split) || (lookupFirst && width >= 350 && !d.largeType)
  const portrait = lookupFirst && (d.android || !split)
  const grow = d.largeType && !d.android
  const picture = portrait ? 64 : 112
  const size = mac ? 96 : grow ? (portrait ? 96 : 140) : picture

  useLayoutEffect(() => {
    const page = root.current!
    const scroll = page.closest<HTMLElement>('.scroll')!
    const title = page.querySelector<HTMLElement>('.profile h1')!
    const toolbar = page.querySelector<HTMLElement>('.entityBar')!
    const read = () => {
      const pastTitle = title.getBoundingClientRect().bottom < toolbar.getBoundingClientRect().bottom
      page.toggleAttribute('data-past-title', pastTitle)
      page.toggleAttribute('data-scrolled', scroll.scrollTop > 24)
    }
    const size = new ResizeObserver(() => {
      if (!scroll.offsetWidth) return
      setWidth(scroll.offsetWidth)
      page.style.setProperty('--bar-height', toolbar.offsetHeight + 'px')
      page.style.setProperty('--side-height', scroll.clientHeight + 'px')
      read()
    })
    size.observe(scroll)
    size.observe(toolbar)
    size.observe(title)
    scroll.addEventListener('scroll', read, { passive: true })
    read()
    return () => {
      size.disconnect()
      scroll.removeEventListener('scroll', read)
    }
  }, [])

  useLayoutEffect(() => {
    if (!independent) return
    const side = root.current!.querySelector<HTMLElement>('.pageSide')!
    side.scrollTop = position.side
    const remember = () => {
      if (side.clientHeight && side.scrollHeight > side.clientHeight) position.side = side.scrollTop
    }
    side.addEventListener('scroll', remember, { passive: true })
    return () => side.removeEventListener('scroll', remember)
  }, [independent, position])

  return { root, split, independent, foot, beside, size }
}
