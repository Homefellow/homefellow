// Opt-in from About. Only serve the exact bundle this worker verified.
// Never use a request URL as a cache key: demo links can contain a query.
const files = __FILES__
const prefix = 'homefellow-preview-static-v1-'
const key = prefix + __BUILD__

async function save(cache, path) {
  const response = await fetch(path, { redirect: 'error', cache: 'no-store' })
  if (!response.ok) throw Error('Missing offline file')
  const digest = await crypto.subtle.digest('SHA-256', await response.clone().arrayBuffer())
  const hash = Array.from(new Uint8Array(digest), (v) => v.toString(16).padStart(2, '0')).join('')
  if (hash !== files[path]) throw Error('App changed while downloading')
  await cache.put(path, response)
}

async function install() {
  const cache = await caches.open(key)
  const paths = Object.keys(files)
  // Bound memory even on a phone with both Ask engine variants.
  try {
    const small = paths.filter((path) => !path.endsWith('.wasm'))
    for (let i = 0; i < small.length; i += 4)
      await Promise.all(small.slice(i, i + 4).map((path) => save(cache, path)))
    for (const path of paths) if (path.endsWith('.wasm')) await save(cache, path)
  } catch (error) {
    await caches.delete(key)
    throw error
  }
}

self.addEventListener('install', (event) => event.waitUntil(install()))
// Keep an old build intact while any of its clients still need it.
self.addEventListener('activate', (event) =>
  event.waitUntil(
    (async () => {
      for (const name of await caches.keys())
        if (name.startsWith(prefix) && name !== key) await caches.delete(name)
      await self.clients.claim()
    })(),
  ),
)

self.addEventListener('message', (event) => {
  if (!['offline-status', 'offline-repair'].includes(event.data) || !event.ports[0]) return
  event.waitUntil(
    (async () => {
      const cache = await caches.open(key)
      const entries = new Set((await cache.keys()).map((request) => new URL(request.url).pathname))
      const missing = Object.keys(files).filter((path) => !entries.has(path))
      if (event.data === 'offline-repair') {
        for (const path of missing) await save(cache, path)
      }
      event.ports[0].postMessage(missing.length === 0 || event.data === 'offline-repair')
    })().catch(() => event.ports[0].postMessage(false)),
  )
})

async function serve(request, path) {
  const response = await caches.match(path, { cacheName: key, ignoreVary: true })
  if (!response) return fetch(request)
  return request.method === 'HEAD' ? new Response(null, { headers: response.headers }) : response
}

self.addEventListener('fetch', (event) => {
  const request = event.request
  if (!['GET', 'HEAD'].includes(request.method) || request.headers.has('range')) return
  const url = new URL(request.url)
  if (url.origin !== self.location.origin) return
  const path = url.pathname === '/' ? '/index.html' : url.pathname
  if (Object.hasOwn(files, path) && (!url.search || path === '/index.html')) {
    event.respondWith(serve(request, path))
  } else if (path === '/ask/available.json' && !url.search) {
    // A stored model remains usable when downloads are unavailable.
    event.respondWith(
      fetch(request).catch(
        () =>
          new Response('{"available":false,"compact":false}', {
            headers: { 'Content-Type': 'application/json', 'Cache-Control': 'no-store' },
          }),
      ),
    )
  }
})
