import { useFullPane } from './fullScreen'
import { isJoining } from './join'
import { useEffect, useRef, useLayoutEffect } from 'react'
import type { Entity, Layout } from './deviceContext'
import { type Household } from './store'
import { androidBrowser, type LayoutChoice } from './labOpening'
import type { LabOptions } from './labOptions'
import type { LabSession } from './labSession'

function deviceLabels(home: Household | undefined) {
  const baseLabels = home
    ? Array.from({ length: home.count }, (_, i) => {
        const st = home.read(i, 'status')
        if (st.role === 'node') return ''
        if (st.person_needed) return 'Joining device ' + (i + 1)
        if (st.state === 'needs_invite') return 'Restored device ' + (i + 1)
        if (st.state !== 'member')
          return (st.state === 'not_set_up' ? 'Cleared device ' : 'Removed device ') + (i + 1)
        return st.role === 'shared'
          ? home.read(i, 'device_settings').settings.name
          : home.read(i, 'home_lists').lists.people.find((p: Entity) => p.id === st.person)?.name ||
              'Device ' + (i + 1)
      })
    : []
  return baseLabels.map((label, i) => {
    if (!home || baseLabels.indexOf(label) === i) return label
    const device = home.read(i, 'status')
    const name =
      device.role === 'shared' || home.read(i, 'device_settings').settings.family_screen
        ? label
        : home.read(i, 'devices').devices.find((p) => p.this_device)?.name
    return (name || label) + ' · ' + (i + 1)
  })
}

export function useLabLayout(
  {
    layout,
    size,
    rotated,
    rotate,
    index,
    switchTo,
    preferredSide,
    second,
    split,
    coarse,
    shortPhone,
    dim,
    setMounted,
  }: LabOptions,
  { home, revision, error, fail, unsaved }: LabSession,
) {
  const labelsFor = deviceLabels(home)
  // A new household starts with a single device. Pairing its first
  // companion must not leave the second panel empty or select a hub.
  const secondary =
    preferredSide !== index && labelsFor[preferredSide]
      ? preferredSide
      : labelsFor.findIndex((name, i) => name && i !== index)
  const canSplit = secondary >= 0 && dim.width >= 800 && !shortPhone
  const room = split && canSplit
  useEffect(() => {
    if (home) setMounted((v) => [...new Set([...v, index, ...(room ? [secondary] : [])])])
  }, [home, index, secondary, room])
  const isScreen = (i: number) =>
    !!home &&
    home.read(i, 'status').state === 'member' &&
    home.read(i, 'status').role !== 'node' &&
    (home.read(i, 'status').role === 'shared' || home.read(i, 'device_settings').settings.family_screen)
  const sharedScreen = labelsFor.findIndex(
    (_, i) => isScreen(i) && home?.read(i, 'status').role === 'shared',
  )
  const screenIndex = sharedScreen >= 0 ? sharedScreen : labelsFor.findIndex((_, i) => isScreen(i))
  const top = useFullPane()
  const full =
    top &&
    home &&
    top.index < home.count &&
    isScreen(top.index) &&
    !unsaved &&
    !error &&
    !home.error &&
    !home.syncError
      ? top
      : undefined
  useLayoutEffect(() => {
    if (top && !full && document.fullscreenElement) void document.exitFullscreen().catch(() => {})
  }, [top, full])
  const primary = labelsFor.findIndex(
    (_, i) =>
      home?.read(i, 'status').state === 'member' &&
      home.read(i, 'status').role === 'grown_up' &&
      !isJoining(home, i) &&
      !isScreen(i),
  )
  // Start a due backup before exposing the saved household as idle.
  // A delayed first write can race another tab or an immediate reload.
  const backupDevice = primary < 0 ? -1 : isScreen(index) && room ? secondary : index
  const backupPerson = backupDevice < 0 ? undefined : home?.read(backupDevice, 'status').person
  useLayoutEffect(() => {
    if (!home || !backupPerson) return
    const check = () => {
      if (!document.hidden) home.backUpIfDue(backupDevice)
    }
    check()
    document.addEventListener('visibilitychange', check)
    return () => document.removeEventListener('visibilitychange', check)
  }, [home, backupDevice, backupPerson])
  // A visit to Kitchen must not silently turn a phone into a wide Mac
  // or use a different parent's device when returning from the frame.
  const personal = useRef<{ layout: LayoutChoice; index: number; rotated: boolean }>({
    layout: 'auto',
    index: 0,
    rotated: false,
  })
  const wallTurn = useRef(false)
  // A household setting can put a tablet on the wall while the user is
  // looking at it. Keep the preview controls in step, and restore the
  // previous layout when Back to the app is used on that tablet.
  useLayoutEffect(() => {
    if (!home || home.read(index, 'status').state !== 'member') return
    if (isScreen(index)) {
      if (layout !== 'frame') {
        size('frame')
        rotate(wallTurn.current)
      } else wallTurn.current = rotated
    } else if (layout === 'frame') {
      size(personal.current.layout)
      rotate(personal.current.rotated)
    } else personal.current = { layout, index, rotated }
  }, [home, layout, index, rotated, revision])
  function chooseLayout(next: LayoutChoice) {
    if (home && next === 'frame') {
      let i = screenIndex
      if (i < 0) {
        if (primary < 0) {
          fail('Finish setup on a grown-up’s device to add a screen.')
          return
        }
        if (!confirm('Add a simulated kitchen screen to this household?')) return
        try {
          home.write(primary, 'pair', { name: 'Kitchen', shared: true })
          i = home.count - 1
        } catch (e) {
          fail((e as Error).message)
          return
        }
      }
      if (secondary === i) second(index === i ? 0 : index)
      switchTo(i)
    } else if (home && isScreen(index)) {
      const last = personal.current.index
      const which =
        last < home.count && !isScreen(last) && home.read(last, 'status').state === 'member'
          ? last
          : primary >= 0
            ? primary
            : labelsFor.findIndex(
                (label, i) => !!label && !isScreen(i) && home.read(i, 'status').state === 'member',
              )
      if (which < 0) {
        // Only a shared screen and a personal tablet in Family Screen may
        // be left. A layout control must never take the tablet out of it.
        const tablet = labelsFor.findIndex(
          (_, i) => isScreen(i) && home.read(i, 'status').role !== 'shared',
        )
        if (tablet >= 0 && tablet !== index) chooseDevice(tablet)
        fail(
          tablet >= 0
            ? 'Choose Back to the app on the tablet to leave Family Screen.'
            : 'There is no personal device available in this household.',
        )
        return
      }
      second(index)
      switchTo(which)
    }
    rotate(false)
    size(next)
  }
  function chooseDevice(i: number) {
    if (isScreen(i) && layout !== 'frame') {
      size('frame')
      rotate(wallTurn.current)
    }
    if (!isScreen(i) && layout === 'frame') {
      size(personal.current.layout)
      rotate(personal.current.rotated)
    }
    if (i === secondary) second(index)
    switchTo(i)
  }
  const auto: Layout =
    dim.width < 600 || shortPhone
      ? 'phone'
      : dim.width < 1100 || coarse || androidBrowser
        ? 'tablet'
        : 'mac'
  function layoutFor(i: number, side = false): Layout {
    if (isScreen(i)) return 'frame'
    if (side || (layout === 'auto' && room)) return 'phone'
    if (layout === 'auto') return auto
    return layout === 'frame' && home ? 'tablet' : layout
  }
  const usesTextSize = (kind: Layout) => kind === 'phone' || kind === 'tablet'
  const showSize =
    usesTextSize(layoutFor(index)) ||
    (room && index !== secondary && usesTextSize(layoutFor(secondary, true)))
  // Both panels must agree on the same partition of the available width.
  const pairLayouts = room ? [layoutFor(index), layoutFor(secondary, true)] : []
  const mixed = pairLayouts.includes('phone') && pairLayouts.includes('frame')

  return {
    labelsFor,
    secondary,
    canSplit,
    room,
    isScreen,
    full,
    primary,
    chooseLayout,
    chooseDevice,
    auto,
    layoutFor,
    usesTextSize,
    showSize,
    mixed,
  }
}
export type LabLayout = ReturnType<typeof useLabLayout>
