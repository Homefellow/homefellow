// Keep a short setup form with its submit button on screen. At large
// text sizes the form can be taller than the viewport above the keyboard.
export function revealSetupEntry(field: HTMLElement) {
  if (field !== document.activeElement) return
  const setup = field.closest('.setup')
  if (!setup) return
  const form = field.closest('form')
  const target = form && form.clientHeight + 12 <= setup.clientHeight ? form : field
  target.scrollIntoView({ block: 'center', inline: 'nearest', behavior: 'instant' })
}

// Phone browsers can pan the visual viewport and shorten it without resizing
// the page's layout viewport. Follow that usable area while the keyboard is
// open. Leave pinch zoom, the device switcher and the page's scale alone.
export function trackKeyboard() {
  const view = window.visualViewport
  const root = document.getElementById('root')
  if (!view || !root) return
  let frame = 0
  let reveal = 0
  let body: HTMLElement | null = null
  const settled = new ResizeObserver(() => {
    const focused = document.activeElement
    if (
      !root.dataset.keyboard ||
      !(focused instanceof HTMLElement) ||
      !body?.contains(focused) ||
      !focused.matches('input,textarea,[contenteditable="true"]')
    )
      return
    // A sheet can finish shrinking after the device's ResizeObserver
    // updates React. Recheck the field against its final scroll area.
    focused.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: 'instant' })
  })
  const restore = () => {
    settled.disconnect()
    body = null
    delete root.dataset.keyboard
    root.style.removeProperty('--keyboard-top')
    root.style.removeProperty('--keyboard-height')
  }
  const update = () => {
    const field = document.activeElement
    const focused =
      field instanceof HTMLElement && field.matches('input, textarea, [contenteditable="true"]')
    const height = view.height
    if (
      Math.abs(view.scale - 1) > 0.02 ||
      innerHeight - height < 90 ||
      height < 1 ||
      (!focused && !root.dataset.keyboard)
    ) {
      restore()
      return
    }
    root.dataset.keyboard = 'open'
    root.style.setProperty('--keyboard-top', view.offsetTop + 'px')
    root.style.setProperty('--keyboard-height', height + 'px')
    if (focused) {
      const sheet = field.closest<HTMLElement>('.sheetBody')
      if (sheet !== body) {
        settled.disconnect()
        body = sheet
        if (body) settled.observe(body)
      }
      cancelAnimationFrame(reveal)
      reveal = requestAnimationFrame(() => {
        if (document.activeElement !== field || !root.dataset.keyboard) return
        // Let the stage ResizeObserver and sheet layout finish before
        // asking only the scrollable ancestors to bring the field in view.
        if (field.closest('.setup')) revealSetupEntry(field)
        else field.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: 'instant' })
      })
    }
  }
  const schedule = () => {
    cancelAnimationFrame(frame)
    frame = requestAnimationFrame(update)
  }
  view.addEventListener('resize', schedule)
  view.addEventListener('scroll', schedule)
  window.addEventListener('resize', schedule)
  document.addEventListener('focusin', schedule)
  schedule()
  return () => {
    cancelAnimationFrame(frame)
    cancelAnimationFrame(reveal)
    restore()
    view.removeEventListener('resize', schedule)
    view.removeEventListener('scroll', schedule)
    window.removeEventListener('resize', schedule)
    document.removeEventListener('focusin', schedule)
  }
}
