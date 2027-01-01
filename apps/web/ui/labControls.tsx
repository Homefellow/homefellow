import type { ChangeEvent } from 'react'
import { isJoining } from './join'
import {
  SlidersHorizontal,
  RotateCcw,
  RefreshCw,
  Columns2,
  EyeOff,
  Pause,
  Play,
  RotateCw,
  Images,
  Share,
  Server,
} from 'lucide-react'
import { IconButton } from './toolbar'
import { scenario, hubExample } from './browserMode'
import { previewSections } from './previewScreens'
import {
  androidBrowser,
  layouts,
  labels,
  comparison,
  choice,
  appearances,
  textSizes,
} from './labOpening'
import type { LabOptions } from './labOptions'
import type { LabSession } from './labSession'
import type { LabLayout } from './labLayout'

function onChoice<T extends string>(options: readonly T[], choose: (value: T) => void) {
  return (event: ChangeEvent<HTMLSelectElement>) => {
    const selected = choice(options, event.currentTarget.value)
    if (selected !== undefined) choose(selected)
  }
}

export function LabControls({
  options,
  session,
  display,
}: {
  options: LabOptions
  session: LabSession
  display: LabLayout
}) {
  const {
    visible,
    expanded,
    open,
    layout,
    rotated,
    size,
    rotate,
    index,
    split,
    pair,
    second,
    request,
    jump,
    look,
    theme,
    textSize,
    resizeText,
    toggle,
  } = options
  const { loading, home, held, sync, unsaved, local, leave, launch, hasNew, canReset, reset } = session
  const { labelsFor, chooseLayout, auto, chooseDevice, canSplit, room, secondary, isScreen, showSize } =
    display
  const selectDevice = (i: number, action: (i: number) => void, label: string) => (
    <select
      aria-label={label}
      value={i}
      onChange={(e) => {
        // An empty selection would turn into zero and switch to the first device.
        const chosen = labelsFor.findIndex((name, j) => !!name && String(j) === e.target.value)
        if (chosen >= 0) action(chosen)
      }}
    >
      {labelsFor.map(
        (s, j) =>
          !!s && (
            <option key={j} value={j}>
              {s}
            </option>
          ),
      )}
    </select>
  )
  const sections =
    visible && home && home.read(index, 'status').state === 'member' && !isJoining(home, index)
      ? previewSections(home, index, isScreen(index))
      : undefined
  const exitExample = scenario && (
    <a href="/" title="Return to the saved demo">
      Temporary · Exit
    </a>
  )
  return (
    <>
      {visible ? (
        <aside className={'dev ' + (expanded ? 'expanded' : '')} inert={!!loading}>
          {!expanded && exitExample}
          <button
            className="devTitle"
            aria-label="Preview"
            aria-expanded={expanded}
            aria-controls="preview-options"
            title={expanded ? 'Fewer preview controls' : 'More preview controls'}
            onClick={() => open(!expanded)}
            onKeyDown={(e) => {
              if (expanded && e.key === 'Escape') open(false)
            }}
          >
            <SlidersHorizontal />
            Preview
          </button>
          <select aria-label="Layout" value={layout} onChange={onChoice(layouts, chooseLayout)}>
            {layouts.map((k) => (
              <option key={k} value={k}>
                {labels[k]}
              </option>
            ))}
          </select>
          <IconButton
            label="Rotate"
            pressed={rotated}
            icon={RotateCw}
            onClick={() => {
              if (layout === 'auto') size(auto)
              rotate(!rotated)
            }}
          />
          {home && selectDevice(index, chooseDevice, 'Device')}
          <div className="devMore" id="preview-options">
            <div className="previewLine">
              {home && home.count > 1 && (
                <>
                  {canSplit && (
                    <IconButton
                      label="Side by side"
                      pressed={room}
                      className={split ? 'active' : ''}
                      icon={Columns2}
                      onClick={() => pair(!split)}
                    />
                  )}
                  {room &&
                    selectDevice(
                      secondary,
                      (i) => (i === index ? chooseDevice(secondary) : second(i)),
                      'Second device',
                    )}
                  <IconButton
                    label={home.paused ? 'Resume sync' : 'Pause sync'}
                    icon={home.paused ? Play : Pause}
                    className={home.paused ? 'active' : ''}
                    onClick={() => {
                      home.paused = !home.paused
                      if (!home.paused) sync()
                      else {
                        home.cancelDelivery()
                        home.redraw()
                      }
                    }}
                  />
                  <button title={home.lastSync || 'Sync now'} onClick={sync}>
                    <RefreshCw />
                    {home.paused ? 'Paused' : 'Sync'}
                  </button>
                </>
              )}
              <select
                aria-label="Household"
                disabled={unsaved || local?.pending}
                value={(home ?? held)?.slot || 'welcome'}
                onChange={(e) => {
                  const slot = e.target.value
                  if (slot === 'welcome') leave()
                  else if (slot === 'riveras' || (slot === 'new' && hasNew)) launch(slot)
                }}
              >
                <option value="welcome">Welcome</option>
                <option value="riveras">The Riveras</option>
                {(hasNew || (home ?? held)?.slot === 'new') && <option value="new">My household</option>}
              </select>
              {sections && (
                <select
                  aria-label="Screen"
                  value=""
                  onChange={(e) => {
                    const scene = e.target.value
                    if (!sections.some(({ options }) => options.some(([name]) => name === scene))) return
                    request({ scene, device: index, number: jump.number + 1 })
                    open(undefined)
                  }}
                >
                  <option value="" disabled>
                    Screen
                  </option>
                  {sections.map(({ label, options }) => (
                    <optgroup key={label} label={label}>
                      {options.map(([name, title]) => (
                        <option key={name} value={name}>
                          {title}
                        </option>
                      ))}
                    </optgroup>
                  ))}
                </select>
              )}
            </div>
            <div className="previewLine previewAppearance">
              <select aria-label="Appearance" value={theme} onChange={onChoice(appearances, look)}>
                <option value="system">System</option>
                <option value="light">Light</option>
                <option value="dark">Dark</option>
              </select>
              {showSize && (
                <select
                  aria-label="Text size"
                  title={
                    androidBrowser ? 'Text size on phone and tablet' : 'Text size on iPhone and iPad'
                  }
                  value={textSize}
                  onChange={onChoice(textSizes, resizeText)}
                >
                  <option value="standard">Standard text</option>
                  <option value="large">Large text</option>
                  <option value="largest">Largest text</option>
                </select>
              )}
              {home &&
                !isScreen(index) &&
                home.read(index, 'status').state === 'member' &&
                !isJoining(home, index) && (
                  <IconButton
                    icon={Share}
                    label="Share into Homefellow"
                    onClick={() => {
                      request({ scene: 'incoming', device: index, number: jump.number + 1 })
                      open(undefined)
                    }}
                  />
                )}
              <IconButton icon={RotateCcw} label="Reset" disabled={!canReset} onClick={reset} />
            </div>
            <div className="previewLine">
              {expanded && exitExample}
              {!scenario && (
                <a
                  href={
                    '/?scene=hub&layout=' +
                    (layout === 'frame' ? 'tablet' : layout) +
                    '&theme=' +
                    theme +
                    '&preview=1'
                  }
                  title="Try a separate temporary Rivera household with a home hub"
                  className="hubDemoLink"
                  target="_blank"
                  rel="noopener"
                >
                  <Server />
                  Home hub example
                </a>
              )}
              {hubExample && <span className="hubDemoNote">Sample hub</span>}
              <a href={'/gallery/' + comparison} target="_blank" rel="noreferrer">
                <Images />
                Gallery
              </a>
            </div>
          </div>
          <IconButton icon={EyeOff} label="Hide controls" onClick={() => toggle(false)} />
        </aside>
      ) : (
        <IconButton
          className="devTab"
          label="Preview controls"
          disabled={!!loading}
          icon={SlidersHorizontal}
          onClick={() => {
            toggle(true)
            open(true)
          }}
        />
      )}
    </>
  )
}
