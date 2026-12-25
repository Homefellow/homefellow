import { setupChoice, type WeatherPatch } from './householdActions'
import { calendarSharing } from './contracts/preferences'
import { useState } from 'react'
import { CalendarDays, Tv, House, Check, Smartphone, Tablet, Monitor } from 'lucide-react'
import { reading, linkedExample, matchExamples } from './examples'
import { Row } from './tableRows'
import { SetupBack } from './toolbar'
import { Face } from './faces'
import { Choice } from './formControls'
import type { Household } from './store'
import type { Draft } from './setupMembers'
import type { Reply } from './contracts'
import { zone } from './riveras'
import { format, time } from './date'
import { WeekExample, ChosenWeek, type WeekMember } from './weekExample'
import { SetupTown } from './weather'
import { InviteActions } from './invitations'

type Person = Reply<'home_lists'>['lists']['people'][number]
type CalendarPlan = NonNullable<Draft['plan']>
type Examples = NonNullable<Draft['calendars']>
const defaultCalendars: Examples = { 'sample-family': 'everything', 'sample-work': 'off' }
export function Week({
  home,
  mac,
  members,
  today,
  step,
  go,
  finish,
  joining,
  calendars,
  plan = {},
  update,
}: {
  home?: Household
  mac: boolean
  members: WeekMember[]
  today: string
  step: string
  go: (s: 'invite' | 'review' | 'week' | 'calendars') => void
  finish: () => void
  joining?: number
  plan?: CalendarPlan
  calendars?: Examples
  update: (change: { plan?: CalendarPlan; calendars?: Examples }) => void
}) {
  const [error, fail] = useState('')
  const [busy, wait] = useState(false)
  const index = joining ?? 0
  const me = members.find((m) => m.group === 'adult')
  const next = () => (joining != null ? finish() : go('invite'))
  const starter = home?.read(index, 'status').person
  const household = home?.display(index)
  const people = (home?.read(index, 'home_lists').lists.people ?? [])
    .filter((p) => p.lives_here !== false && !p.left)
    .sort(
      (a, b) =>
        Number(b.id === starter) - Number(a.id === starter) ||
        Number(a.kind === 'child') - Number(b.kind === 'child'),
    )
  const roster = home && step === 'invite' ? home.read(index, 'devices').devices : []
  const devices = roster.filter((d) => !d.this_device && !d.removed_at)
  const here = roster.find((d) => d.this_device)?.device_type
  const adults = people.filter((p) => p.kind === 'adult')
  function targetDevices(p: Person) {
    const kinds = ['phone', 'tablet', 'computer'].filter((k) => p.id !== starter || k !== here)
    return mac ? kinds.slice(0, 2) : kinds.slice(0, 1)
  }
  function deviceName(p: Person, kind: string) {
    return p.name + '’s ' + kind
  }
  async function device(p?: Person, kind = 'phone') {
    if (!home || busy) return
    wait(true)
    try {
      home.write(
        index,
        'pair',
        p
          ? {
              name: deviceName(p, kind),
              person: p.id,
              adult: true,
              tablet: kind === 'tablet',
              computer: kind === 'computer',
            }
          : { name: 'Kitchen', shared: true },
      )
      await home.saving
      if (home.error) throw Error(home.error)
    } catch (e) {
      fail(e instanceof Error ? e.message : 'Try that step again.')
    } finally {
      wait(false)
    }
  }
  const options = Object.keys(defaultCalendars).map((k) =>
    reading(k, today, household?.time_zone || zone),
  )
  const matches =
    joining == null || !home ? [] : matchExamples((op, args) => home.read(index, op, args), options)
  const linked = (key: string) => matches.find((m) => m.key === key)
  const chosen = (key: string) => calendars?.[key] ?? (joining == null ? defaultCalendars[key] : 'off')
  const owner = (key: string) => people.find((p) => p.id === plan.owners?.[key])
  const writable = options.map((o) => o.calendar).filter((c) => chosen(c.key) === 'everything')
  const target = writable.find((c) => c.key === (plan.target ?? 'sample-family'))
  const newEvents = target
    ? 'New events go to ' + target.name + '.'
    : 'New events you add here stay in Homefellow.'
  function pickOwner(key: string, id: string) {
    const enabled = chosen(key) !== 'off'
    if (enabled && (plan.owners?.[key] ?? '') === id)
      update({ calendars: { ...calendars, [key]: 'off' } })
    else
      update({
        plan: { ...plan, owners: { ...plan.owners, [key]: id } },
        ...(!enabled && { calendars: { ...calendars, [key]: 'everything' } }),
      })
  }
  const events = options
    .flatMap(({ calendar: c, events }) => {
      const visibility = chosen(c.key)
      if (visibility === 'off' || visibility === 'linked') return []
      const who =
        owner(c.key) ??
        (visibility === 'busy_only' ? (people.find((p) => p.id === starter) ?? me) : undefined)
      return events.map((e) => ({
        ...e,
        colour: c.colour,
        who,
        title: visibility === 'busy_only' ? (who?.name ?? 'Someone') + ' is busy' : e.title,
      }))
    })
    .sort((a, b) => a.starts.localeCompare(b.starts))
  async function setTown(change: WeatherPatch) {
    if (!home || joining != null || busy) return
    wait(true)
    fail('')
    try {
      setupChoice(home, index, change)
      await home.saving
      if (home.error) throw Error(home.error)
    } catch (e) {
      fail(e instanceof Error ? e.message : 'Try that step again.')
    } finally {
      wait(false)
    }
  }
  async function apply() {
    if (!home || busy) return
    wait(true)
    try {
      let destination: string | undefined
      for (const r of options) {
        const key = r.calendar.key,
          shown_as = chosen(key)
        if (shown_as === 'off') continue
        if (shown_as === 'linked') {
          const match = linked(key)
          if (match)
            home.write(index, 'link_local_calendar', {
              key: linkedExample(home.read(index, 'events').events, match.calendar, key),
              calendar: match.calendar,
            })
          else if (!home.read(index, 'calendars').calendars.some((c) => c.key === key))
            throw Error('That calendar has changed. Choose it again or skip this step.')
          continue
        }
        home.write(index, 'set_shown_as', { key, shown_as })
        home.write(index, 'take_calendar_reading', { reading: r })
        const created = home.read(index, 'calendars').calendars.find((c) => c.sent_here && c.key === key)
        if (!created) throw Error('This example could not be connected. Try again.')
        const whose = owner(key)?.id ?? null
        // The calendar supplies the default person for its events. Leave
        // any explicit event participants, including existing ones, alone.
        if ((created.whose ?? null) !== whose)
          home.write(index, 'set_calendar_whose', { calendar: created.id, whose })
        if (target?.key === key) destination = created.id
      }
      if (joining == null && destination) setupChoice(home, index, { new_events_calendar: destination })
      await home.saving
      if (home.error) throw Error(home.error)
      next()
    } catch (e) {
      fail(e instanceof Error ? e.message : 'Try that step again.')
    } finally {
      wait(false)
    }
  }
  return (
    <>
      {step === 'review' && <SetupBack action={() => go('calendars')} />}
      {step === 'calendars' && <SetupBack action={() => go('week')} />}
      {step !== 'invite' && (
        <h1 tabIndex={-1}>
          {step === 'calendars'
            ? 'Your calendars'
            : step === 'week' && mac
              ? 'See everyone’s week together'
              : 'Your week'}
        </h1>
      )}
      {step === 'week' && (
        <>
          {!mac && <h2>Everyone's week, in one place.</h2>}
          <WeekExample mac={mac} members={members} today={today} name={household?.name} />
        </>
      )}
      {step === 'review' && (
        <section className="card stack weekSample">
          {options
            .filter((o) => chosen(o.calendar.key) === 'linked')
            .map((o) => (
              <p key={o.calendar.key}>{o.calendar.name} will use the existing household calendar.</p>
            ))}
          {events.length ? (
            events.map((e, i) => (
              <div key={e.source_id}>
                {(!i || events[i - 1].starts.slice(0, 10) !== e.starts.slice(0, 10)) && (
                  <h2>{format(e.starts, { weekday: 'long' })}</h2>
                )}
                <Row
                  title={e.title}
                  icon={
                    <span className="eventTime" style={{ borderColor: e.colour }}>
                      {time(e.starts)}
                    </span>
                  }
                  note={
                    <span className="line">
                      {e.who ? (
                        <Face
                          who={e.who}
                          size={23}
                          preview={
                            ('draftPhoto' in e.who && e.who.draftPhoto) ||
                            (e.who.picture ? home?.picture(index, e.who.picture) : undefined)
                          }
                        />
                      ) : (
                        <House />
                      )}
                      {e.who?.name ?? 'Family'}
                    </span>
                  }
                />
              </div>
            ))
          ) : (
            <p>{joining == null ? 'Nothing on the calendar this week.' : 'No new events this week.'}</p>
          )}
        </section>
      )}
      {step === 'week' && (
        <>
          <p>Homefellow shows the calendars you choose.</p>
          <p className="muted">
            Use an example calendar here or skip this step. No account is connected.
          </p>
          {!mac && <h2 className="sectionTitle">Where are your calendars?</h2>}
          <div className="weekBar">
            <button className="solid" onClick={() => go('calendars')}>
              <CalendarDays />
              Try a sample calendar
            </button>
            <button className="chip" onClick={next} disabled={busy || !home}>
              Not now
            </button>
          </div>
        </>
      )}
      {step === 'calendars' && (
        <>
          <p>
            Choose what to share and who each calendar belongs to. {mac ? 'Click' : 'Tap'} a selected
            face or house again to turn it off. No account is connected.
          </p>
          {mac && home && (
            <ChosenWeek
              people={people}
              events={events}
              town={
                joining == null ? (
                  <SetupTown household={household ?? {}} choose={setTown} disabled={busy} />
                ) : undefined
              }
            />
          )}
          {matches.length > 0 && (
            <div className="card stack smallGap">
              <h2>Is this the same calendar?</h2>
              {matches.map((match) => (
                <p key={match.key}>
                  {options.find((o) => o.calendar.key === match.key)?.calendar.name} is already shared by
                  another device. Link it to use that copy or keep the calendars separate.
                </p>
              ))}
            </div>
          )}
          <section className="card stack">
            {options.map(({ calendar: c }) => (
              <div className="setupCalendar" key={c.key}>
                <Choice
                  label={c.name}
                  value={chosen(c.key)}
                  change={(v) => {
                    if (calendarSharing(v) && (v !== 'linked' || linked(c.key)))
                      update({ calendars: { ...calendars, [c.key]: v } })
                  }}
                  options={
                    linked(c.key)
                      ? [
                          ['off', 'Off'],
                          ['linked', 'Same calendar · link it'],
                          ['everything', 'Separate · everything'],
                          ['busy_only', 'Separate · busy only'],
                        ]
                      : [
                          ['everything', 'Everything'],
                          ['busy_only', 'Busy only'],
                          ['off', 'Off'],
                        ]
                  }
                />
                {(['everything', 'busy_only'].includes(chosen(c.key)) ||
                  (mac && chosen(c.key) === 'off' && !linked(c.key))) && (
                  <div className="wrap" role="group" aria-label={'Owner of ' + c.name}>
                    <button
                      className="chip"
                      type="button"
                      aria-pressed={chosen(c.key) !== 'off' && !owner(c.key)}
                      onClick={() => pickOwner(c.key, '')}
                    >
                      <House />
                      Family
                    </button>
                    {people.map((p) => (
                      <button
                        type="button"
                        className="chip"
                        key={p.id}
                        aria-pressed={chosen(c.key) !== 'off' && p.id === plan.owners?.[c.key]}
                        onClick={() => pickOwner(c.key, p.id)}
                      >
                        <Face
                          who={p}
                          size={27}
                          preview={p.picture ? home?.picture(index, p.picture) : undefined}
                        />
                        {p.name}
                      </button>
                    ))}
                  </div>
                )}
              </div>
            ))}
            {joining == null && writable.length > 0 && (
              <Choice
                label="New events go to"
                value={target?.key || ''}
                options={[
                  ['', 'Homefellow only'],
                  ...writable.map((c): [string, string] => [c.key, c.name]),
                ]}
                change={(target) => update({ plan: { ...plan, target } })}
              />
            )}
          </section>
          <small>
            Busy only shares times without event titles or places. {joining == null && newEvents}
          </small>
          <div className="weekBar">
            <button className="solid" disabled={busy || !home} onClick={() => go('review')}>
              Continue
            </button>
            <button className="chip" onClick={next} disabled={busy || !home}>
              Not now
            </button>
          </div>
        </>
      )}
      {step === 'review' && joining == null && <p>{newEvents}</p>}
      {step === 'review' && (
        <div className="weekBar">
          <button className="solid" disabled={!home || busy} onClick={apply}>
            {busy ? 'Adding your calendars…' : joining != null ? 'Go to Today' : 'Next'}
          </button>
        </div>
      )}
      {step === 'invite' && (
        <>
          <h1 tabIndex={-1}>Bring everyone in</h1>
          <p>
            {mac
              ? 'Choose a device to join here, or invite people later. These invitations stay in this browser.'
              : 'Share this demo with another simulated device. Grown-ups can remove devices and make a new recovery code.'}
          </p>
          {!home ? (
            <small>Opening household…</small>
          ) : (
            <>
              <div className="invitationRow">
                {adults.map((p) => {
                  const mine = p.id === starter
                  const joined = devices.find((d) => d.person === p.id)
                  return (
                    <section className="card stack smallGap invitation" key={p.id} aria-label={p.name}>
                      {mac && mine && <small className="invited">On this {here}</small>}
                      <div className="line">
                        <Face
                          who={p}
                          size={mac ? 96 : 52}
                          preview={p.picture ? home?.picture(index, p.picture) : undefined}
                        />
                        <h2>
                          {mine
                            ? mac && here !== 'phone'
                              ? 'Add your phone'
                              : 'Add another device'
                            : 'Invite ' + p.name}
                        </h2>
                      </div>
                      <div className="stack smallGap inviteActions">
                        {joined ? (
                          <p className="line" role="status">
                            <Check />
                            Device joined. {joined.name}
                          </p>
                        ) : (
                          <>
                            {!mine ? (
                              <InviteActions house={home} index={index} adult />
                            ) : (
                              !mac && (
                                <small>
                                  Each invitation works once. This demo accepts it in the same browser.
                                </small>
                              )
                            )}
                            {targetDevices(p).map((kind) => {
                              const Icon =
                                kind === 'phone' ? Smartphone : kind === 'tablet' ? Tablet : Monitor
                              return (
                                <button
                                  className="chip"
                                  type="button"
                                  key={kind}
                                  disabled={busy}
                                  onClick={() => device(p, kind)}
                                >
                                  {mac && <Icon />}
                                  {deviceName(p, kind)}
                                </button>
                              )
                            })}
                          </>
                        )}
                      </div>
                    </section>
                  )
                })}
              </div>
              <section className="card">
                {devices.some((d) => d.shared) ? (
                  <p className="line">
                    <Check />
                    Device joined. Kitchen
                  </p>
                ) : (
                  <Row title="Kitchen screen" onClick={() => device()} icon={<Tv />} />
                )}
              </section>
            </>
          )}
          <small>Switch devices in Preview. Add a child’s device or more screens in Settings.</small>
          <div className="weekBar">
            <button
              className="solid"
              onClick={() => {
                finish()
              }}
              disabled={!home || busy}
            >
              {mac ? 'Enter your home' : 'Go to Today'}
            </button>
          </div>
        </>
      )}
      {error && <p role="alert">{error}</p>}
    </>
  )
}
