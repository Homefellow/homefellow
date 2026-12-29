import { Joining, isJoining } from './join'
import { RemovedCopy, OpenProblem } from './removed'
import { frameMetrics } from './frameDisplay'
import React from 'react'
import { params, scenario } from './browserMode'
import { Setup } from './setup'
import { isFrame, androidBrowser, fixedMac, sizes, androidLayout } from './labOpening'
import { Device } from './device'
import { previewEntry } from './previewEntry'
import type { LabOptions } from './labOptions'
import type { LabSession } from './labSession'
import type { LabLayout } from './labLayout'

export function LabPanes({
  options,
  session,
  display,
}: {
  options: LabOptions
  session: LabSession
  display: LabLayout
}) {
  const {
    layout,
    rotated,
    index,
    lastPane,
    focusPane,
    shortPhone,
    textSize,
    dim,
    mounted,
    jump,
    request,
    ref,
  } = options
  const {
    home,
    held,
    settingUpWeek,
    error,
    failed,
    draft,
    setDraft,
    hasNew,
    reportStore,
    select,
    launch,
    leave,
    revision,
    reset,
    resetLocal,
    loading,
    unsaved,
  } = session
  const {
    layoutFor,
    full,
    isScreen,
    usesTextSize,
    mixed,
    room,
    secondary,
    chooseDevice,
    labelsFor,
    primary,
  } = display
  function pane(i: number, side = false, hidden = false) {
    const kind = layoutFor(i, side)
    const fill = full?.index === i ? full : undefined
    if (full) hidden = !fill
    const shared = isScreen(i)
    const type = usesTextSize(kind) && textSize !== 'standard' ? textSize : undefined
    const flexWidth = mixed && dim.width >= 1000 ? (shared ? dim.width - 430 : 418) : dim.width / 2 - 6
    const width = fill?.width || (room ? flexWidth : dim.width)
    const height = fill?.height || dim.height
    const flex =
      !room &&
      ((layout === 'auto' && !rotated) ||
        (shared && !rotated && dim.width >= 800 && !shortPhone) ||
        (kind === 'mac' && !rotated && !fixedMac && width >= 900))
    // Fit Kitchen to a tall phone or narrow split pane. Use the window
    // aspect on mobile so toggling the toolbar or keyboard can't turn it.
    // The gallery's fixed landscape/portrait links retain their orientation.
    const tallFrame =
      kind === 'frame' && !(scenario && isFrame) && (room ? height > width : innerHeight > innerWidth)
    const flip = tallFrame !== (rotated && !side)
    const preset = room && kind === 'mac' && !fixedMac && width < 900 ? [900, 640] : sizes[kind]
    const minScale = fill ? Math.max(1, 640 / Math.min(width, height)) : 1
    const [w, h] = fill
      ? [width * minScale, height * minScale]
      : flex || (scenario && params.has('fit'))
        ? [width, height]
        : flip
          ? preset.slice().reverse()
          : preset
    const scale = Math.min(1, width / w, height / h)
    // An inert pane still hears window shortcuts, including Undo.
    const focused = !loading && !hidden && i === (room && lastPane === secondary ? secondary : index)
    return (
      <div
        key={home ? home.read(i, 'status').device : 'welcome'}
        className="pane"
        onPointerDownCapture={() => {
          if (room) focusPane(i)
        }}
        onFocusCapture={() => {
          if (room) focusPane(i)
        }}
        style={{ display: hidden ? 'none' : undefined, flex: room ? '0 0 ' + width + 'px' : 1 }}
        data-device={i}
      >
        <div
          className={'viewport ' + kind + (flex ? ' full' : '')}
          data-layout={kind}
          data-android={androidLayout(kind) || undefined}
          data-android-frame={(androidBrowser && kind === 'frame') || undefined}
          data-text={type}
          data-short={kind === 'frame' && h <= w && h < 960 ? '' : undefined}
          style={{
            width: w,
            height: h,
            transform: 'scale(' + scale + ')',
            ...(kind === 'frame' && frameMetrics(w, h)),
          }}
        >
          {held ? (
            !loading &&
            !failed && (
              <OpenProblem
                slot={held.slot}
                erased={held.erased}
                temporary={session.temporary}
                error={error}
                unfinished={settingUpWeek}
                retry={() => launch(held.slot, held.index)}
                leave={leave}
              />
            )
          ) : !home ? (
            <Setup
              layout={kind}
              android={androidLayout(kind)}
              draft={draft}
              setDraft={setDraft}
              active={hasNew}
              reportStore={reportStore}
              ready={select}
              resume={() => launch('new')}
              explore={(n) => launch('riveras', n ?? (layout === 'frame' ? 2 : 0))}
            />
          ) : home.read(i, 'status').state !== 'member' ? (
            <RemovedCopy
              home={home}
              visible={!hidden}
              index={i}
              leave={leave}
              openLocal={chooseDevice}
              primary={labelsFor[primary]}
              visit={() => chooseDevice(primary)}
              invite={() => {
                chooseDevice(primary)
                request({ scene: 'pair', device: primary, number: jump.number + 1 })
              }}
            />
          ) : !shared && isJoining(home, i) ? (
            <Joining
              home={home}
              visible={!hidden}
              index={i}
              mac={kind === 'mac'}
              android={focused && androidLayout(kind)}
            />
          ) : (
            <Boundary key={home.read(i, 'status').access_revision ?? (shared ? 'wall' : 'personal')}>
              <Device
                largeType={!!type}
                ownsShortcuts={focused}
                active={!hidden}
                layout={kind}
                width={w}
                height={h}
                home={home}
                index={i}
                revision={revision}
                jump={
                  jump.device === i
                    ? previewEntry(jump, () =>
                        request((current) => (current === jump ? { ...current, scene: '' } : current)),
                      )
                    : null
                }
                exit={leave}
                reset={reset}
                resetLocal={resetLocal}
                switchDevice={chooseDevice}
              />
            </Boundary>
          )}
        </div>
      </div>
    )
  }
  return (
    <div
      className="stage"
      inert={!!loading}
      aria-busy={(!unsaved && home?.pending) || !!loading}
      ref={ref}
    >
      {[
        pane(index),
        ...(home && room && index !== secondary ? [pane(secondary, true)] : []),
        ...(home
          ? mounted
              .filter((i) => i < home.count && i !== index && (!room || i !== secondary))
              .map((i) => pane(i, false, true))
          : []),
      ]}
    </div>
  )
}
class Boundary extends React.Component<{ children: React.ReactNode }, { error: string }> {
  state = { error: '' }
  static getDerivedStateFromError(e: Error) {
    return { error: e.message }
  }
  render() {
    return this.state.error ? (
      <div className="card">
        <h2>Couldn’t open this screen</h2>
        <p>{this.state.error}</p>
        <button className="soft" onClick={() => this.setState({ error: '' })}>
          Return to Today
        </button>
      </div>
    ) : (
      this.props.children
    )
  }
}
