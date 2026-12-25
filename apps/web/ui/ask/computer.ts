import type { DeviceState } from '../deviceContext'

export const computerPreference = 'ask.computer'
export const computerExample = 'https://computer.example/v1'

// Like the local mailbox and hub, this reserved address names an in-process
// example. Never send even a test to the address someone typed.
export function addressAsUsed(input: string) {
  const typed = input.trim()
  if (!/^https?:\/\/[^/]/i.test(typed) || /\s|\\|\?|#/.test(typed)) return
  try {
    const url = new URL(typed)
    if (url.username || url.password) return
    return url.origin + (url.pathname.replace(/\/+$/, '') || '/v1')
  } catch {
    return
  }
}
export function usingComputer(d: DeviceState, model: string) {
  return !d.shared && d.pref<string>(computerPreference, '') === model
}
