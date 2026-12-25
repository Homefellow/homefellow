import type { Layout } from './deviceContext'

// Presentation only. Device roles, storage and available browser capabilities
// are independent of the platform's preferred phone and tablet layout.
export const androidBrowser = /\bAndroid\b/i.test(navigator.userAgent)
export const androidLayout = (layout: Layout) =>
  androidBrowser && (layout === 'phone' || layout === 'tablet')
