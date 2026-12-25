import { findTodo } from './todoActions'
import { useRowMenu } from './swipe'
import { useState, useLayoutEffect, useRef } from 'react'
import { Plus, AlarmClock, ChevronDown, ChevronLeft, Search } from 'lucide-react'
import { CheckButton, SearchBox } from './formControls'
import { Face } from './faces'
import { Header, IconButton } from './toolbar'
import { Message } from './tableRows'
import { showsInspector } from './screenPlacement'
import { useDevice } from './deviceContext'
import { useMacCommands, usePageState } from './pageState'
import { due, pendingTodo } from './todayReading'
import { TodoRow, useHeldTasks } from './dayRows'
import { format, plus, week } from './date'
import type { DueTodo } from './todayReading'
import { takeBack, standingTicks } from './todoActions'
import { TaskDetail } from './tasks'
import { usePlaceSearch } from './placeSearch'

export function Tasks() {
  const d = useDevice()
  const mac = d.layout === 'mac'
  const androidSplit = d.android && d.wide
  const roomy = d.android && !androidSplit && d.pageWidth >= 600 && !d.largeType
  const place = usePlaceSearch()
  const [selectedOnce, markSelected] = usePageState('firstTaskOpened', false)
  const root = useRef<HTMLDivElement>(null)
  const [room, resize] = useState(false)
  const [chosen, choose] = usePageState<string | null>('chosen', d.route.chosen ?? null)
  const [searching, search] = usePageState('searching', false)
  useLayoutEffect(() => {
    const el = root.current?.closest('.content')
    if (!mac || !el) return
    const update = () => {
      if (el.clientWidth) resize(el.clientWidth >= 760)
    }
    update()
    const observer = new ResizeObserver(update)
    observer.observe(el)
    return () => observer.disconnect()
  }, [mac])
  const [query, set] = usePageState('query', '')
  const [done, show] = usePageState('done', false)
  const [unneeded, expand] = usePageState('unneeded', false)
  const matches = (t: DueTodo) => t.title.toLowerCase().includes(query.trim().toLowerCase())
  const all = due(d, false).filter(matches)
  const open = all.filter(pendingTodo)
  const overdue = open.filter((t) => t.overdue).length
  const weekEnd = plus(week(d.today, d.household.week_starts === 'monday'), 7)
  const labels = ['Today', 'This week', 'Later', 'Anytime']
  function category(t: DueTodo) {
    return !t.due ? 3 : t.due <= d.today ? 0 : t.due < weekEnd ? 1 : 2
  }
  open.sort(
    (a, b) =>
      category(a) - category(b) ||
      (a.due || '').localeCompare(b.due || '') ||
      a.title.localeCompare(b.title),
  )
  const held = useHeldTasks(open, matches)
  // Wide tablets start with the first task open in the inspector. Medium
  // windows wait for a selection. A dismissal lasts for this page visit.
  useLayoutEffect(() => {
    if (
      d.layout !== 'tablet' ||
      !d.active ||
      selectedOnce ||
      d.shared ||
      !d.wide ||
      (!androidSplit && d.width < 1100)
    )
      return
    markSelected(true)
    if (!d.sheet && !place.results && held.todos.length) {
      const first = root.current?.querySelector<HTMLButtonElement>('button[data-origin]')
      first?.focus({ preventScroll: true })
      d.show('todo', { id: held.todos[0].id })
    }
  }, [
    d.active,
    d.layout,
    d.width,
    d.wide,
    androidSplit,
    d.shared,
    d.sheet,
    selectedOnce,
    place.results,
    held.todos,
    markSelected,
    d.show,
  ])
  const recent = d.shared
    ? []
    : all
        .filter(
          (t) => !held.standing.has(t.id) && ((t.done && !t.repeats) || (t.repeats && t.last_done)),
        )
        .flatMap((t) => {
          const on = t.repeats
            ? t.last_done
            : d.read('todo', { todo: t.id, today: d.today }).todo.ticks.find((k) => !k.skipped)?.on
          return on && on >= plus(d.today, -14) ? [{ ...t, on }] : []
        })
        .sort((a, b) => b.on.localeCompare(a.on))
  const stopped = d.shared ? [] : all.filter((t) => !t.open)
  const empty = !held.todos.length && !recent.length && !stopped.length && !query
  const split = room && mac && !empty
  const selected =
    !split || chosen === '' ? undefined : (all.find((t) => t.id === chosen) ?? held.todos[0])
  const subtitle = open.length
    ? open.length + ' open' + (overdue ? ' · ' + overdue + ' overdue' : '')
    : 'All caught up'
  function focusSearch() {
    search(true)
    root.current?.querySelector<HTMLInputElement>('input[type=search]')?.focus()
  }
  function openTask(id: string) {
    if (split) {
      choose(id)
      const row = root.current?.querySelector<HTMLButtonElement>(
        'button[data-origin="todo:' + CSS.escape(id) + '"]',
      )
      row?.focus({ preventScroll: true })
    } else d.show(d.shared ? 'who' : 'todo', { id })
  }
  useMacCommands((key) => {
    const cancel = root.current?.querySelector<HTMLButtonElement>('.taskPaneHeading [data-back]')
    if ((key === 'escape' || key === '[') && cancel) cancel.click()
    else if (key === 'f') focusSearch()
    else if (key === 'escape' && (searching || !!query)) {
      search(false)
      set('')
    } else if (key === 'n') d.show('newTodo')
    else if (key === 'e' && selected) {
      const todo = findTodo(d, selected.id)
      if (todo) d.show('editTodo', { todo })
      else d.alert('This to-do is no longer here.')
    } else return false
    return true
  })
  const title = mac ? (
    <div className="line taskBar">
      <div className="grow">
        <h1>To-dos</h1>
        <small>{subtitle}</small>
      </div>
      <button type="button" className="soft" aria-label="Back to Today" onClick={d.back}>
        <ChevronLeft /> Today
      </button>
      <IconButton icon={Search} label="Search to-dos" onClick={focusSearch} />
      <IconButton icon={AlarmClock} label="Reminders" onClick={() => d.show('reminders')} />
      <IconButton className="solid" icon={Plus} label="Add a to-do" onClick={() => d.show('newTodo')} />
    </div>
  ) : (
    <Header
      title="To-dos"
      subtitle={subtitle}
      back={
        showsInspector(d)
          ? () => (d.android && !d.route.planner ? d.openTab('today') : d.openTab('calendar', true))
          : d.layout === 'phone'
            ? 'icon'
            : true
      }
    >
      {!d.shared && (
        <>
          {!d.android && (
            <IconButton
              className="pill"
              icon={AlarmClock}
              label="Reminders"
              onClick={() => d.show('reminders')}
            />
          )}
          <div className="pill">
            {!place.input && <IconButton icon={Search} label="Search" onClick={place.toggle} />}
            {roomy ? (
              <button className="sun" onClick={() => d.show('newTodo')}>
                New to-do
              </button>
            ) : (
              <IconButton
                icon={Plus}
                label={d.android ? 'New to-do' : 'Add a to-do'}
                onClick={() => d.show('newTodo')}
              />
            )}
          </div>
          {place.input}
        </>
      )}
    </Header>
  )
  const current = (t: DueTodo) =>
    split ? selected?.id === t.id : d.sheet?.name === 'todo' && d.sheet.id === t.id
  return (
    <div
      ref={root}
      className={split ? 'taskSplit' : 'taskListPage'}
      data-task-panes={androidSplit || undefined}
    >
      <div className="taskIndex stack">
        {title}
        {place.drawer}
        {((mac && (searching || !!query)) || d.shared) && (
          <SearchBox value={query} change={set} placeholder="Search to-dos" focus={mac && searching} />
        )}
        {place.results || (
          <div className="taskSections stack">
            {labels.map((label, i) => {
              const tasks = held.todos.filter((t) => category(t) === i)
              return tasks.length ? (
                <div className="stack smallGap" key={label}>
                  <h2 className="sectionTitle">
                    {label}
                    {(mac || d.android) && (
                      <small className={d.android ? 'indexCount' : undefined}>{tasks.length}</small>
                    )}
                  </h2>
                  <section className="card">
                    {tasks.map((t) => (
                      <TodoRow
                        todo={t}
                        key={t.id}
                        choose={openTask}
                        chosen={current(t)}
                        held={held.standing.has(t.id)}
                        change={(by) => held.change(t, held.todos.indexOf(t), by)}
                      />
                    ))}
                  </section>
                </div>
              ) : null
            })}
            {!held.todos.length &&
              !recent.length &&
              !stopped.length &&
              (mac && !query ? (
                <section className="card stack taskZero">
                  <h2>All caught up</h2>
                  <p>
                    Nothing needs you right now. A to-do keeps what’s next, like a form to send back or a
                    call to make.
                  </p>
                  <button className="soft" onClick={() => d.show('newTodo')}>
                    New to-do
                  </button>
                </section>
              ) : (
                <Message>{query ? 'No matching to-dos.' : 'All caught up.'}</Message>
              ))}
            {!d.shared && !(mac && empty) && (
              <>
                <button className="back" aria-expanded={done} onClick={() => show(!done)}>
                  Done lately ({recent.length})
                  <ChevronDown className="arrow" style={{ transform: done ? '' : 'rotate(-90deg)' }} />
                </button>
                {done &&
                  (!recent.length ? (
                    <Message>Nothing done in the last two weeks.</Message>
                  ) : (
                    <section className="card">
                      {recent.map((t) => (
                        <RecentTask
                          key={t.id}
                          task={t}
                          chosen={current(t)}
                          open={() => openTask(t.id)}
                        />
                      ))}
                    </section>
                  ))}
              </>
            )}
            {!!stopped.length && (
              <>
                <button className="back" aria-expanded={unneeded} onClick={() => expand(!unneeded)}>
                  Not needed ({stopped.length})
                </button>
                {unneeded && (
                  <section className="card">
                    {stopped.map((t) => (
                      <TodoRow key={t.id} todo={t} chosen={current(t)} choose={openTask} />
                    ))}
                  </section>
                )}
              </>
            )}
            {d.android && (
              <button type="button" className="line" onClick={() => d.show('reminders')}>
                <AlarmClock /> Reminders
              </button>
            )}
          </div>
        )}
      </div>
      {split && (
        <section className="taskDetailPane" aria-label="To-do details" key={selected?.id ?? 'empty'}>
          {selected ? (
            <TaskDetail pane={{ id: selected.id, close: () => choose('') }} />
          ) : (
            <p className="muted">Choose a to-do.</p>
          )}
        </section>
      )}
    </div>
  )
}

function RecentTask({
  task: t,
  chosen,
  open,
}: {
  task: DueTodo & { on: string }
  chosen: boolean
  open: () => void
}) {
  const d = useDevice()
  const detail = findTodo(d, t.id)
  const ticks = detail ? standingTicks(detail) : []
  const by = d.entity(ticks[0]?.by)?.name
  const menu = useRowMenu<HTMLDivElement>(
    d.active && !d.shared && !!ticks.length && (d.canOpenMenu || showsInspector(d)),
    () =>
      d.show('todoMenu', {
        id: t.id,
        completed: true,
        tick: ticks[0].id,
        version: detail?.edit_revision,
      }),
  )
  return (
    <div {...menu} className="todoRow line recentTask">
      <CheckButton
        done
        label={'Not done after all · ' + t.title}
        onClick={() => detail && takeBack(d, detail)}
      />
      <button
        className="grow"
        type="button"
        data-origin={'todo:' + t.id}
        aria-current={chosen || undefined}
        onClick={open}
      >
        {t.title}
        <small>
          Done {format(t.on)}
          {by && ' by ' + by}
        </small>
      </button>
      {t.who && <Face who={d.entity(t.who)} size={24} />}
    </div>
  )
}
