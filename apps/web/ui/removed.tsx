import { ServiceHistory } from './service'
import { JoinDemo } from './setup'
import { useLayoutEffect, useRef, useState } from 'react'
import { ChevronLeft, LockKeyhole } from 'lucide-react'
import { Face } from './faces'
import { Row } from './tableRows'
import { SearchBox } from './formControls'
import type { Entity } from './deviceContext'
import { areas, records } from './household'
import { dateWords, factWords, customFact, type Fact } from './factValues'
import { forgetConversation } from './ask/controller'
import type { FailedCopy, Household, Slot } from './store'
import { zone } from './riveras'

export function OpenFailed({
  failure,
  retry,
  close,
  cleared,
}: {
  failure: FailedCopy
  retry: () => void
  close: (problem: string) => void
  cleared: () => void
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  const safe = useRef<HTMLButtonElement>(null)
  const [confirm, ask] = useState(false)
  const [working, busy] = useState(false)
  const [message, notice] = useState('')
  useLayoutEffect(() => {
    const el = dialog.current!
    el.showModal()
    return () => el.close()
  }, [])
  useLayoutEffect(() => {
    if (!working) safe.current?.focus()
  }, [confirm, working])
  const name = failure.slot === 'riveras' ? 'The Riveras' : 'My household'
  const device = failure.index === undefined ? '' : ' · device ' + (failure.index + 1)
  const problem = failure.update ? 'Update Homefellow to open your home.' : failure.message
  const cancel = () => (confirm ? ask(false) : close(problem))
  async function reset() {
    if (working) return
    busy(true)
    try {
      await failure.reset()
      cleared()
    } catch (error) {
      busy(false)
      ask(false)
      notice((error as Error).message || 'Couldn’t reset this copy. Try again.')
    }
  }
  return (
    <dialog
      ref={dialog}
      className="openFailed"
      aria-labelledby="failedTitle"
      onCancel={(e) => {
        e.preventDefault()
        if (!working) cancel()
      }}
    >
      <div className="stack" key={confirm ? 'confirm' : 'retry'}>
        <small>
          {name}
          {device}
        </small>
        <h1 id="failedTitle">{confirm ? 'Reset this local copy?' : problem}</h1>
        {confirm ? (
          <>
            <p>
              {failure.count === 1
                ? 'This is the only device in this household. Resetting erases its changes, demo keys, photos and local backup. You won’t be able to open its exported backups.'
                : 'This erases the local copy on this device, including its chats, photos and demo keys. Its unsent changes will be lost. The other devices and household backup stay here.'}
            </p>
            <p>This can’t be undone.</p>
            <button type="button" ref={safe} className="soft" onClick={cancel} disabled={working}>
              Cancel
            </button>
            <button type="button" className="solid danger" disabled={working} onClick={reset}>
              {working ? 'Resetting…' : 'Reset local copy'}
            </button>
          </>
        ) : (
          <>
            <p>
              {failure.update
                ? 'A newer version saved this household. Reopen it in the latest version of Homefellow.'
                : failure.index === undefined
                  ? 'Try again to open the saved household. Nothing has been removed.'
                  : 'Try again first. If this keeps happening, you can reset the affected device and start fresh.'}
            </p>
            {message && (
              <p role="alert" className="danger">
                {message}
              </p>
            )}
            <button type="button" ref={safe} className="solid" onClick={retry}>
              Try again
            </button>
            {failure.index !== undefined && !message && (
              <button type="button" className="danger" onClick={() => ask(true)}>
                Start fresh
              </button>
            )}
            <button type="button" onClick={cancel}>
              Dismiss
            </button>
          </>
        )}
      </div>
    </dialog>
  )
}

export function TemporaryDemo() {
  return <a href="/?scene=welcome&preview=1">Open temporary demo</a>
}

// No household is open. Wait here for a choice, without showing the old copy
// or anything from a setup draft.
export function OpenProblem({
  slot,
  erased,
  temporary,
  error,
  unfinished,
  retry,
  leave,
}: {
  slot: Slot
  erased?: boolean
  temporary: boolean
  error: string
  unfinished: boolean
  retry: () => void
  leave: () => void
}) {
  const heading = useRef<HTMLHeadingElement>(null)
  // A focused button could take a held Enter as the answer.
  useLayoutEffect(() => heading.current?.focus(), [])
  const sample = slot === 'riveras'
  return (
    <div className="removedBackdrop">
      <section className="removed stack card" role="alert">
        <h1 ref={heading} tabIndex={-1}>
          {sample ? 'The Riveras' : 'My household'} couldn’t open
        </h1>
        {sample && erased && <p>The old copy was erased.</p>}
        {error && <p>{error}</p>}
        {temporary && <TemporaryDemo />}
        <button type="button" className="solid" onClick={retry}>
          Try again
        </button>
        <button type="button" onClick={leave}>
          {unfinished ? 'Resume setup' : 'Return to welcome'}
        </button>
      </section>
    </div>
  )
}

type CopyProps = { home: Household; index: number }
function OldHome({ home, index, exit }: CopyProps & { exit: () => void }) {
  const [path, open] = useState<string[]>([])
  const [query, filter] = useState('')
  const lists = home.read(index, 'removed_index').lists
  const groups: [string, Entity[]][] = [
    ['Family', lists.people],
    ...areas.map((area): [string, Entity[]] => [area.title, records(lists, area.id)]),
    ['No longer here', lists.gone],
  ]
  // An item may live in more than one area. A linked page should appear just once.
  const all = [...new Map(groups.flatMap(([, rows]) => rows.map((p) => [p.id, p] as const))).values()]
  const terms = query.trim().toLowerCase().split(/\s+/)
  const matches = (p: Entity) => {
    const text = [p.name, p.kind_label, p.make, p.model, p.location, p.provider_focus?.label]
      .join(' ')
      .toLowerCase()
    return terms.every((term) => text.includes(term))
  }
  const id = path.at(-1)
  const page = id
    ? home.read(index, 'removed_page', { entity: id, today: home.now(zone).slice(0, 10) }).page
    : undefined
  const facts: Fact[] = page
    ? [...page.columns.filter((c: Fact) => c.value != null), ...page.typed, ...page.free.map(customFact)]
    : []
  const links = page ? [...page.providers, ...page.looks_after] : []
  const connected = all.filter((p) => links.some((l) => l.other === p.id))
  function back() {
    if (id) open(path.slice(0, -1))
    else exit()
  }
  const row = (p: Entity) => (
    <Row
      key={p.id}
      icon={<Face who={p} size={36} />}
      title={p.name}
      note={p.kind_label}
      onClick={() => open([...path, p.id])}
    />
  )
  return (
    <section
      className="oldHome stack"
      onKeyDown={(e) => {
        if (e.key === 'Escape') back()
      }}
    >
      <header className="line">
        <button onClick={back}>
          <ChevronLeft />
          Back
        </button>
        <small>
          <LockKeyhole /> Removed device · Read only
        </small>
      </header>
      <div className="oldPages stack" key={id}>
        {page ? (
          <>
            <div className="line">
              <Face who={page} size={64} />
              <h1>{page.name}</h1>
            </div>
            {!!facts.length && (
              <section className="card">
                {facts.map((f) => (
                  <Row key={f.id} title={f.label} note={factWords(f)} />
                ))}
              </section>
            )}
            {!!connected.length && (
              <>
                <h3>{page.entity_type === 'provider' ? 'Looks after' : 'Who helps'}</h3>
                <section className="card">{connected.map(row)}</section>
              </>
            )}
            <ServiceHistory page={page} />
            {!!page.notes.length && (
              <>
                <h3>Notes</h3>
                <section className="card">
                  {page.notes.map((n) => (
                    <Row key={n.id} title={n.text} note={dateWords(n.on)} />
                  ))}
                </section>
              </>
            )}
            {!!page.todos.length && (
              <>
                <h3>To-dos</h3>
                <section className="card">
                  {page.todos.map((t, i) => (
                    <Row key={i} title={t.title} note={dateWords(t.due)} />
                  ))}
                </section>
              </>
            )}
            {!page.service?.records.length &&
              !page.notes.length &&
              !page.todos.length &&
              !facts.length &&
              !connected.length && <p>No details here yet.</p>}
          </>
        ) : (
          <>
            <h1>Household</h1>
            <p>These pages show what was here when this device was removed.</p>
            <SearchBox value={query} change={filter} placeholder="Find a page" />
            {groups.map(([label, rows]) => {
              const visible = rows.filter(matches)
              return (
                visible.length > 0 && (
                  <section className="stack" key={label}>
                    <h3>{label}</h3>
                    <div className="card">{visible.map(row)}</div>
                  </section>
                )
              )
            })}
            {!all.some(matches) && <p>No matching pages.</p>}
          </>
        )}
      </div>
    </section>
  )
}

export function RemovedCopy({
  home,
  visible,
  index,
  invite,
  leave,
  primary,
  visit,
  openLocal,
}: CopyProps & {
  visible: boolean
  openLocal: (i: number) => void
  invite: () => void
  leave: () => void
  primary?: string
  visit: () => void
}) {
  const [screen, change] = useState<'main' | 'read' | 'forget' | 'recover' | 'join'>('main')
  const [error, fail] = useState('')
  const status = home.read(index, 'status')
  const restored = status.state === 'needs_invite'
  if (screen === 'read' && status.can_browse)
    return <OldHome home={home} index={index} exit={() => change('main')} />
  function forget() {
    try {
      home.write(index, 'forget_removed', { confirmed: true })
      forgetConversation(home, index)
      change('main')
    } catch {
      fail('Couldn’t clear this device. Try again.')
    }
  }
  return (
    <div className="removedBackdrop">
      <section className="removed stack card">
        {screen === 'recover' || screen === 'join' ? (
          <>
            <button className="line" onClick={() => change('main')}>
              <ChevronLeft />
              Back
            </button>
            <h1>{screen === 'join' ? 'Join with an invite' : 'Use a recovery code'}</h1>
            <JoinDemo
              key={screen}
              visible={visible}
              current={home}
              step={screen}
              active={false}
              invite={() => change('join')}
              ready={(_, i) => openLocal(i)}
            />
          </>
        ) : screen === 'forget' ? (
          <>
            <h1>Remove everything from this device?</h1>
            <p>
              This clears its local copy, including its chats, drafts and demo keys. The other devices
              and the household backup stay.
            </p>
            <button className="solid danger" onClick={forget}>
              Remove this copy
            </button>
            <button className="soft" onClick={() => change('main')}>
              Cancel
            </button>
            {error && <p role="alert">{error}</p>}
          </>
        ) : restored ? (
          <>
            <h1>This device was restored from a backup.</h1>
            <p>
              What unlocks your home stays on each device. This example restored the records without the
              keys.
            </p>
            <button className="solid" onClick={() => change('join')}>
              I have an invite
            </button>
            <button className="soft" onClick={() => change('recover')}>
              Use a recovery code
            </button>
            <small>This demo uses its own local key. You won’t need to enter a real one.</small>
            <button className="danger" onClick={() => change('forget')}>
              Start fresh
            </button>
          </>
        ) : (
          <>
            <h1>{status.state === 'removed' ? 'This device was removed' : 'This copy is empty'}</h1>
            <p>
              {status.state === 'removed'
                ? 'What’s on it stays. Nothing new will arrive.'
                : 'The local household and keys have been cleared.'}
            </p>
            {primary && (
              <>
                <small>
                  A grown-up can invite a new local device. Continue on {primary}’s device to choose who
                  will use it.
                </small>
                <button className="solid" onClick={invite}>
                  Join again with an invite
                </button>
              </>
            )}
            {status.can_browse && (
              <button className="soft" onClick={() => change('read')}>
                See what’s here
              </button>
            )}
            {status.state === 'removed' && (
              <button className="danger" onClick={() => change('forget')}>
                Remove from this device
              </button>
            )}
            {primary && <button onClick={visit}>Switch to {primary}</button>}
            <button onClick={leave}>Back to setup</button>
          </>
        )}
      </section>
    </div>
  )
}
