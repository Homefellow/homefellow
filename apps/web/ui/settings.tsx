import { leavingPage, pageDelivery } from './pageEdits'
import { householdDelivery } from './householdActions'
import { shownAs } from './contracts/records'
import type { Checked } from './decode'
import { decode } from './decode'
import { layer, overlay, removalTarget } from './sheets'
import { Version, ForTesting, version } from './testing'
import { SwipeRemove } from './swipe'
import { HubSettings } from './hub'
import { resumeSync, scenario } from './store'
import { OfflineCopy } from './offline'
import { useLayoutEffect, useRef, useState } from 'react'
import { RecoveryWords } from './recovery'
import { Recovery } from './recoverySettings'
import { AskSheet } from './ask/view'
import { delivery, Reminders, morningDefault } from './reminders'
import { WeatherSettings } from './weather'
import {
  CloudSun,
  Info,
  DoorOpen,
  ChevronLeft,
  LayoutGrid,
  AlarmClock,
  CalendarDays,
  Check,
  ChevronRight,
  Lock,
  MessageSquareText,
  Monitor,
  PanelLeft,
  Plus,
  RefreshCw,
  ShieldCheck,
  Smartphone,
  Server,
  Tablet,
  Tv,
  UserPlus,
  UsersRound,
  House,
} from 'lucide-react'
import { Current, useDevice, type DeviceState, personalDevices } from './deviceContext'
import { Back, IconButton } from './toolbar'
import { SearchBox, Field, Choice, Toggle } from './formControls'
import { Face } from './faces'
import { Sheet, SheetGrip, Confirm } from './actionSheet'
import { Row, Message } from './tableRows'
import { places } from './places'
import { useMacCommands } from './pageState'
import { householdStamp, plus, inZone } from './date'
import { CopyGap } from './join'
import { InviteActions, issueInvitation, type Offer } from './invitations'
import { Nearby } from './nearby'
import type { Args, Reply } from './contracts'
import { changedFields } from './changes'
import { reading, calendarOptions, linkedExample, matchExamples, type Calendar } from './examples'
import { TimeZonePage, timeZones, zoneName } from './timeZones'
import { Licences } from './licences'

type Member = Reply<'devices'>['devices'][number]
const two = (n: number) => String(n).padStart(2, '0')
const stamp = (m: number) => two(Math.floor(m / 60)) + ':' + two(m % 60)
const minute = (s: string) => +s.slice(0, 2) * 60 + Number(s.slice(3))
export function AppSettings() {
  const d = useDevice()
  return (
    <section className="card">
      <h3>Household apps</h3>
      {d.appAccess.settings.map((app) => (
        <Toggle
          key={app}
          label={places[app][0]}
          on={d.household.apps[app]}
          disabled={!d.appAccess.manage}
          change={(enabled) =>
            d.write('set_household_app', { app, enabled }, enabled ? 'App added' : 'App hidden')
          }
        />
      ))}
      <small>
        {d.adult
          ? 'When you turn an app off, its contents stay in the household.'
          : 'Grown-ups choose which apps the household uses.'}
      </small>
    </section>
  )
}
function DeviceIcon({ device }: { device: Member }) {
  if (device.node) return <Server />
  if (device.shared || device.device_type === 'frame') return <Tv />
  if (device.device_type === 'computer') return <Monitor />
  if (device.device_type === 'tablet') return <Tablet />
  return <Smartphone />
}

function deviceNote(d: DeviceState, p: Member) {
  if (p.removed_at) return 'Removed'
  const owner = p.person && d.entity(p.person)?.name
  const role = p.node
    ? 'Always-on Homefellow'
    : p.shared
      ? 'Family Screen'
      : [p.this_device && 'This device', owner || 'Choosing an owner', !p.adult && 'Child']
          .filter(Boolean)
          .join(' · ')
  if (!p.last_entry_at) return role
  const here = inZone(d.household.time_zone, new Date(p.last_entry_at)).slice(0, 10)
  const days = (Date.parse(d.today) - Date.parse(here)) / 86400000
  return (
    role +
    ' · ' +
    (days <= 0 ? 'Here today' : days === 1 ? 'Here yesterday' : 'Here ' + days + ' days ago')
  )
}
function DeviceRow({ p }: { p: Member }) {
  const d = useDevice(),
    mac = d.layout === 'mac'
  const [menu, display] = useState(false)
  const box = useRef<HTMLDivElement>(null)
  const opener = useRef<HTMLElement | null>(null)
  useLayoutEffect(() => {
    if (!menu) return
    const dismiss = (e: Event) => {
      if (!(e.target instanceof Node) || !box.current?.contains(e.target)) display(false)
    }
    box.current?.querySelector('button')?.focus({ preventScroll: true })
    document.addEventListener('pointerdown', dismiss, true)
    document.addEventListener('focusin', dismiss, true)
    return () => {
      document.removeEventListener('pointerdown', dismiss, true)
      document.removeEventListener('focusin', dismiss, true)
    }
  }, [menu])
  const open = () => {
    display(false)
    d.show('settingsDevice', { id: p.device })
  }
  const remove = () => {
    display(false)
    d.show('removeDevice', { p: decode(removalTarget, p) })
  }
  const action = !p.removed_at && (p.this_device || d.adult || p.node)
  const row = (
    <Row
      title={p.name ?? 'Device'}
      note={deviceNote(d, p)}
      icon={<DeviceIcon device={p} />}
      onClick={action ? open : undefined}
    />
  )
  return (
    <div
      className="deviceListItem"
      onContextMenu={
        mac && action
          ? (e) => {
              e.preventDefault()
              opener.current = e.currentTarget.querySelector('button')
              display(true)
            }
          : undefined
      }
      onKeyDown={
        mac && action
          ? (e) => {
              if (menu && e.key === 'Escape') {
                e.preventDefault()
                e.stopPropagation()
                display(false)
                opener.current?.focus()
              } else if (!menu && (e.key === 'ContextMenu' || (e.shiftKey && e.key === 'F10'))) {
                e.preventDefault()
                opener.current = e.currentTarget.querySelector('button')
                display(true)
              }
            }
          : undefined
      }
    >
      {!mac && d.adult && !p.removed_at ? (
        <SwipeRemove name={p.name ?? 'Device'} remove={remove}>
          {row}
        </SwipeRemove>
      ) : (
        row
      )}
      {mac && menu && action && (
        <div ref={box} role="group" aria-label={'Actions for ' + p.name} className="deviceMenu">
          <button type="button" onClick={open}>
            Open
          </button>
          {d.adult && (
            <button type="button" className="danger" onClick={remove}>
              Remove
            </button>
          )}
        </div>
      )}
    </div>
  )
}

function DeviceList() {
  const d = useDevice()
  const [gone, show] = useState(false)
  const devices = d.read('devices').devices
  const me = devices.find((p) => p.this_device)
  const offer =
    d.adult && (d.home.replacements.get(d.status.device) || d.pref<string>('replacement', ''))
  const previous = offer
    ? devices.filter((p) => !p.this_device && !p.removed_at && p.person === d.me?.id)
    : []
  return (
    <>
      {previous.length > 0 && (
        <section className="card stack">
          {d.status.files_owed > 0 ? (
            <p>
              Photos are still coming from the old device. Keep it in the household until they arrive.
            </p>
          ) : (
            <>
              <h3>Is your old device gone?</h3>
              {offer === 'recovered' && (
                <p>
                  Have a backup? Bring it in first from Recovery code. A backup made by a removed phone
                  can’t be opened.
                </p>
              )}
              {previous.map((p) => (
                <button
                  key={p.device}
                  type="button"
                  className="soft"
                  onClick={() =>
                    d.show('removeDevice', { p: decode(removalTarget, p), replacement: true })
                  }
                >
                  Remove {p.name}
                </button>
              ))}
              <button
                type="button"
                className="soft"
                onClick={() => {
                  d.home.replacements.delete(d.status.device)
                  d.setPref('replacement', '')
                }}
              >
                Keep it
              </button>
            </>
          )}
        </section>
      )}
      <section className="card">
        {d.wide && <h3>Devices</h3>}
        {devices
          .filter((p) => !p.removed_at || gone)
          .map((p) => (
            <DeviceRow key={p.device} p={p} />
          ))}
        {devices.some((p) => p.removed_at) && (
          <button type="button" className="muted" onClick={() => show(!gone)}>
            {gone ? 'Hide removed devices' : 'Show removed devices'}
          </button>
        )}
        {!d.adult && <small>A grown-up can remove a phone.</small>}
      </section>
      {d.adult && (
        <section className="card">
          {d.me && (
            <Row
              title="Set up a new phone of mine"
              arrow={false}
              icon={<Smartphone />}
              onClick={() => d.show('pair', { person: d.me?.id, own: true })}
            />
          )}
          <Row
            title="Add a device side by side"
            arrow={false}
            note="Try a local pairing in this browser."
            icon={<Plus />}
            onClick={() => d.show('pair', { near: true })}
          />
        </section>
      )}
      {me?.device_type === 'tablet' && (
        <section className="card">
          <Row
            title="Family Screen on this tablet"
            icon={<Tablet />}
            note={me.family_screen ? 'On' : 'Off'}
            onClick={() => d.show('settingsDevice', { id: me.device })}
          />
        </section>
      )}
    </>
  )
}
function NewCalendar() {
  const d = useDevice()
  const calendars = d.read('calendars').calendars
  const options: [string, string][] = [
    ['', 'Homefellow only'],
    ...calendars
      .filter((c) => c.shown_as !== 'off')
      .map((c): [string, string] => [c.id, c.name ?? 'Calendar']),
  ]
  const current = d.household.new_events_calendar
  return (
    <Choice
      label="New events go to"
      value={current || ''}
      options={options}
      change={(calendar) =>
        d.write('set_new_events_calendar', { calendar: calendar || null }, 'Calendar preference saved')
      }
    />
  )
}
function Heading() {
  const d = useDevice()
  return (
    <div className="homeIdentity line">
      <span className="household">
        <span />
      </span>
      <div className="grow">
        <h2>{d.household.name || 'Your home'}</h2>
        <small>
          {d.me?.name}
          {d.android ? ', on this ' + d.layout : ' · This device'}
        </small>
      </div>
    </div>
  )
}
function People() {
  const d = useDevice()
  return (
    <>
      {d.family
        .filter((p) => p.entity_type === 'person' && p.lives_here !== false)
        .map((p) => (
          <Row
            key={p.id}
            title={p.name}
            note={p.kind === 'adult' ? 'Grown-up' : p.kind_label}
            icon={<Face who={p} size={38} />}
            onClick={() => d.push('entity', { id: p.id })}
          />
        ))}
    </>
  )
}
function enabledApps(d: DeviceState) {
  return (
    d.appAccess.settings
      .filter(d.appAccess.has)
      .map((k) => places[k][0])
      .join(', ') || 'None'
  )
}
function HouseholdSummary({ phone = false }: { phone?: boolean }) {
  const d = useDevice()
  const [save] = useState(householdDelivery)
  const zone = d.household.time_zone
  const name = zoneName(zone)
  const edit = d.adult ? () => d.show('household') : undefined
  return (
    <section className="card">
      {d.household.awaiting_copy && (
        <small>
          Until a copy arrives, dates use this device’s time zone. Enter a name to change the household
          settings now.
        </small>
      )}
      <Row title="Name" onClick={edit}>
        <span className="value">
          {d.household.name || (d.household.awaiting_copy ? 'Waiting for a copy' : 'Add')}
        </span>
      </Row>
      <Row title="Time zone" onClick={d.adult ? () => d.show('timeZone') : undefined}>
        <span className="value">{name}</span>
      </Row>
      {phone && (
        <>
          <Row
            title="Household apps"
            icon={d.android && <LayoutGrid />}
            note={enabledApps(d)}
            onClick={d.adult ? () => d.show('appSettings') : undefined}
          />
          <Row
            title="Weather"
            icon={d.android && <CloudSun />}
            onClick={d.adult ? () => d.show('weather') : undefined}
          >
            <span className="value">{d.household.weather_place || 'Off'}</span>
          </Row>
        </>
      )}
      <Choice
        label="First day of the week"
        value={d.household.week_starts}
        disabled={!d.adult}
        options={[
          ['sunday', 'Sunday'],
          ['monday', 'Monday'],
        ]}
        change={(week_starts) => save(d, { week_starts })}
      />
    </section>
  )
}
function About() {
  const d = useDevice()
  const [result, report] = useState('')
  const elapsed = Math.max(0, Math.floor((Date.now() - (d.home.lastSyncAt || 0)) / 60000))
  const relative = new Intl.RelativeTimeFormat('en-US', { numeric: 'auto' })
  const last = !d.home.lastSyncAt
    ? 'Not yet'
    : elapsed < 1
      ? 'Just now'
      : elapsed < 60
        ? relative.format(-elapsed, 'minute')
        : elapsed < 1440
          ? relative.format(-Math.floor(elapsed / 60), 'hour')
          : relative.format(-Math.floor(elapsed / 1440), 'day')
  const connection =
    d.home.syncError || d.home.paused
      ? (d.home.syncError ? 'Sync interrupted' : 'Sync paused') +
        ' · ' +
        (d.status.unsent || 0) +
        ' unsent'
      : undefined
  const diagnostics = [
    'Homefellow browser preview · ' + version,
    'Devices known · ' + d.read('devices').devices.filter((member) => !member.removed_at).length,
    'Family Screen · ' + (d.shared ? 'on' : 'off'),
    'Layout · ' + d.layout,
    'Role · ' + d.status.role,
    'Last caught up · ' + last,
    ...(connection ? [connection] : []),
    'Database · SQLite in WASI',
    'Keeps up to date through · encrypted local mailbox',
    'Cross-origin isolated · ' + crossOriginIsolated,
  ].join('\n')
  async function copy() {
    try {
      await navigator.clipboard.writeText(diagnostics)
      report('Copied')
    } catch {
      report('Select the text below to copy it.')
    }
  }
  return (
    <>
      <section className="card stack">
        <h2>Homefellow</h2>
        <Version />
        <p>
          Each device has its own keys and household copy here. The encrypted mailbox stays in this
          browser. Resetting or clearing site data erases this demo.
        </p>
        <div className="row">
          <span className="grow">Last caught up</span>
          <span className="value">{last}</span>
        </div>
        {connection && <small role="status">{connection}</small>}
        <button
          className="soft"
          type="button"
          onClick={() => d.write('sync', {}, 'Local copies synced')}
        >
          <RefreshCw />
          Sync now
        </button>
        <button className="soft" type="button" onClick={copy}>
          Copy diagnostics
        </button>
        <small>
          Includes this version, sync status, device count and role. Leaves out household records and
          recovery words.
        </small>
        {result && (
          <>
            <small role="status">{result}</small>
            <pre>{diagnostics}</pre>
          </>
        )}
      </section>
      {!scenario && <OfflineCopy mac={d.layout === 'mac'} />}
      <ForTesting />
      {d.layout === 'mac' ? (
        <>
          <h3>Licences</h3>
          <Licences />
        </>
      ) : (
        <section className="card">
          <Row
            title="Licences"
            note="Ask models, fonts and browser libraries"
            onClick={() => d.show('licences')}
          />
        </section>
      )}
      <section className="card stack">
        <button type="button" disabled={d.home.pending} onClick={d.exit}>
          Return to welcome
        </button>
        <button className="danger" type="button" disabled={d.home.pending} onClick={d.reset}>
          Reset demo household
        </button>
      </section>
    </>
  )
}
function PhoneSettings() {
  const d = useDevice()
  const list = useRef<HTMLDivElement>(null)
  // Deep links should return to their setting on dismissal, even when the
  // corresponding row is several screens down on a small phone.
  useLayoutEffect(() => {
    const area = list.current
    const section = d.route.section
    if (!area || !section) return
    const row = area.querySelector<HTMLElement>('[data-section="' + CSS.escape(section) + '"]')
    if (!row) return
    const a = area.getBoundingClientRect(),
      b = row.getBoundingClientRect()
    if (b.top < a.top || b.bottom > a.bottom) row.scrollIntoView({ block: 'center', inline: 'nearest' })
  }, [d.route])
  const show =
    (
      name:
        | 'recovery'
        | 'calendars'
        | 'devices'
        | 'pair'
        | 'movingOut'
        | 'reminders'
        | 'customize'
        | 'askSettings'
        | 'about',
    ) =>
    () =>
      d.show(name)
  const recovery = d.adult ? d.read('recovery_info') : undefined
  const nudge = recovery && (!recovery.has_code || recovery.waiting)
  const reminders = d.pref('reminders', true)
  return (
    <div className="settingsPage phoneSettings">
      {!d.android && d.layout === 'phone' && <SheetGrip dismiss={d.back} />}
      <header className="line">
        {d.android ? <Back /> : <span />}
        <h1>Settings</h1>
        {!d.android && (
          <button className="pill" onClick={d.back}>
            Done
          </button>
        )}
      </header>
      <div ref={list} className="stack settingsSections">
        <CopyGap />
        <div className="card">
          <Heading />
        </div>
        {nudge && (
          <button className="card recoveryNudge" onClick={show('recovery')}>
            Keep your recovery code somewhere safe. If every phone is lost, its 24 words bring your home
            back.
          </button>
        )}
        <h3>The household</h3>
        <HouseholdSummary phone />
        <h3>Calendars</h3>
        <section className="card">
          <Row
            title="Connected calendars"
            icon={d.android && <CalendarDays />}
            section="calendars"
            onClick={show('calendars')}
          />
          <NewCalendar />
        </section>
        <h3>People and devices</h3>
        <section className="card">
          <People />
          <Row title="Devices" section="devices" onClick={show('devices')} />
          {d.adult && (
            <>
              <Row title="Invite someone" section="pair" onClick={show('pair')} />
              <Row title="Someone moving out" section="movingOut" onClick={show('movingOut')} />
            </>
          )}
        </section>
        {d.adult && (
          <>
            <h3>Keeping it safe</h3>
            <section className="card">
              <Row
                title="Recovery code"
                note={
                  nudge
                    ? 'Not kept yet'
                    : recovery?.kept
                      ? 'Kept in this browser'
                      : 'Waiting for the key'
                }
                section="recovery"
                onClick={show('recovery')}
              />
            </section>
          </>
        )}
        <h3>Reminders</h3>
        <section className="card">
          <Toggle label="Reminders" on={reminders} change={(v) => d.setPref('reminders', v)} />
          <Field
            type="time"
            label="Each morning at"
            disabled={!reminders}
            value={d.pref('morning', morningDefault)}
            change={(v) => {
              if (v) d.setPref('morning', v)
            }}
          />
          <Row title="Preview reminders" section="reminders" onClick={show('reminders')} />
          <small>{delivery(d)}</small>
        </section>
        <h3>On this device</h3>
        <section className="card">
          <Row title="Customize Today" onClick={show('customize')} />
          <Row title="Ask uses" onClick={show('askSettings')} />
          <Row
            title="About"
            note="Demo storage, sync and licences"
            section="about"
            onClick={show('about')}
          />
        </section>
      </div>
    </div>
  )
}
const settingPages = [
  ['summary', 'Household', House],
  ['appSettings', 'Household apps', LayoutGrid],
  ['weather', 'Weather', CloudSun],
  ['calendars', 'Calendars', CalendarDays],
  ['people', 'People', UsersRound],
  ['devices', 'Devices', Tablet],
  ['pair', 'Invite someone', UserPlus],
  ['movingOut', 'Someone moving out', DoorOpen],
  ['recovery', 'Recovery code', ShieldCheck],
  ['reminders', 'Reminders', AlarmClock],
  ['askSettings', 'Ask', MessageSquareText],
  ['about', 'About', Info],
] as const
const settingGroups = [
  ['The household', 'summary', 'appSettings', 'weather'],
  ['Calendars', 'calendars'],
  ['People and devices', 'people', 'devices', 'pair', 'movingOut'],
  ['Keeping it safe', 'recovery'],
  ['Reminders', 'reminders'],
  ['On this device', 'askSettings', 'about'],
]
function WideSettings() {
  const d = useDevice()
  const recovery = d.adult ? d.read('recovery_info') : undefined
  const [query, search] = useState('')
  const [history, visit] = useState<string[]>([d.route.section || 'summary'])
  const [position, move] = useState(0)
  const current = history[position]
  const pages = settingPages.filter(
    ([key]) => d.adult || !['pair', 'movingOut', 'recovery'].includes(key),
  )
  const [name, title] = pages.find(([key]) => key === current) || pages[0]
  const shown = pages.filter(([, label]) => label.toLowerCase().includes(query.trim().toLowerCase()))
  function open(key: string) {
    if (key === name) return
    visit([...history.slice(0, position + 1), key])
    move(position + 1)
  }
  const done = () => (position ? move(position - 1) : open('summary'))
  const detail = {
    ...d,
    embedded: true,
    sheet: name === 'summary' ? undefined : overlay.make(name),
    close: done,
    finish: () => open('summary'),
  }
  const mac = d.layout === 'mac'
  const menu = useRef<HTMLElement>(null)
  useMacCommands((key) => {
    if (key === 'f') {
      const input = menu.current?.querySelector('input')
      input?.focus()
      input?.select()
      return !!input
    }
    if (key === '[' || key === ']') {
      move(Math.min(history.length - 1, Math.max(0, position + (key === '[' ? -1 : 1))))
      return true
    }
    return false
  })
  return (
    <div className="settingsPage splitSettings">
      <aside className="settingsMenu stack" ref={menu}>
        <h1>Settings</h1>
        {mac && <SearchBox placeholder="Search settings" value={query} change={search} />}
        <Heading />
        {recovery && (!recovery.has_code || recovery.waiting) && name !== 'recovery' && !query && (
          <button className="card recoveryNudge" onClick={() => open('recovery')}>
            Keep your recovery code somewhere safe.
          </button>
        )}
        {d.android
          ? settingGroups.map(([group, ...keys]) => {
              const members = shown.filter(([key]) => keys.includes(key))
              if (!members.length) return null
              return (
                <section className="card" key={group}>
                  <h3>{group}</h3>
                  {members.map(([key, label, Icon]) => (
                    <Row
                      key={key}
                      title={key === 'calendars' ? 'Connected calendars' : label}
                      note={key === 'appSettings' ? enabledApps(d) : undefined}
                      current={key === name}
                      onClick={() => open(key)}
                      icon={<Icon />}
                    >
                      {key === 'weather' && (
                        <span className="value">{d.household.weather_place || 'Off'}</span>
                      )}
                    </Row>
                  ))}
                  {group === 'Calendars' && <NewCalendar />}
                </section>
              )
            })
          : shown.map(([key, label, Icon]) => (
              <button
                type="button"
                key={key}
                onClick={() => open(key)}
                className="line"
                aria-current={key === name ? 'page' : undefined}
              >
                <Icon />
                {label}
              </button>
            ))}
        {!shown.length && <Message>No matching settings.</Message>}
      </aside>
      <section className="settingsDetail">
        <header className="line">
          {!d.android && (
            <IconButton
              label="Previous setting"
              icon={ChevronLeft}
              disabled={!position}
              onClick={() => move(position - 1)}
            />
          )}
          {mac && (
            <IconButton
              label="Next setting"
              icon={ChevronRight}
              disabled={position === history.length - 1}
              onClick={() => move(position + 1)}
            />
          )}
          <h2 className="grow">{title}</h2>
          {!d.android && (
            <button type="button" className="pill" onClick={d.back}>
              Done
            </button>
          )}
        </header>
        <div className="settingsSections stack" key={name}>
          {name === 'summary' ? (
            <>
              <HouseholdSummary />
              <section className="card">
                <Row title="Customize Today" icon={<PanelLeft />} onClick={() => d.show('customize')} />
                <Row
                  title="Local demo"
                  note="Browser storage and diagnostics"
                  icon={<Monitor />}
                  onClick={() => open('about')}
                />
              </section>
            </>
          ) : name === 'devices' ? (
            <DeviceList />
          ) : name === 'people' ? (
            <section className="card">
              <People />
            </section>
          ) : name === 'appSettings' ? (
            <AppSettings />
          ) : name === 'about' ? (
            <About />
          ) : (
            <Current.Provider value={detail}>
              {name === 'askSettings' ? (
                <AskSheet />
              ) : name === 'reminders' ? (
                <Reminders />
              ) : (
                <SettingsSheet />
              )}
            </Current.Provider>
          )}
        </div>
      </section>
    </div>
  )
}
export function Settings() {
  return useDevice().wide ? <WideSettings /> : <PhoneSettings />
}
function EditHousehold() {
  const d = useDevice()
  const [home] = useState(d.household)
  const [save] = useState(householdDelivery)
  const [name, edit] = useState<string>(home.name || '')
  const [address, locate] = useState(home.address || '')
  const [zone, set] = useState(home.time_zone)
  const [week, choose] = useState(home.week_starts)
  const [search, filter] = useState('')
  const zones = timeZones(zone, search).filter((z) => z.id !== zone)
  return (
    <Sheet
      title="Household"
      disabled={!name.trim()}
      submit={() => {
        const change = changedFields(home, {
          name: name.trim(),
          address: address.trim() || null,
          time_zone: zone,
          week_starts: week,
        })
        if (!Object.keys(change).length || save(d, change)) d.close()
      }}
    >
      <Field label="Household name" value={name} change={edit} required />
      <Field label="Address" value={address} change={locate} placeholder="Fictional address" />
      <SearchBox placeholder="Find a time zone" value={search} change={filter} />
      {search && !zones.length && <small>No other matching zone.</small>}
      <Choice
        label="Time zone"
        value={zone}
        change={set}
        options={[
          [zone, zoneName(zone) + ' · ' + (zone.split('/').at(-1) ?? zone).replaceAll('_', ' ')],
          ...zones.map((z): [string, string] => [z.id, z.name + ' · ' + z.city]),
        ]}
      />
      <Choice
        label="First day of the week"
        value={week}
        change={choose}
        options={[
          ['sunday', 'Sunday'],
          ['monday', 'Monday'],
        ]}
      />
      <small>Changes apply to every copy in this browser.</small>
    </Sheet>
  )
}
const displays: [Checked<typeof shownAs>, string][] = [
  ['everything', 'Everything'],
  ['busy_only', 'Busy only'],
  ['off', 'Off'],
]
function Calendars() {
  const d = useDevice(),
    calendars = d.read('calendars').calendars
  const [pick, choose] = useState('sample-family')
  const [sharing, share] = useState<Checked<typeof shownAs>>('everything')
  const choices = calendarOptions(calendars)
  const selected = choices.find(([k]) => k === pick)?.[0] || choices[0]?.[0]
  const match = selected && matchExamples(d.read, [reading(selected, d.today, d.household.time_zone)])[0]
  const [confirm, setConfirm] = useState('')
  function takeOver(c: Calendar) {
    if (!c.key) return
    if (!d.write('take_over_calendar', { calendar: c.id, key: c.key }, false)) return
    setConfirm('')
    const from = c.read_from ? plus(c.read_from, 7) : d.today
    d.write(
      'take_calendar_reading',
      { reading: reading(c.key, from, d.household.time_zone) },
      'This device now keeps ' + c.name + ' up to date',
    )
  }
  return (
    <Sheet title="Calendars">
      <p>Local calendar examples only. No external account is connected.</p>
      {calendars.length > 0 && (
        <>
          <h3>Household calendars</h3>
          {calendars.map((c) => (
            <div key={c.id} className="card">
              <Row
                icon={<span className="calDot" style={{ backgroundColor: c.colour ?? undefined }} />}
                title={c.name}
                note={
                  c.sender_removed
                    ? 'The sending device was removed.'
                    : c.sent_here
                      ? 'From this device'
                      : 'From ' +
                        (d.read('devices').devices.find((v) => v.device === c.sent_by)?.name ||
                          'another device')
                }
              />
              {c.key && c.sent_here ? (
                <Choice
                  label={'Share ' + c.name}
                  value={c.shown_as ?? ''}
                  change={(shown_as) => {
                    if (!c.key || !shownAs(shown_as)) return
                    if (
                      d.write('set_shown_as', { key: c.key, shown_as }, 'Calendar sharing updated') &&
                      shown_as !== 'off'
                    ) {
                      const sampleDay = c.read_from ? plus(c.read_from, 7) : d.today
                      d.write(
                        'take_calendar_reading',
                        { reading: reading(c.key, sampleDay, d.household.time_zone) },
                        'Calendar sharing updated',
                      )
                    }
                  }}
                  options={displays}
                />
              ) : (
                <div className="stack smallGap">
                  <small>{displays.find(([k]) => k === c.shown_as)?.[1]}</small>
                  {c.key &&
                    d.adult &&
                    (confirm === c.id ? (
                      <>
                        <p>
                          Use this copy of {c.name} to keep the calendar up to date for everyone? The
                          previous device will stop sending updates.
                        </p>
                        <button className="solid" type="button" onClick={() => takeOver(c)}>
                          Use this device
                        </button>
                        <button className="chip" type="button" onClick={() => setConfirm('')}>
                          Cancel
                        </button>
                      </>
                    ) : (
                      <>
                        <p>Linked to this device’s example calendar.</p>
                        <button className="soft" type="button" onClick={() => setConfirm(c.id)}>
                          Keep {c.name} up to date from this device
                        </button>
                        <button
                          type="button"
                          onClick={() =>
                            d.write('unlink_local_calendar', { calendar: c.id }, 'Local link removed')
                          }
                        >
                          Unlink {c.name} here
                        </button>
                      </>
                    ))}
                </div>
              )}
              <Choice
                label="Belongs to"
                value={c.whose ?? ''}
                change={(whose) =>
                  d.write(
                    'set_calendar_whose',
                    { calendar: c.id, whose: whose || null },
                    'Calendar updated',
                  )
                }
                options={[
                  ['', 'Everyone'],
                  ...d.groups.people.map((p): [string, string] => [p.id, p.name]),
                ]}
              />
            </div>
          ))}
        </>
      )}
      {choices.length > 0 && (
        <section className="card stack">
          <h3>Add an example</h3>
          <Choice label="Calendar" value={selected} change={choose} options={choices} />
          {match && (
            <div className="stack smallGap">
              <h3>Is this the same calendar?</h3>
              <p>
                Another device already shares this name. Link the calendars to keep a single copy, or add
                a separate example below.
              </p>
              <button
                type="button"
                className="soft"
                onClick={() =>
                  d.write(
                    'link_local_calendar',
                    {
                      calendar: match.calendar,
                      key: linkedExample(d.read('events').events, match.calendar, match.key),
                    },
                    'Example linked',
                  )
                }
              >
                Link to {calendars.find((c) => c.id === match.calendar)?.name}
              </button>
            </div>
          )}
          <Choice
            label="Show as"
            value={sharing}
            change={(v) => {
              if (shownAs(v)) share(v)
            }}
            options={displays.slice(0, 2)}
          />
          <button
            type="button"
            className="solid"
            onClick={() => {
              if (!d.write('set_shown_as', { key: selected, shown_as: sharing }, false)) return
              d.write(
                'take_calendar_reading',
                { reading: reading(selected, d.today, d.household.time_zone) },
                'Example added',
              )
            }}
          >
            Use sample calendar
          </button>
        </section>
      )}
      <small>
        One device keeps each calendar up to date and sets how much it shares. Linked devices can add
        events to their local example. Other copies keep new events in Homefellow.
      </small>
      <NewCalendar />
      <button
        type="button"
        onClick={() => {
          d.setPref('calendarsHiddenUntil', plus(d.today, 7))
          d.close()
        }}
      >
        {calendars.length ? 'Done' : 'Not now'}
      </button>
    </Sheet>
  )
}
function DeviceSettings({ p }: { p: Member }) {
  const d = useDevice(),
    device = p.device
  const s = d.read('device_settings', { device }).settings
  const [name, edit] = useState(s.name || p.name || '')
  const [after, delay] = useState(String(s.rests_after))
  const [from, start] = useState(stamp(s.night_from))
  const [to, stop] = useState(stamp(s.night_to))
  const frame = s.shared || p.device_type === 'tablet' || p.device_type === 'frame'
  const change = (values: Args<'set_device_settings'>['change']) =>
    d.write('set_device_settings', { device, change: values }, 'Device settings saved')
  const layoutOn = p.shared || s.family_screen
  const seen = p.last_entry_at ? householdStamp(d, p.last_entry_at) : 'No changes yet'
  return (
    <Sheet title={p.name ?? 'Device'}>
      <section className="card">
        <Row
          title="Role"
          note={p.shared ? 'Shared by the household' : p.adult ? 'A grown-up’s own' : 'A child’s own'}
          icon={<DeviceIcon device={p} />}
        />
        {frame && d.adult && !p.adult && !p.this_device && (
          <Toggle
            label="Shared by the household"
            on={p.shared}
            note={
              p.shared
                ? p.person
                  ? 'Turn off to return it to ' + d.entity(p.person)?.name + '.'
                  : 'Turn off to choose a child on that device.'
                : 'When shared, it only shows the Family Screen.'
            }
            change={(shared) =>
              change({ shared, ...(!shared && !p.person ? { family_screen: false } : {}) })
            }
          />
        )}
        {p.person && !p.shared && (
          <Row
            title="Belongs to"
            note={d.entity(p.person)?.name}
            icon={<Face who={d.entity(p.person)} />}
          />
        )}
        <Row title="Last change" note={seen} />
      </section>
      {(d.adult || p.this_device) && (
        <Row title="Today layout" onClick={() => d.show('customize', { device })} />
      )}
      {frame && (d.adult || p.this_device) && (
        <>
          <section className="card stack smallGap">
            {p.shared ? (
              <>
                <Row title="Family Screen" note="Always on" />
                <Field label="Screen name" value={name} change={edit} />
                {name !== s.name && (
                  <button
                    type="button"
                    disabled={!name.trim()}
                    className="soft"
                    onClick={() => change({ name: name.trim() })}
                  >
                    Save name
                  </button>
                )}
              </>
            ) : (
              <Toggle
                label="Family Screen"
                on={s.family_screen}
                change={(family_screen) => change({ family_screen })}
              />
            )}
            {layoutOn &&
              (['lists', 'chores', 'todos'] as const).map((k) => (
                <Toggle
                  key={k}
                  label={'Show ' + places[k][0]}
                  on={s[k]}
                  change={(on) => change({ [k]: on })}
                />
              ))}
            {p.shared && (
              <Choice
                label="Add events"
                value={s.events_edit}
                options={[
                  ['off', 'Off'],
                  ['code', 'Grown-up code'],
                  ['anyone', 'Anyone'],
                ]}
                change={(events_edit) => change({ events_edit })}
              />
            )}
            {p.shared && d.adult && (
              <Row
                title="Grown-up code"
                note={s.code_set ? 'Set · Change or remove' : 'Not set'}
                icon={<Lock />}
                onClick={() => d.show('screenCode', { id: device })}
              />
            )}
          </section>
          {layoutOn && (
            <>
              <small>Private lists, to-dos and notes never appear on a Family Screen.</small>
              {s.calendars.length > 0 && (
                <section className="card">
                  <h3>Calendars on this screen</h3>
                  {s.calendars.map((c) => (
                    <Choice
                      key={c.calendar}
                      label={c.name ?? 'Calendar'}
                      value={c.chosen || ''}
                      change={(shown_as) =>
                        d.write(
                          'set_screen_calendar',
                          { device, calendar: c.calendar, shown_as: shown_as || null },
                          'Calendar visibility saved',
                        )
                      }
                      options={[
                        ['', 'As shared'],
                        ...displays.filter(([v]) => v !== 'everything' || c.shared_as === 'everything'),
                      ]}
                    />
                  ))}
                </section>
              )}
              <section className="card stack">
                <h3>Rest and night</h3>
                <Field
                  label="Rest after (minutes)"
                  type="number"
                  min="1"
                  max="120"
                  value={after}
                  change={delay}
                />
                <div className="two">
                  <Field label="Night from" value={from} type="time" change={start} />
                  <Field label="Until" value={to} type="time" change={stop} />
                </div>
                <small>Set the two times equal to turn night mode off.</small>
                <button
                  className="soft"
                  type="button"
                  disabled={!from || !to || !Number.isInteger(+after) || +after < 1 || +after > 120}
                  onClick={() =>
                    change({ rests_after: +after, night_from: minute(from), night_to: minute(to) })
                  }
                >
                  Save times
                </button>
              </section>
            </>
          )}
        </>
      )}
      {d.adult && (
        <button
          type="button"
          className="danger"
          onClick={() => d.show('removeDevice', { p: decode(removalTarget, p) })}
        >
          Remove device
        </button>
      )}
    </Sheet>
  )
}
function ScreenCode() {
  const d = useDevice(),
    device = layer(d.sheet, 'screenCode').id
  const [code, set] = useState(''),
    [confirm, check] = useState('')
  const existing = d.read('device_settings', { device }).settings.code_set
  const valid = code.length === 4 && code === confirm
  function save(value?: string) {
    if (
      d.write('set_screen_code', { device, code: value ?? null }, value ? 'Code saved' : 'Code removed')
    )
      d.close()
  }
  return (
    <Sheet title="Grown-up code" submit={() => save(code)} disabled={!valid}>
      <p>Choose four digits for this fictional screen. Use a made-up code, never a real passcode.</p>
      <label className="field">
        New code
        <input
          type="password"
          inputMode="numeric"
          autoComplete="new-password"
          maxLength={4}
          value={code}
          onChange={(e) => set(e.target.value.replace(/\D/g, ''))}
        />
      </label>
      <label className="field">
        Confirm code
        <input
          type="password"
          inputMode="numeric"
          autoComplete="new-password"
          maxLength={4}
          value={confirm}
          onChange={(e) => check(e.target.value.replace(/\D/g, ''))}
        />
      </label>
      {confirm.length === 4 && !valid && <p className="danger">Those codes don’t match.</p>}
      {existing && (
        <button type="button" className="danger" onClick={() => save()}>
          Remove code
        </button>
      )}
    </Sheet>
  )
}
function Invite() {
  const d = useDevice()
  const own = !!d.sheet?.own
  const [near, approach] = useState(!!d.sheet?.near)
  const [instead, setLink] = useState<Offer>()
  const [waiting, catchingUp] = useState(false)
  const [role, select] = useState('adult')
  const [person, choose] = useState<string>(d.sheet?.person || '')
  const [type, kind] = useState('phone')
  const [name, edit] = useState('')
  const [joined, ready] = useState<number>()
  const candidates = d.groups.people.filter((p) =>
    role === 'child' ? p.kind === 'child' : p.kind !== 'child',
  )
  const who = d.entity(person)
  const screen = role === 'shared'
  const label = name.trim() || (screen ? 'Kitchen' : (who?.name || 'Person') + '’s ' + type)
  function pair() {
    if (
      d.write(
        'pair',
        {
          name: label,
          own,
          person: person || undefined,
          shared: screen,
          adult: role === 'adult',
          tablet: type === 'tablet',
          computer: type === 'computer',
        },
        'Device joined',
      )
    ) {
      const index = d.home.count - 1
      ready(index)
    }
  }
  if (joined != null)
    return (
      <Sheet title="Device joined">
        <h2>{label}</h2>
        <p>
          This copy has its own keys and store in the browser. It shares the household’s local mailbox.
        </p>
        {waiting && (
          <p role="status">Some changes are still on the way. Keep both devices here and resume sync.</p>
        )}
        <button
          className="solid"
          type="button"
          onClick={() => {
            d.finish()
            d.switchDevice(joined)
          }}
        >
          Open this device
        </button>
        {screen && (
          <button
            type="button"
            className="soft"
            onClick={() => d.show('screenCode', { id: d.home.read(joined, 'status').device })}
          >
            Set a grown-up code
          </button>
        )}
      </Sheet>
    )
  if (near)
    return (
      <Sheet key="near" title="Add a device side by side">
        <Nearby
          visible={d.active}
          house={d.home}
          owner={d.index}
          initialKind={type}
          name={name}
          assign={own ? 'own' : screen ? 'screen' : role === 'child' ? 'children' : 'choose'}
          linkInstead={
            own || screen || d.sheet?.near
              ? undefined
              : async () => {
                  setLink(await issueInvitation(d.home, d.index, role === 'adult'))
                  approach(false)
                }
          }
          joined={(i, label, shared, waiting) => {
            edit(label)
            select(shared ? 'shared' : 'adult')
            catchingUp(waiting)
            ready(i)
          }}
          cancel={() => (d.sheet?.near ? d.close() : approach(false))}
        />
      </Sheet>
    )
  return (
    <Sheet title={own ? 'Set up a new phone of mine' : 'Invite someone'}>
      {own ? (
        <section className="card">
          <Row title={who?.name} icon={<Face who={who} />} note="This new phone will be yours too." />
          <p>The household goes straight across. The new phone won’t need to ask who you are.</p>
          <button className="soft" type="button" onClick={() => approach(true)}>
            Set up side by side
          </button>
        </section>
      ) : (
        <>
          <h2>Who’s it for?</h2>
          <section className="card">
            {[
              ['adult', 'A grown-up’s phone', 'Can invite people and manage the home.'],
              ['child', 'A child’s phone', 'Can add and tick things.'],
              ['shared', 'A Family Screen', 'Shared by the household. No personal Ask.'],
            ].map(([key, title, note]) => (
              <Row
                key={key}
                title={title}
                note={note}
                arrow={false}
                onClick={() => {
                  select(key)
                  setLink(undefined)
                  choose('')
                  edit('')
                }}
              >
                {role === key && <Check />}
              </Row>
            ))}
          </section>
          {!screen && (
            <InviteActions
              key={role}
              house={d.home}
              index={d.index}
              adult={role === 'adult'}
              initialLink={instead}
            />
          )}
          <button
            type="button"
            className="soft"
            onClick={() => {
              setLink(undefined)
              approach(true)
            }}
          >
            {screen ? 'Set up side by side' : 'They’re here with me'}
          </button>
          {!screen && (
            <>
              <h3>Who will use it?</h3>
              <div className="wrap">
                {candidates.map((p) => (
                  <button
                    type="button"
                    className="chip"
                    key={p.id}
                    aria-pressed={person === p.id}
                    onClick={() => choose(p.id)}
                  >
                    <Face who={p} />
                    {p.name}
                  </button>
                ))}
              </div>
              {!candidates.length && (
                <button type="button" className="soft" onClick={() => d.go('home')}>
                  Add someone in Household
                </button>
              )}
              <Choice label="Device type" value={type} change={kind} options={personalDevices} />
            </>
          )}
        </>
      )}
      <Field label="Device name" value={name} change={edit} placeholder={label} />
      <p>
        This creates and accepts a single-use invitation between simulated devices in this browser. No
        message is sent.
      </p>
      <button
        type="button"
        className="solid"
        disabled={d.home.paused || (!screen && !who)}
        onClick={pair}
      >
        Join local device
      </button>
      {d.home.paused && <small>{resumeSync}</small>}
      {!own && (
        <button type="button" className="soft" onClick={d.close}>
          Later
        </button>
      )}
    </Sheet>
  )
}
function moveSteps(d: DeviceState, id: string) {
  const devices = d
    .read('devices')
    .devices.filter((p) => p.person === id && !p.this_device && !p.removed_at)
  const recovery = d.read('recovery_info')
  const revision = d.read('entity_page', { entity: id, today: d.today }).page.edit_revision
  return {
    devices,
    revision,
    recovery,
    guard: JSON.stringify([revision, recovery.version, devices.map((p) => [p.device, p.name, p.adult])]),
  }
}
function MoveUnlock() {
  const [deliver] = useState(pageDelivery)
  const d = useDevice(),
    s = d.sheet!
  const [problem, report] = useState('')
  const person = d.groups.people.find(
    (p) => p.id === s.id && p.lives_here !== false && p.id !== d.me?.id,
  )
  const plan = person && d.adult ? moveSteps(d, person.id) : null
  if (problem || !plan || !person || plan.guard !== s.guard)
    return (
      <Sheet title="Someone moving out">
        <p>
          {problem ||
            'This person or their devices changed. Review the latest details before continuing.'}
        </p>
      </Sheet>
    )
  const chosen = plan.devices.filter((p) => s.remove.includes(p.device))
  function move() {
    if (!person || !plan || !d.active || d.home.paused || d.home.syncError) return
    // Removing an adult who holds the code rotates it atomically in the core.
    // With no such removal, the native clients make fresh words first.
    if (
      !(plan.recovery.has_code && chosen.some((p) => p.adult)) &&
      !d.write('new_recovery_demo', {}, false)
    )
      return
    for (const p of chosen)
      if (!d.write('remove', { device: p.device }, false)) {
        report('This move couldn’t finish. Check Recovery code and Devices before continuing.')
        return
      }
    if (!deliver(d, leavingPage(person.id, plan.revision), false)) {
      report('The recovery code and device access changed. Review where this person lives in Household.')
      return
    }
    d.finish()
    const version = d.read('recovery_info').version
    if (version === null) return d.alert('Open Recovery again to review the current code.')
    d.show('recoveryWords', { version, mustKeep: true })
  }
  return (
    <Sheet title="Confirm move" closeLabel="Cancel">
      <section className="card stack">
        <Lock aria-hidden="true" />
        <h2>Unlock to finish {person.name}’s move.</h2>
        <p>
          This practice unlock updates the demo recovery code, removes the checked devices and marks{' '}
          {person.name} as living elsewhere.
        </p>
        {chosen.map((p) => (
          <strong key={p.device}>Remove {p.name}</strong>
        ))}
        {!chosen.length && <strong>No devices will be removed.</strong>}
        {plan.devices.length > chosen.length && <p>Unchecked devices keep access to the home.</p>}
        {(d.home.paused || d.home.syncError) && <small>{d.home.syncError || resumeSync}</small>}
        <button
          type="button"
          className="solid"
          disabled={d.home.paused || !!d.home.syncError}
          onClick={move}
        >
          Unlock demo
        </button>
      </section>
    </Sheet>
  )
}
function MoveOut() {
  const d = useDevice(),
    s = d.sheet!
  const people = d.groups.people.filter((p) => p.id !== d.me?.id && p.lives_here !== false)
  const [id, select] = useState(s.id || '')
  const [keep, exclude] = useState<string[]>([])
  const person = people.find((p) => p.id === id)
  const plan = person ? moveSteps(d, person.id) : null
  const devices = plan?.devices || []
  const go = () =>
    d.show('moveUnlock', {
      id,
      guard: plan?.guard,
      remove: devices.filter((p) => !keep.includes(p.device)).map((p) => p.device),
    })
  return (
    <Sheet title="Someone moving out">
      {person ? (
        <>
          <h2>{person.name} is moving out</h2>
          <section className="card stack">
            <h3>1. Make a new recovery code</h3>
            <p>The previous code and backups made with it will stop working.</p>
          </section>
          <section className="card stack">
            <h3>2. Remove {person.name}’s devices</h3>
            {devices.map((p) => (
              <Toggle
                key={p.device}
                label={p.name ?? 'Device'}
                on={!keep.includes(p.device)}
                change={(on) => exclude(on ? keep.filter((v) => v !== p.device) : [...keep, p.device])}
              />
            ))}
            {!devices.length && <small>No active devices.</small>}
          </section>
          <section className="card stack">
            <h3>3. Mark {person.name} as living elsewhere</h3>
            <p>Their page stays in Household.</p>
          </section>
          <button
            className="solid"
            type="button"
            disabled={d.home.paused || !!d.home.syncError}
            onClick={go}
          >
            Do all three
          </button>
          {(d.home.paused || d.home.syncError) && <small>{d.home.syncError || resumeSync}</small>}
        </>
      ) : (
        <>
          <h2>Who’s moving out?</h2>
          {people.map((p) => (
            <Row key={p.id} title={p.name} icon={<Face who={p} />} onClick={() => select(p.id)} />
          ))}
          {!people.length && (
            <Message>Another grown-up can manage your own move from their phone.</Message>
          )}
        </>
      )}
    </Sheet>
  )
}
export function SettingsSheet() {
  const d = useDevice(),
    s = d.sheet!
  switch (s.name) {
    case 'licences':
      return (
        <Sheet title="Licences">
          <Licences />
        </Sheet>
      )
    case 'about':
      return (
        <Sheet title="About">
          <About />
        </Sheet>
      )
    case 'weather':
      return <WeatherSettings />
    case 'timeZone':
      return <TimeZonePage />
    case 'household':
      return <EditHousehold />
    case 'people':
      return (
        <Sheet title="People">
          <section className="card">
            {d.groups.people.map((p) => (
              <Row
                key={p.id}
                icon={<Face who={p} />}
                title={p.name}
                note={p.kind_label}
                onClick={() => d.push('entity', { id: p.id })}
              />
            ))}
          </section>
        </Sheet>
      )
    case 'devices':
      return (
        <Sheet title="Devices">
          <DeviceList />
        </Sheet>
      )
    case 'settingsDevice': {
      const p = d.read('devices').devices.find((p) => p.device === s.id)
      return p && !p.removed_at ? (
        p.node ? (
          <HubSettings member={p} />
        ) : (
          <DeviceSettings p={p} />
        )
      ) : (
        <Sheet title="Devices">
          <p>This device has been removed.</p>
        </Sheet>
      )
    }
    case 'recovery':
      return <Recovery />
    case 'newRecovery':
    case 'recoveryWords':
      return <RecoveryWords />
    case 'pair':
      return <Invite />
    case 'calendars':
      return <Calendars />
    case 'movingOut':
      return <MoveOut />
    case 'moveUnlock':
      return <MoveUnlock />
    case 'screenCode':
      return <ScreenCode />
    case 'resetLocal': {
      const same = d.resetLocal && s.device === d.status.device && d.home.onlyCopy(d.index) === s.only
      return (
        <Confirm
          title="Reset this Mac’s local household?"
          label="Reset local household"
          cancelLabel="Cancel"
          blocked={
            !same
              ? 'This device changed. Go back and check it before resetting.'
              : d.home.error ||
                (d.home.pending || d.home.catchingUp
                  ? 'Wait for the current save to finish.'
                  : undefined)
          }
          text={
            s.only
              ? 'This is the only copy. Resetting erases this household, its photos, chats, demo keys and local backup. You won’t be able to open its exported backups. The Riveras stay separate. This can’t be undone.'
              : 'This erases this device’s local copy, chats, photos, demo keys and unsent changes. The other devices keep their copies and the household backup. You’ll need a new invitation to rejoin. This can’t be undone.'
          }
          action={() => {
            if (!same) return
            d.close()
            d.resetLocal?.(s.only)
          }}
        />
      )
    }
    case 'removeDevice': {
      const target =
        d.adult && d.read('devices').devices.find((p) => p.device === s.p.device && !p.removed_at)
      if (
        !target ||
        target.name !== s.p.name ||
        target.person !== s.p.person ||
        target.shared !== s.p.shared
      )
        return (
          <Sheet title="Devices">
            <p>This device changed. Review the latest details before removing it.</p>
          </Sheet>
        )
      return (
        <Confirm
          blocked={d.home.syncError || (d.home.paused ? resumeSync : undefined)}
          title={'Remove ' + s.p.name + '?'}
          cancelLabel="Cancel"
          label="Remove"
          text={
            'This demo device will stop receiving household changes.' +
            (!s.p.shared && !s.p.node ? ' Its last Home pages stay on that device.' : '') +
            (s.p.adult ? ' Your recovery code will change if you have one.' : '') +
            ' It needs a new invitation to come back.'
          }
          action={() => {
            if (d.write('remove', { device: s.p.device }, 'Device removed')) {
              if (s.replacement) {
                d.home.replacements.delete(d.status.device)
                d.setPref('replacement', '')
              }
              d.finish()
            }
          }}
        />
      )
    }
    default:
      return (
        <Sheet
          title={s.library ? 'Household apps' : 'Settings'}
          closeLabel={s.library ? 'Done' : undefined}
        >
          <AppSettings />
        </Sheet>
      )
  }
}
