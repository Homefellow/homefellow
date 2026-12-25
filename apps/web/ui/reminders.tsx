import { useEffect, useRef, useState } from 'react'
import { AlarmClock, Sun, X } from 'lucide-react'
import { Field, Toggle } from './formControls'
import { IconButton } from './toolbar'
import { Message, Row } from './tableRows'
import { Sheet } from './actionSheet'
import { useDevice, type DeviceState } from './deviceContext'
import type { Checked } from './decode'
import type { plannedNotification } from './contracts/planning'
import { format, time } from './date'
import { finishTodo } from './todoActions'
import { permission, requestAlerts, skipAlert, useBrowserAlert, type AlertMode } from './deviceAlerts'

export const morningDefault = '08:00'

// This offer belongs to one device, after saving a dated to-do. Opening
// Settings alone needn't suppress it. Declining defers it for seven days.
export function offerReminders(d: DeviceState) {
  if (d.shared || !d.pref('reminders', true) || d.pref('reminderRead', false)) return
  if (Date.now() < d.pref('remindersAfter', 0)) return
  d.show('reminders', { offer: true })
}

function Offer({
  preview,
  enable,
  pending,
}: {
  preview: () => void
  enable: () => void
  pending: boolean
}) {
  const d = useDevice()
  function later() {
    d.setPref('remindersAfter', Date.now() + 7 * 86400000)
    d.close()
  }
  return (
    <Sheet title="Reminders" close={later} dismiss={later} center>
      <h2>Homefellow can remind you the morning something is due.</h2>
      <p>
        {permission() === 'unavailable'
          ? 'Keep this tab open for reminders here. No system notifications.'
          : 'Keep this tab open. Titles can appear on your lock screen. No system notifications are queued.'}
      </p>
      <button type="button" className="solid sun" disabled={pending} onClick={enable}>
        <Sun />
        Turn on reminders
      </button>
      <button type="button" className="soft" disabled={pending} onClick={preview}>
        Preview reminders
      </button>
      <button type="button" disabled={pending} onClick={later}>
        Not now
      </button>
    </Sheet>
  )
}

type Planned = Checked<typeof plannedNotification>

function body(p: Planned) {
  if (p.repeats) return 'Due this week'
  return p.due === p.at.slice(0, 10) ? 'Due today' : 'Due ' + format(p.due)
}

function plan(d: DeviceState, at: string, now = d.wall): Planned[] {
  const [hour, minute] = at.split(':').map(Number)
  return d.read('notification_plan', { now, hour, minute }).plan.schedule
}

function stillPlanned(schedule: Planned[], seen: Planned) {
  return schedule.some(
    (p) =>
      p.id === seen.id &&
      p.revision === seen.revision &&
      p.due === seen.due &&
      p.time_zone === seen.time_zone,
  )
}

function finish(d: DeviceState, item: Planned, skip: boolean) {
  const { revision, due, time_zone, todo, repeats } = item
  return finishTodo(d, { id: todo, repeats }, { skip, reminder: { revision, due, time_zone } })
}

type Batch = { key: string; from: string; items: Planned[] }
type Choice = 'open' | 'done' | typeof skipAlert

function BrowserReminder({ item, act }: { item: Planned; act: (action: Choice) => void }) {
  const d = useDevice()
  useBrowserAlert(
    d,
    { id: item.id, title: item.title, body: body(item), task: true, repeats: item.repeats },
    act,
  )
  return null
}

// Only fire a reminder the active device actually had in its future plan.
// Re-read that plan from the same wall minute on each store revision: a
// completion, reassignment, moved event or removal invalidates stale clicks.
export function useReminders(d: DeviceState, free: boolean) {
  const at = d.pref('morning', morningDefault)
  const watching =
    d.active &&
    !d.shared &&
    d.status.state === 'member' &&
    !!d.me &&
    ['grown_up', 'child'].includes(d.status.role) &&
    d.pref('reminders', true) &&
    d.pref<AlertMode>('alertMode', 'preview') !== 'preview'
  const key = [d.status.device, d.status.person, d.household.time_zone, at].join('/')
  const previous = useRef<Batch | undefined>(undefined)
  const [batch, set] = useState<Batch>()
  const [requested, open] = useState<string>()
  const schedule = watching ? plan(d, at) : undefined
  useEffect(() => {
    const old = previous.current
    previous.current = schedule && { key, from: d.wall, items: schedule }
    if (!schedule || old?.key !== key || d.wall < old.from) {
      set(undefined)
      open(undefined)
      return
    }
    if (old.from === d.wall) return
    const items = old.items.filter((p) => p.at <= d.wall && p.at.startsWith(d.today))
    if (items.length) set({ key, from: old.from, items })
  }, [key, schedule, d.wall])
  const live = watching && batch?.key === key ? plan(d, at, batch.from) : []
  const alerts = (batch?.items ?? []).filter(
    (item) => item.at.startsWith(d.today) && stillPlanned(live, item),
  )
  useEffect(() => {
    if (batch && alerts.length !== batch.items.length)
      set(alerts.length ? { ...batch, items: alerts } : undefined)
    if (requested && !alerts.some((a) => a.id === requested)) open(undefined)
  }, [batch, alerts.length, requested])
  function dismiss(id: string) {
    set((old) => {
      if (!old) return
      const items = old.items.filter((p) => p.id !== id)
      return items.length ? { ...old, items } : undefined
    })
  }
  function act(id: string, action: Choice) {
    const current = alerts.find((a) => a.id === id)
    if (!current) return
    if (action === 'open') open(id)
    else if (finish(d, current, action === skipAlert)) dismiss(id)
  }
  // An OS click may arrive while an unrelated draft is open. Keep the
  // requested to-do until it is safe to open rather than replacing the draft.
  useEffect(() => {
    if (!requested || !free || d.sheet) return
    const current = alerts.find((a) => a.id === requested)
    if (current) {
      d.show('todo', { id: current.todo })
      dismiss(requested)
    }
    open(undefined)
  }, [requested, free, d.sheet])
  const first = alerts[0]
  return {
    system: alerts.map((item) => (
      <BrowserReminder
        key={item.id + item.revision}
        item={item}
        act={(action) => act(item.id, action)}
      />
    )),
    notice:
      first && free && !d.sheet ? (
        <div role="status" className="toast morningReminder">
          <span>
            <b>{first.title}</b> {body(first)}
            {alerts.length > 1 && ' · ' + (alerts.length - 1) + ' more'}
          </span>
          <button onClick={() => act(first.id, 'open')}>View to-do</button>
          <button onClick={() => act(first.id, 'done')}>Done</button>
          {first.repeats && <button onClick={() => act(first.id, skipAlert)}>Skip this time</button>}
          <IconButton label="Dismiss reminder" icon={X} onClick={() => dismiss(first.id)} />
        </div>
      ) : null,
  }
}

export function delivery(d: DeviceState) {
  const mode = d.pref<AlertMode>('alertMode', 'preview')
  if (!d.pref('reminders', true)) return 'Reminders are off on this device.'
  if (mode === 'preview') return 'Preview only. No system notifications are scheduled.'
  if (mode === 'browser' && permission() === 'granted')
    return 'Show alerts while this device is open in the browser.'
  return 'Show reminders in this tab while this device is open.'
}

// A reminder may have moved or disappeared on another device since a
// long press. Only act on a row that is still in this device's current plan.
function Actions({ task }: { task?: Planned }) {
  const d = useDevice()
  const complete = (skip = false) => {
    if (task && finish(d, task, skip)) d.close()
  }
  return (
    <Sheet title="Reminder" closeLabel="Close">
      {task ? (
        <>
          <h2>{task.title}</h2>
          <button type="button" className="solid" onClick={() => complete()}>
            Done
          </button>
          {task.repeats && (
            <button type="button" className="soft" onClick={() => complete(true)}>
              Skip this time
            </button>
          )}
        </>
      ) : (
        <Message>This reminder is no longer in the plan.</Message>
      )}
    </Sheet>
  )
}

export function Reminders() {
  const d = useDevice()
  const sheet = d.sheet?.name === 'reminders' ? d.sheet : undefined
  const [offer, prompt] = useState(!!sheet?.offer)
  const [enabled, toggle] = useState<boolean>(!!sheet?.reminder || d.pref('reminders', true))
  const [at, change] = useState<string>(sheet?.at || d.pref('morning', morningDefault))
  const [mode, choose] = useState<AlertMode>(d.pref('alertMode', 'preview'))
  const [pending, wait] = useState(false)
  const [allowed, allow] = useState(permission)
  const [issue, failed] = useState(d.pref('alertIssue', false))
  const active = useRef(false)
  useEffect(() => {
    active.current = d.active
    const readPermission = () => allow(permission())
    window.addEventListener('focus', readPermission)
    return () => {
      active.current = false
      window.removeEventListener('focus', readPermission)
    }
  }, [d.active])
  async function enable() {
    if (pending) return
    wait(true)
    const result = await requestAlerts()
    wait(false)
    if (!active.current) return
    const next = result === 'granted' ? 'browser' : 'tab'
    choose(next)
    allow(result)
    failed(false)
    if (offer) {
      d.setPref('reminderRead', true)
      d.setPref('alertMode', next)
      d.setPref('alertIssue', false)
      prompt(false)
    }
  }
  if (offer)
    return (
      <Offer
        pending={pending}
        enable={enable}
        preview={() => {
          d.setPref('reminderRead', true)
          prompt(false)
        }}
      />
    )
  // The live tab can deliver a reminder as the minute arrives. It cannot
  // acknowledge an advance system schedule to notifications_scheduled.
  const schedule = enabled && at ? plan(d, at) : []
  if (sheet?.reminder) {
    const seen = sheet.reminder
    return <Actions task={stillPlanned(schedule, seen) ? seen : undefined} />
  }
  function save() {
    d.setPref('reminders', enabled)
    d.setPref('alertMode', mode)
    d.setPref('alertIssue', issue)
    if (at) d.setPref('morning', at)
    d.setPref('reminderRead', true)
    d.close()
  }
  return (
    <Sheet title="Reminders" submit={save} label="Done" disabled={pending || (enabled && !at)}>
      <p>Preview the plan for this device. No system notifications are scheduled in advance.</p>
      {d.adult && d.appAccess.has('chores') && (
        <small>
          With reminders on, you’ll see a preview here in the app when someone reaches a reward.
        </small>
      )}
      <Toggle label="Reminders" on={enabled} change={toggle} />
      <Field label="Morning time" disabled={!enabled} type="time" value={at} change={change} />
      {enabled && (
        <section className="card stack reminderChoices">
          <Toggle
            label="Show in this tab"
            on={mode !== 'preview'}
            change={(on) => choose(on ? 'tab' : 'preview')}
          />
          {mode !== 'preview' && (
            <>
              <small>
                Keep this device open in the browser. If the tab is asleep, reminders may be late.
              </small>
              {allowed === 'unavailable' ? (
                <small>Browser alerts aren’t available here. Reminders will appear in this tab.</small>
              ) : allowed === 'denied' ? (
                <small>
                  Browser alerts are blocked. You can allow them in your browser settings. Reminders will
                  appear in this tab.
                </small>
              ) : mode === 'browser' && allowed === 'granted' ? (
                <Toggle
                  label="Browser alerts"
                  note="Titles may appear on your lock screen."
                  on
                  change={() => choose('tab')}
                />
              ) : (
                <>
                  {issue && (
                    <small>
                      The last browser alert couldn’t be shown. Reminders still appear in this tab.
                    </small>
                  )}
                  <small>With browser alerts, titles may appear on your lock screen.</small>
                  <button type="button" className="soft" disabled={pending} onClick={enable}>
                    Allow browser alerts
                  </button>
                </>
              )}
            </>
          )}
        </section>
      )}
      <section className="card" aria-label="Upcoming reminders">
        <h3>Upcoming reminders</h3>
        {schedule.map((p) => (
          <Row
            key={p.id}
            icon={<AlarmClock />}
            title={p.title}
            note={format(p.at) + ' · ' + time(p.at) + ' · ' + body(p)}
            onClick={() => d.show('todo', { id: p.todo })}
            onMenu={() => d.show('reminders', { reminder: p, at })}
          />
        ))}
        {!schedule.length && <Message>No upcoming reminders.</Message>}
      </section>
      {!!schedule.length && <small>Hold a reminder for quick actions.</small>}
    </Sheet>
  )
}
