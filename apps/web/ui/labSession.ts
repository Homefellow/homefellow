import { visit } from './labStore'
import { StorageBlocked } from './slots'
import { resumeJoining, joinScene } from './join'
import { checkConversations, leaveHousehold } from './ask/controller'
import React, { useState, useEffect, useRef, useLayoutEffect } from 'react'
import { useStored } from './pageState'
import {
  scenario,
  save,
  load,
  FailedCopy,
  hasSavedHousehold,
  preferenceWarning,
  storageFull,
  spaceNeeded,
  type Slot,
  type Household,
} from './store'
import { compileCore, CoreUnavailable } from './core'
import { blank, startHousehold, type Draft } from './setupMembers'
import {
  startDraft,
  initialSlot,
  openingMessage,
  initialLayout,
  disconnected,
  deviceScene,
  clearEntry,
} from './labOpening'
import type { LabOptions } from './labOptions'

// These steps reopen a household this browser already started.
const atWeek = (draft: Draft) => ['week', 'invite', 'calendars', 'review'].includes(draft.step)

// One local WASI household at a time, including interrupted setup and failed opens.
// Loading a different copy must retire the current delivery and Ask work first.
export function useLabSession({
  index,
  switchTo,
  pair,
  second,
  size,
  setMounted,
  toggle,
  jump,
  request,
}: LabOptions) {
  const [home, setHome] = useState<Household>()
  const retrySave = React.useSyncExternalStore(spaceNeeded.subscribe, spaceNeeded.first)
  const unsaved = !!retrySave || home?.error === storageFull
  const [draft, set] = useState(startDraft)
  const [hasNew, markNew] = useStored('hasNew', false)
  const [draftStore, reportStore] = useState<Household>()
  const [error, fail] = useState('')
  const [preferencesLost, warn] = useState(false)
  useEffect(() => {
    const unavailable = () => warn(true)
    window.addEventListener(preferenceWarning, unavailable)
    return () => window.removeEventListener(preferenceWarning, unavailable)
  }, [])
  const [first] = useState(initialSlot)
  const [loading, busy] = useState(first ? openingMessage(first) : '')
  const [retry, offerRetry] = useState<{ slot: Slot; index: number }>()
  const [failed, showFailure] = useState<{ copy: FailedCopy; requested: number }>()
  const opening = useRef(false)
  // The first open, and any after an erased sample, owns the pane until it
  // succeeds or the visitor leaves. Setup stays closed until then because
  // mounting a saved step can open another household.
  const [held, hold] = useState<{ slot: Slot; index: number; erased?: boolean } | undefined>(
    first ? { slot: first, index } : undefined,
  )
  const [revision, render] = useState(0)
  const setDraft = (v: Draft) => {
    save('draft', v)
    set(v)
  }
  const local = home ?? draftStore
  useLayoutEffect(
    () =>
      local?.subscribe(() => {
        checkConversations(local)
        render((n) => n + 1)
      }),
    [local],
  )
  const sampleLink = !!deviceScene && jump.number === 0
  function select(h: Household, i = 0, showCleared = false) {
    if (!showCleared && !disconnected && h.read(i, 'status').state !== 'member')
      i =
        Array.from({ length: h.count }, (_, j) => j).find(
          (j) => h.read(j, 'status').state === 'member' && h.read(j, 'status').role !== 'node',
        ) ?? 0
    setMounted([i])
    setHome(h)
    hold(undefined)
    switchTo(i)
    pair(false)
    second(i === Math.min(h.count - 1, 2) ? 0 : Math.min(h.count - 1, 2))
    // A link into the sample family must not displace a personal household,
    // even when a reset replaces the sample.
    const linked =
      (!home || (home.slot === 'riveras' && !showCleared)) && sampleLink && h.slot === 'riveras'
    if (!linked) clearEntry()
    if (
      !linked ||
      (load<Slot | null>('active', null) !== 'new' &&
        (draft.step === 'welcome' || draft.step === 'join'))
    )
      save('active', h.slot)
    if (h.slot === 'new') {
      markNew(true)
      setDraft(blank)
    }
  }
  async function launch(slot: Slot, i = 0, showCleared = false) {
    if (opening.current || unsaved) return
    opening.current = true
    showFailure(undefined)
    offerRetry(undefined)
    hold((h) => h && { ...h, slot, index: i })
    home?.cancelDelivery()
    leaveHousehold(home)
    busy(openingMessage(slot))
    fail('')
    try {
      await new Promise((resolve) => requestAnimationFrame(() => setTimeout(resolve, 0)))
      const h = await visit(
        slot,
        deviceScene === 'emptyToday' && slot === 'new'
          ? (core) =>
              startHousehold(
                core,
                {
                  ...blank,
                  name: 'The Riveras',
                  members: [{ name: 'Sam', group: 'adult', colour: 'teal', type: 'person' }],
                },
                initialLayout === 'mac' || initialLayout === 'tablet' ? initialLayout : 'phone',
              )
          : undefined,
        busy,
        'launch',
      )
      const joined = scenario && slot === 'riveras' ? joinScene(h, deviceScene) : undefined
      if (joined !== undefined) request({ scene: '', number: 0, device: joined })
      if (showCleared && i < h.count) select(h, i, true)
      else select(h, joined ?? resumeJoining(h) ?? (i < h.count ? i : 0))
    } catch (e) {
      if (e instanceof FailedCopy) {
        showFailure({ copy: e, requested: i })
        return
      }
      if (e instanceof CoreUnavailable || e instanceof StorageBlocked) offerRetry({ slot, index: i })
      fail((e as Error).message)
    } finally {
      opening.current = false
      busy('')
    }
  }
  function leave() {
    if (unsaved) return
    clearEntry()
    home?.cancelDelivery()
    leaveHousehold(home)
    // Closing a failed sample link leaves the saved personal choice alone.
    if (!sampleLink || held?.slot !== 'riveras' || load<Slot | null>('active', null) !== 'new')
      save('active', null)
    setHome(undefined)
    if (held) {
      hold(undefined)
      offerRetry(undefined)
      fail('')
      // Another tab may have finished or erased this setup since it was read.
      // Save Welcome over any step that would open or prepare a household
      // nobody chose, now or after a reload. Names already entered stay.
      const saved = scenario ? draft : startDraft()
      if (atWeek(saved) || saved.step === 'welcome') set(saved)
      else setDraft({ ...saved, step: 'welcome' })
    }
    switchTo(0)
    pair(false)
    size('auto')
    request({ scene: '', device: 0, number: jump.number + 1 })
  }
  useEffect(() => {
    if (first) launch(first, index)
    // Only compile the shared program on Welcome. No keys, example data or
    // optional models are created. The first real request can retry a miss.
    else if (!scenario) void compileCore().catch(() => {})
    const key = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.shiftKey && e.key.toLowerCase() === 'l') {
        e.preventDefault()
        toggle((p) => !p)
      }
    }
    addEventListener('keydown', key)
    return () => {
      removeEventListener('keydown', key)
    }
  }, [])
  // An interrupted setup that reached Week has a live store of its
  // own. Only the Welcome page checks for a previously completed setup.
  useEffect(() => {
    // A foreground launch already checks storage. A second open can queue
    // behind a blocked upgrade and run it after the owner saw a refusal.
    if (scenario || home || held || opening.current || draft.step !== 'welcome') return
    let watching = true
    const check = () =>
      hasSavedHousehold()
        .then((saved) => {
          if (watching && saved !== hasNew) markNew(saved)
        })
        .catch((error: unknown) => {
          if (watching && error instanceof StorageBlocked) fail(error.message)
          else if (watching)
            fail(
              'Can’t open local demo storage. Check this browser’s storage permissions or use a temporary session.',
            )
        })
    void check()
    const changed = (e: StorageEvent) => {
      if (!opening.current && (e.key === null || e.key?.endsWith(':hasNew'))) void check()
    }
    addEventListener('storage', changed)
    return () => {
      watching = false
      removeEventListener('storage', changed)
    }
  }, [home, held, draft.step, hasNew])
  const settingUpWeek = !home && atWeek(draft)
  const canReset =
    !unsaved &&
    !held &&
    (home || settingUpWeek
      ? !!(home || draftStore)
      : !!(draft.name || draft.members.length || draft.step !== 'welcome'))
  async function reset() {
    const target = home ?? draftStore
    const what =
      home?.slot === 'riveras'
        ? 'Reset the Riveras and erase your changes, devices and local backup?'
        : home
          ? 'Erase My household, its devices and local backup? The Riveras will stay here.'
          : draftStore
            ? 'Erase the household you just started, its devices and the setup draft? The Riveras will stay here.'
            : 'Clear this setup draft? Saved households will stay here.'
    if (!canReset || opening.current || !confirm(what + ' This can’t be undone.')) return
    try {
      if (target) {
        opening.current = true
        busy('Resetting…')
        fail('')
        leaveHousehold(target)
        await target.erase()
        if (target.slot === 'riveras') {
          // Detach only once the erase is saved. A refused one keeps the family.
          hold({ slot: 'riveras', index: 0, erased: true })
          setHome(undefined)
          opening.current = false
          await launch('riveras')
          return
        }
        markNew(false)
      }
      setDraft(blank)
      leave()
    } catch (e) {
      fail((e as Error).message)
    } finally {
      opening.current = false
      busy('')
    }
  }
  async function resetLocal(i: number, id: string, only: boolean) {
    if (!home || opening.current || unsaved || home.pending || home.error || home.catchingUp) return
    opening.current = true
    busy('Resetting this device…')
    fail('')
    try {
      leaveHousehold(home)
      await home.resetLocal(i, id, only)
      if (only) {
        markNew(false)
        setDraft(blank)
        leave()
      } else {
        // Detach the old WASI instance, including its chats and keys, before
        // opening the replacement. Keep every other local device selectable.
        setHome(undefined)
        opening.current = false
        await launch(home.slot, i, true)
      }
    } catch (e) {
      fail((e as Error).message)
    } finally {
      opening.current = false
      busy('')
    }
  }
  function sync() {
    if (!home || unsaved) return
    try {
      home.write(index, 'sync')
      render((n) => n + 1)
    } catch (e) {
      fail((e as Error).message)
    }
  }

  return {
    home,
    held,
    settingUpWeek,
    unsaved,
    retrySave,
    draft,
    setDraft,
    hasNew,
    markNew,
    reportStore,
    local,
    error,
    fail,
    preferencesLost,
    warn,
    loading,
    retry,
    temporary: !scenario && !home && !retry,
    offerRetry,
    failed,
    showFailure,
    revision,
    select,
    launch,
    leave,
    canReset,
    reset,
    resetLocal,
    sync,
  }
}
export type LabSession = ReturnType<typeof useLabSession>
