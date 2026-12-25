import { useState, useRef, useLayoutEffect } from 'react'
import { params, scenario } from './browserMode'
import {
  initialLayout,
  isFrame,
  disconnected,
  deviceScene,
  androidBrowser,
  choice,
  appearances,
  textSizes,
} from './labOpening'

function useSize() {
  const ref = useRef<HTMLDivElement>(null)
  const [dim, set] = useState({ width: innerWidth, height: innerHeight })
  useLayoutEffect(() => {
    const obs = new ResizeObserver(([e]) =>
      set({ width: e.contentRect.width, height: e.contentRect.height }),
    )
    obs.observe(ref.current!)
    return () => obs.disconnect()
  }, [])
  return [ref, dim] as const
}

// These controls belong to the preview window. Device navigation is scoped inside each pane.
export function useLabOptions() {
  const [layout, size] = useState(initialLayout)
  const [rotated, rotate] = useState(params.get('rotate') === '1')
  const [index, switchTo] = useState(
    isFrame ? 2 : disconnected ? 1 : deviceScene === 'todayChild' ? 3 : 0,
  )
  const [preferredSide, second] = useState(2)
  const [lastPane, focusPane] = useState(index)
  const [split, pair] = useState(false)
  const coarse = matchMedia('(pointer:coarse)').matches
  const shortPhone = androidBrowser
    ? innerHeight < 480
    : coarse && innerHeight < 500 && innerWidth < 1000
  const [visible, toggle] = useState(!scenario && innerWidth >= 800 && !shortPhone)
  const [theme, look] = useState(() => choice(appearances, params.get('theme')) ?? 'system')
  const [textSize, resizeText] = useState(() => choice(textSizes, params.get('text')) ?? 'standard')
  const [menu, open] = useState<boolean>()
  const [ref, dim] = useSize()
  const expanded = menu ?? dim.width > 1000
  const [mounted, setMounted] = useState<number[]>([])
  const [jump, request] = useState({ scene: deviceScene, number: 0, device: index })

  return {
    layout,
    size,
    rotated,
    rotate,
    index,
    switchTo,
    preferredSide,
    second,
    lastPane,
    focusPane,
    split,
    pair,
    coarse,
    shortPhone,
    visible,
    toggle,
    theme,
    look,
    textSize,
    resizeText,
    open,
    ref,
    dim,
    expanded,
    mounted,
    setMounted,
    jump,
    request,
  }
}

export type LabOptions = ReturnType<typeof useLabOptions>
