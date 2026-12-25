// This worker only returns clicks to the tab that posted the alert. It
// doesn't intercept fetches, open tabs, receive pushes or hold a household.
self.addEventListener('message', (event) => {
  if (event.data === 'reminder-client' && event.source?.type === 'window')
    event.ports[0]?.postMessage(event.source.id)
})

self.addEventListener('notificationclick', (event) => {
  const { client, token } = event.notification.data || {}
  event.notification.close()
  if (!client || !token) return
  event.waitUntil(
    self.clients.get(client).then(async (tab) => {
      if (tab?.type !== 'window') return
      tab.postMessage({ token, action: event.action || 'open' })
      await tab.focus().catch(() => {})
    }),
  )
})
