// Apple tablets may request desktop sites. The presence of a touchscreen
// distinguishes that presentation from macOS. The engine itself still uses
// WebAssembly feature detection, independent of this memory policy.
export const appleMobile =
  /iPhone|iPod|iPad/.test(navigator.userAgent) ||
  (navigator.maxTouchPoints > 1 && /Macintosh|MacIntel/.test(navigator.userAgent + navigator.platform))

// A killed WebContent process can't report an exception. A surviving tab may
// retain this hint. It never holds the question, a household ID or a tool call.
const key = 'hf:ask:in-flight'
type Size = 'standard' | 'compact'
export function interruptedModel(): Size | undefined {
  if (!appleMobile) return
  try {
    const marker = sessionStorage.getItem(key)
    sessionStorage.removeItem(key)
    if (marker === 'standard' || marker === 'compact') return marker
  } catch {}
}
export function markRunning(size?: Size) {
  if (!appleMobile) return
  try {
    if (size) sessionStorage.setItem(key, size)
    else sessionStorage.removeItem(key)
  } catch {}
}
