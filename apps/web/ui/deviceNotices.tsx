import { mergeNotice } from './pageEdits'
import { undoEntries } from './undoActions'
import { type Layer } from './sheets'
import { type Page as PageRoute } from './destinations'
import { screenUndoWindow, undoRecentChore } from './choreActions'
import { useRewardPreview } from './rewardNotice'
import { useReminders } from './reminders'
import { useState, useEffect } from 'react'
import { WifiOff, X } from 'lucide-react'
import { type Route, type DeviceState, type AddedItem, type DateTask } from './deviceContext'
import { IconButton } from './toolbar'
import { scenario } from './store'
import type { DeviceReading } from './deviceReading'
/** Notice state belongs to one pane. A hidden sheet can delay the timer. */
export function useFeedback(reading: DeviceReading) {
  const { home, status } = reading
  const [toast, say] = useState<
    | {
        message: string
        joined?: boolean
        entry?: string | string[]
        added?: AddedItem
        task?: DateTask
        servicePage?: Route
        list?: string
        householdItem?: string
      }
    | undefined
  >(() => mergeNotice(reading))
  useEffect(() => {
    home.mergeNotices.delete(status.device)
  }, [home, status.device])
  const alert: DeviceState['alert'] = (message, entry, added, task) =>
    say({ message, entry, added, task })
  return { toast, say, alert }
}
export type Feedback = ReturnType<typeof useFeedback>

export function undoNotice(d: DeviceState, { toast, alert }: Feedback) {
  const { shared, recentChores } = d
  const entries = toast?.entry
  if (!entries) return
  if (shared && typeof entries === 'string' && recentChores.has(entries)) {
    if (!undoRecentChore(d, entries)) alert('A grown-up can take back a star.')
    return
  }
  if (undoEntries(d, entries)) alert('Undone')
}

export function pageFeedback(
  reading: DeviceReading,
  route: PageRoute,
  sheet: Layer | undefined,
  { toast, say }: Feedback,
  undo: () => void,
): Pick<
  DeviceState,
  | 'syncNote'
  | 'savedVisit'
  | 'serviceFeedback'
  | 'listActivity'
  | 'recentItem'
  | 'savedInArea'
  | 'clearNotice'
> {
  const { home, shared, status, entity, offline, waiting } = reading
  const serviceFeedback =
    !sheet &&
    toast?.servicePage === route &&
    !home.error &&
    !shared &&
    status.role === 'grown_up' &&
    !!route.id &&
    !entity(route.id)?.left
  return {
    syncNote:
      !shared &&
      (offline && waiting && !home.syncError ? (
        <small className="line syncNote" role="status">
          <WifiOff />
          Sync paused. Changes will go out when you resume.
        </small>
      ) : home.catchingUp && route.name === 'today' ? (
        <small className="line syncNote" role="status">
          Catching up…
        </small>
      ) : null),
    savedVisit: (message, entry) => say({ message, entry, servicePage: route }),
    serviceFeedback: serviceFeedback ? (
      <div className="visitFeedback line" role="status">
        <small className="grow">{home.pending ? 'Saving…' : toast.message}</small>
        <button type="button" className="soft" onClick={undo}>
          Undo
        </button>
      </div>
    ) : undefined,
    listActivity: (list, message, entry) => say({ list, message, entry }),
    recentItem: toast?.list
      ? { list: toast.list, message: toast.message, undo: toast.entry ? undo : undefined }
      : undefined,
    savedInArea: (message, householdItem, entry) => say({ message, householdItem, entry }),
    clearNotice: () => say(undefined),
  }
}

export function useDeviceAnnouncements(d: DeviceState, { toast, say }: Feedback) {
  const { active, shared, route, sheet, read, household, pref, setPref } = d
  const waitingForReminderChoice = !!toast?.added && sheet?.name === 'reminders'
  useEffect(() => {
    if (!toast || waitingForReminderChoice) return
    const id = setTimeout(() => say(undefined), shared ? screenUndoWindow : 8000)
    return () => clearTimeout(id)
  }, [toast, shared, waitingForReminderChoice])
  // As on a phone, the first roster is the baseline. Announce a new
  // personal device only when its owner has actually picked a name.
  const roster = !shared && active && !scenario ? read('devices').devices : undefined
  useEffect(() => {
    if (!roster) return
    const seen = pref<string[] | null>('devicesSeen', null)
    const added = roster.filter(
      (p) => !p.this_device && !p.removed_at && p.person && !seen?.includes(p.device),
    )
    if (seen && !added.length) return
    const newest = added.at(-1)
    if (seen && newest && sheet?.name !== 'pair' && route.section !== 'pair') {
      if (toast || sheet) return
      say({
        message:
          (newest.name || 'A new phone') +
          ' joined ' +
          (household.name?.replace(/^The /, 'the ') || 'your home') +
          '.',
        joined: true,
      })
    }
    setPref('devicesSeen', [...(seen ?? []), ...added.map((p) => p.device)])
  }, [roster, toast, sheet, route.section])
  return waitingForReminderChoice
}

export function useNotice(
  d: DeviceState,
  { toast, say }: Feedback,
  undo: () => void,
  options: {
    blocked: boolean
    behindDay?: PageRoute
    waitingForReminderChoice: boolean
    wideFor: (name: string) => boolean
  },
) {
  const { shared, home, sheet, route, entity, push, show } = d
  const { blocked, behindDay, waitingForReminderChoice, wideFor } = options
  const mac = d.layout === 'mac'
  const free = !toast && !home.error && !blocked
  const reward = useRewardPreview(d, free)
  const reminders = useReminders(d, free && !reward)
  // Ask keeps its composer at the foot of the window. An Undo or Copy
  // confirmation needs its own row there, including on the Mac.
  const inlineNotice = !shared && (!mac || route.name === 'ask')
  const destination =
    !shared && route.name !== 'entity' && toast?.householdItem && entity(toast.householdItem)
      ? toast.householdItem
      : undefined
  const fromQuestion = sheet?.name === 'moreQuestions' && destination
  const added = toast?.added
  const addedDay = added?.day
  const notice =
    toast && !home.error && !toast.list ? (
      <div role="status" className="toast">
        {fromQuestion ? (
          <button
            type="button"
            className="filedNote"
            disabled={home.pending}
            onClick={() => push('entity', { id: fromQuestion })}
          >
            <span>{home.pending ? 'Saving…' : toast.message}</span>
            {!home.pending && <strong>Open</strong>}
          </button>
        ) : (
          <span>{home.pending ? 'Saving…' : toast.message}</span>
        )}
        {toast.joined && !shared && (
          <button
            onClick={() => {
              say(undefined)
              push('settings', { section: 'devices' })
              if (!wideFor('settings')) show('devices')
            }}
          >
            View devices
          </button>
        )}
        {added && 'todo' in added && !shared
          ? !waitingForReminderChoice && (
              <button onClick={() => show('todo', { id: added.id })}>View to-do</button>
            )
          : addedDay &&
            !behindDay && <button onClick={() => push('day', { date: addedDay })}>View day</button>}
        {toast.task && entity(toast.task.about) && !shared && (
          <button onClick={() => show('newTodo', toast.task)}>Add a to-do for this</button>
        )}
        {destination && !fromQuestion && (
          <button onClick={() => push('entity', { id: destination })}>Open</button>
        )}
        {toast.entry && <button onClick={undo}>Undo</button>}
        <IconButton label="Dismiss" icon={X} onClick={() => say(undefined)} />
      </div>
    ) : (
      (reward ?? reminders.notice)
    )
  return { reminders, inlineNotice, notice }
}

export function useScreenGuide(d: DeviceState, destination?: string) {
  const { active, shared, home, status, pref, setPref, show } = d
  useEffect(() => {
    if (!active || !shared) return
    if (home.frameGuides.delete(status.device) || pref('showGuide', false)) {
      setPref('showGuide', false)
      if (!destination || destination === 'today') show('help')
    }
  }, [active, shared, status.device])
}
