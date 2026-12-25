// Opening the compatibility engine and reading the first prompt can take
// several minutes. Keep a slow device running while it is making progress,
// with separate limits for an unresponsive worker and the entire turn.
type Timer = {
  setTimeout(fn: () => void, milliseconds: number): number
  clearTimeout(id: number): void
}
export function watchTurn(controller: AbortController, timer: Timer = window) {
  const minute = 60_000
  const deadline = timer.setTimeout(() => controller.abort('timeout'), 15 * minute)
  const onIdle = () => controller.abort('idle')
  let idle = timer.setTimeout(onIdle, 6 * minute)
  return {
    progress() {
      if (controller.signal.aborted) return
      timer.clearTimeout(idle)
      idle = timer.setTimeout(onIdle, 6 * minute)
    },
    stop() {
      timer.clearTimeout(idle)
      timer.clearTimeout(deadline)
    },
  }
}
