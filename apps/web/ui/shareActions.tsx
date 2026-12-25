import { useState } from 'react'
import { Share } from 'lucide-react'
import { useDevice } from './deviceContext'

// Keep each action tied to the user's gesture on the preview. Don't load
// external resources, resolve an address or start another app during render.
function destination(action: string, text: string) {
  const value = text.trim()
  if (!value || /[\u0000-\u001f\u007f]/.test(value)) return
  switch (action) {
    case 'Call':
    case 'Message': {
      if (!/^\+?[\d ().-]+$/.test(value)) return
      const number = value.replace(/[ ().-]/g, '')
      if (!/^\+?\d+$/.test(number)) return
      return action === 'Call'
        ? { label: 'Open phone app', href: 'tel:' + number }
        : { label: 'Open messages', href: 'sms:' + number }
    }
    case 'Email': {
      // Only one mailbox. A literal query or a header in imported text
      // must never supply extra recipients, a subject or a message.
      if (!/^[^\s@,;:<>?&#%\\]+@[^\s@,;:<>?&#%\\]+$/.test(value)) return
      return { label: 'Open mail app', href: 'mailto:' + encodeURIComponent(value).replace('%40', '@') }
    }
    case 'Directions': {
      const query = encodeURIComponent(value)
      return {
        label: 'Open maps app',
        href: (/iPhone|iPad|Macintosh/.test(navigator.userAgent) ? 'maps://?q=' : 'geo:0,0?q=') + query,
      }
    }
    case 'Open link':
    case 'Website': {
      if (!/^(https?:\/\/|www\.)/i.test(value)) return
      let url: URL
      try {
        url = new URL(/^www\./i.test(value) ? 'https://' + value : value)
      } catch {
        return
      }
      if (url.username || url.password || !['https:', 'http:'].includes(url.protocol)) return
      return { label: 'Open ' + url.hostname, href: url.href, web: true }
    }
  }
}
export function AppLink({ action, value }: { action: string; value: string }) {
  const d = useDevice()
  if (d.shared || typeof value !== 'string') return null
  const target = destination(action, value)
  if (!target) return null
  return target.web ? (
    <button
      className="chip"
      type="button"
      onClick={() => window.open(target.href, '_blank', 'noopener,noreferrer')}
    >
      {target.label}
    </button>
  ) : (
    <a className="chip appLink" href={target.href} rel="noreferrer">
      {target.label}
    </a>
  )
}

// Web Share hands control to the operating system. The user still
// chooses a destination. Copy/download remain available on every device.
export function ShareButton({ data, label }: { data: ShareData; label: string }) {
  const d = useDevice()
  const [busy, wait] = useState(false)
  const [failed, fail] = useState(false)
  if (d.shared || typeof navigator.share !== 'function') return null
  try {
    if (navigator.canShare ? !navigator.canShare(data) : !!data.files) return null
  } catch {
    return null
  }
  async function share() {
    if (busy) return
    wait(true)
    fail(false)
    try {
      await navigator.share(data)
    } catch (e) {
      if (!(e instanceof DOMException && e.name === 'AbortError')) fail(true)
    } finally {
      wait(false)
    }
  }
  return (
    <>
      <button type="button" className="soft" onClick={share} disabled={busy}>
        <Share />
        {label}
      </button>
      {failed && (
        <small role="status">
          Couldn’t open sharing. {data.files ? 'Save the file instead.' : 'Copy the text instead.'}
        </small>
      )}
    </>
  )
}
