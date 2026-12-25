import type { Checked } from './decode'
import { editableTodo, todoTiming } from './contracts/planning'
import { layer } from './sheets'
import { offerReminders } from './reminders'
import { PersonalText, TaskAssignee, TaskAboutField } from './personalFields'
import { useTaskTiming, showingOptions } from './taskTiming'
import { useRowMenu } from './swipe'
import { useState, type ComponentProps } from 'react'
import {
  CalendarDays,
  Check,
  Plus,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  SkipForward,
} from 'lucide-react'
import { Choice, Field, PeoplePicker, Toggle } from './formControls'
import { Face } from './faces'
import { More } from './toolbar'
import { Row } from './tableRows'
import { Sheet } from './actionSheet'
import { useDevice } from './deviceContext'
import { readAgenda, when } from './todayReading'
import { dayDate, format, plus, time, week } from './date'
import type { AgendaItem } from './todayReading'
import { draftChanges } from './changes'
import {
  changeTodo,
  removeTodo,
  todoDelivery,
  before as relativeTime,
  findTodo,
  whyStopped,
  lengthLabel,
  finishTodo,
  takeBack,
  correctCredit,
  standingTicks,
  appointmentDraft,
  bookingOpen,
  bookingFor,
} from './todoActions'

type InPane = { id: string; close: () => void }
const changedTask = 'This to-do changed. Reopen it to review the latest version before trying again.'
const longDate = (day: string) => format(day, { weekday: 'long', month: 'long', day: 'numeric' })
const booked = (event: AgendaItem) =>
  'Booked for ' + longDate(event.starts.slice(0, 10)) + (event.all_day ? '' : ', ' + time(event.starts))

// The list and detail share one keyboard scope on a wide Mac. Keep the
// inspector's fields, confirmations and validation without a modal focus trap.
function TaskSurface({ pane, ...props }: ComponentProps<typeof Sheet> & { pane?: InPane }) {
  if (!pane) return <Sheet {...props} />
  const { title, submit, children, close, trailing, label, disabled } = props
  return (
    <form
      className="taskInPane stack"
      aria-label={title}
      onSubmit={(e) => {
        e.preventDefault()
        if (!disabled) submit?.()
      }}
    >
      {trailing && <div className="line taskPaneActions">{trailing}</div>}
      {title !== 'To-do' && (
        <div className="line taskPaneHeading">
          {close && (
            <button className="soft" type="button" data-back autoFocus onClick={close}>
              {props.closeLabel || 'Back'}
            </button>
          )}
          <h2 className="grow">{title}</h2>
          {submit && (
            <button className="solid" disabled={disabled}>
              {label ?? 'Save'}
            </button>
          )}
        </div>
      )}
      {children}
    </form>
  )
}

export function TaskDetail({ pane }: { pane?: InPane }) {
  const d = useDevice()
  const id = pane?.id ?? d.sheet?.id
  const close = pane?.close ?? d.close
  const record = findTodo(d, id)
  const [on, change] = useState(d.today)
  type Panel = 'detail' | 'people' | 'done' | 'more' | 'remove' | 'stop'
  const [{ panel, opened }, setPanel] = useState<{ panel: Panel; opened?: ReturnType<typeof findTodo> }>(
    { panel: 'detail' },
  )
  const open = (panel: Panel) => setPanel({ panel, opened: record })
  const back = () => open('detail')
  const doneBy = useRowMenu(d.android && d.active && panel === 'detail', () => open('done'))
  const [offer, book] = useState<ReturnType<typeof findTodo>>()
  if (!record?.due || record.gone)
    return (
      <TaskSurface pane={pane} title="To-do">
        This to-do is no longer here.
      </TaskSurface>
    )
  const t = record,
    todo = t.id
  if (panel !== 'detail' && panel !== 'people' && JSON.stringify(t) !== JSON.stringify(opened))
    return (
      <TaskSurface pane={pane} title="To-do changed" back close={back} dismiss={back}>
        <p>{changedTask}</p>
      </TaskSurface>
    )
  const when = t.timing
  const action = (op: 'not_needed' | 'reopen', message: string) => {
    if (d.write(op, { todo }, message)) close()
  }
  const e = when.event || t.appointment
  const related = e ? d.read('events').events.find((v) => v.id === e) : undefined
  const before = when.todo
    ? d.read('due', { today: d.today }).todos.find((v) => v.id === when.todo)
    : undefined
  const last = t.ticks[0]
  const ticks = standingTicks(t)
  const people = d.family
    .filter((p) => p.entity_type === 'person' && !p.left)
    .sort((a, b) => Number(b.id === d.me?.id) - Number(a.id === d.me?.id))
  const done = t.due.done && !t.due.repeats
  const untick = () => {
    if (takeBack(d, t)) close()
  }
  function tick(by?: string) {
    if (done) {
      if (by && correctCredit(d, t, by)) back()
      return
    }
    if (!finishTodo(d, t.due, { by, on: by ? on : d.today })) return
    const target = before?.repeats ? findTodo(d, before.id) : undefined
    if (target?.timing.way === 'repeats' && target.due.open) book(target)
    else close()
  }
  if (offer) {
    if (!bookingOpen(d, offer))
      return (
        <TaskSurface pane={pane} title="To-do changed" close={close}>
          <p>{changedTask}</p>
        </TaskSurface>
      )
    const target = offer
    return (
      <TaskSurface pane={pane} title="Is it on the calendar?">
        <p>{target.title}</p>
        <button
          className="solid"
          type="button"
          onClick={() => {
            book(undefined)
            d.show('booking', { todo: target })
          }}
        >
          Choose it
        </button>
        <button
          className="soft"
          type="button"
          onClick={() => d.show('newEvent', appointmentDraft(target, d.today))}
        >
          Add it
        </button>
        <button type="button" onClick={close}>
          Not yet
        </button>
      </TaskSurface>
    )
  }
  const active = t.due.open && !done
  if (panel === 'done' && (active || done))
    return (
      <TaskSurface pane={pane} key="done" title="Done by" close={back} back dismiss={back}>
        <h2>{t.title}</h2>
        {!done && (
          <Field label="Done on" value={on} change={change} type="date" max={d.today} required />
        )}
        {done && <p>Keep the completion on {format(ticks[0]?.on ?? d.today)} and change who did it.</p>}
        <div className="card">
          {people.map((person) => (
            <button
              type="button"
              key={person.id}
              className="row"
              disabled={!done && (!on || on > d.today)}
              onClick={() => tick(person.id)}
            >
              <Face who={person} size={34} />
              <span className="grow">{person.name}</span>
              {done && ticks.some((k) => k.by === person.id) && <Check />}
            </button>
          ))}
        </div>
      </TaskSurface>
    )
  if (panel === 'people') return <TaskAbout pane={pane} todo={t} close={back} />
  if (panel === 'remove' || panel === 'stop') {
    const remove = panel === 'remove'
    return (
      <TaskSurface
        pane={pane}
        key="confirm"
        title={remove ? 'Remove to-do?' : 'Stop repeating?'}
        close={back}
        dismiss={back}
        closeLabel="Cancel"
      >
        <h2>{t.title}</h2>
        <p>
          {remove
            ? 'Remove this to-do from the household. You can undo this.'
            : 'Stop future reminders for this to-do and keep its history.'}
        </p>
        <button
          type="button"
          className="danger soft"
          onClick={() => {
            if (!remove) return action('not_needed', 'No longer needed')
            if (removeTodo(d, t)) close()
          }}
        >
          {remove ? 'Remove' : 'Stop repeating'}
        </button>
      </TaskSurface>
    )
  }
  if (panel === 'more')
    return (
      <TaskSurface pane={pane} key="more" title="To-do options" back close={back} dismiss={back}>
        <div className="card">
          {active && t.due.repeats && (
            <Row
              title="Skip this time"
              icon={<SkipForward />}
              onClick={() => {
                if (finishTodo(d, t.due, { skip: true })) close()
              }}
            />
          )}
          {active && (
            <Row
              title="Add a to-do before this"
              icon={<Plus />}
              onClick={() => {
                back()
                d.show('newTodo', { before: todo })
              }}
            />
          )}
          {active && (
            <Row
              title="Not needed"
              onClick={() => (t.due.repeats ? open('stop') : action('not_needed', 'No longer needed'))}
            />
          )}
          <Row title="Remove to-do" className="danger" onClick={() => open('remove')} />
        </div>
      </TaskSurface>
    )

  const relative = when.days_before === undefined ? '' : relativeTime(when.days_before)
  const repeating = when.way === 'repeats'
  const appointment =
    repeating &&
    active &&
    t.appointment &&
    related &&
    !related.gone &&
    !t.due.target &&
    related.title &&
    related.status === 'confirmed' &&
    d.read('event', { event: t.appointment }).event?.item
  const completed = repeating && t.ticks.find((tick) => !tick.skipped)
  const linked = when.event ? related?.title : before?.title
  const caption =
    when.way === 'repeats' && when.every ? (
      'Every ' + lengthLabel(when.every)
    ) : when.days_before !== undefined ? (
      <>
        {relative}{' '}
        {linked && !related?.gone ? (
          <button
            type="button"
            className="taskLink"
            onClick={() =>
              when.event
                ? d.show('event', { id: when.event, occurrence: when.occurrence })
                : before && d.show('todo', { id: before.id })
            }
          >
            ‘{linked}’
          </button>
        ) : (
          'the date'
        )}
      </>
    ) : (
      ''
    )
  const date = t.due.due
  const dueText = t.due.stopped
    ? whyStopped(t.due.stopped)
    : !date
      ? when.todo
        ? 'No date yet'
        : 'No particular day'
      : active && date < d.today
        ? 'Was due ' + (date > plus(d.today, -7) ? format(date, { weekday: 'long' }) : format(date))
        : repeating
          ? 'Next ' +
            (t.due.target && t.due.week_of ? 'the week of ' + format(t.due.week_of) : longDate(date))
          : 'By ' + longDate(date)
  const first = d.read('who_set', { table: 'todo', row: todo, column: 'gone' }).set_by
  const author = d.entity(t.added_by)?.name || 'the household'
  const about = t.about.map((id: string) => d.entity(id))
  const assignee = d.entity(t.who)
  return (
    <TaskSurface
      pane={pane}
      key="detail"
      title="To-do"
      trailing={
        <>
          <button type="button" onClick={() => d.show('editTodo', { todo: t })}>
            Edit
          </button>
          <More onClick={() => open('more')} />
        </>
      }
    >
      <div className="detailSummary">
        <h1 className={done ? 'struck' : ''}>{t.title}</h1>
        <p>
          {caption && <>{caption}. </>}
          {completed && (
            <>
              Last done {format(completed.on)}
              {d.entity(completed.by) ? ', by ' + d.entity(completed.by)!.name : ''}.{' '}
            </>
          )}
          {active || done ? dueText + '.' : 'Not needed.'}
        </p>
        {t.note && <p className="muted">{t.note}</p>}
      </div>
      {active && (
        <div className="doneSplit">
          <button type="button" {...doneBy} onClick={() => tick()}>
            Done
          </button>
          <button type="button" aria-label="Done by" title="Done by" onClick={() => open('done')}>
            <ChevronDown />
          </button>
        </div>
      )}
      {done && last && (
        <div className="stack smallGap">
          <p className="line">
            <Check />
            Done {format(last.on)} by{' '}
            {new Intl.ListFormat().format([
              ...new Set(ticks.map((k) => d.entity(k.by)?.name || 'the household')),
            ])}
          </p>
          <button className="soft" type="button" onClick={untick}>
            Not done after all
          </button>
        </div>
      )}
      {!active && !done && (
        <button type="button" className="soft" onClick={() => action('reopen', 'Reopened')}>
          Reopen
        </button>
      )}
      <section className="detailGroup">
        <h2 className="sectionTitle">Who’s doing it</h2>
        <label className="row taskAssign">
          {assignee && <Face who={assignee} size={34} />}
          <span className="grow">{assignee?.name || 'Anyone'}</span>
          <ChevronRight className="arrow" />
          <select
            aria-label="Who’s doing it"
            value={t.who || ''}
            onChange={(ev) => changeTodo(d, t, { who: ev.target.value || null })}
          >
            <option value="">Anyone</option>
            {people.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>
        </label>
      </section>
      <section className="detailGroup">
        <h2 className="sectionTitle">What it’s about</h2>
        <button type="button" className="row" onClick={() => open('people')}>
          <span className="wrap grow">
            {about.length
              ? about.map((p, i) => (
                  <span key={t.about[i]} className="line">
                    {p && <Face who={p} size={34} />} {p?.name || 'Former member'}
                  </span>
                ))
              : 'Nothing yet'}
          </span>
          <ChevronRight className="arrow" />
        </button>
      </section>
      {repeating && active && (
        <section className="detailGroup">
          <h2 className="sectionTitle">Booked?</h2>
          {appointment ? (
            <Row
              title={appointment.title}
              note={booked(appointment)}
              onClick={() => d.show('event', { id: appointment.event })}
            />
          ) : (
            <p className="muted">
              {t.appointment && !t.due.target ? 'Appointment unavailable' : 'Not booked yet'}
            </p>
          )}
          <Row
            title={appointment ? 'Change appointment' : 'Book an appointment'}
            className="appointmentAction"
            icon={<CalendarDays />}
            onClick={() => d.show('booking', { todo: t })}
          />
        </section>
      )}
      {!!t.ticks.length && t.due.repeats && (
        <section className="detailGroup">
          <h2 className="sectionTitle">History</h2>
          {t.ticks.map((tick) => (
            <Row
              key={tick.id}
              title={(tick.skipped ? 'Skipped' : 'Done') + ' · ' + format(tick.on)}
              note={d.entity(tick.by)?.name}
            />
          ))}
          <button className="soft" type="button" onClick={untick}>
            {last.skipped ? 'Not skipped after all' : 'Not done after all'}
          </button>
        </section>
      )}
      <Toggle
        label="Private"
        note="Never shown on a family screen."
        on={!!t.private}
        change={(value) => changeTodo(d, t, { private: value })}
      />
      <small className="detailSource">
        Added by {author}
        {first?.on ? ', ' + format(first.on) : ''}
      </small>
      {done && (
        <button type="button" className="soft" onClick={() => open('done')}>
          Done by someone else…
        </button>
      )}
    </TaskSurface>
  )
}
function TaskAbout({
  todo,
  close,
  pane,
}: {
  todo: Checked<typeof editableTodo>
  close: () => void
  pane?: InPane
}) {
  const d = useDevice()
  const [original] = useState(todo)
  const [ids, pick] = useState<string[]>(todo.about)
  const people = d.entities.filter((p) => !p.left)
  return (
    <TaskSurface
      pane={pane}
      title="What it’s about"
      close={close}
      dismiss={close}
      submit={() => {
        const change = draftChanges(original, { about: ids }, todo)
        if (!change) return d.alert(changedTask)
        if (!change.about || changeTodo(d, todo, { about: ids })) close()
      }}
    >
      <PeoplePicker label={todo.title} people={people} selected={ids} change={pick} />
      {todo.about.length > 0 && (
        <div className="card">
          {todo.about.map(
            (id: string) =>
              d.entity(id) && (
                <Row
                  key={id}
                  title={'Open ' + d.entity(id)!.name}
                  icon={<Face who={d.entity(id)} />}
                  onClick={() => d.push('entity', { id })}
                />
              ),
          )}
        </div>
      )}
    </TaskSurface>
  )
}
export function Booking() {
  const d = useDevice(),
    t = layer(d.sheet, 'booking').todo
  const [selected, setSelected] = useState<string>()
  if (!bookingOpen(d, t))
    return (
      <Sheet title="To-do changed">
        <p>{changedTask}</p>
      </Sheet>
    )
  const around = selected || t.due.week_of || t.due.due || d.today
  const start = week(around < d.today ? d.today : around, d.household.week_starts === 'monday')
  const first = start < d.today ? d.today : start
  const days = 7 - (dayDate(first).getTime() - dayDate(start).getTime()) / 86400000
  const { items, cutShort, missing } = readAgenda(d, first, days, false)
  const events = items.filter((e) => !e.repeats && e.title)
  return (
    <Sheet title="Appointment">
      <p>When is {t.title} booked for?</p>
      <div className="line">
        <button
          type="button"
          className="icon"
          aria-label="Previous week"
          disabled={start <= d.today}
          onClick={() => setSelected(plus(start, -7))}
        >
          <ChevronLeft />
        </button>
        <strong className="grow" aria-live="polite">
          Week of {format(start, { month: 'long', day: 'numeric', year: 'numeric' })}
        </strong>
        <button
          type="button"
          className="icon"
          aria-label="Next week"
          disabled={start > '9999-12-17'}
          onClick={() => setSelected(plus(start, 7))}
        >
          <ChevronRight />
        </button>
      </div>
      {cutShort || missing ? (
        <p className="muted">Some events may be missing. Check the calendar.</p>
      ) : (
        !events.length && <p className="muted">No appointments to choose this week.</p>
      )}
      <section className="card">
        <Row
          title="Add an event"
          icon={<Plus />}
          onClick={() => d.show('newEvent', appointmentDraft(t, d.today))}
        />
        {events.map((e) => (
          <Row
            key={e.event}
            title={e.title}
            note={format(e.starts) + ' · ' + when(e)}
            onClick={() => {
              if (
                d.write(
                  'tie_appointment',
                  { ...bookingFor(t), event: e.event, starts: e.starts },
                  booked(e),
                )
              )
                d.close()
            }}
          />
        ))}
        {t.appointment && (
          <Row
            title="Unlink appointment"
            onClick={() => {
              if (d.write('tie_appointment', bookingFor(t))) d.close()
            }}
          />
        )}
      </section>
    </Sheet>
  )
}

export function TaskForm() {
  const d = useDevice(),
    s = layer(d.sheet, 'newTodo', 'editTodo'),
    t = s.todo
  const mac = d.layout === 'mac'
  const [title, setTitle] = useState<string>(t?.title ?? s.title ?? '')
  const [note, setNote] = useState<string>(t?.note ?? '')
  const { controls, timing, last, missing } = useTaskTiming()
  const { way } = timing
  const [who, setWho] = useState<string>(t?.who ?? '')
  const [about, setAbout] = useState<string[]>(t?.about ?? (s.about ? [s.about] : []))
  const [lead, setLead] = useState(t ? (t.shows_before ?? '') : 'P1W')
  const [hidden, priv] = useState(!!t?.private)
  const [deliver] = useState(todoDelivery)
  const [confirmTiming, confirm] = useState(false)
  const [removing, askRemove] = useState(false)
  function remove() {
    if (!t) return
    if (JSON.stringify(t) !== JSON.stringify(findTodo(d, t.id))) return d.alert(changedTask)
    if (removeTodo(d, t)) d.finish()
  }
  const submit = (keepDone?: boolean) => {
    if (!todoTiming(timing)) return d.alert('Check when this to-do is due.')
    const change = {
      title: title.trim(),
      note: note.trim() || null,
      who: who || null,
      shows_before: way === 'none' ? null : lead || null,
    }
    if (!t) {
      const saved = deliver(d, { add: { ...change, timing, about, last_done: last, private: hidden } })
      if (!saved) return
      d.close()
      const id = saved.id
      const due = findTodo(d, id)?.due
      d.alert('To-do added', saved.entry ?? undefined, {
        id,
        todo: true,
        day: due && !due.target ? (due.due ?? undefined) : undefined,
      })
    } else {
      const current = findTodo(d, t.id)
      if (!current || current.status !== t.status) return d.alert(changedTask)
      const changed = draftChanges(t, { ...change, about, private: hidden }, current)
      if (!changed) return d.alert(changedTask)
      const old: Record<string, unknown> = t.timing
      const retimed =
        way !== old.way ||
        Object.entries(timing).some(([key, val]) => (val ?? null) !== (old[key] ?? null))
      // A timing change can invalidate a one-off completion. Keep a decision
      // about the original ticks from being applied to newer ones.
      if (
        (retimed || 'shows_before' in changed) &&
        JSON.stringify(current.timing) !== JSON.stringify(old)
      )
        return d.alert(changedTask)
      if (retimed) {
        if (
          JSON.stringify(t.ticks) !== JSON.stringify(current.ticks) ||
          current.appointment !== t.appointment ||
          current.due.done !== t.due.done
        )
          return d.alert(changedTask)
        if (t.due.done && old.way !== 'repeats' && keepDone === undefined) {
          confirm(true)
          return
        }
      }
      if (!retimed && !Object.keys(changed).length) return d.close()
      const saved = deliver(d, {
        sheet: current,
        change: {
          ...changed,
          ...(retimed ? { timing, keep_done: keepDone, last_done: last } : {}),
        },
      })
      if (!saved) return
      d.close()
    }
    if (way !== 'none' && (way !== 'repeats' || last || timing.first_due)) offerReminders(d)
  }
  const values = JSON.stringify([title, note, timing, last, who, [...about].sort(), lead, hidden])
  const [original] = useState(values)
  if (removing && t)
    return (
      <Sheet title="Remove to-do?" closeLabel="Cancel" close={() => askRemove(false)}>
        <p>
          Remove {t.title}
          {t.due.repeats ? ' and all future repeats' : ''}? You can undo this.
        </p>
        <button type="button" className="danger soft" onClick={remove}>
          Remove
        </button>
      </Sheet>
    )
  if (confirmTiming && t)
    return (
      <Sheet title="Mark it not done?" close={() => confirm(false)}>
        <p>
          It was done {format(t.ticks[0].on)} by{' '}
          {new Intl.ListFormat().format([
            ...new Set(standingTicks(t).map((k) => d.entity(k.by)?.name || 'the household')),
          ])}
          . Its new day makes it due again.
        </p>
        <button type="button" className="solid" onClick={() => submit(true)}>
          Keep it done
        </button>
        <button type="button" className="soft" onClick={() => submit(false)}>
          Mark it not done
        </button>
      </Sheet>
    )
  const waiting = !title.trim() ? 'Give it a title' : missing
  const androidCard = d.android && d.layout === 'tablet'
  const removeButton = t && (
    <button
      type="button"
      className={mac ? 'danger' : 'card danger personalRemove'}
      onClick={() => (t.due.repeats || !mac ? askRemove(true) : remove())}
    >
      Remove to-do
    </button>
  )
  const dirty = original !== values
  return (
    <Sheet
      title={t ? 'Edit to-do' : 'New to-do'}
      footer={mac && removeButton}
      mainButton={!mac}
      discard={dirty ? 'Discard this to-do?' : undefined}
      label={(!mac && !androidCard && waiting) || (t ? 'Save' : 'Add to-do')}
      submit={submit}
      disabled={!!waiting}
    >
      <div className={mac ? 'macColumnForm macTodoForm' : 'personalForm'}>
        {mac ? (
          <>
            <label className="macLead">
              <input
                aria-label="Title"
                placeholder="Buy stamps"
                autoFocus={!t}
                required
                value={title}
                onChange={(e) => setTitle(e.target.value)}
              />
            </label>
            {!title.trim() && <small className="macMissing">Give it a title</small>}
            <input
              aria-label="Note (optional)"
              placeholder="Note (optional)"
              value={note}
              onChange={(e) => setNote(e.target.value)}
            />
          </>
        ) : (
          <div className="card personalTitle">
            <PersonalText
              label="Title"
              placeholder={d.largeType ? 'Title' : 'Buy stamps'}
              hint={androidCard && !title.trim() ? 'Give it a title' : undefined}
              focus={!t}
              title
              value={title}
              change={setTitle}
            />
            <PersonalText label="Note (optional)" value={note} change={setNote} />
          </div>
        )}
        {controls}
        {androidCard && title.trim() && missing && <small aria-live="polite">{missing}</small>}
        <TaskAssignee who={who} change={setWho} />
        <TaskAboutField selected={about} change={setAbout} />
        {way !== 'none' && (
          <div className={mac ? 'macShowing' : 'card personalControl'}>
            <Choice
              label="Start showing it"
              value={lead}
              change={setLead}
              options={showingOptions(t?.shows_before ?? undefined)}
            />
          </div>
        )}
        {!d.shared &&
          (mac ? (
            <div className="macPair">
              <span>Private</span>
              <label className="line">
                <input
                  type="checkbox"
                  aria-label="Private"
                  role="switch"
                  checked={hidden}
                  onChange={(e) => priv(e.target.checked)}
                />
                <small>Never shown on a family screen.</small>
              </label>
            </div>
          ) : (
            <div className="card personalControl">
              <Toggle label="Private" note="Never shown on a family screen." on={hidden} change={priv} />
            </div>
          ))}
        {!mac && removeButton}
      </div>
    </Sheet>
  )
}
