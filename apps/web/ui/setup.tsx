import { startHousehold, type Draft, type Member } from './setupMembers'
import { RiveraWelcome } from './riveraWelcome'
import { useCloseRequest } from './androidBack'
import { Week } from './week'
import { beginJoining } from './join'
import { InviteEntry, type Invitation, incomingInvite, clearInvite } from './invitations'
import { Nearby } from './nearby'
import { RecoveryEntry } from './recovery'
import { useState, useRef, useEffect, useLayoutEffect } from 'react'
import { MailOpen, KeyRound, Tv, Plus, ArrowRight } from 'lucide-react'
import { Row, Message } from './tableRows'
import { SetupBack } from './toolbar'
import { Face, initial } from './faces'
import { Sheet } from './actionSheet'
import { Field, Choice } from './formControls'
import { type Layout, deviceKind, personalDevices } from './deviceContext'
import { visit } from './labStore'
import { scenario, now, params } from './browserMode'
import type { Household } from './store'
import { zone } from './riveras'
import { revealSetupEntry } from './viewport'
import { FitPortrait, type PictureSource } from './fitPicture'
import { AllFaces, Faces, type FaceChoices } from './faceTray'

const rows = [
  ['adult', 'Grown-ups', 'Add a grown-up'],
  ['child', 'Children', 'Add a child'],
  ['animal', 'Pets', 'Add a pet'],
] as const
const colours = ['teal', 'violet', 'orange', 'blue', 'rose', 'brown', 'green', 'plum', 'red', 'slate']

export function Setup({
  layout,
  android,
  ready,
  explore,
  resume,
  draft,
  setDraft,
  active,
  reportStore,
}: {
  layout: Layout
  android: boolean
  reportStore: (home: Household | undefined) => void
  ready: (home: Household, index?: number) => void
  explore: (index?: number) => void
  resume: () => void
  draft: Draft
  setDraft: (d: Draft) => void
  active: boolean
}) {
  const [editing, edit] = useState<(Member & { i: number }) | undefined>(() => {
    if (!scenario || draft.step !== 'meet') return
    const entry = params.get('scene')
    const i =
      entry === 'parentPicture' ? 0 : entry === 'childPicture' ? 2 : entry === 'petPicture' ? 4 : -1
    if (draft.members[i]) return { ...draft.members[i], i }
  })
  const [removing, remove] = useState(false)
  const [fitting, fit] = useState<PictureSource>()
  const [faces, browse] = useState<FaceChoices>()
  const [error, fail] = useState('')
  const [busy, loading] = useState(false)
  const [home, house] = useState<Household>()
  const [introducing, introduce] = useState(false)
  const exploreButton = useRef<HTMLButtonElement>(null)
  const [welcome, returning] = useState(!scenario && draft.step === 'meet')
  const page = useRef<HTMLDivElement>(null)
  const { members, step, adding, text } = draft
  const patch = (p: Partial<Draft>) => {
    setDraft({ ...draft, ...p })
    fail('')
  }
  const go = (step: string) => {
    if (step === 'welcome') clearInvite()
    patch({ step })
  }
  const me = members.find((m) => m.group === 'adult')
  const mac = layout === 'mac'
  const firstPerson = mac && !me && adding === 'adult' && !text
  const self = editing && members[editing.i] === me
  const previousStep = useRef(step)
  const week = ['week', 'invite', 'calendars', 'review'].includes(step)
  useLayoutEffect(() => {
    reportStore(week ? home : undefined)
    return () => reportStore(undefined)
  }, [week, home, reportStore])
  useLayoutEffect(() => {
    page.current?.scrollTo(0, 0)
    page.current?.querySelector('.setupBody')?.scrollTo(0, 0)
    const from = previousStep.current
    previousStep.current = step
    if (
      week &&
      from !== step &&
      (document.activeElement === document.body || page.current?.contains(document.activeElement))
    ) {
      page.current?.querySelector<HTMLElement>('.setupPage h1')?.focus({ preventScroll: true })
    }
    if (step !== 'meet' || !mac || adding) return
    if (!draft.name.trim()) page.current?.querySelector<HTMLInputElement>('.familyTitle')?.focus()
    else if (!me) patch({ adding: 'adult', text: '' })
  }, [step])
  useLayoutEffect(() => {
    if (mac || step !== 'meet' || adding || members.length !== 1 || !me) return
    // The first Add closes the name field. Show the household and the
    // newly added face together, including after the keyboard had panned.
    const setup = page.current!
    const reveal = () => {
      setup.scrollTop = 0
      setup.querySelector('.setupBody')?.scrollTo(0, 0)
      setup.querySelector('[data-cast="0"]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    }
    reveal()
    let closed = false
    if (document.fonts.status === 'loading')
      void document.fonts.ready.then(() => {
        if (!closed && !setup.querySelector('input:focus')) reveal()
      })
    return () => {
      closed = true
    }
  }, [members.length])
  useLayoutEffect(() => {
    if (!editing) return
    const member = page.current?.querySelector('[data-cast="' + editing.i + '"]')
    if (!member) return
    const reveal = () => member.scrollIntoView({ block: 'center', inline: 'nearest' })
    reveal()
    // A direct link can open the editor before the custom fonts have settled.
    let closed = false
    if (document.fonts.status === 'loading')
      void document.fonts.ready.then(() => {
        if (!closed) reveal()
      })
    return () => {
      closed = true
    }
  }, [editing?.i])
  useEffect(() => {
    let current = true
    if (week && !home && !busy)
      visit('new', (c) => startHousehold(c, draft, layout))
        .then((h) => {
          if (current) house(h)
        })
        .catch((e) => {
          if (current) fail(e.message)
        })
    return () => {
      current = false
    }
  }, [week])
  async function create() {
    const ready = { ...withMember(false), name: draft.name.trim() }
    if (busy || !ready.name || !ready.members.some((m) => m.group === 'adult')) return
    loading(true)
    patch(ready)
    try {
      const h = await visit('new', (c) => startHousehold(c, ready, layout), undefined, 'create')
      house(h)
      patch({ ...ready, step: 'week' })
    } catch (e) {
      fail((e as Error).message)
    } finally {
      loading(false)
    }
  }
  function withMember(again: boolean): Draft {
    if (!adding || !text.trim()) return { ...draft, adding: '', text: '' }
    const colour =
      colours.find((c) => !members.some((m) => m.colour === c)) ??
      colours[members.length % colours.length]
    const member: Member = {
      draftId: crypto.randomUUID(),
      group: adding,
      name: text.trim(),
      colour,
      type: adding === 'animal' ? 'animal' : 'person',
    }
    return {
      ...draft,
      members: adding === 'adult' && !me ? [member, ...members] : [...members, member],
      noPets: adding === 'animal' ? false : draft.noPets,
      text: '',
      adding: again ? adding : '',
    }
  }
  function add(again = false) {
    if (text.trim()) returning(false)
    patch(withMember(again))
  }
  const noPets = !members.some((m) => m.group === 'animal') && (
    <button
      disabled={adding === 'animal' && !!text.trim()}
      className="chip"
      aria-pressed={draft.noPets}
      onClick={() =>
        patch({
          noPets: !draft.noPets,
          ...(adding === 'animal' ? { adding: '', text: '' } : {}),
        })
      }
    >
      {draft.noPets ? 'Undo no pets' : 'No pets'}
    </button>
  )
  const canStart =
    !!draft.name.trim() && (mac ? !!me || (adding === 'adult' && !!text.trim()) : !!me && !text.trim())
  const canGoBack = ['meet', 'join', 'joinFrame', 'recover', 'review', 'calendars'].includes(step)
  function back(previous = false) {
    if (faces) browse(undefined)
    else if (fitting) fit(undefined)
    else if (removing) remove(false)
    else if (editing) edit(undefined)
    else if (firstPerson && previous) patch({ adding: '', step: 'welcome' })
    else if (adding) patch({ adding: '', text: '' })
    else if (['meet', 'join', 'joinFrame', 'recover'].includes(step)) go('welcome')
    else if (step === 'review') go('calendars')
    else if (step === 'calendars') go('week')
  }
  useCloseRequest(android && !busy && !introducing && canGoBack, back)
  if (introducing)
    return (
      <RiveraWelcome
        android={android}
        close={() => {
          introduce(false)
          requestAnimationFrame(() => exploreButton.current?.focus({ preventScroll: true }))
        }}
        enter={() => {
          introduce(false)
          explore()
        }}
      />
    )
  const today = now(home?.display(0).time_zone || zone).slice(0, 10)
  return (
    <div
      className={'setup ' + step}
      ref={page}
      onFocusCapture={(event) => {
        const field = event.target
        if (!mac && field instanceof HTMLInputElement) {
          requestAnimationFrame(() => revealSetupEntry(field))
          if (document.fonts.status === 'loading')
            void document.fonts.ready.then(() => revealSetupEntry(field))
        }
      }}
      onKeyDown={(e) => {
        if (busy || e.nativeEvent.isComposing) return
        const previous = layout === 'mac' && (e.metaKey || e.ctrlKey) && e.key === '['
        if (e.key !== 'Escape' && !previous) return
        e.preventDefault()
        back(previous)
      }}
    >
      <div className="painting" aria-hidden="true">
        <div className="nightHouse">
          {[
            [60.1, 59.4, 1.7, 5.6],
            [63.3, 61.5, 2.2, 5.2],
            [69.7, 56.7, 14.5, 14.4],
            [72.1, 39.2, 7.8, 9.9],
          ].map(([left, top, width, height], i) => (
            <i
              key={i}
              style={{
                left: left + '%',
                top: top + '%',
                width: width + '%',
                height: height + '%',
                opacity: step !== 'meet' || members.length >= i ? 0 : 0.94,
              }}
            />
          ))}
        </div>
      </div>
      <div className="setupBody" inert={!!editing || busy}>
        <div className="setupPage stack" key={step}>
          {step === 'welcome' && (
            <>
              <h1>Homefellow</h1>
              <h2 className="muted">Your family's week, to-dos and home, in one place.</h2>
              {active ? (
                <button className="solid" onClick={resume}>
                  Return to your household
                </button>
              ) : (
                <form
                  className="stack"
                  onSubmit={(e) => {
                    e.preventDefault()
                    go('meet')
                  }}
                >
                  <label>
                    What do you call your household?
                    <input
                      autoFocus={params.get('scene') === 'naming'}
                      aria-label="Household name"
                      placeholder="The Riveras"
                      value={draft.name}
                      onChange={(e) => patch({ name: e.target.value })}
                    />
                  </label>
                  <button className="solid">Start a household</button>
                </form>
              )}
              <button ref={exploreButton} className="explore" onClick={() => introduce(true)}>
                <span className="portraits">
                  {['04', '07', '01'].map((n) => (
                    <Face who={{ name: '', picture: 'person-' + n }} ring={false} key={n} size={36} />
                  ))}
                </span>
                Explore the Riveras
                <ArrowRight />
              </button>
              <section className={mac ? 'card welcomeWays' : 'welcomeWays'}>
                <Row title="I have an invite" icon={<MailOpen />} onClick={() => go('join')} />
                <Row title="Use a recovery code" icon={<KeyRound />} onClick={() => go('recover')} />
                <Row
                  className="tabletOnly"
                  title="Make this a family screen"
                  icon={<Tv />}
                  onClick={() => go('joinFrame')}
                />
              </section>
              <small>
                {scenario
                  ? 'Temporary demo · Use made-up details only. Reloading or closing this page discards the household and its edits.'
                  : 'Local demo · Use made-up details only. This browser stores the demo and its keys. Reset or clear site data to erase them.'}
              </small>
            </>
          )}
          {step === 'meet' && (
            <>
              <SetupBack
                action={() =>
                  adding && !firstPerson
                    ? patch({ adding: '', text: '' })
                    : patch({ step: 'welcome', adding: '', text: '' })
                }
              />
              {welcome && <p>Welcome back.</p>}
              {!mac && <h1>Who lives here?</h1>}
              <input
                className="familyTitle"
                value={draft.name}
                onChange={(e) => patch({ name: e.target.value })}
                placeholder={mac ? 'Your household’s name' : 'The Riveras'}
                aria-label="Household name"
                onKeyDown={(e) => {
                  if (
                    mac &&
                    !me &&
                    draft.name.trim() &&
                    e.key === 'Enter' &&
                    !e.nativeEvent.isComposing
                  ) {
                    e.preventDefault()
                    patch({ adding: 'adult', text: '' })
                  }
                }}
              />
              {mac ? (
                <div className="wrap whoLives">
                  <h1>Who lives here?</h1>
                  {!!members.length && <small>Click any face to pick a picture or colour.</small>}
                </div>
              ) : (
                <p className="muted">Add a name, then tap a face to change its picture or colour.</p>
              )}
              {rows.map(([id, label, action]) => (
                <section key={id} className="card stack familyRow">
                  <h2>{label}</h2>
                  <div className="wrap cast">
                    {members.map(
                      (m, i) =>
                        m.group === id && (
                          <button
                            key={m.draftId ?? i}
                            data-cast={i}
                            onClick={() => {
                              remove(false)
                              edit({ ...m, i })
                            }}
                          >
                            <Face
                              key={m.picture ?? 'letter'}
                              who={m}
                              size={mac ? 76 : 56}
                              preview={m.draftPhoto}
                            />
                            {m.name}
                            {m === me && <small>You</small>}
                          </button>
                        ),
                    )}
                    {adding !== id && !(mac && id === 'animal' && draft.noPets) && (
                      <button disabled={!!text.trim()} onClick={() => patch({ adding: id, text: '' })}>
                        <span className="addFace">
                          <Plus />
                        </span>
                        {id === 'adult' && !me ? 'You' : action}
                      </button>
                    )}
                    {id === 'animal' && !mac && noPets}
                  </div>
                  {adding === id && (
                    <form
                      className="stack smallGap addMember"
                      onSubmit={(e) => {
                        e.preventDefault()
                        add()
                      }}
                    >
                      {mac && (
                        <span className="addFace" aria-hidden="true">
                          {text.trim() && <span key={initial(text)}>{initial(text)}</span>}
                        </span>
                      )}
                      <input
                        autoFocus
                        placeholder={id === 'adult' && !me ? 'Your name' : action}
                        aria-label={id === 'adult' && !me ? 'Your name' : action}
                        value={text}
                        onChange={(e) => patch({ text: e.target.value })}
                        onKeyDown={(e) => {
                          if (e.key === 'Enter' && !e.nativeEvent.isComposing) {
                            e.preventDefault()
                            add(true)
                          }
                        }}
                      />
                      <div className="line">
                        {mac && <small>Return to add</small>}
                        <button className="soft" disabled={!text.trim()}>
                          Add
                        </button>
                        <button type="button" onClick={() => patch({ adding: '', text: '' })}>
                          Cancel
                        </button>
                      </div>
                    </form>
                  )}
                  {id === 'animal' && mac && noPets}
                </section>
              ))}
              <div className="finishFamily">
                {(!draft.name.trim() || (!me && !canStart)) && (
                  <small>
                    {!draft.name.trim()
                      ? 'Give your household a name to carry on.'
                      : 'Add yourself to carry on.'}
                  </small>
                )}
                <button className="solid" disabled={busy || !canStart} onClick={create}>
                  {busy ? 'Starting…' : members.length <= 1 ? "It's just me" : "That's everyone"}
                </button>
              </div>
            </>
          )}
          {week && (
            <Week
              home={home}
              mac={layout === 'mac'}
              members={members}
              today={today}
              step={step}
              go={go}
              plan={draft.plan}
              update={patch}
              calendars={draft.calendars}

              finish={() => home && ready(home)}
            />
          )}
          {step === 'joinFrame' && (
            <>
              <div className="stack frameIntro">
                <h1>Homefellow</h1>
                <h2>Make this your family’s screen.</h2>
                <ol>
                  <li>Open Homefellow on a grown-up’s phone.</li>
                  <li>
                    <span>
                      Go to <strong>Settings</strong>, then <strong>Devices</strong>, then{' '}
                      <strong>Add a device side by side</strong>.
                    </span>
                  </li>
                  <li>Scan the code and compare the numbers.</li>
                </ol>
                <p>Everyone at home can use this screen. No sign-in needed.</p>
                <small>In this demo both devices are in this browser. The code only works here.</small>
                <button className="back" type="button" onClick={() => go('welcome')}>
                  Set up for myself instead
                </button>
              </div>
              <section className="stack frameJoinCard">
                <h2>Family Screen</h2>
                <JoinDemo
                  initialKind={deviceKind(layout)}
                  step="joinFrame"
                  active={active}
                  ready={(h, i) => {
                    go('welcome')
                    ready(h, i)
                  }}
                />
              </section>
            </>
          )}
          {['join', 'recover'].includes(step) && (
            <>
              <SetupBack action={() => go('welcome')} />
              <h1>{step === 'recover' ? 'Enter your recovery code' : 'Join a household'}</h1>
              <p>
                This demo uses fictional devices in this browser. Keep your real invites and recovery
                words private.
              </p>
              <JoinDemo
                key={step}
                invite={() => go('join')}
                initialKind={deviceKind(layout)}
                step={step}
                active={active}
                ready={(h, i) => {
                  go('welcome')
                  ready(h, i)
                }}
              />
            </>
          )}
          {error && <p role="alert">{error}</p>}
        </div>
      </div>
      {editing && (
        <div
          className="overlay"
          onClick={(e) => {
            if (e.target === e.currentTarget) {
              if (faces) browse(undefined)
              else if (fitting) fit(undefined)
              else if (removing) remove(false)
              else edit(undefined)
            }
          }}
        >
          {faces ? (
            <AllFaces choices={faces} close={() => browse(undefined)} />
          ) : fitting ? (
            <FitPortrait
              name={editing.name.trim() || 'your family'}
              sample={fitting}
              select={(picture) => edit({ ...editing, picture: undefined, draftPhoto: picture.url })}
              close={() => fit(undefined)}
            />
          ) : removing ? (
            <Sheet title="Remove this entry?" close={() => remove(false)}>
              <p>Take {members[editing.i].name} off the page?</p>
              <button
                type="button"
                className="danger"
                onClick={() => {
                  patch({ members: members.filter((_, i) => i !== editing.i) })
                  edit(undefined)
                  remove(false)
                }}
              >
                Remove
              </button>
            </Sheet>
          ) : (
            <Sheet
              title="Edit face"
              close={() => edit(undefined)}
              submit={() => {
                patch({
                  members: members.map((m, i) =>
                    editing.i === i ? { ...editing, name: editing.name.trim() } : m,
                  ),
                })
                edit(undefined)
              }}
              disabled={!editing.name.trim()}
              label="Done"
            >
              <div className="draftFace">
                {editing.draftPhoto ? (
                  <img src={editing.draftPhoto} className="fittedPicture" alt="Fitted picture" />
                ) : (
                  <Face who={editing} size={92} />
                )}
              </div>
              <Field label="Name" value={editing.name} change={(name) => edit({ ...editing, name })} />
              {editing.group === 'animal' ? (
                <Choice
                  label="Kind of pet"
                  value={editing.kind}
                  options={[['', 'Not set'], ...['dog', 'cat', 'rabbit', 'bird', 'fish', 'other']]}
                  change={(kind) => edit({ ...editing, kind })}
                />
              ) : (
                !self && (
                  <Choice
                    label="Role"
                    value={editing.group}
                    options={[
                      ['adult', 'Grown-up'],
                      ['child', 'Child'],
                    ]}
                    change={(group) => {
                      if (group === 'adult' || group === 'child') edit({ ...editing, group })
                    }}
                  />
                )
              )}
              <Faces
                self={self}
                android={android}
                browse={browse}
                used={
                  new Set(
                    members
                      .filter((_, i) => i !== editing.i)
                      .flatMap((m) => (m.picture ? [m.picture] : [])),
                  )
                }
                photos={{
                  item: { name: editing.name },
                  fit,
                  mac,
                  pending: editing.draftPhoto,
                }}
                member={editing.draftPhoto ? { ...editing, picture: 'fitted' } : editing}
                update={(p) =>
                  edit({ ...editing, ...p, ...('picture' in p && { draftPhoto: undefined }) })
                }
              />
              {!self && (
                <button type="button" className="danger" onClick={() => remove(true)}>
                  Remove from household
                </button>
              )}
            </Sheet>
          )}
        </div>
      )}
    </div>
  )
}

export function JoinDemo({
  initialKind = 'phone',
  visible = true,
  step,
  active,
  ready,
  current,
  invite,
}: {
  invite?: () => void
  step: string
  active: boolean
  current?: Household
  initialKind?: string
  visible?: boolean
  ready: (h: Household, i: number) => void
}) {
  const incoming = !current && step === 'join' ? incomingInvite() : undefined
  const [slot, select] = useState<'new' | 'riveras'>(incoming?.slot ?? (active ? 'new' : 'riveras'))
  const [offer, accept] = useState<Invitation>()
  const [near, approach] = useState(step === 'joinFrame')
  const [admitted, done] = useState<{ i: number; name: string; screen: boolean; waiting: boolean }>()
  const [house, set] = useState<Household | undefined>(current)
  const [error, fail] = useState('')
  const [role, choose] = useState('')
  const [kind, deviceType] = useState(initialKind)
  const [name, edit] = useState('')
  const [busy, working] = useState(false)
  const [joined, index] = useState<number>()
  const shared = step === 'joinFrame',
    recover = step === 'recover'
  useEffect(() => {
    if (current) return
    let here = true
    fail('')
    set(undefined)
    choose('')
    edit('')
    visit(slot, undefined, undefined, incoming ? 'existing' : 'setup')
      .then((h) => {
        if (here) set(h)
      })
      .catch((e) => {
        if (here) fail(e.message)
      })
    return () => {
      here = false
    }
  }, [slot])
  if (!house) return <p role={error ? 'alert' : 'status'}>{error || 'Opening the local demo…'}</p>
  const owner = Array.from({ length: house.count }, (_, i) => i).find((i) => {
    const status = house.read(i, 'status')
    return (
      status.state === 'member' &&
      !status.person_needed &&
      status.role === 'grown_up' &&
      !house.read(i, 'device_settings').settings.family_screen &&
      (!recover || house.read(i, 'recovery_info').kept)
    )
  })
  const chooser = active && !offer && (
    <Choice
      label="Local household"
      value={slot}
      change={(k) => {
        clearInvite()
        select(k as typeof slot)
      }}
      options={[
        ['new', 'My household'],
        ['riveras', 'The Riveras'],
      ]}
    />
  )
  if (owner == null)
    return (
      <>
        {chooser}
        <Message>
          {recover
            ? 'No recovery key is kept for this example. A grown-up can make one on their phone in Settings.'
            : 'No grown-up’s phone with access is available here.'}
        </Message>
      </>
    )
  const home = house.display(owner)
  const people = house.read(owner, 'home_lists').lists.people
  const label = shared ? name.trim() || 'Family room' : (recover ? 'Recovered ' : 'New ') + kind
  async function add(backup?: Uint8Array<ArrayBuffer>, id?: string) {
    if (!house || owner == null || busy) return
    working(true)
    try {
      const result = id
        ? house.write(owner, 'accept_invite_demo', {
            id,
            name: label,
            tablet: kind === 'tablet',
            computer: kind === 'computer',
          })
        : house.write(owner, recover ? 'recover_demo' : 'pair', {
            ...(recover && backup ? { backup } : {}),
            person_later: !shared,
            adult: recover || role === 'adult',
            name: label,
            shared,
            tablet: kind === 'tablet',
            computer: kind === 'computer',
          })
      const joined = house.count - 1
      await house.saving
      if (house.error) throw Error(house.error)
      if (shared || result.backup_loaded === false) index(joined)
      else {
        beginJoining(house, joined)
        ready(house, joined)
      }
    } catch (e) {
      fail((e as Error).message)
    } finally {
      working(false)
    }
  }
  if (joined != null && shared)
    return (
      <>
        <div className="wrap welcomePeople">
          {people.map((p) => (
            <Face who={p} size={52} key={p.id} />
          ))}
        </div>
        <h2>{home.name}</h2>
        <p>{label} is ready. A grown-up can choose what appears here in Settings on their phone.</p>
        <button className="solid" onClick={() => ready(house, joined)}>
          Go to Today
        </button>
      </>
    )
  if (joined != null && recover)
    return (
      <>
        <h2>Your device joined {home.name}</h2>
        <p>
          The optional backup couldn’t be opened. A grown-up can bring in another file from Recovery code
          in Settings.
        </p>
        <button
          className="solid"
          type="button"
          onClick={() => {
            beginJoining(house, joined)
            ready(house, joined)
          }}
        >
          Continue
        </button>
      </>
    )
  if (admitted)
    return (
      <>
        <h2>{admitted.name} joined.</h2>
        <p>
          {admitted.waiting
            ? 'Some changes are still on the way. Keep both devices here.'
            : home.name + ' is here.'}
        </p>
        <button type="button" className="solid" onClick={() => ready(house, admitted.i)}>
          {admitted.screen ? 'Go to Today' : 'Next'}
        </button>
      </>
    )
  if (near)
    return (
      <>
        {shared && chooser}
        <Nearby
          key={slot}
          house={house}
          visible={visible}
          owner={owner}
          initialKind={kind}
          name={name}
          assign={shared ? 'screen' : 'choose'}
          joined={(i, name, screen, waiting) => done({ i, name, screen, waiting })}
          cancel={() => approach(false)}
        />
      </>
    )
  return (
    <>
      {chooser}
      {!offer && !incoming && !recover && (
        <button className="soft" type="button" onClick={() => approach(true)}>
          Hold your devices together
        </button>
      )}
      {!recover && !shared && (
        <InviteEntry
          key={slot}
          house={house}
          owner={owner}
          busy={busy || !visible}
          initial={incoming?.id}
          choose={accept}
          offer={offer}
          join={() => add(undefined, offer?.id)}
          kind={kind}
          deviceType={deviceType}
          cancel={() => {
            clearInvite()
            accept(undefined)
            fail('')
          }}
        />
      )}
      {!offer && !incoming && (
        <>
          <section className="card stack">
            <Row
              title={home.name}
              icon={recover ? <KeyRound /> : <MailOpen />}
              note={
                recover
                  ? 'Use the demo’s existing recovery key'
                  : 'Make and accept a single-use local invitation'
              }
            />
            {shared ? (
              <Field label="Screen name" value={name} change={edit} placeholder={label} />
            ) : (
              <>
                {!recover && (
                  <>
                    <h2 className="sectionTitle">Who is this invitation for?</h2>
                    <div className="wrap">
                      <button
                        type="button"
                        className="chip"
                        aria-pressed={role === 'adult'}
                        onClick={() => choose('adult')}
                      >
                        A grown-up
                      </button>
                      <button
                        type="button"
                        className="chip"
                        aria-pressed={role === 'child'}
                        onClick={() => choose('child')}
                      >
                        A child
                      </button>
                    </div>
                  </>
                )}
                <Choice label="Device type" value={kind} change={deviceType} options={personalDevices} />
                <small>
                  {recover ? 'Recovery creates a new grown-up’s copy. ' : ''}You’ll choose your name once
                  this device has a copy of the household.
                </small>
              </>
            )}
          </section>
          {recover ? (
            <RecoveryEntry
              key={slot}
              house={house}
              owner={owner}
              busy={busy}
              add={add}
              invite={invite}
            />
          ) : (
            <button className="solid" disabled={busy || (!shared && !role)} onClick={() => add()}>
              {busy
                ? 'Bringing in your home…'
                : shared
                  ? 'Join as a Family Screen'
                  : 'Accept local invite'}
            </button>
          )}
        </>
      )}
      {error && <p role="alert">{error}</p>}
    </>
  )
}
