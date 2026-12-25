import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { Bookmark, ChevronDown, ChevronRight, ChevronUp, Ellipsis, Plus, Wind } from 'lucide-react'
import tokens from '../../../assets/design/tokens.json'
import { Face } from './faces'
import { Header, IconButton } from './toolbar'
import { Row } from './tableRows'
import { useDevice, type DeviceState } from './deviceContext'
import { usePageState } from './pageState'
import {
  areaContent,
  areaChoices,
  areas,
  filterUnits,
  itemName,
  preview,
  savedLabel,
  type AreaContent,
  type Suggestion,
} from './household'
import { summary } from './placeSearch'
import { showAirFilter } from './airFilter'

// Use the actual room inside a folded or expanded sidebar. Each column
// keeps its panels even when an earlier card grows taller.
function useAcross(active: boolean, least: number, inset = 0, gap = 12) {
  const ref = useRef<HTMLDivElement>(null)
  const [count, set] = useState(1)
  useLayoutEffect(() => {
    const element = ref.current
    if (!active || !element) return
    const measure = () => {
      if (element.clientWidth)
        set(Math.max(1, Math.floor((element.clientWidth - inset + gap) / (least + gap))))
    }
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(element)
    return () => observer.disconnect()
  }, [active, least, inset, gap])
  return [ref, count] as const
}

export function FamilyPortraits() {
  const d = useDevice()
  const [open, setOpen] = usePageState('wholeFamily', false)
  const [add, setAdd] = useState(false)
  const family = d.android ? d.groups.people.concat(d.groups.animals) : d.family
  const members = family.filter((p) => p.lives_here !== false)
  const board = d.layout === 'tablet'
  const size = d.android
    ? board && !open && !d.largeType
      ? 84
      : 64
    : d.largeType
      ? 48
      : d.layout === 'phone'
        ? 54
        : 68
  const [card, across] = useAcross(d.android, board ? 100 : 72, 40)
  const limit =
    d.layout === 'mac'
      ? members.length
      : d.largeType
        ? 2
        : d.android
          ? across
          : Math.max(2, Math.floor((d.width - 52) / (size + 16)))
  return (
    <section className="card familyPortraits" aria-label="Family" ref={card}>
      <div className="line disclosure">
        <h2 className="sectionTitle">Family</h2>{' '}
        {limit < members.length && (
          <button className="familyToggle" aria-expanded={open} onClick={() => setOpen(!open)}>
            {open ? 'Show less' : 'Show all (' + members.length + ')'}
            <ChevronDown />
          </button>
        )}
      </div>
      <div
        style={{ '--portraits': d.android && open ? Math.min(6, limit) : limit } as React.CSSProperties}
        className={'cast' + (open || d.layout === 'mac' || d.largeType ? ' fullFamily' : '')}
      >
        {members.slice(0, open || !d.largeType ? undefined : limit).map((p) => (
          <button key={p.id} onClick={() => d.push('entity', { id: p.id })}>
            <Face who={p} size={d.android ? size - 8 : size} />
            <span>{p.name}</span>
          </button>
        ))}
        {(open || !d.largeType || limit >= members.length) && (
          <button onClick={() => setAdd(!add)} aria-expanded={add}>
            <span className="addFace" style={{ width: size, height: size }}>
              <Plus />
            </span>
            Person or pet
          </button>
        )}
      </div>
      {add && (
        <div className="wrap">
          {(['person', 'animal'] as const).map((step) => (
            <button
              key={step}
              className="soft"
              onClick={() => {
                setAdd(false)
                d.show('add', { step })
              }}
            >
              {step === 'person' ? 'Person' : 'Pet'}
            </button>
          ))}
        </div>
      )}
    </section>
  )
}
function start(d: DeviceState, item: Suggestion, area?: string) {
  d.show('add', { step: item.step, draft: item.draft, area })
}
function prompt(item: Suggestion, later = false) {
  return (
    (item.draft?.for?.some((id: string) => id !== 'all') ? 'Choose ' : later ? 'Add ' : '') + item.label
  )
}
function Later({ contents }: { contents: AreaContent[] }) {
  const d = useDevice()
  const [open, set] = usePageState('showLater', false)
  const seen = new Set<string>()
  const groups = contents
    .map(({ area, marked, later }) => ({
      area,
      later,
      saved: marked.filter((p) => !seen.has(p.id) && seen.add(p.id)),
    }))
    .filter((g) => g.saved.length + g.later.length)
  if (!groups.length) return null
  return (
    <section className="card later">
      <button className="line disclosure" aria-expanded={open} onClick={() => set(!open)}>
        <Bookmark />
        Later ({groups.reduce((n, g) => n + g.saved.length + g.later.length, 0)})<ChevronDown />
      </button>
      {open &&
        groups.map(({ area, saved, later }) => (
          <div key={area.id}>
            <h3>{area.title}</h3>
            {saved.map((p) => (
              <Row
                key={p.id}
                title={'Open ' + itemName(p)}
                icon={<Bookmark />}
                onClick={() => d.push('entity', { id: p.id })}
              />
            ))}
            {later.map((s) => (
              <Row
                key={s.key}
                title={prompt(s, true)}
                icon={<Plus />}
                onClick={() => start(d, s, d.android ? area.id : undefined)}
              />
            ))}
          </div>
        ))}
    </section>
  )
}

function AreaTile({ content }: { content: AreaContent }) {
  const d = useDevice()
  const { area, rows, count } = content
  const Icon = area.icon
  return (
    <button className="card areaTile" onClick={() => d.push('area', { id: area.id })}>
      <span className="line disclosure">
        <span className="areaSymbol" style={{ background: tokens.fills[area.tint] }}>
          <Icon />
        </span>
        <ChevronRight />
      </span>
      <strong>{area.title}</strong>
      {!!rows.length && <span>{savedLabel(area.id, rows)}</span>}
      <span className="muted">{preview(area, rows)}</span>
      {!!count && <span>{count} for later</span>}
    </button>
  )
}

function AirFilter() {
  const d = useDevice()
  return <Row title="Air filter" icon={<Wind />} onClick={() => showAirFilter(d, 'systems')} />
}

function Panel({ content, desktop = false }: { content: AreaContent; desktop?: boolean }) {
  const d = useDevice()
  const { area, rows, marked, toggle, paused, pause, later, hidden, suggestions, choose } = content
  const [open, setOpen] = usePageState(area.id + 'Open', d.route.area === area.id)
  const inline = d.android && d.route.name === 'home'
  const added = d.home.areaAddition.get(d.status.device)
  const recent = added?.access === d.status.access_revision ? added : undefined
  const last = useRef(recent)
  const panel = useRef<HTMLElement>(null)
  useEffect(() => {
    if (!recent || recent === last.current || recent.area !== area.id) return
    if (inline && !open) {
      setOpen(true)
      return
    }
    last.current = recent
    const row = panel.current?.querySelector('[data-saved="' + CSS.escape(recent.id) + '"]')
    row?.scrollIntoView({ block: 'nearest' })
    if (row && !window.matchMedia('(prefers-reduced-motion: reduce)').matches)
      row.animate([{ backgroundColor: 'var(--pale)' }, { backgroundColor: 'transparent' }], 1400)
  }, [area.id, recent, inline, open, setOpen])
  const [expanded, expand] = usePageState(area.id + 'Expanded', false)
  const [menu, setMenu] = usePageState(area.id + 'Options', '')
  const [browse, setBrowse] = usePageState(area.id + 'Add', false)
  const [restore, setRestore] = useState(false)
  const filter = area.id === 'systems' && !!filterUnits(d).length
  const toggleMenu = (s: Suggestion) => setMenu(menu === s.key ? '' : s.key)
  const suggestion = (s: Suggestion, deferred: boolean) => (
    <div className="suggestion" key={s.key}>
      <div className="areaRow">
        <Row
          title={prompt(s, deferred)}
          icon={!inline && <Plus />}
          arrow={!inline}
          onClick={() => start(d, s, area.id)}
          onMenu={() => toggleMenu(s)}
        />
        <IconButton icon={Ellipsis} label={'Options for ' + s.label} onClick={() => toggleMenu(s)} />
      </div>
      {menu === s.key && (
        <div className="wrap">
          <button
            className="soft"
            onClick={() => {
              choose(s, deferred ? undefined : 'later')
              setMenu('')
              if (deferred) expand(true)
            }}
          >
            {deferred ? 'Move to suggestions' : 'Later'}
          </button>
          <button
            className="soft"
            onClick={() => {
              choose(s, 'hidden')
              setMenu('')
            }}
          >
            Doesn’t apply
          </button>
        </div>
      )}
    </div>
  )
  const Icon = area.icon
  return (
    <section
      ref={panel}
      aria-label={area.title}
      className={'areaPanel stack ' + (desktop || inline ? 'card' : '')}
    >
      {inline && (
        <button
          className="areaToggle"
          aria-expanded={open}
          data-origin={area.id}
          onClick={() => {
            setOpen(!open)
            setBrowse(false)
            setMenu('')
            setRestore(false)
          }}
        >
          <span className="grow">
            {area.title}
            {!!rows.length && <small>{savedLabel(area.id, rows)}</small>}
            {!open && <small>{preview(area, rows)}</small>}
            {!!content.count && <small>{content.count} for later</small>}
          </span>
          {open ? <ChevronUp /> : <ChevronDown />}
        </button>
      )}
      {(!inline || open) && (
        <>
          {desktop && (
            <div className="line">
              <span className="areaSymbol" style={{ background: tokens.fills[area.tint] }}>
                <Icon />
              </span>
              <div>
                <h2>{area.title}</h2>
                <small>{rows.length ? savedLabel(area.id, rows) : area.hint}</small>
              </div>
            </div>
          )}
          {!!rows.length && (
            <div className="card">
              {!desktop && !inline && <h2 className="sectionTitle">Saved</h2>}
              {rows.map((p) => {
                const saved = marked.includes(p)
                return (
                  <div className="areaRow" key={p.id} data-saved={p.id}>
                    <Row
                      title={p.name}
                      icon={<Face who={p} size={inline ? 28 : 36} ring={!inline} />}
                      note={summary(p)}
                      onClick={() => d.push('entity', { id: p.id })}
                    />
                    <IconButton
                      label={
                        saved
                          ? 'Remove ' + itemName(p) + ' from Later'
                          : 'Revisit ' + itemName(p) + ' later'
                      }
                      icon={Bookmark}
                      pressed={saved}
                      onClick={() => toggle(p)}
                    />
                  </div>
                )
              })}
            </div>
          )}
          {!!later.length && (
            <div className="card">
              <h2 className="sectionTitle">Later</h2>
              {later.map((s) => suggestion(s, true))}
            </div>
          )}
          {!paused && !!suggestions.length && (
            <div className="card">
              <h2 className="sectionTitle">{rows.length ? 'Suggestions' : 'Start with one thing'}</h2>
              {suggestions.slice(0, expanded ? undefined : 3).map((s) => suggestion(s, false))}
              {!expanded && suggestions.length > 3 && (
                <button onClick={() => expand(true)}>Show all suggestions</button>
              )}
              {!rows.length && !desktop && !inline && (
                <p className="muted">Save what you know. You can fill in the rest anytime.</p>
              )}
            </div>
          )}
          {!!hidden.length && (
            <div className="card">
              <button aria-expanded={restore} onClick={() => setRestore(!restore)}>
                Doesn’t apply ({hidden.length})<ChevronDown />
              </button>
              {restore &&
                hidden.map((s) => (
                  <Row
                    key={s.key}
                    title={'Restore ' + s.label}
                    onClick={() => {
                      choose(s)
                      expand(true)
                    }}
                  />
                ))}
            </div>
          )}
          <div className="card">
            {filter && <AirFilter />}
            {area.id === 'insurance' && (
              <Row
                title="Add by company name"
                onClick={() =>
                  d.show('add', {
                    area: area.id,
                    step: 'helperWho',
                    draft: { does: 'insurer', for: [] },
                  })
                }
              />
            )}
            <button
              className="line disclosure"
              aria-expanded={browse}
              onClick={() => setBrowse(!browse)}
            >
              {!inline && <Plus />}
              {filter ? 'Add equipment' : area.add}
              {!inline && <ChevronDown />}
            </button>
            {browse && (
              <div className="areaChoices">
                {areaChoices(d, area.id, true).map((s) => (
                  <Row key={s.key} title={s.label} onClick={() => start(d, s, area.id)} />
                ))}
                {area.id === 'systems' && !filter && <AirFilter />}
                <Row
                  title="Someone who helps"
                  onClick={() => d.show('add', { step: 'helperDoes', area: area.id })}
                />
                <Row title="Browse all" onClick={() => d.show('add', { area: area.id })} />
              </div>
            )}
            {(!!suggestions.length || paused) && (
              <button className="suggestionPause" onClick={() => pause(!paused)}>
                {paused ? 'Show suggestions' : 'Hide suggestions'}
              </button>
            )}
          </div>
        </>
      )}
    </section>
  )
}
export function HouseholdArea() {
  const d = useDevice()
  const area = areas.find((a) => a.id === d.route.id)!
  return (
    <div className="stack areaPage">
      <Header title={area.title} back />
      <Panel content={areaContent(d, area)} />
    </div>
  )
}
export function HouseholdBoard({ away }: { away: React.ReactNode }) {
  const d = useDevice()
  const desktop = d.layout === 'mac'
  const contents = areas
    .filter((area) => d.groups.guide?.areas[area.id]?.visible)
    .map((area) => areaContent(d, area))
  const added = d.home.recentItem.get(d.status.device)
  const recent = added?.access === d.status.access_revision ? d.entity(added.id) : undefined
  const [grid, across] = useAcross(d.android, d.largeType ? 450 : 300, 0, 16)
  const count = contents.length + (away ? 1 : 0)
  const columns = d.android
    ? Math.min(count === 4 ? 2 : 3, across)
    : Math.max(1, Math.min(3, Math.floor((d.width - 60) / 335)))
  return (
    <>
      {!desktop && recent && !recent.left && (
        <div className="card recentItem">
          <small>Recently added</small>
          <Row
            title={recent.name}
            note={summary(recent)}
            icon={<Face who={recent} />}
            onClick={() => d.push('entity', { id: recent.id })}
          />
        </div>
      )}
      {contents.every((c) => !c.rows.length) && (
        <p className="muted">
          Pick an area to start. Save a filter size or your vet’s number so it’s easy to find later.
        </p>
      )}
      <Later contents={contents} />
      {desktop || d.android ? (
        <div className="areaColumns" ref={grid}>
          {Array.from({ length: columns }, (_, i) => (
            <div className="stack" key={i}>
              {contents
                .filter((_, n) => n % columns === i)
                .map((c) => (
                  <Panel content={c} desktop={desktop} key={c.area.id} />
                ))}
              {i === contents.length % columns && away}
            </div>
          ))}
        </div>
      ) : (
        <div className="areaGrid">
          {contents.map((c) => (
            <AreaTile content={c} key={c.area.id} />
          ))}
        </div>
      )}
    </>
  )
}
