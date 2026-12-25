import { mergePeople } from './pageEdits'
import { joinDraft } from './contracts/preferences'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { Plus, ArrowRight, CircleCheck, Smartphone, RefreshCw } from 'lucide-react'
import { Choice, Field } from './formControls'
import { Face } from './faces'
import { SetupBack } from './toolbar'
import { useDevice } from './deviceContext'
import { Nearby } from './nearby'
import { useCloseRequest } from './androidBack'
import type { Reply } from './contracts'
import type { Checked } from './decode'
import { Refusal } from './core'
import { type Household, load, save } from './store'
import { format, inZone } from './date'
import { Week } from './week'
import { FitPortrait, type PictureSource } from './fitPicture'
import { AllFaces, Faces, type FaceChoices } from './faceTray'

type Progress = Checked<typeof joinDraft>
type Person = Reply<'home_lists'>['lists']['people'][number]
const joining = new WeakMap<Household, Map<string, Progress | null>>()
function stages(home: Household) {
  if (!joining.has(home)) joining.set(home, new Map())
  return joining.get(home)!
}
function key(home: Household, device: string) {
  return home.slot + ':' + device + ':joining'
}
function remember(home: Household, index: number, state: Progress | null) {
  const id = home.read(index, 'status').device
  stages(home).set(id, state)
  save(key(home, id), state)
  const last = home.slot + ':joining'
  if (state || load(last, '') === id) save(last, state ? id : '')
}
export function beginJoining(home: Household, index: number) {
  remember(home, index, { step: 'which' })
}
// Approved, temporary gallery states. These calls use ordinary invitations
// and claim rows, just like the guided route from the Welcome screen.
export function joinScene(home: Household, scene: string) {
  if (scene === 'overdue' || scene === 'copyGap' || scene === 'copyBackup') {
    const index = 1
    home.paused = true
    if (scene === 'copyGap') home.write(index, 'carry_on_without_copy')
    else {
      const fromBackup = scene === 'copyBackup'
      if (fromBackup) home.write(index, 'load_demo')
      remember(home, index, { step: 'waiting', fromBackup })
    }
    return index
  }
  if (scene === 'waiting' || scene === 'copyArrived') {
    const index = home.count - 1
    // Preserve the same member through receipt and choice of identity.
    // Keeping the other four copies paused lets the visitor choose
    // when the first answer is sent. Any normal sync also answers it.
    home.paused = scene === 'waiting'
    remember(home, index, { step: 'waiting' })
    if (!home.paused) home.write(index, 'sync')
    return index
  }
  if (!['joinWhich', 'joinPicture', 'joinCalendar'].includes(scene)) return
  home.write(0, 'pair', { person_later: true, adult: true, name: 'New phone' })
  const index = home.count - 1
  if (scene === 'joinWhich') beginJoining(home, index)
  else {
    const picture = scene === 'joinPicture'
    const jo = home.read(1, 'status').person
    if (picture) home.write(index, 'set_device_person', { name: 'Alex', device_kind: 'phone' })
    else if (jo) home.write(index, 'set_device_person', { person: jo, device_kind: 'phone' })
    else throw Error('Missing person in the example household.')
    remember(home, index, { step: picture ? 'hi' : 'calendars', picture })
  }
  return index
}
function read(home: Household, index: number): Progress | null | undefined {
  const status = home.read(index, 'status')
  if (status.state !== 'member' || status.role === 'shared') return null
  const map = stages(home)
  if (!map.has(status.device))
    map.set(status.device, load<Progress | null>(key(home, status.device), null, joinDraft))
  const stored = map.get(status.device)
  if (stored?.step === 'waiting') return stored
  if (status.waiting) return { step: 'waiting' }
  if (status.person_needed && stored?.step !== 'name') return { step: 'which' }
  return stored
}
export function isJoining(home: Household, index: number) {
  return !!read(home, index)
}
export function resumeJoining(home: Household) {
  const last = load(home.slot + ':joining', '')
  return Array.from({ length: home.count }, (_, i) => i).find(
    (i) => home.read(i, 'status').device === last && isJoining(home, i),
  )
}

// This is a real member from this point on. Refreshes, rotation and device
// changes must continue with those keys, never issue another invitation.
type JoiningProps = { home: Household; index: number; mac: boolean; android: boolean; visible: boolean }
export function Joining(props: JoiningProps) {
  const { home, index } = props
  if (read(home, index)?.step === 'waiting') return <WaitingForCopy {...props} />
  return <Identify {...props} />
}

export function CopyGap() {
  const d = useDevice()
  if (d.shared) return null
  if (d.status.copy_state !== 'gap') return <DelayedName />
  const before = d.status.gap_before
    ? inZone(d.household.time_zone, new Date(d.status.gap_before)).slice(0, 10)
    : d.today
  return (
    <div className="copyGap copyNotice card line" role="status">
      <span className="grow">
        Some changes from before {format(before, { month: 'long', day: 'numeric' })} may be missing. This
        device is still asking for a copy.
      </span>
      <button
        type="button"
        className="soft"
        onClick={() => {
          d.home.paused = false
          d.write('sync', {}, false)
        }}
      >
        {d.home.paused ? 'Resume local sync' : 'Check again'}
      </button>
    </div>
  )
}

// Only the device which entered a name against an empty roster has an
// identity to reconcile. Store the id, never a name match or an inferred
// relationship. Merge moves this device’s person pointer, Undo restores it.
const earlyPerson = 'personBeforeCopy'
function DelayedName() {
  const d = useDevice()
  const mine = d.me
  const pending = d.home.peopleBeforeCopy.get(d.status.device) ?? d.pref(earlyPerson, '')
  const reviewing = mine && pending === mine.id && d.status.copy_state === 'filled'
  const others = reviewing
    ? d.groups.people.filter(
        (p) =>
          p.id !== mine.id && p.name.localeCompare(mine.name, undefined, { sensitivity: 'base' }) === 0,
      )
    : []
  function dismiss() {
    d.home.peopleBeforeCopy.delete(d.status.device)
    d.setPref(earlyPerson, '')
  }
  // A later addition with the same name is unrelated to this initial copy.
  useEffect(() => {
    if (reviewing && !others.length) dismiss()
  }, [reviewing, others.length])
  if (!mine || !others.length) return null
  const other = others.length === 1 ? others[0] : undefined
  const compatible =
    d.adult && other && other.kind !== 'child' && !other.left && other.lives_here !== false
  return (
    <div className="copyNotice card line" role="group" aria-label="Two people with the same name">
      <span className="grow">
        {other
          ? 'There are two people named ' + mine.name + '.'
          : 'More than one person is named ' + mine.name + '.'}{' '}
        You added a page before this device received the household copy.
      </span>
      {compatible && other ? (
        <button
          type="button"
          className="soft"
          onClick={() => {
            mergePeople(d, mine.id, other.id, mine.name + ' is one person again.')
          }}
        >
          They’re the same person
        </button>
      ) : (
        <small>A grown-up can check the pages in Household before combining them.</small>
      )}
      <button type="button" className="soft" onClick={dismiss}>
        They’re different people
      </button>
    </div>
  )
}

function BringCopy({ home, index, visible, cancel }: JoiningProps & { cancel: () => void }) {
  const [picked, pick] = useState('')
  const options: [string, string][] = []
  for (let i = 0; i < home.count; i++) {
    if (i === index) continue
    const s = home.read(i, 'status')
    if (
      s.state !== 'member' ||
      s.role !== 'grown_up' ||
      !s.person ||
      s.copy_state !== 'filled' ||
      home.read(i, 'device_settings').settings.family_screen
    )
      continue
    const label = home.read(i, 'devices').devices.find((d) => d.this_device)?.name
    options.push([String(i), label || 'Device ' + (i + 1)])
  }
  const selected = picked || options[0]?.[0]
  const device = home.read(index, 'status').device
  const name = home.read(index, 'devices').devices.find((d) => d.this_device)?.name || 'New device'
  return (
    <>
      <h1>Bring in a copy</h1>
      {options.some(([i]) => i === selected) ? (
        <>
          <Choice label="Device sending the copy" value={selected} options={options} change={pick} />
          <Nearby
            key={selected}
            house={home}
            owner={Number(selected)}
            visible={visible}
            refill={{
              device,
              name,
              done: (via) => {
                remember(home, index, { step: 'waiting', via })
                home.redraw()
              },
            }}
            cancel={cancel}
          />
        </>
      ) : (
        <>
          <p role="status">Open a grown-up’s personal device with a complete copy first.</p>
          <button className="soft" type="button" onClick={cancel}>
            Back
          </button>
        </>
      )}
    </>
  )
}
function WaitingForCopy(props: JoiningProps) {
  const { home, index, android, visible } = props
  const status = home.read(index, 'status')
  const [error, fail] = useState('')
  const paused = home.paused
  const existing = status.person && status.role === 'grown_up'
  const { fromBackup, via } = read(home, index) ?? {}
  const [holding, hold] = useState(false)
  const sideBySide = holding && status.waiting
  const page = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    // A compact phone scrolls the whole painting, a split view scrolls
    // the panel. A new step always begins with the instructions in view.
    page.current?.scrollTo(0, 0)
    page.current?.closest('.setup')?.scrollTo(0, 0)
  }, [sideBySide, status.copy_state])
  useCloseRequest(android && visible && sideBySide, () => hold(false))
  const copy = existing && status.waiting && home.read(index, 'recovery_info').backup
  const [elapsed, setElapsed] = useState(false)
  useEffect(() => {
    if (!status.waiting || !status.waiting_since) return
    const remaining = Date.parse(status.waiting_since) + 60000 - home.instant()
    if (!(remaining > 0)) {
      setElapsed(true)
      return
    }
    const timer = window.setTimeout(() => setElapsed(true), remaining)
    return () => window.clearTimeout(timer)
  }, [status.waiting, status.waiting_since])
  function restore(backup: boolean) {
    try {
      fail('')
      home.write(index, backup ? 'load_demo' : 'carry_on_without_copy')
      const state = home.read(index, 'status')
      if (backup && (state.waiting || state.copy_state === 'gap')) {
        fail('That backup did not include all missing changes. Another device can still send its copy.')
        return
      }
      remember(
        home,
        index,
        backup ? { step: 'waiting', fromBackup: true } : state.person_needed ? { step: 'which' } : null,
      )
      home.redraw()
    } catch (e) {
      fail(e instanceof Error ? e.message : 'Try that step again.')
    }
  }
  function sync() {
    try {
      fail('')
      home.write(index, 'sync')
    } catch (e) {
      fail(e instanceof Error ? e.message : 'Try that step again.')
    }
  }
  useEffect(() => {
    if (!status.waiting || paused || home.error || sideBySide) return
    const timer = window.setInterval(sync, 10_000)
    return () => window.clearInterval(timer)
  }, [home, index, paused, status.waiting, home.error, sideBySide])
  return (
    <div className="setup joining waitingForCopy">
      <div className="painting">
        <div className="nightHouse" />
      </div>
      <div ref={page} className="setupBody">
        <div
          className="setupPage stack"
          aria-live="polite"
          key={sideBySide ? 'nearby' : status.copy_state}
        >
          {sideBySide ? (
            <BringCopy {...props} cancel={() => hold(false)} />
          ) : status.waiting ? (
            <>
              <span className="copyPhones" aria-hidden="true">
                <Smartphone />
                <ArrowRight />
                <Smartphone />
              </span>
              <h1>Waiting for another device in your home</h1>
              <p>Your home comes across from one of your family’s devices when it opens Homefellow.</p>
              <div className="card stack">
                <p className="line">
                  <RefreshCw />
                  {paused ? 'Local sync is paused' : 'Checking for a copy…'}
                </p>
                <small>
                  {existing
                    ? 'This device was away long enough for the mailbox to drop older changes. Another local device can send them now.'
                    : 'This example uses simulated devices in this browser. The invitation joined this device without a copy. Another local device can send it now.'}
                </small>
              </div>
              {status.copy_too_large && (
                <p>
                  This home is too big to send through the mailbox. Hold two devices together or use a
                  backup.
                </p>
              )}
              {status.copies_refused >= 3 && (
                <small>
                  A copy of your home didn’t check out {status.copies_refused} times. Homefellow keeps
                  asking.
                </small>
              )}
              <button
                type="button"
                className="solid"
                onClick={() => {
                  home.paused = false
                  sync()
                }}
              >
                {paused ? 'Resume local sync' : 'Check for a copy'}
              </button>
              <button
                type="button"
                className="soft"
                onClick={() => {
                  fail('')
                  hold(true)
                }}
              >
                Hold another device next to this one
              </button>
              {elapsed && (
                <div className="stack smallGap">
                  <button type="button" className="soft" onClick={() => restore(false)}>
                    Carry on without it
                  </button>
                  <small>
                    You can keep working with what’s here. This device will still ask for the missing
                    changes.
                  </small>
                </div>
              )}
              {copy && copy.current && copy.maker_belongs && (
                <div className="stack smallGap">
                  <small>There’s an encrypted demo backup in this browser.</small>
                  <button type="button" className="soft" onClick={() => restore(true)}>
                    Bring in this backup
                  </button>
                </div>
              )}
            </>
          ) : (
            <>
              <span className="copyPhones">
                <CircleCheck aria-hidden="true" />
              </span>
              <h1>{fromBackup ? 'Backup brought in.' : 'Your home is up to date.'}</h1>
              <p>
                {fromBackup
                  ? 'The encrypted demo backup filled the gap. Your local changes are still here.'
                  : via === 'nearby'
                    ? 'This device received an encrypted copy side by side. Your local changes are still here.'
                    : via === 'mailbox'
                      ? 'The encrypted copy arrived through local sync while the devices checked membership.'
                      : 'This device received the encrypted household copy.'}
              </p>
              <button
                type="button"
                className="solid"
                onClick={() => {
                  remember(home, index, status.person_needed ? { step: 'which' } : null)
                  home.redraw()
                }}
              >
                Continue
              </button>
            </>
          )}
          {error && <p role="alert">{error}</p>}
        </div>
      </div>
    </div>
  )
}

function Identify({ home, index, mac, android, visible }: JoiningProps) {
  const status = home.read(index, 'status')
  const child = status.role === 'child'
  const devices = home.read(index, 'devices').devices
  const kind = devices.find((d) => d.this_device)?.device_type || 'device'
  const { people, animals } = home.read(index, 'home_lists').lists
  const me = people.find((p) => p.id === status.person)
  const claimed = new Set(devices.filter((d) => !d.removed_at && !d.this_device).map((d) => d.person))
  const choices = people.filter((p) =>
    child ? p.kind === 'child' || !claimed.has(p.id) : p.kind !== 'child',
  )
  const first = choices.filter((p) => !claimed.has(p.id))
  const rest = choices.filter((p) => claimed.has(p.id))
  const [draft, update] = useState<Progress>(() => read(home, index) ?? { step: 'which' })
  const [fitting, fit] = useState<PictureSource>()
  const [faces, browse] = useState<FaceChoices>()
  const { step, text = '', calendars } = draft
  const [error, fail] = useState('')
  const [busy, work] = useState(false)
  const scroll = useRef<HTMLDivElement>(null)
  function patch(p: Partial<Progress>) {
    const state = { ...draft, ...p }
    update(state)
    remember(home, index, state)
    fail('')
  }
  function go(step: Progress['step']) {
    patch({ step })
  }
  function finish() {
    remember(home, index, null)
    home.redraw()
  }
  useEffect(() => {
    scroll.current?.scrollTo(0, 0)
  }, [step])
  const household = home.display(index)
  const today = home.now(household.time_zone).slice(0, 10)
  const picking = step === 'which' || step === 'name'
  const correct = () => patch({ step: 'which', matched: false, text: '' })
  function back() {
    if (faces) browse(undefined)
    else if (fitting) fit(undefined)
    else if (step === 'name') correct()
    else if (step === 'review') go('calendars')
    else if (step === 'calendars') go('week')
    else if (step === 'week') go('hi')
  }
  useCloseRequest(
    android && !busy && (!!faces || !!fitting || ['name', 'review', 'calendars', 'week'].includes(step)),
    back,
  )
  async function answer(p?: Person) {
    if (busy || (!p && !text.trim())) return
    if (child && p && p.kind !== 'child') {
      fail(
        p.name +
          ' is down as a grown-up. A grown-up can correct the role on their Household page first.',
      )
      return
    }
    work(true)
    try {
      const result = home.write(index, 'set_device_person', {
        ...(p ? { person: p.id } : { name: text.trim() }),
        device_kind: kind,
        change: !!status.person,
      })
      if (!people.length && status.copy_state === 'gap' && !result.existing) {
        home.peopleBeforeCopy.set(status.device, result.id)
        save(home.slot + ':' + status.device + ':' + earlyPerson, result.id)
      }
      await home.saving
      if (home.error) throw Error(home.error)
      if (child) {
        finish()
        return
      }
      const selected = home
        .read(index, 'home_lists')
        .lists.people.find((p: Person) => p.id === result.id)
      patch({ step: 'hi', picture: !selected?.picture, matched: result.existing, text: '' })
    } catch (e) {
      fail(
        e instanceof Refusal && e.code === 'not_a'
          ? child
            ? 'This device is for a child. A grown-up can correct the role in Home first.'
            : 'That name belongs to a child. Choose a grown-up or use a child invitation.'
          : e instanceof Error
            ? e.message
            : 'Try that step again.',
      )
    } finally {
      work(false)
    }
  }
  function face(p: Person) {
    return (
      <button type="button" key={p.id} onClick={() => answer(p)} disabled={busy} aria-label={p.name}>
        <Face who={p} size={67} preview={p.picture ? home.picture(index, p.picture) : undefined} />
        <span>{p.name}</span>
        {p.id === status.person && <small>That’s you</small>}
      </button>
    )
  }
  return (
    <div
      className="setup joining"
      ref={scroll}
      onKeyDown={(e) => {
        if (e.key !== 'Escape' || busy || e.nativeEvent.isComposing) return
        e.preventDefault()
        back()
      }}
    >
      <div className="painting">
        <div className="nightHouse" />
      </div>
      <div className="setupBody" inert={!!faces || !!fitting}>
        <div className="setupPage stack" key={step}>
          {picking && (
            <>
              <p className="muted">
                {household.name || 'Your home'} · {child ? 'Child’s device' : 'Grown-up’s device'}
              </p>
              {step === 'name' ? (
                <>
                  <SetupBack action={correct} />
                  <h1>And you?</h1>
                  <form
                    className="stack"
                    onSubmit={(e) => {
                      e.preventDefault()
                      void answer()
                    }}
                  >
                    <Field label="Name" value={text} change={(text) => patch({ text })} required />
                    <small>
                      {people.length
                        ? 'If someone already goes by that name, Homefellow will use their page.'
                        : 'When the copy arrives, you can review any matching names.'}
                    </small>
                    <button className="solid" disabled={busy || !text.trim()}>
                      Add me
                    </button>
                  </form>
                </>
              ) : (
                <>
                  <h1>Which one are you?</h1>
                  {!people.length && status.copy_state === 'gap' && (
                    <p>
                      The people in your home will appear when the copy arrives. Add yourself by name for
                      now.
                    </p>
                  )}
                  <div className="joinFaces">
                    {first.map(face)}
                    <button type="button" disabled={busy} onClick={() => go('name')}>
                      <span className="other">
                        <Plus />
                      </span>
                      Someone else
                    </button>
                  </div>
                  {!!rest.length && (
                    <>
                      <h2 className="sectionTitle">Already has a phone</h2>
                      <div className="joinFaces">{rest.map(face)}</div>
                    </>
                  )}
                  {me && (
                    <button className="chip" onClick={() => (child ? finish() : go('hi'))}>
                      Keep {me.name}
                    </button>
                  )}
                </>
              )}
            </>
          )}
          {step === 'hi' && me && (
            <>
              <div className="line">
                <Face
                  who={me}
                  size={80}
                  preview={me.picture ? home.picture(index, me.picture) : undefined}
                />
                <div className="grow">
                  <h1>Hi, {me.name}.</h1>
                  <p>{household.name || 'Your home'}</p>
                </div>
              </div>
              {draft.matched && <p>{me.name} already has a page. This device uses it too.</p>}
              <button className="plain joinCorrection" onClick={correct}>
                That’s not me
              </button>
              {draft.picture && (
                <JoinPicture
                  home={home}
                  index={index}
                  person={me}
                  fail={fail}
                  browse={browse}
                  android={android}
                  fit={fit}
                  mac={mac}
                  visible={visible && !fitting && !faces}
                />
              )}
              <button className="solid" onClick={() => go('week')}>
                Next
              </button>
              <button className="chip" onClick={finish}>
                Go to Today
              </button>
            </>
          )}
          {step === 'hi' && !me && (
            <button className="chip" onClick={correct}>
              Choose your name
            </button>
          )}
          {['week', 'calendars', 'review'].includes(step) && (
            <>
              {step === 'week' && <SetupBack action={() => go('hi')} />}
              <Week
                mac={mac}
                joining={index}
                home={home}
                members={[
                  ...people
                    .filter((p) => p.lives_here !== false)
                    .sort((a, b) => Number(b.id === status.person) - Number(a.id === status.person))
                    .map((p) => ({ ...p, group: p.kind })),
                  ...animals.map((p) => ({ ...p, group: 'animal' })),
                ]}
                today={today}
                step={step}
                go={(step) => (step === 'invite' ? finish() : go(step))}
                finish={finish}
                plan={draft.plan}
                update={patch}
                calendars={calendars}
              />
            </>
          )}
          {error && <p role="alert">{error}</p>}
        </div>
      </div>
      {faces && me && (
        <div
          className="overlay"
          onClick={(e) => {
            if (e.target === e.currentTarget) browse(undefined)
          }}
        >
          <AllFaces choices={faces} close={() => browse(undefined)} />
        </div>
      )}
      {fitting && me && (
        <div
          className="overlay"
          onClick={(e) => {
            if (e.currentTarget === e.target) fit(undefined)
          }}
        >
          <FitPortrait
            name={me.name}
            sample={fitting}
            select={(picture) => {
              try {
                home.write(index, 'set_photo', { entity: me.id, jpeg: picture.jpeg })
                fail('')
              } catch (error) {
                fail(error instanceof Error ? error.message : 'Try the picture again.')
              }
            }}
            close={() => fit(undefined)}
          />
        </div>
      )}
    </div>
  )
}

function JoinPicture({
  browse,
  android,
  fit,
  mac,
  visible,
  home,
  index,
  person,
  fail,
}: {
  home: Household
  index: number
  person: Person
  browse: (options: FaceChoices) => void
  mac: boolean
  android: boolean
  visible: boolean
  fit: (source: PictureSource) => void
  fail: (s: string) => void
}) {
  return (
    <Faces
      member={person}
      browse={browse}
      android={android}
      self
      photos={{ item: { name: person.name }, fit, mac, visible }}
      heading="A picture for you"
      headingTag="h2"
      update={(patch) => {
        try {
          if ('colour' in patch)
            home.write(index, 'set_colour', { entity: person.id, colour: patch.colour })
          else
            home.write(index, 'change_entity', { entity: person.id, change: { picture: patch.picture } })
          fail('')
        } catch (e) {
          fail(e instanceof Error ? e.message : 'Try that step again.')
        }
      }}
    />
  )
}
