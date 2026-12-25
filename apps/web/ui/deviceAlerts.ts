import { nonempty } from './decode'
import { useEffect, useRef } from 'react'
import type { DeviceState } from './deviceContext'

export type AlertMode = 'preview' | 'tab' | 'browser'
export const skipAlert = 'skip'
type Action = 'done' | typeof skipAlert | 'open'
type Alert = { id: string; title: string; body: string; task?: boolean; repeats?: boolean }

export function permission() {
  try {
    if (isSecureContext && typeof window.Notification?.requestPermission === 'function')
      return window.Notification.permission
  } catch {
    // Some private and embedded browser contexts disable the API.
  }
  return 'unavailable' as const
}

// Only called from an explicit button, never on entry, load or device change.
export async function requestAlerts(): Promise<NotificationPermission | 'unavailable'> {
  const current = permission()
  try {
    const allowed = current === 'default' ? await Notification.requestPermission() : current
    // Make the worker available before the tab goes offline. A plain
    // desktop notification is still possible without this registration.
    if (allowed === 'granted') void register().catch(() => {})
    return allowed
  } catch {
    return 'unavailable'
  }
}

async function register() {
  return navigator.serviceWorker.register('/local-reminders/click.js')
}

async function connect() {
  // Mobile browsers can require ServiceWorkerRegistration.showNotification.
  // Keep the scope away from the client, the demo links and the Ask workers.
  const saved = await navigator.serviceWorker.getRegistration('/local-reminders/')
  const registration =
    saved?.active?.scriptURL === new URL('/local-reminders/click.js', location.href).href
      ? saved
      : await register()
  const worker = registration.active || registration.waiting || registration.installing
  if (!worker || !registration.showNotification) throw Error()
  const client = await new Promise<string>((resolve, reject) => {
    const port = new MessageChannel()
    const timer = window.setTimeout(() => finish(), 5000)
    function finish(id?: string) {
      clearTimeout(timer)
      worker!.removeEventListener('statechange', ready)
      port.port1.close()
      if (id) resolve(id)
      else reject(Error())
    }
    function ready() {
      if (worker!.state === 'redundant') return finish()
      if (worker!.state !== 'activated') return
      port.port1.onmessageerror = () => finish()
      port.port1.onmessage = ({ data }: MessageEvent<unknown>) =>
        finish(nonempty(data) ? data : undefined)
      try {
        worker!.postMessage('reminder-client', [port.port2])
      } catch {
        finish()
      }
    }
    worker.addEventListener('statechange', ready)
    ready()
  })
  return { registration, client, worker }
}

// The only authority to act stays in the mounted device's current handler.
// The OS receives the chosen title and body plus a random, single-use token.
// A late click after a switch, removal, completion or close does nothing.
export function useBrowserAlert(
  d: DeviceState,
  alert: Alert | undefined,
  act: (action: Action) => void,
) {
  const current = useRef(act)
  current.current = act
  const enabled =
    d.active &&
    d.status.state === 'member' &&
    !d.shared &&
    !!d.me &&
    d.pref('reminders', true) &&
    d.pref<AlertMode>('alertMode', 'preview') === 'browser' &&
    permission() === 'granted'
  const device = d.status.device
  useEffect(() => {
    if (!alert || !enabled) return
    const token = crypto.randomUUID()
    const tag = 'homefellow-' + token
    let disposed = false
    let release: (() => void) | undefined
    function close() {
      if (disposed) return
      disposed = true
      window.removeEventListener('pagehide', close)
      release?.()
    }
    function respond(action: Action) {
      if (disposed || permission() !== 'granted') return
      close()
      current.current(action)
    }
    window.addEventListener('pagehide', close)
    const { title, body, task, repeats } = alert
    async function post() {
      try {
        const { registration, client, worker } = await connect()
        if (disposed || permission() !== 'granted') return
        const receive = (event: MessageEvent) => {
          if (event.origin !== location.origin || event.source !== worker || event.data?.token !== token)
            return
          const action = event.data.action
          if (action === 'open' || (task && (action === 'done' || (repeats && action === skipAlert))))
            respond(action)
        }
        navigator.serviceWorker.addEventListener('message', receive)
        const actions = task ? [{ action: 'done', title: 'Done' }] : []
        if (repeats) actions.push({ action: skipAlert, title: 'Skip this time' })
        const options = { body, tag, actions, data: { client, token } }
        const clear = async () => {
          try {
            const items = await registration.getNotifications({ tag })
            for (const n of items) n.close()
          } catch {
            // Some engines don't expose delivered notifications. The
            // channel is still removed and the click token expires.
          }
        }
        release = () => {
          navigator.serviceWorker.removeEventListener('message', receive)
          void clear()
        }
        await registration.showNotification(title, options)
        if (disposed) void clear()
      } catch {
        // Some desktop browsers offer page alerts without worker actions.
        release?.()
        release = undefined
        if (disposed || permission() !== 'granted') return
        try {
          const notice = new Notification(title, { body, tag })
          notice.onclick = () => {
            window.focus()
            respond('open')
          }
          release = () => notice.close()
        } catch {
          // The in-tab reminder still offers Open, Done and Skip.
          d.setPref('alertMode', 'tab')
          d.setPref('alertIssue', true)
        }
      }
    }
    void post()
    return close
  }, [device, enabled, alert?.id, alert?.title, alert?.body, alert?.repeats, alert?.task])
}
