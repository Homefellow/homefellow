import { widgetSize, type listView, type choresDay } from './contracts/records'
import type { Checked } from './decode'
import { boardEventsOn, timelineTiming } from './schedule'
import { calendarOptions } from './examples'
import { scenario } from './store'
import { painting } from './painting'
import { dateWords } from './factValues'
import { SampleWeather, ThreeDays } from './weather'
import { Grid } from './grid'
import { CardOrder } from './cardOrder'
import { CardStyle, TodayDrawer, useTodayDrawer } from './todayDrawer'
import { usePlaceSearch } from './placeSearch'
import { FrameClock, FramePhotoCard } from './frameDisplay'
import { CopyGap } from './join'
import { AddItem, ListRow } from './listRows'
import { choreTap } from './choreActions'
import { MyChores, Stars } from './choreRows'
import { Code } from './screenCode'
import { useContext, useState, useLayoutEffect, useRef, type ReactNode } from 'react'
import {
  Plus,
  ChevronRight,
  SlidersHorizontal,
  Search,
  X,
  CalendarDays,
  ListChecks,
  UserPlus,
  MessageSquareText,
  Check,
} from 'lucide-react'
import { Actions, IconButton } from './toolbar'
import { Choice, Toggle } from './formControls'
import { Face, colour } from './faces'
import { Filters } from './boardFilters'
import { Message, Row } from './tableRows'
import { Sheet } from './actionSheet'
import { SymbolIcon } from './places'
import { useMacCommands } from './pageState'
import { useDevice, type Entity } from './deviceContext'
import { format, plus, dayName, time } from './date'
import { Refusal } from './core'
import type { AgendaItem, DueTodo, BoardWidget } from './todayReading'
import { samples } from './sampleLibrary'
import { useHeldTasks, TodoRow, EventRow } from './dayRows'
import { Photo } from './libraryPhoto'
import { agenda, involves } from './todayReading'

function TodayTasks({ compact }: { compact: boolean }) {
  const d = useDevice()
  const list = d.read('today', { today: d.today, everyone: d.shared }).todos
  const visible = (t: DueTodo) => !d.filter || t.who === d.filter
  const open = list.filter(visible)
  const board =
    d.layout === 'mac'
      ? [...open.filter((t) => t.due), ...open.filter((t) => !t.due).slice(0, 3)].slice(0, 5)
      : open.slice()
  const extra = open.length - board.length
  if (extra && d.added && !board.some((t) => t.id === d.added?.id)) {
    const added = open.find((t) => t.id === d.added?.id)
    if (added && board.length) board[board.length - 1] = added
  }

  const { todos, standing, change } = useHeldTasks(board, visible, true)
  return (
    <>
      <CardHead
        title="To-dos"
        count={todos.length}
        add={d.shared ? undefined : () => d.show('newTodo')}
        link={d.shared ? undefined : extra ? extra + ' more' : 'All to-dos'}
        open={() => d.push('todos')}
      />
      <div className="cardScroll">
        {todos.map((t, i) => (
          <TodoRow
            todo={t}
            key={t.id}
            compact={compact}
            held={standing.has(t.id)}
            change={(by) => change(t, i, by)}
          />
        ))}
        {!todos.length && (
          <Message>{d.layout === 'mac' ? 'Nothing needs you right now.' : 'Nothing due today.'}</Message>
        )}
      </div>
    </>
  )
}

// A personal card may use the first collection when there's no frame.
// The shared board uses only its own authorized display source.
function TodayPhoto() {
  const d = useDevice()
  const albums = d.read('photo_collections').collections
  const collection = albums.find((c) => c.kind === 'frame') ?? albums[0]
  const picks = collection ? d.read('photo_collection', { collection: collection.id }).picks : []
  // The local gallery has both synced photos and bundled, offline samples.
  const mac = d.layout === 'mac'
  const pick =
    picks.find(
      (p) => p.file || (p.ref_key?.startsWith('sample:') && samples.includes(p.ref_key.slice(7))),
    ) ?? (mac ? picks[0] : undefined)
  const plate = painting(Number(d.wall.slice(-5, -3)), true)
  const caption = pick?.caption || (mac ? d.household.name : undefined)
  const date = mac && pick?.taken_on ? 'Taken ' + dateWords(pick.taken_on) : undefined
  return (
    <button
      className="photoButton personalPhoto"
      onClick={() => (d.layout === 'phone' ? d.push('photos') : d.go('photos'))}
    >
      {pick ? (
        <Photo pick={pick} captioned />
      ) : (
        !mac && (
          <span className="frameArt" data-plate={plate}>
            <img className="sample" src={'/art/paintings/' + plate + '.jpg'} alt="" />
          </span>
        )
      )}
      <div className="shade">
        {caption && <strong>{caption}</strong>}
        <small>{date || 'Photos'}</small>
        {date && <span className="srOnly">Photos</span>}
      </div>
    </button>
  )
}
function CardHead({
  title,
  count,
  add,
  link,
  open,
}: {
  title: string
  count?: number
  add?: () => void
  link?: string
  open?: () => void
}) {
  const style = useContext(CardStyle)
  return (
    <div className="cardHead line">
      <h2 className="sectionTitle">{title}</h2>
      {!!count && <span className="count">{count}</span>}
      <div className="grow" />
      {style ?? (
        <>
          {add && <IconButton icon={Plus} label={'Add to ' + title} onClick={add} />}
          {link && (
            <button onClick={open}>
              {link}
              <ChevronRight />
            </button>
          )}
        </>
      )}
    </div>
  )
}
function Schedule({ variant }: { variant: string }) {
  const d = useDevice()
  const { today, wall } = d
  const events = agenda(d, today, 3)
  const mac = d.layout === 'mac'
  const items = boardEventsOn(events, today, mac)
  const now = (
    <div className="now" key="now">
      <span>Now {time(wall)}</span>
    </div>
  )
  const timing = timelineTiming(items, wall, mac)
  const blocks: ReactNode[] = items.map((e, i) => (
    <EventRow
      item={e}
      boardDay={today}
      key={e.event + e.occurrence}
      live={timing.live[i]}
      soon={i === timing.line ? timing.soon : undefined}
    />
  ))
  if (timing.line >= 0) blocks.splice(timing.line, 0, now)
  const nextDay = plus(today, 1)
  const tomorrow = boardEventsOn(events, nextDay, mac)
  const shown = mac ? tomorrow.slice(0, 4) : tomorrow
  const people = d.family.filter(
    (p) =>
      p.lives_here !== false &&
      (d.layout !== 'mac' || p.entity_type === 'person') &&
      (!d.filter || p.id === d.filter) &&
      (p.entity_type !== 'animal' || items.some((e) => involves(e, p.id))),
  )
  const other = items.filter((e) => !people.some((p) => involves(e, p.id)))
  const columns: { title: string; events: AgendaItem[]; person?: Entity; day?: string }[] =
    variant === 'person'
      ? people.map((p) => ({ title: p.name, events: items.filter((e) => involves(e, p.id)), person: p }))
      : Array.from({ length: 3 }, (_, i) => ({
          title: dayName(plus(today, i), today),
          day: plus(today, i),
          events: boardEventsOn(events, plus(today, i), mac),
        }))
  if (variant === 'person' && (other.length || !columns.length))
    columns.push({ title: 'Family', events: other })
  return (
    <>
      <CardHead
        title={variant === 'threeday' ? 'Next 3 days' : 'Today’s schedule'}
        count={variant === 'threeday' ? 0 : items.length}
        add={!d.shared || d.settings.events_edit !== 'off' ? () => d.show('newEvent') : undefined}
        link={d.shared ? 'Week' : 'Calendar'}
        open={() => (d.shared ? d.go('week') : d.openTab('calendar', true))}
      />
      {variant === 'timeline' ? (
        <div className="timeline stack smallGap">
          {blocks.length ? blocks : <Message>Nothing scheduled today.</Message>}
          {(!mac || tomorrow.length > 0) && <div className="divider">Tomorrow</div>}
          {shown.map((e) => (
            <EventRow key={e.event + e.occurrence} tomorrow boardDay={nextDay} item={e} />
          ))}
          {!mac && !shown.length && <Message>Nothing scheduled yet.</Message>}
          {tomorrow.length > shown.length && (
            <button className="pill" onClick={() => d.push('day', { date: nextDay })}>
              {tomorrow.length - shown.length} more tomorrow
            </button>
          )}
        </div>
      ) : (
        <div
          className={'scheduleColumns timeline ' + (variant === 'threeday' ? '' : 'byPersonSchedule')}
        >
          {columns.map((col, i) => (
            <div key={i} className="stack">
              <h3 className="line">
                <Face who={col.person} />
                {col.title}
                {variant === 'threeday' && <ThreeDays index={i} />}
              </h3>
              {col.events.map((e) => (
                <EventRow
                  item={e}
                  key={e.event + e.occurrence}
                  boardDay={col.day ?? today}
                  byPerson={variant === 'person'}
                />
              ))}
              {!col.events.length && <small>Nothing scheduled.</small>}
            </div>
          ))}
        </div>
      )}
    </>
  )
}
function Widget({ w }: { w: BoardWidget }) {
  const d = useDevice()
  const { today } = d
  if (w.id === 'schedule') return <Schedule variant={w.variant} />
  if (w.id === 'todos') return <TodayTasks key={d.today} compact={w.variant === 'compact'} />
  if (w.id === 'groceries') {
    // Like TodayBoard, leave the rest of Today usable when the first list
    // read fails. Opening Lists tries again by id under the same permissions.
    let list: Checked<typeof listView>
    try {
      list = d.read('list').list
    } catch (error) {
      if (!(error instanceof Refusal)) throw error
      if (!d.appAccess.has('lists') || (d.shared && !d.settings.lists)) return null
      return (
        <button
          className="strong grow"
          style={{ minHeight: 80 }}
          onClick={() => d.openTab('lists', true)}
        >
          Open Groceries
        </button>
      )
    }
    return (
      <>
        <CardHead
          title={list.name}
          count={list.to_get.length}
          link="Open list"
          open={() => d.push('list', { id: list.id })}
        />
        <div className={'cardScroll grow ' + w.variant}>
          {list.to_get.map((item) => (
            <ListRow list={list} item={item} key={item.id} />
          ))}
          {!list.to_get.length && <Message>All caught up.</Message>}
        </div>
        <AddItem list={list} />
      </>
    )
  }
  if (w.id === 'chores') {
    const chart: Checked<typeof choresDay> = d.read('chores', { on: today }).chores
    const personal = !d.shared && d.status.role === 'child' && d.layout !== 'mac'
    const open = () => (d.layout === 'phone' ? d.push('chores') : d.openTab('chores'))
    const children = chart.children.filter((c) => !d.filter || d.filter === c.child)
    return (
      <>
        <CardHead title="Chores" link="Stars" open={open} />
        <div className="cardScroll stack smallGap">
          {personal ? (
            <MyChores chart={chart} open={open} />
          ) : (
            children.map((p) => (
              <div key={p.child} className="kid" style={colour(p.colour)}>
                <button className="line" onClick={open}>
                  <Face who={p} size={28} />
                  <strong className="grow">{p.name}</strong>
                  <Stars n={p.stars} />
                </button>
                <div className="wrap">
                  {p.chores.map((c) => (
                    <button
                      title={c.title}
                      aria-label={c.title + ' · ' + p.name}
                      aria-description={c.done ? 'Done' : c.stars === 1 ? '1 star' : c.stars + ' stars'}
                      aria-pressed={!!c.done}
                      disabled={!!c.done && !d.shared}
                      key={c.chore}
                      onClick={() => choreTap(d, c, p.child)}
                      className={'choreDot' + (w.variant === 'list' ? ' named' : '')}
                    >
                      {c.done ? <Check /> : <SymbolIcon name={c.icon} />}
                      {w.variant === 'list' && c.title}
                    </button>
                  ))}
                  {!p.chores.length ? (
                    <small>All clear</small>
                  ) : (
                    w.variant !== 'list' && <small>{p.left ? p.left + ' to do' : 'All done'}</small>
                  )}
                </div>
              </div>
            ))
          )}
          {!personal &&
            !children.length &&
            (d.layout === 'mac' && !d.filter ? (
              <div className="stack">
                <strong>No chores set up yet.</strong>
                <p>A daily chart for the children, with stars to save up.</p>
                <button className="soft" onClick={open}>
                  Open Chores
                </button>
              </div>
            ) : (
              <Message>No chores today.</Message>
            ))}
        </div>
      </>
    )
  }
  if (w.id === 'photo') return d.shared ? <FramePhotoCard /> : <TodayPhoto />
  if (w.id === 'note' && d.shared)
    return (
      <>
        <CardHead title="Family note" />
        <button
          className="grow"
          disabled={d.status.role === 'shared' && !d.settings.code_set}
          onClick={() => d.show('frameNote')}
        >
          {d.pref('wallNote', '') || 'Leave a note on this device'}
        </button>
      </>
    )
  if (w.id === 'note')
    return (
      <>
        <CardHead title="Family note" />
        <textarea
          className="grow"
          placeholder="Leave a note on this device"
          aria-label="Family note"
          data-board-entry="note"
          defaultValue={d.pref('note', '')}
          onChange={(e) => d.setPref('note', e.target.value)}
        />
      </>
    )
  return null
}
function TodayOffer() {
  const d = useDevice()
  if (!d.adult) return null
  const calendars = d.read('calendars').calendars
  const devices = d.read('devices').devices.filter((v) => !v.removed_at && !v.node)
  const missing = d.family.filter(
    (p) =>
      p.kind === 'adult' &&
      p.lives_here !== false &&
      p.id !== d.me?.id &&
      !devices.some((v) => v.person === p.id),
  )
  const started =
    d.home.slot === 'new' && d.index === 0 && !d.pref('firstDismissed', false)
      ? d.pref('setupDay', scenario ? d.today : '')
      : ''
  const hide = (key: string) => d.setPref(key + 'HiddenUntil', plus(d.today, 7))
  const available = (key: string) => d.pref(key + 'HiddenUntil', '') <= d.today
  const connect = available('calendars') && calendarOptions(calendars).length > 0
  const invite = () => d.show('pair', { person: missing.length === 1 ? missing[0].id : undefined })
  const inviteLabel = missing.length === 1 ? 'Invite ' + missing[0].name : 'Invite family'
  if (started && d.today >= started && d.today < plus(started, 7)) {
    const first =
      started === d.today &&
      !calendars.length &&
      !d.read('due', { today: d.today }).todos.length &&
      !d.read('events').events.some((e) => !e.gone)
    const add = devices.length <= 1 && d.me
    const calendarsNext = connect && !calendars.length && (!missing.length || !add)
    if (started !== d.today && !add && !calendarsNext && !missing.length) return null
    const name = d.household.name?.trim().replace(/^the +/i, '')
    return (
      <div className="card weekWelcome wrap">
        <div className="weekFaces">
          {d.family
            .filter((p) => p.lives_here !== false)
            .slice(0, d.wide ? 8 : 5)
            .map((p) => (
              <Face key={p.id} who={p} size={31} />
            ))}
        </div>
        <h2>
          {first ? 'What’s coming up first?' : name ? 'Welcome home, ' + name + '.' : 'Welcome home.'}
        </h2>
        {first ? (
          <>
            <button className="solid" onClick={() => d.show('newEvent')}>
              Add an event
            </button>
            <button className="soft" onClick={() => d.show('newTodo')}>
              Add a to-do
            </button>
          </>
        ) : (
          <>
            {missing.length > 0 && (
              <button className="soft" onClick={invite}>
                {inviteLabel}
              </button>
            )}
            {add && (
              <button className="soft" onClick={() => d.show('pair', { person: d.me?.id })}>
                Add another device
              </button>
            )}
            {calendarsNext && (
              <button className="soft" onClick={() => d.show('calendars')}>
                Connect calendars
              </button>
            )}
          </>
        )}
        <button
          onClick={() => {
            d.setPref('firstDismissed', true)
            hide('calendars')
            hide('invite')
          }}
        >
          Not now
        </button>
      </div>
    )
  }
  if (!connect && (!missing.length || !available('invite'))) return null
  return (
    <div className="card connect line">
      {connect ? <CalendarDays /> : <UserPlus />}
      <h2 className="sectionTitle grow">{connect ? 'Connect your calendars' : inviteLabel}</h2>
      <button aria-label="Not now" onClick={() => hide(connect ? 'calendars' : 'invite')}>
        {d.wide ? 'Not now' : <X />}
      </button>
      <button className="soft" onClick={connect ? () => d.show('calendars') : invite}>
        {connect ? 'Connect' : 'Invite'}
      </button>
    </div>
  )
}
export function Today() {
  const d = useDevice()
  const search = usePlaceSearch()
  const tools = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const header = tools.current!
    const list = header.closest<HTMLElement>('.scroll')!
    // Leave the pinned filters clear when keyboard focus reveals a row.
    const measure = () => list.style.setProperty('--today-tools', header.offsetHeight + 'px')
    const watcher = new ResizeObserver(measure)
    watcher.observe(header)
    measure()
    return () => {
      watcher.disconnect()
      list.style.removeProperty('--today-tools')
    }
  }, [])
  const board = d.read('today_board').board
  const names = new Map(board.catalog.map((card) => [card.id, card.name]))
  const widgets = board.widgets.filter((w: BoardWidget) => w.on && names.has(w.id))
  const mac = d.layout === 'mac'
  const [customizing, customize] = useState(!!d.route.customize)
  const control = useRef<HTMLButtonElement>(null)
  const live = mac && !d.shared && customizing
  const editor = useTodayDrawer(board)
  const close = () => {
    customize(false)
    control.current?.focus({ preventScroll: true })
  }
  useLayoutEffect(() => {
    if (!mac || d.shared) customize(false)
  }, [mac, d.shared])
  useMacCommands((key) => {
    if (!live || key !== 'escape') return false
    close()
    return true
  })
  const grid = widgets.length ? (
    <Grid
      cards={widgets}
      name={(w) => names.get(w.id) ?? w.id}
      customizing={live}
      render={(w) => (
        <CardStyle.Provider value={live ? editor.style(w.id) : null}>
          <Widget w={w} />
        </CardStyle.Provider>
      )}
    />
  ) : (
    <Message>Choose what you want to see here in Customize Today.</Message>
  )
  const shortcutCalendar =
    !d.shared && d.layout === 'phone' && !widgets.some((w: BoardWidget) => w.id === 'schedule')
  const shortcutTasks = !d.shared && !mac && !widgets.some((w: BoardWidget) => w.id === 'todos')
  const compactTools = d.layout === 'phone' || d.largeType
  const showRange = d.pageWidth >= 620
  const weatherByClock = d.shared && showRange
  return (
    <div className="today stack">
      <div className="boardHeader" ref={tools}>
        {d.android && search.drawer}
        {!(d.android && search.results) && (
          <div className="line boardTools">
            <div className="grow">
              <div className="dateTitle">
                <h1>{format(d.today, { weekday: 'long' })}</h1>
                <span>{format(d.today)}</span>
              </div>
              {mac && (
                <div className="line">
                  <Filters />
                  <SampleWeather />
                </div>
              )}
            </div>
            {d.shared ? (
              <>
                {(d.settings.code_set || d.status.role !== 'shared') && (
                  <IconButton
                    icon={SlidersHorizontal}
                    label="Customize Today"
                    onClick={() => d.show('customize')}
                  />
                )}
                {weatherByClock && <SampleWeather range />}
                <FrameClock />
              </>
            ) : mac ? (
              <div className="line">
                <button className="pill" onClick={() => d.show('askAbout', { fromToday: true })}>
                  <MessageSquareText />
                  Ask
                </button>
                <button
                  className="pill"
                  ref={control}
                  aria-expanded={live}
                  onClick={() => customize(!live)}
                >
                  <SlidersHorizontal />
                  Customize
                </button>
                <IconButton icon={Plus} label="Add" className="sun" onClick={() => d.show('create')} />
              </div>
            ) : d.android ? (
              <div className="line actions">
                <IconButton icon={Search} label="Search" onClick={search.toggle} />
                {compactTools ? (
                  <IconButton
                    icon={SlidersHorizontal}
                    label="Customize Today"
                    onClick={() => d.show('customize')}
                  />
                ) : (
                  <button
                    type="button"
                    className="chip"
                    aria-label="Customize Today"
                    onClick={() => d.show('customize')}
                  >
                    <SlidersHorizontal /> Customize
                  </button>
                )}
                <IconButton icon={Plus} label="Add" onClick={() => d.show('create')} />
                {d.layout === 'phone' && (
                  <button className="household" aria-label="Settings" onClick={() => d.push('settings')}>
                    <span />
                  </button>
                )}
              </div>
            ) : search.input ? (
              <div className="line actions">
                <div className="pill">
                  <IconButton icon={Plus} label="Add" onClick={() => d.show('create')} />
                  <IconButton
                    icon={SlidersHorizontal}
                    label="Customize Today"
                    onClick={() => d.show('customize')}
                  />
                </div>
                {search.input}
              </div>
            ) : (
              <Actions search={search.toggle} />
            )}
          </div>
        )}
        {!d.android && search.drawer}
        {!mac && !search.results && (
          <div
            className={'line todayFilters' + (shortcutCalendar || shortcutTasks ? ' hasShortcuts' : '')}
          >
            <Filters />
            {shortcutCalendar && (
              <IconButton
                icon={CalendarDays}
                label="Calendar"
                onClick={() => d.openTab('calendar', true)}
              />
            )}
            {shortcutTasks && (
              <IconButton icon={ListChecks} label="All to-dos" onClick={() => d.push('todos')} />
            )}
            {!weatherByClock && <SampleWeather range={showRange} />}
            {!d.shared && !d.android && !search.input && (
              <IconButton
                className="pill"
                icon={SlidersHorizontal}
                label="Customize Today"
                onClick={() => d.show('customize')}
              />
            )}
          </div>
        )}
        {d.syncNote}
      </div>
      {!search.results && <CopyGap />}
      {!search.results && <TodayOffer />}
      {search.results ||
        (mac && !d.shared ? (
          <div className="desktopCards">
            {grid}
            {live && <TodayDrawer editor={editor} close={close} />}
          </div>
        ) : (
          grid
        ))}
    </div>
  )
}
export function Customize() {
  const d = useDevice()
  const device = d.sheet?.device
  const b = d.read('today_board', { device }).board
  const [widgets, update] = useState(() =>
      b.widgets.filter((w) => b.catalog.some((c) => c.id === w.id)),
    ),
    [preset, choose] = useState<string>('custom')
  const arrows = d.layout === 'mac' || d.shared
  const [announcement, announce] = useState('')
  const [code, setCode] = useState('')
  function edit(i: number, patch: Partial<(typeof widgets)[number]>) {
    choose('custom')
    update(widgets.map((w, n) => (n === i ? { ...w, ...patch } : w)))
  }
  function move(i: number, shift: number, name: string) {
    const copy = widgets.slice()
    copy.splice(i + shift, 0, ...copy.splice(i, 1))
    choose('custom')
    update(copy)
    announce(name + ' moved to position ' + (i + shift + 1) + ' of ' + copy.length + '.')
  }
  function apply() {
    if (d.status.role === 'shared' && d.settings.code_set && !code) return
    const r = d.write(
      'set_today_board',
      {
        device,
        code: code || undefined,
        ...(preset === 'custom'
          ? { board: { widgets: widgets.filter((w) => b.catalog.some((c) => c.id === w.id)) } }
          : { preset: preset || undefined }),
      },
      'Today updated',
    )
    if (r) d.close()
  }
  return (
    <Sheet
      title="Customize Today"
      submit={apply}
      disabled={
        (d.status.role === 'shared' && d.settings.code_set && code.length !== 4) ||
        (preset === 'custom' && !widgets.some((w) => w.on))
      }
    >
      {d.status.role === 'shared' && d.settings.code_set && <Code value={code} set={setCode} />}
      <small>{device ? 'Layout on the selected device' : 'Layout for this device'}</small>
      <section className="card">
        {[
          { id: 'custom', label: 'My cards', description: undefined },
          ...b.presets,
          { id: '', label: 'Automatic', description: 'Follow the household’s apps.' },
        ].map((p) => (
          <Row
            key={p.id}
            title={p.label}
            note={p.description}
            onClick={() => choose(p.id)}
            arrow={false}
          >
            {preset === p.id && <Check />}
          </Row>
        ))}
      </section>
      {preset === 'custom' && (
        <>
          <small>Cards</small>
          <div className={arrows ? 'stack' : 'cardOrder card'}>
            {widgets.map((w, i) => {
              const catalog = b.catalog.find((e) => e.id === w.id)
              if (!catalog) return null
              return (
                <section
                  key={w.id}
                  aria-label={catalog.name}
                  className={arrows ? 'card' : 'cardPosition'}
                >
                  <div className="line">
                    <div className="grow">
                      <Toggle label={catalog.name} on={w.on} change={(on) => edit(i, { on })} />
                    </div>
                    <CardOrder
                      name={catalog.name}
                      index={i}
                      count={widgets.length}
                      arrows={arrows}
                      move={(by) => move(i, by, catalog.name)}
                    />
                  </div>
                  {w.on && (
                    <>
                      {catalog.variants.length > 1 && (
                        <Choice
                          label="Style"
                          value={w.variant}
                          options={catalog.variants.map((v) => [v.id, v.label])}
                          change={(variant) => edit(i, { variant })}
                        />
                      )}
                      {catalog.sizes.length > 1 && (
                        <Choice
                          label="Size"
                          value={w.size}
                          options={catalog.sizes.map((s) => [s.size, s.label])}
                          change={(size) => {
                            if (widgetSize(size)) edit(i, { size })
                          }}
                        />
                      )}
                    </>
                  )}
                </section>
              )
            })}
          </div>
          <span aria-live="polite" aria-atomic="true" className="srOnly">
            {announcement}
          </span>
          <small>
            {arrows ? 'Use the arrows to reorder.' : 'Drag a handle to reorder, or tap it for arrows.'}{' '}
            Phones stack the cards in this order.
          </small>
        </>
      )}
    </Sheet>
  )
}
