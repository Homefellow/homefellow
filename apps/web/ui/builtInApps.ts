// Generated from crates/core/src/apps.rs by scripts/contracts/apps.py --write.
export const appKeys = ['lists', 'chores', 'contacts', 'photos'] as const
export type BuiltInApp = (typeof appKeys)[number]
export const appInfo = {
  lists: { title: 'Lists', detail: 'Groceries and shared lists' },
  chores: { title: 'Chores', detail: 'Chore charts, stars and rewards' },
  contacts: { title: 'Address book', detail: 'Contacts and holiday cards' },
  photos: { title: 'Photos', detail: 'Shared photos and family frames' },
} as const

export function isBuiltInApp(value: unknown): value is BuiltInApp {
  return typeof value === 'string' && Object.hasOwn(appInfo, value)
}
