import { useState, useRef } from 'react'
import { save, load, type Household } from './store'
import { preference } from './contracts/preferences'

/** Keep preferences per device. Fixture overrides stay in the pane that opened them. */
export function useDevicePreferences(home: Household, device: string) {
  const [, update] = useState(0)
  const local = home.slot + ':' + device + ':'
  const prefs = useRef<Record<string, unknown>>({})
  const pref = <T>(key: string, fallback: T): T =>
    Object.hasOwn(prefs.current, key)
      ? preference(key, prefs.current[key], fallback)
      : load(local + key, fallback)
  const setPref = (key: string, value: unknown) => {
    prefs.current[key] = value
    save(local + key, value)
    update((n) => n + 1)
  }
  return { prefs, pref, setPref }
}
