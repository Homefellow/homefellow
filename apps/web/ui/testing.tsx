import { useEffect, useRef, useState } from 'react'
import { Download } from 'lucide-react'
import { Row } from './tableRows'
import { Toggle } from './formControls'
import { useDevice, type DeviceState } from './deviceContext'
import { conversation, useModel } from './ask/controller'
import { ShareButton } from './shareActions'
import { download } from './download'
import type { Household } from './store'

declare const HF_VERSION: string
export const version = HF_VERSION + ' (browser preview)'

export function Version() {
  const d = useDevice()
  const taps = useRef({ last: 0, count: 0 })
  function tap() {
    if (d.shared || d.pref('testing.unlocked', false)) return
    const now = performance.now()
    const { last, count } = taps.current
    taps.current = { last: now, count: now - last <= 1500 ? count + 1 : 1 }
    if (taps.current.count === 7) {
      d.setPref('testing.unlocked', true)
      d.alert('For testing is now in About.')
    }
  }
  return (
    <button type="button" className="wrap testVersion" onClick={tap}>
      <span>Version</span>
      <small>{version}</small>
    </button>
  )
}

type Sample = { screen: string; frames: number; dropped: number; mean: number; p95: number; max: number }
const readings = new WeakMap<Household, Map<string, Sample[]>>()
function log(d: DeviceState) {
  let devices = readings.get(d.home)
  if (!devices) readings.set(d.home, (devices = new Map()))
  let samples = devices.get(d.status.device)
  if (!samples) devices.set(d.status.device, (samples = []))
  return samples
}

const screens: Record<string, string> = {
  today: 'Today',
  home: 'Household',
  entity: 'A page',
  ask: 'Ask',
  apps: 'Apps',
  chores: 'Chores',
  lists: 'Lists',
  list: 'A list',
  day: 'A day',
  calendar: 'Planner',
  contacts: 'Address book',
  photos: 'Photos',
  settings: 'Settings',
  todo: 'A to-do',
  event: 'An event',
  about: 'About',
  askAbout: 'Ask about',
  askSettings: 'Ask uses',
  chats: 'Chats',
}

// Display cadence, not CPU time. The browser doesn't expose a native run-loop
// observer. Keep a bounded sample per personal device, with no record titles.
export function FrameMeter() {
  const d = useDevice()
  const [line, set] = useState('')
  const screen = screens[d.sheet?.name || d.route.name] || 'Page'
  const samples = log(d)
  useEffect(() => {
    let start = 0,
      last = 0
    let intervals: number[] = []
    let next = 0
    function reset() {
      start = last = 0
      intervals = []
    }
    function frame(now: number) {
      next = requestAnimationFrame(frame)
      if (document.hidden) return
      if (!start) start = now
      if (last && now > last) intervals.push(now - last)
      last = now
      if (now - start < 1000 || !intervals.length) return
      const n = intervals.length
      intervals.sort((a, b) => a - b)
      const cadence = intervals[Math.floor(n / 2)]
      const dropped = intervals.reduce(
        (count, ms) => count + Math.max(0, Math.round(ms / cadence) - 1),
        0,
      )
      const mean = Math.round((now - start) / n)
      const p95 = Math.round(intervals[Math.ceil(n * 0.95) - 1])
      const max = Math.round(intervals[n - 1])
      samples.push({ screen, frames: n, dropped, mean, p95, max })
      if (samples.length > 300) samples.shift()
      set(screen + ' · ' + dropped + ' dropped · ' + mean + ' ms avg · ' + max + ' ms max')
      start = now
      intervals = []
    }
    document.addEventListener('visibilitychange', reset)
    next = requestAnimationFrame(frame)
    return () => {
      cancelAnimationFrame(next)
      document.removeEventListener('visibilitychange', reset)
    }
  }, [samples, screen])
  return (
    <div className="frameMeter" aria-live="off">
      {line || screen + ' · Measuring frames…'}
    </div>
  )
}

function LogFiles({ name, entries }: { name: string; entries: unknown[] }) {
  if (!entries.length) return <small>No {name} measurements yet.</small>
  const file = new File([JSON.stringify(entries, null, 2)], name.toLowerCase() + '-log.json', {
    type: 'application/json',
  })
  return (
    <div className="wrap">
      <button type="button" className="soft" onClick={() => download(file, file.name)}>
        <Download /> Download {name} log
      </button>
      <ShareButton label={'Share the ' + name + ' log'} data={{ files: [file] }} />
    </div>
  )
}

export function ForTesting() {
  const d = useDevice()
  if (d.shared || !d.pref('testing.unlocked', false)) return null
  return <TestingRows />
}
function TestingRows() {
  const d = useDevice()
  const model = useModel()
  const talk = conversation(d)
  const speed = talk.speed
  const running = !!speed.controller
  const meter = d.pref('testing.frameMeter', false)
  const [frames, read] = useState(() => log(d).slice())
  const [permission, report] = useState('Check in browser settings')
  useEffect(() => {
    if (!meter) return
    const id = setInterval(() => read(log(d).slice()), 1100)
    return () => clearInterval(id)
  }, [d.home, d.status.device, meter])
  useEffect(() => {
    if (!navigator.permissions?.query) return
    let here = true
    void navigator.permissions
      .query({ name: 'microphone' as PermissionName })
      .then((result) => {
        if (here)
          report(
            result.state === 'prompt'
              ? 'Ask first'
              : result.state === 'granted'
                ? 'Allowed'
                : 'Not allowed',
          )
      })
      .catch(() => {})
    return () => {
      here = false
    }
  }, [])
  const runs = Array.from(talk.runs.values(), ({ model, elapsed, recorded, timings, steps }) => ({
    model,
    elapsed,
    recorded,
    timings,
    steps: steps.length,
  }))
  return (
    <section className="card stack testingRows">
      <h3>For testing</h3>
      <Toggle
        label="Show the frame meter"
        on={meter}
        change={(v) => d.setPref('testing.frameMeter', v)}
      />
      <small>
        Browser frame intervals over the last five minutes in this tab. Missed frames are estimates.
      </small>
      <LogFiles name="frame" entries={frames} />
      <Toggle
        label="Show Ask’s working"
        on={d.pref('testing.askWorking', false)}
        change={(v) => d.setPref('testing.askWorking', v)}
      />
      <Toggle
        label="Show lookups that found nothing"
        on={d.pref('testing.askShowNothing', true)}
        change={(v) => d.setPref('testing.askShowNothing', v)}
      />
      <Row title="Ask’s model" onClick={() => d.show('askSettings', { testing: true })} />
      <Row
        title="Local voice"
        note={'Microphone · ' + permission}
        onClick={() => d.show('voiceSettings')}
      />
      <small>
        The log has counts and times for recent turns on this device. Copy the workings in a chat only if
        you want to include its words and household details.
      </small>
      <LogFiles
        name="Ask"
        entries={speed.results.length ? [...runs, { kind: 'speed_check', rows: speed.results }] : runs}
      />
      <button
        type="button"
        className="soft"
        disabled={
          !running &&
          (!model.installed.length ||
            !!model.speaking ||
            !!model.controller ||
            !!model.queued ||
            model.switching)
        }
        onClick={() => (running ? speed.stop() : void talk.measure(d))}
      >
        {running ? 'Stop speed check' : 'Run Ask’s speed check'}
      </button>
      <small role="status">
        {running
          ? 'Running ' + speed.results.length + ' of ' + speed.total + ' questions. Keep this tab open.'
          : speed.message ||
            (!model.installed.length
              ? 'No model is saved in this browser yet.'
              : model.installed.join(', ') +
                ' · Three questions on a separate example household, first with the default settings, then with Thinking off. This can take several minutes.')}
      </small>
      <button
        type="button"
        className="soft"
        disabled={!model.canRelease || !(model.hot || model.warming)}
        onClick={model.releaseEngine}
      >
        Put the model away
      </button>
      <small role="status">
        {model.putAway && !model.switching
          ? 'Put away. It opens again with the next question.'
          : 'Close the running model in this tab. The download and chats stay here.'}
      </small>
      {d.layout === 'mac' && (
        <>
          <button
            type="button"
            className="danger"
            disabled={!d.resetLocal || d.home.pending || !!d.home.error || d.home.catchingUp}
            onClick={() =>
              d.show('resetLocal', { device: d.status.device, only: d.home.onlyCopy(d.index) })
            }
          >
            Reset local household…
          </button>
          <small>
            {d.resetLocal
              ? 'Erase this device’s copy and demo keys. Other devices keep their copies.'
              : 'Available in a household you started, outside the sample and temporary previews.'}
          </small>
        </>
      )}
    </section>
  )
}
