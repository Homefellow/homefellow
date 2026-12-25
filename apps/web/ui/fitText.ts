import { useLayoutEffect, useRef } from 'react'

// Older browsers do not resize a textarea to its content. Refit when
// available width or type size changes, including during rotation.
export function useFitText(value: string) {
  const control = useRef<HTMLTextAreaElement>(null)
  useLayoutEffect(() => {
    const el = control.current
    if (!el || CSS.supports('field-sizing', 'content')) return
    let width = 0,
      font = ''
    function fit() {
      if (!el || !el.clientWidth) return
      width = el.clientWidth
      font = getComputedStyle(el).fontSize
      el.style.height = 'auto'
      el.style.height = el.scrollHeight + 2 + 'px'
    }
    fit()
    const observer = new ResizeObserver(() => {
      if (el.clientWidth !== width || getComputedStyle(el).fontSize !== font) fit()
    })
    observer.observe(el)
    return () => observer.disconnect()
  }, [value])
  return control
}
