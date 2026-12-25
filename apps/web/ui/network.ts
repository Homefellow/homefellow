// Throughput estimates do not identify an unmetered connection.
type Connection = EventTarget & { type?: string; saveData?: boolean; metered?: boolean }
export const connection = () => (navigator as Navigator & { connection?: Connection }).connection
// Consent belongs to one transfer on the kind of connection the person saw.
// A low-data Wi-Fi exception must not also opt someone into cellular data.
export type LimitedNetwork = 'cellular' | 'limited'
export function restriction(): LimitedNetwork | 'offline' | undefined {
  const link = connection()
  if (!navigator.onLine || link?.type === 'none') return 'offline'
  if (link?.type === 'cellular') return 'cellular'
  if (link?.saveData || link?.metered) return 'limited'
}
export function connectionBlocked(once?: LimitedNetwork) {
  const current = restriction()
  return current !== undefined && (current === 'offline' || current !== once)
}
