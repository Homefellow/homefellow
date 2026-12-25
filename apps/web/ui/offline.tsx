import { useEffect, useState } from 'react'

const workerPath = '/offline.js'
const namespace = 'homefellow-preview-static-v1-'
type Status = 'checking' | 'blocked' | 'available' | 'saving' | 'ready' | 'incomplete' | 'removing'

async function ownRegistration() {
  if (!isSecureContext || !window.caches || !navigator.serviceWorker) throw Error()
  const scope = location.origin + '/'
  const registration = await navigator.serviceWorker.getRegistration(scope)
  if (
    registration &&
    (registration.scope !== scope ||
      [registration.active, registration.waiting, registration.installing].some(
        (worker) => worker && worker.scriptURL !== location.origin + workerPath,
      ))
  )
    throw Error()
  return registration
}

async function complete(registration: ServiceWorkerRegistration, repair = false) {
  const worker = registration.active || registration.installing || registration.waiting
  if (!worker) return false
  return new Promise<boolean>((resolve) => {
    const { port1, port2 } = new MessageChannel()
    function done(result: boolean) {
      clearTimeout(timeout)
      worker!.removeEventListener('statechange', check)
      port1.close()
      resolve(result)
    }
    function check() {
      if (worker!.state === 'redundant') return done(false)
      if (worker!.state !== 'activated') return
      port1.onmessage = (e) => done(e.data === true)
      worker!.postMessage(repair ? 'offline-repair' : 'offline-status', [port2])
    }
    const timeout = window.setTimeout(() => done(false), 120000)
    worker.addEventListener('statechange', check)
    check()
  })
}

async function remove(registration?: ServiceWorkerRegistration) {
  if (registration) await registration.unregister()
  for (const key of await caches.keys()) if (key.startsWith(namespace)) await caches.delete(key)
}

// Use the browser's update algorithm for the opted-in app only. Never tell
// a waiting worker to take over pages that may still have unsaved work.
async function checkVersion(registration: ServiceWorkerRegistration) {
  if (registration.waiting) return true
  const target = registration.installing ? registration : await registration.update()
  if (target.waiting) return true
  return target.installing ? finishUpdate(target.installing) : false
}

function finishUpdate(candidate: ServiceWorker) {
  // update() can resolve before the install event finishes. Only announce
  // the update after the worker has checked and cached every static file.
  return new Promise<boolean>((resolve, reject) => {
    function finish(ok: boolean) {
      clearTimeout(timer)
      candidate.removeEventListener('statechange', changed)
      if (ok) resolve(true)
      else reject(Error('Offline installation did not complete'))
    }
    function changed() {
      if (candidate.state === 'redundant') finish(false)
      else if (['installed', 'activating', 'activated'].includes(candidate.state)) finish(true)
    }
    const timer = window.setTimeout(() => finish(false), 120000)
    candidate.addEventListener('statechange', changed)
    changed()
  })
}

export function OfflineCopy({ mac }: { mac: boolean }) {
  const [state, set] = useState<Status>('checking')
  const [warning, report] = useState('')
  const [version, showVersion] = useState<'' | 'checking' | 'current' | 'waiting'>('')
  useEffect(() => {
    let active = true
    ownRegistration()
      .then(async (registration) => {
        const next = !registration
          ? 'available'
          : (await complete(registration))
            ? 'ready'
            : 'incomplete'
        if (active) {
          set(next)
          if (registration?.waiting) showVersion('waiting')
        }
      })
      .catch(() => {
        if (active) set('blocked')
      })
    return () => {
      active = false
    }
  }, [])
  async function check() {
    report('')
    showVersion('checking')
    try {
      const registration = await ownRegistration()
      if (!registration?.active) {
        set('available')
        showVersion('')
        return
      }
      if (!navigator.onLine && !registration.waiting) throw Error()
      showVersion((await checkVersion(registration)) ? 'waiting' : 'current')
    } catch {
      showVersion('')
      report(
        navigator.onLine
          ? 'Couldn’t check for updates. Check your connection and available space, then try again.'
          : 'Connect to the internet to check for updates.',
      )
    }
  }
  async function change(enable: boolean) {
    const previous = state
    showVersion('')
    set(enable ? 'saving' : 'removing')
    report('')
    try {
      const registration = await ownRegistration()
      if (!enable) {
        await remove(registration)
        set('available')
      } else {
        const saved =
          registration ??
          (await navigator.serviceWorker.register(workerPath, {
            scope: '/',
            updateViaCache: 'none',
          }))
        if (!(await complete(saved, true))) throw Error()
        set('ready')
      }
    } catch {
      set(previous)
      report(
        enable
          ? 'Couldn’t save the offline app. Check your connection and available space, then try again.'
          : 'Couldn’t remove the offline app. Check this browser’s storage permissions and try again.',
      )
    }
  }
  return (
    <section className="card stack" aria-label="Offline app">
      <h3>Offline app</h3>
      <small role="status">
        {state === 'ready'
          ? 'Ready to open offline in this browser. Removing app files keeps your saved households and downloads.'
          : state === 'saving'
            ? 'Saving app files in this browser…'
            : state === 'removing'
              ? 'Removing offline app files…'
              : state === 'blocked'
                ? 'This browser can’t keep an offline app here. Keep this tab open to work offline.'
                : state === 'checking'
                  ? 'Checking this browser…'
                  : state === 'incomplete'
                    ? 'Some app files are missing. Save them again while connected.'
                    : 'Open Homefellow even without a connection. Includes the app, example photos, a barcode and text reader, and Ask engines. Live Ask models and voice packs need separate downloads.'}
      </small>
      {mac && state === 'ready' && (
        <>
          <button type="button" className="soft" disabled={version === 'checking'} onClick={check}>
            Check for Updates…
          </button>
          {version && (
            <small role="status">
              {version === 'checking'
                ? 'Checking for updates…'
                : version === 'current'
                  ? 'This offline app is up to date.'
                  : 'An update is saved. Close all Homefellow tabs when you’re ready, then reopen the app to use it.'}
            </small>
          )}
        </>
      )}
      {warning && <small role="alert">{warning}</small>}
      {(state === 'available' || state === 'incomplete') && (
        <button className="soft" type="button" onClick={() => change(true)}>
          Save app for offline use
        </button>
      )}
      {(state === 'ready' || state === 'incomplete') && (
        <button
          className="soft"
          type="button"
          disabled={version === 'checking'}
          onClick={() => change(false)}
        >
          Remove offline app files
        </button>
      )}
    </section>
  )
}
