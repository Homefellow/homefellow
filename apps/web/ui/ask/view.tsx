import { maxQuestion } from '../contracts/limits'
import { decode, arrayOf, type Checked } from '../decode'
import { layer, proposal } from '../sheets'
import { editable, editChanges, type DraftValues } from './review'
import { demoDevice, matches, recordings, type Recording } from './playback'
import { Activity, type Run } from './activity'
import { Records } from './records'
import { householdTopic, pageQuestion, topicName } from './subject'
import { Mic, Waves, PawPrint, Backpack, ShoppingBasket, Luggage } from 'lucide-react'
import { addDictation, ReadAction, readMode } from '../voice/controls'
import { useAudio } from '../voice/audio'
import { useVoicePacks, hasDictation } from '../voice/packages'
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import {
  History,
  Menu,
  FileText,
  Link2,
  SquarePen,
  X,
  Copy,
  RotateCcw,
  ArrowUp,
  Square,
  CalendarDays,
  ListChecks,
  ChevronRight,
  ChevronDown,
  HardDriveDownload,
} from 'lucide-react'
import { Header, IconButton } from '../toolbar'
import { Choice, Field, Toggle } from '../formControls'
import { Face } from '../faces'
import { Sheet, Confirm } from '../actionSheet'
import { Row, Message } from '../tableRows'
import { useDevice } from '../deviceContext'
import { showsChatColumn } from '../screenPlacement'
import type { ChatLine, TrailItem } from './trail'
import { DownloadOnce } from '../mobileData'
import { Chats } from './history'
import { Working } from './workings'
import { Trail } from './lookupChips'
import { Computer, Where } from './where'
import { usingComputer, computerPreference } from './computer'
import { offeredHub, selectedHub, useHub } from './hub'
import { address } from '../hubAccess'
import { useRowMenu } from '../swipe'
import { appleMobile } from './device'
import { useModel, conversation, firstSuggestion } from './controller'

type Model = ReturnType<typeof useModel>
const downloadSize = (m: Model, extra = m.extra) => {
  const bytes = m.release.bytes + extra
  return bytes < 1e9 ? Math.ceil(bytes / 1e6) + ' MB' : (bytes / 1e9).toFixed(1) + ' GB'
}
const megabytes = (n: number) => Math.floor(n / 1e6).toLocaleString('en-US') + ' MB'
function Status({ model: m }: { model: Model }) {
  const label = m.checking ? 'Checking the download' : 'Getting Ask ready'
  return (
    <div className="askProgress" role="status">
      <div className="line">
        <div className="grow">
          {label} · {Math.floor((m.progress * 100) / m.total)}%
          {!m.checking && (
            <small>
              {megabytes(m.progress)} of {megabytes(m.total)}
            </small>
          )}
        </div>
        <button type="button" className="chip" onClick={m.stopDownload}>
          Stop download
        </button>
      </div>
      <progress max={m.total} value={m.progress} aria-label={label} />
    </div>
  )
}
function Availability({ model: m }: { model: Model }) {
  const d = useDevice()
  if (!m.checked || m.switching) return <small>Checking this browser…</small>
  if (m.controller) return <Status model={m} />
  const name = m.ready
    ? m.hot
      ? 'Ask is ready on this device'
      : m.warming
        ? 'Opening Ask on this device…'
        : m.temporary
          ? 'Ask is in this tab'
          : 'Ask is saved on this device'
    : m.waiting
      ? d.layout === 'mac'
        ? 'Waiting for a connection'
        : 'Waiting for Wi-Fi'
      : m.status
        ? 'Download paused'
        : m.progress
          ? 'Resume download'
          : m.available
            ? 'Get Ask for this browser'
            : 'About local Ask'
  return (
    <button
      type="button"
      className="modelLink"
      onClick={() => d.show('askSettings', { fromPage: d.sheet?.name === 'askAbout' })}
    >
      <HardDriveDownload />
      {name}
      {!m.ready && !m.waiting && m.available && ' · ' + downloadSize(m)}
      <ChevronRight />
    </button>
  )
}
function ModelChoice({ model: m, testing = false }: { model: Model; testing?: boolean }) {
  const d = useDevice()
  const restricted = testing && m.preferCompact && m.standard
  const showAll = d.pref('testing.askAboveTier', false)
  const locked = m.switching || !!m.speaking || !!m.queued
  if (m.controller) return null
  // With no server catalog, deleting this size can leave only the other
  // local file. Keep it reachable without reloading or starting a download.
  const choices = m.small ? m.standard : m.compact
  if (!choices && !testing) return null
  return (
    <>
      {testing && m.checked && (
        <div className="stack smallGap" role="group" aria-label="Model recommendation">
          <p>Detected RAM · {m.reported ? 'About ' + m.reported + ' GiB' : 'Not reported'}</p>
          <p>
            Default tier ·{' '}
            {m.preferCompact ? 'Compact · 0.8B' : m.standard ? 'Standard · 2B' : 'No model offered'}
          </p>
          <small>Browsers may round or cap the memory estimate. Touch devices favor Compact.</small>
          {restricted && (
            <>
              <Toggle
                label="Show models above the recommended tier"
                on={showAll}
                disabled={locked}
                change={(on) => d.setPref('testing.askAboveTier', on)}
              />
              {(showAll || !m.small) && (
                <small>Standard needs more memory and may close this tab.</small>
              )}
            </>
          )}
        </div>
      )}
      {choices && (
        <div className="askModels" role="group" aria-label="Model size">
          {m.compact && (
            <button
              type="button"
              aria-pressed={m.small}
              disabled={locked}
              onClick={() => m.choose(true)}
            >
              Compact · 0.8B
            </button>
          )}
          {m.standard && (!restricted || showAll || !m.small) && (
            <button
              type="button"
              aria-pressed={!m.small}
              disabled={locked}
              onClick={() => m.choose(false)}
            >
              Standard · 2B
            </button>
          )}
        </div>
      )}
      {appleMobile && !m.small && !restricted && (
        <small>
          Standard needs more memory and may cause this tab to reload. We recommend Compact on this
          device.
        </small>
      )}
      {appleMobile && m.small && m.savedStandard && !m.ready && (
        <small>Standard is still saved. Compact needs a separate download and uses less memory.</small>
      )}
    </>
  )
}
function Setup({ model: m, queue }: { model: Model; queue: (temporary?: boolean) => void }) {
  const d = useDevice(),
    talk = conversation(d)
  if (!m.checked || m.switching) return <small>Checking this browser…</small>
  if (m.ready) return null
  if (!m.available || !crossOriginIsolated) return <Availability model={m} />
  return (
    <section className="card stack askSetup" aria-label="Get Ask ready">
      {m.controller ? (
        <>
          <Status model={m} />
          {talk.queued ? (
            <div className="line">
              <small>Ask will send your question when it’s ready. You can explore in this tab.</small>
              <button className="chip" type="button" onClick={() => talk.finishDownload()}>
                Cancel question
              </button>
            </div>
          ) : (
            <button
              className="soft"
              type="button"
              disabled={!!m.queued || !talk.draft.trim()}
              onClick={() => queue()}
            >
              Send when ready
            </button>
          )}
        </>
      ) : (
        <>
          <strong>Ask runs privately on this device</strong>
          {d.layout !== 'phone' && <ModelChoice model={m} />}
          <small>
            {d.layout === 'phone' &&
              appleMobile &&
              !m.small &&
              m.compact &&
              'Standard uses more memory. You can switch to Compact in Download options. '}

            {appleMobile
              ? 'Keep this tab open. The first answer can take several minutes. '
              : m.small
                ? 'Compact uses less memory. '
                : 'Standard is better at complex questions. '}
            {m.storage
              ? 'You can keep exploring while it downloads.'
              : 'This browser can only keep the model until you reload or close this tab.'}
          </small>
          {m.status && <small role="status">{m.status}</small>}
          {m.blocked && (
            <>
              <small>Waiting for an unmetered connection with Data Saver off.</small>
              <DownloadOnce
                file={m.offerTab ? 'Ask for this tab' : 'Ask'}
                size={downloadSize(m)}
                inline
                disabled={!!m.queued || !!m.speaking}
                start={(once) => void m.download({ temporary: m.offerTab, once })}
              />
            </>
          )}
          <button
            className="solid"
            type="button"
            disabled={m.blocked || !!m.queued || !talk.draft.trim()}
            onClick={() => queue()}
          >
            {m.progress ? 'Resume & ask' : 'Download & ask'} · {downloadSize(m)}
          </button>
          {m.offerTab && (
            <button
              className="soft"
              type="button"
              disabled={m.blocked || !!m.queued}
              onClick={() => queue(true)}
            >
              Download for this tab & ask · {downloadSize(m)}
            </button>
          )}
          <div className="line">
            <button className="chip" type="button" onClick={() => talk.openSetup(false)}>
              Cancel
            </button>
            <button className="chip" type="button" onClick={() => d.show('askSettings')}>
              Download options
            </button>
          </div>
        </>
      )}
    </section>
  )
}
function ModelPanel() {
  const d = useDevice(),
    m = useModel()
  const size = downloadSize(m)
  const policy = d.read('ask_policy').policy
  const testing = d.pref('testing.unlocked', false) && d.sheet?.testing
  const thinking = d.pref<string>('askThinking', 'short')
  const [computer, show] = useState(!testing && usingComputer(d, m.release.model))
  const open = () => {
    if (d.sheet?.fromPage) d.close()
    else d.go('ask')
  }
  return (
    <Sheet title={testing ? 'Ask’s model' : 'Ask uses'}>
      {!testing && <Where model={m} computer={computer} show={show} />}
      {computer && !testing ? (
        <Computer
          model={m}
          open={open}
          setup={() => {
            d.setPref(computerPreference, '')
            show(false)
          }}
        />
      ) : (
        <section className="card stack">
          <div className="line modelHeading">
            <span className="tileIcon">
              <HardDriveDownload />
            </span>
            <div>
              <h2>{m.release.model}</h2>
              <small>Model · {downloadSize(m, 0)}</small>
            </div>
          </div>
          <p>
            Questions, lookups and answers stay on this device. The optional model is shared by the
            simulated devices in this browser. Chats stay with the device that asked.
          </p>
          {m.temporary && m.compact && m.standard && (
            <small>Switching models releases this tab’s temporary download.</small>
          )}
          <ModelChoice model={m} testing={testing} />
          {testing && !m.small && (
            <section className="askPolicy">
              <Choice
                label="Thinking"
                options={[
                  ['off', 'Off'],
                  ['short', 'Short'],
                  ['full', 'Full'],
                ]}
                value={thinking}
                disabled={!!m.speaking || !!m.queued || m.switching}
                change={(value) => d.setPref('askThinking', value)}
              />
              <small>
                {thinking === 'off'
                  ? 'Answer without a thinking step.'
                  : thinking === 'short'
                    ? 'Think briefly before answering.'
                    : 'Allow more time to think. Answers can take several minutes.'}
              </small>
            </section>
          )}
          {!m.checked || m.switching ? (
            <p>Checking this browser…</p>
          ) : m.controller ? (
            <Status model={m} />
          ) : m.ready ? (
            <>
              <h3>
                {m.temporary
                  ? 'Ready until you reload or close this tab'
                  : m.hot
                    ? 'Ready to use'
                    : m.warming
                      ? 'Opening Ask…'
                      : 'Saved on this device'}
              </h3>
              <button type="button" className="solid" onClick={open}>
                Open Ask
              </button>
              <Toggle
                label="Keep Ask ready on this browser"
                note="Keep the model open between questions. Turning this off keeps the download."
                on={m.keepReady}
                disabled={!m.canRelease}
                change={m.keep}
              />
              {m.extra > 0 && m.available && (
                <>
                  <button
                    type="button"
                    className="soft"
                    disabled={m.blocked || !!m.speaking}
                    onClick={() => m.download({ temporary: m.temporary })}
                  >
                    Get faster startup · {megabytes(m.extra)}
                  </button>
                  {m.blocked && (
                    <DownloadOnce
                      file="faster startup"
                      size={megabytes(m.extra)}
                      disabled={!!m.speaking}
                      start={(once) => void m.download({ temporary: m.temporary, once })}
                    />
                  )}
                </>
              )}
            </>
          ) : (
            <>
              {!crossOriginIsolated ? (
                <p>
                  Ask needs an isolated, secure browser context. Open the private preview directly over
                  HTTPS.
                </p>
              ) : !m.available ? (
                <p>
                  This preview has no model file available. You can still use the rest of Homefellow.
                </p>
              ) : (
                <>
                  {m.extra > 0 && (
                    <p>
                      Includes {megabytes(m.extra)} of preprocessed tool instructions to speed up the
                      first answer.
                    </p>
                  )}
                  {m.progress > 0 && <p>{megabytes(m.progress)} saved so far.</p>}
                  {!m.storage && (
                    <p>
                      This browser can only keep Ask in memory until you reload or close the tab. It
                      can’t resume an interrupted download.
                    </p>
                  )}
                  {m.blocked && (
                    <>
                      <p>Waiting for an unmetered connection with Data Saver off.</p>
                      <DownloadOnce
                        file={m.offerTab ? 'Ask for this tab' : 'Ask'}
                        size={size}
                        disabled={!!m.queued || !!m.speaking}
                        start={(once) => void m.download({ temporary: m.offerTab, once })}
                      />
                    </>
                  )}
                  <button
                    type="button"
                    className="solid"
                    disabled={m.blocked}
                    onClick={() => m.download()}
                  >
                    {m.progress ? 'Resume download' : 'Download Ask · ' + size}
                  </button>
                  {m.offerTab && (
                    <section className="stack smallGap">
                      <p>
                        This browser can’t save all {size}. On a computer with enough memory you can
                        download the whole model for this tab. It will be gone when you reload or close
                        the tab.
                      </p>
                      <button
                        type="button"
                        className="soft"
                        disabled={m.blocked}
                        onClick={() => m.download({ temporary: true })}
                      >
                        Download for this tab · {size}
                      </button>
                    </section>
                  )}
                  {m.storage && (
                    <Toggle
                      label="Download on Wi-Fi"
                      note="While Ask is open, if this browser can detect Wi-Fi and store the file."
                      on={m.waiting}
                      change={m.wifi}
                    />
                  )}
                  <small>
                    {appleMobile
                      ? 'Use Wi-Fi for the download. Keep this tab open while Ask works. The first answer can take several minutes.'
                      : 'A recent desktop browser works best. Start the download only if you have enough data and space.'}
                  </small>
                </>
              )}
            </>
          )}
          {m.status && !m.controller && <p className="muted">{m.status}</p>}
          {!m.controller && (m.ready || m.progress > 0) && (
            <button
              type="button"
              className="danger"
              disabled={!m.canRemove}
              onClick={() => d.show('removeModel', { id: m.release.sha256, model: m.release.model })}
            >
              Remove download
            </button>
          )}
        </section>
      )}
      <section className="card stack askPolicy">
        <h3>Changes on this device</h3>
        <Choice
          label="When Ask suggests a change"
          value={policy.mode}
          options={[
            ['confirm_all', d.largeType ? 'Ask first' : 'Ask before every change'],
            ['auto_add', d.largeType ? 'Auto-add' : 'Auto-apply additions'],
          ]}
          change={(mode) =>
            d.write('ask_set_policy', { auto: mode === 'auto_add' }, 'Ask settings saved')
          }
        />
        <small>
          With automatic additions on, Ask can save groceries right away with Undo. Calendar events,
          edits and removals always need your approval. Check important details in the household records.
        </small>
        <Row
          icon={<Waves />}
          title="Voice settings"
          note="Optional speech on this browser"
          onClick={() => d.show('voiceSettings')}
        />
      </section>
      <small>
        {m.release.notice}{' '}
        <a href="/ask/model-license.txt" target="_blank" rel="noreferrer">
          Model license
        </a>{' '}
        ·{' '}
        <a href="/ask/runtime-license.txt" target="_blank" rel="noreferrer">
          Wllama license
        </a>
      </small>
    </Sheet>
  )
}
function cardArgs(chat: string, message: string, proposal: string) {
  return { chat, message, proposal }
}
type Proposal = Checked<typeof proposal>
function Proposals({ line, chat }: { line: ChatLine; chat: string }) {
  const d = useDevice()
  const cards = decode(arrayOf(proposal), line.proposals)
  const pending = cards.filter((p) => p.status.state === 'pending')
  const args = (p: Proposal) => cardArgs(chat, line.id, p.id)
  const confirm = (p: Proposal) =>
    d.write('ask_confirm_proposal', { ...args(p), today: d.today }, 'Change saved')
  function all() {
    for (const card of pending) if (!confirm(card)) break
  }
  return (
    <div className="stack proposals">
      {cards.map((p) => {
        const status = p.status.state
        const applied = status === 'applied'
        return (
          <section className="card stack proposed" key={p.id}>
            <small>
              {status === 'pending'
                ? 'Suggested change'
                : applied
                  ? p.status.auto
                    ? 'Added automatically'
                    : 'Saved'
                  : status === 'undone'
                    ? 'Undone'
                    : 'Discarded'}
            </small>
            <h2>{p.title}</h2>
            {(p.details ?? []).map((f, i) => (
              <div className="proposalField" key={i}>
                <span>{f.label}</span>
                <strong>{f.value}</strong>
              </div>
            ))}
            {status === 'pending' && (
              <div className="wrap">
                <button type="button" className="solid" onClick={() => confirm(p)}>
                  {p.confirm_label}
                </button>
                {editable(p).length > 0 && (
                  <button
                    type="button"
                    className="soft"
                    onClick={() => d.show('editProposal', { card: p, args: args(p) })}
                  >
                    Edit
                  </button>
                )}
                <button
                  type="button"
                  onClick={() => d.write('ask_dismiss_proposal', args(p), 'Discarded')}
                >
                  Discard
                </button>
              </div>
            )}
            {applied && p.status.entry_id && (
              <button
                type="button"
                className="soft"
                onClick={() => d.write('ask_undo_proposal', args(p), 'Undone')}
              >
                Undo
              </button>
            )}
          </section>
        )
      })}
      {pending.length > 1 && (
        <button type="button" className="solid" onClick={all}>
          Confirm all
        </button>
      )}
    </div>
  )
}

// Keep opened sources available when a streaming answer becomes a saved turn.
const openedSources = new WeakSet<Run>()
function ReplyActions({
  run,
  lookups,
  results,
  children,
}: {
  run?: Run
  lookups: TrailItem[]
  results?: Run['results']
  children?: ReactNode
}) {
  const d = useDevice()
  const [open, expand] = useState(() => !!run && openedSources.has(run))
  const phoneSources =
    d.layout === 'phone' && lookups.some((row) => row.found || d.pref('testing.askShowNothing', true))
  if (!children && !phoneSources) return null
  return (
    <>
      <div className="wrap answerActions">
        {children}
        {phoneSources && (
          <button
            type="button"
            className="sourceLink"
            aria-expanded={open}
            onClick={() => {
              if (run) {
                if (open) openedSources.delete(run)
                else openedSources.add(run)
              }
              expand(!open)
            }}
          >
            Sources <ChevronDown />
          </button>
        )}
      </div>
      {phoneSources && open && (
        <div className="stack smallGap askSources">
          <Trail items={lookups} active={!children} />
          <Records results={results} />
        </div>
      )}
    </>
  )
}

async function copyAnswer(d: ReturnType<typeof useDevice>, text: string) {
  try {
    await navigator.clipboard.writeText(text)
    d.alert('Copied')
  } catch {
    d.alert('Select the answer to copy it.')
  }
}

function ReplyMenu() {
  const d = useDevice()
  const { chat, message, hub } = layer(d.sheet, 'replyMenu')
  const talk = conversation(d)
  const lines: ChatLine[] = hub
    ? selectedHub(d)
      ? talk.hub.lines
      : []
    : d.read('ask_chat', { chat }).lines
  const i = lines.findIndex((line) => line.id === message)
  const question = lines[i - 1]?.text
  return (
    <Sheet title="Answer">
      {i < 0 ? (
        <Message>This answer is no longer available.</Message>
      ) : (
        <section className="card">
          <Working line={lines[i]} question={question} run={conversation(d).runs.get(message)} menu />
          <Row
            title="Copy answer"
            icon={<Copy />}
            onClick={() => {
              void copyAnswer(d, lines[i].text)
              d.close()
            }}
          />
          {question && (
            <Row
              title="Ask again"
              icon={<RotateCcw />}
              onClick={() => {
                if (hub) talk.hub.draft = question
                else talk.repeat(question)
                d.close()
              }}
            />
          )}
        </section>
      )}
    </Sheet>
  )
}

function Exchange({
  line,
  chat,
  question,
  old,
}: {
  line: ChatLine
  chat: string
  question: string
  old: boolean
}) {
  const d = useDevice(),
    talk = conversation(d)
  const [expanded, toggle] = useState(false)
  const error = line.ending === 'gave_up' || line.ending === 'timed_out'
  const stopped = line.ending === 'stopped'
  const menu = useRowMenu<HTMLDivElement>(line.speaker !== 'person' && !!line.text, () =>
    d.show('replyMenu', { chat, message: line.id, hub: line.hub }),
  )
  if (line.speaker === 'person') return <div className="questionBubble">{line.text}</div>
  const run = talk.runs.get(line.id)
  const fold = old && line.text.length > 310
  return (
    <div className="answer stack smallGap">
      <Activity run={run} />
      {(d.layout !== 'phone' || line.hub) && (
        <>
          <Trail items={line.looked_up} />
          <Records results={run?.results} />
        </>
      )}
      {line.text && (
        <div {...menu} className={'prose ' + (fold && !expanded ? 'clipped' : '')}>
          {line.text}
        </div>
      )}
      {fold && (
        <button type="button" className="chip" onClick={() => toggle(!expanded)}>
          {expanded ? 'Less' : 'More'}
        </button>
      )}
      {!!line.proposals?.length && <Proposals line={line} chat={chat} />}
      {error ? (
        <p className="danger">Ask couldn’t finish this answer.</p>
      ) : stopped ? (
        <p className="muted">Stopped.</p>
      ) : (
        line.ending === 'cut_off' && <p>Reached the answer limit.</p>
      )}
      <ReplyActions run={run} lookups={line.hub ? [] : line.looked_up} results={run?.results}>
        {line.text && (
          <IconButton icon={Copy} label="Copy answer" onClick={() => void copyAnswer(d, line.text)} />
        )}
        {line.text && <ReadAction text={line.text} />}
        {question && (
          <button
            type="button"
            onClick={() => {
              if (line.hub) talk.hub.draft = question
              else talk.repeat(question)
            }}
          >
            <RotateCcw />
            {error ? 'Try again' : stopped ? 'Carry on' : 'Ask again'}
          </button>
        )}
      </ReplyActions>
      <Working line={line} question={question} run={run} />
    </div>
  )
}
const icons = { vet: PawPrint, trip: Backpack, lake: Luggage, food: ShoppingBasket }
function SuggestedQuestions({ busy, play }: { busy: boolean; play: (id: Recording) => void }) {
  const d = useDevice()
  // The same records drive every entry point. If one changed, try the
  // packing list in its place, never a stale recorded answer.
  const choices: Recording[] = ['trip', 'vet', 'food', 'lake']
  const ids = choices.filter((id) => matches(d, id)).slice(0, 3)
  if (!ids.length) return null
  return (
    <div className="stack questions demoQuestions" role="group" aria-label="Suggested questions">
      {ids.map((id) => {
        const Icon = icons[id]
        return (
          <button
            className="card"
            type="button"
            key={id}
            disabled={busy}
            aria-description="Plays a saved model run with the Riveras’ records"
            onClick={() => play(id)}
          >
            <Icon />
            <span className="grow">{recordings[id].question}</span>
            <ChevronRight />
          </button>
        )
      })}
    </div>
  )
}
function Chat({ openInAsk, voiceBar }: { openInAsk?: (chat: string) => void; voiceBar?: ReactNode }) {
  const d = useDevice(),
    m = useModel(),
    talk = conversation(d)
  const narrow = !!openInAsk
  const desktop = d.layout === 'mac' && (d.wide || narrow)
  const current = talk.chat
  const node = useHub(d, talk.hub, !!(current || talk.anchor || narrow))
  const hub = node ? talk.hub : undefined
  const offline = node && address(d, node) === 'unavailable'
  const setup = !hub && talk.setup && !m.ready
  const demo = !hub && !narrow && !talk.about && demoDevice(d)
  const input = hub || talk
  const automatic = readMode(d) === 'always' && !d.shared
  const { speak, listen } = useVoicePacks(automatic || hasDictation())
  const audio = useAudio(d.active && (!d.sheet || d.sheet.name === 'askAbout') && automatic)
  const speakingIn = useRef<string | undefined>(undefined)
  useLayoutEffect(() => {
    if (speakingIn.current !== undefined && speakingIn.current !== current) audio.stop()
  }, [current])
  function prepareReading() {
    // Reserve audio at the user's gesture. Leaving the chat, hiding this
    // document or changing device closes it before any reply can play.
    const read = automatic && speak.ready ? audio.player(d.pref('voice', 'slt')) : undefined
    return (result?: Promise<string | undefined>) => {
      const chat = talk.chat
      if (!read) return
      speakingIn.current = chat
      if (!result) read()
      else
        void result.then(
          (answer) => read(chat === talk.chat ? answer : undefined),
          () => read(),
        )
    }
  }
  function request(start: () => Promise<string | undefined> | undefined) {
    const read = prepareReading()
    read(start())
  }
  function queue(temporary = false) {
    const read = prepareReading()
    if (!talk.queue(d, temporary, read)) read()
  }
  const canSend = m.ready || !!offline
  const askHub = (question: string) => {
    if (!canSend) d.show('askSettings')
    else if (node) request(() => talk.throughHub(d, node, question))
  }
  useEffect(() => {
    if (d.active && !asking && (!d.sheet || narrow)) talk.seen()
  }, [d.active, d.sheet, current, talk.unread, talk.controller, narrow])
  const lines: ChatLine[] = hub ? hub.lines : current ? d.read('ask_chat', { chat: current }).lines : []
  const asking = hub ? hub.working : !!talk.controller && talk.current === current
  const debug = d.pref('testing.askWorking', false)
  const busy = !!m.speaking || !!m.queued || m.switching
  const canDictate = listen.ready && !voiceBar && !asking && !busy && !setup && !d.shared
  const capture = useAudio(canDictate && d.active && (!d.sheet || narrow))
  const active = busy || !!capture.phase
  useLayoutEffect(() => {
    capture.stop()
  }, [node, current, talk.about])
  useEffect(() => {
    if (!capture.phase) return
    const cancel = (e: KeyboardEvent) => {
      if (!e.isComposing && (e.key === 'Escape' || ((e.ctrlKey || e.metaKey) && e.key === '.'))) {
        e.preventDefault()
        capture.stop()
      }
    }
    window.addEventListener('keydown', cancel, true)
    return () => window.removeEventListener('keydown', cancel, true)
  }, [capture.phase])
  const closed = !hub && lines.at(-1)?.speaker === 'person' && !asking
  const listing = useRef<HTMLDivElement>(null)
  const field = useRef<HTMLTextAreaElement>(null)
  // A network refresh can redraw Ask between the browser editing the field and
  // onInput. Only replace its text when the saved draft or its owner changes.
  const draft = input.draft
  useLayoutEffect(() => {
    const el = field.current
    if (el && el.value !== draft) el.value = draft
  }, [draft, input, talk.draftKey])
  const nearEnd = useRef(true)
  const about = talk.about === householdTopic ? undefined : d.entity(talk.about || '')
  const subject = topicName(d, talk.about)
  // The core's limit applies to the whole submitted turn in UTF-8, including the topic.
  const tooLong = hub
    ? Array.from(hub.draft.trim()).length > maxQuestion
    : new TextEncoder().encode(pageQuestion(input.draft, subject).trim().normalize()).length >
      maxQuestion
  const pet = d.groups.animals.find((p) => !p.left)
  const family = d.household.name?.replace(/^The /, 'the ') || 'your home'
  const suggestions: [string, ReactNode][] = about
    ? [
        ['What details have we saved?', <FileText />],
        ['What’s linked to this page?', <Link2 />],
        ['Any upcoming events or to-dos?', <CalendarDays />],
      ]
    : [
        [firstSuggestion, <CalendarDays />],
        ['What needs doing this week?', <ListChecks />],
      ]
  if (!about) {
    if (pet) {
      const hasVet = d.groups.providers.some((row) => row.kind === 'vet')
      suggestions.push([
        hasVet
          ? 'Who’s ' + pet.name + (pet.name.endsWith('s') ? '’ vet?' : '’s vet?')
          : 'When was ' + pet.name + ' last groomed?',
        <Face who={pet} />,
      ])
    } else suggestions.splice(1, 0, ['What’s on tomorrow?', <CalendarDays />])
  }
  let contextual = false
  if (!narrow && !about && talk.context && !current) {
    const { page, id, date } = talk.context
    if (['list', 'lists'].includes(page) && d.appAccess.has('lists')) {
      const lists = d.read('lists').lists
      const list = lists.find((l) => l.id === id) ?? lists.find((l) => l.to_get > 0)
      if (list) suggestions.unshift(['What’s on the ' + list.name + ' list?', <ShoppingBasket />])
    }
    if (page === 'entity' && id) {
      const person = d.entity(id)
      if (person && !person.left)
        suggestions.unshift(['What’s coming up for ' + person.name + '?', <Face who={person} />])
    }
    if (['day', 'week', 'month', 'calendar'].includes(page)) {
      const when = page === 'day' && date ? 'on ' + date : 'tomorrow'
      suggestions.unshift(['What’s happening ' + when + '?', <CalendarDays />])
    }
    contextual = suggestions[0][0] !== firstSuggestion
    suggestions.splice(3)
  }
  function fill(question: string) {
    input.draft = question
    field.current?.focus()
  }
  const send = () => {
    if (asking) {
      if (hub) hub.stop()
      else talk.stop()
      return
    }
    if (!input.draft.trim() || active || tooLong) return
    if (!desktop) field.current?.blur()
    if (hub) {
      nearEnd.current = true
      askHub(hub.draft)
      return
    }
    if (!m.ready) {
      if (!narrow && m.available && crossOriginIsolated) {
        if (m.controller) queue()
        else {
          field.current?.blur()
          talk.openSetup(true)
        }
      } else d.show('askSettings', { fromPage: narrow })
      return
    }
    nearEnd.current = true
    request(() => talk.send(d, input.draft))
  }
  useEffect(() => {
    nearEnd.current = true
  }, [current])
  useEffect(() => {
    const el = listing.current
    if (el && nearEnd.current && !el.querySelector('.sourceLink[aria-expanded="true"]'))
      el.scrollTop = el.scrollHeight
  }, [current, lines.length, talk.streaming, talk.run?.steps.length, asking])
  useEffect(() => {
    const el = field.current
    if (el) {
      el.style.height = 'auto'
      el.style.height = Math.min(el.scrollHeight, 142) + 'px'
    }
  }, [input.draft])
  useEffect(() => {
    // Scroll the chat only. Moving an outer viewport would displace its navigation.
    if (!setup && !input.draft) return
    const fieldEl = field.current
    const scroll = fieldEl?.closest('.emptyChat')
    const rect = fieldEl?.closest(setup ? '.composeWrap' : '.askCompose')?.getBoundingClientRect()
    if (scroll && rect)
      scroll.scrollTop += Math.max(0, rect.bottom - scroll.getBoundingClientRect().bottom + 4)
  }, [setup, input.draft])
  // The empty chat scrolls as a whole. If the composer can move off
  // screen, keep the active microphone and its stop button in view.
  const [pinnedVoice, pinVoice] = useState(false)
  const hasBar = !!voiceBar && !lines.length
  useLayoutEffect(() => {
    const panel = field.current?.closest('.emptyChat')
    if (!panel || !hasBar) {
      pinVoice(false)
      return
    }
    const check = () => {
      if (panel.scrollHeight > panel.clientHeight + 1) pinVoice(true)
    }
    const observer = new ResizeObserver(check)
    observer.observe(panel)
    const body = panel.querySelector('.chatWelcome')
    if (body) observer.observe(body)
    check()
    return () => observer.disconnect()
  }, [hasBar])
  const composer = (
    <div className="composeWrap stack">
      {!pinnedVoice && voiceBar}
      {capture.phase && (
        <div className="card smallGap stack">
          <div className="line">
            <small className="grow" role="status">
              {capture.phase === 'listen'
                ? 'Listening… ' + capture.elapsed + 's'
                : capture.phase === 'request'
                  ? 'Waiting for permission…'
                  : 'Understanding…'}
            </small>
            {capture.phase === 'listen' && (
              <meter className="voiceLevel" value={capture.level} aria-label="Microphone level" />
            )}
          </div>
          <div className="wrap">
            <button type="button" className="chip" onClick={capture.stop}>
              Cancel dictation
            </button>
            {capture.phase === 'listen' && (
              <button type="button" className="chip" onClick={capture.finish}>
                Stop dictation
              </button>
            )}
          </div>
        </div>
      )}
      {canDictate && capture.error && <small role="alert">{capture.error}</small>}
      {audio.phase && (
        <div className="line">
          <small role="status" className="grow">
            {audio.phase === 'prepare' ? 'Preparing audio…' : 'Speaking…'}
          </small>
          <button type="button" className="chip" onClick={audio.stop}>
            <Square />
            Stop playback
          </button>
        </div>
      )}
      {audio.error && <small role="alert">{audio.error}</small>}
      {subject && (
        <button
          type="button"
          disabled={talk.queued}
          className="chip pageTopic"
          aria-label={'About ' + subject}
          title={about ? 'Ask about the whole home instead' : 'Remove the household name'}
          onClick={() => {
            talk.removeTopic()
            field.current?.focus()
          }}
        >
          <span>{subject}</span>
          <X />
        </button>
      )}
      <div className={'askCompose line' + (canDictate ? ' dictation' : '')}>
        {!desktop && (
          <button
            type="button"
            className="icon hideKeyboard"
            aria-label="Hide keyboard"
            onMouseDown={(e) => e.preventDefault()}
            onClick={(e) => {
              field.current?.blur()
              e.currentTarget.blur()
            }}
          >
            <ChevronDown />
          </button>
        )}
        <textarea
          placeholder={
            demo
              ? current
                ? 'Ask another question'
                : 'Ask your own question'
              : 'Ask about ' + (subject || (desktop ? 'your home or your week' : 'your home'))
          }
          aria-label="Question"
          ref={field}
          rows={1}
          defaultValue={draft}
          readOnly={talk.queued}
          aria-invalid={tooLong}
          onInput={(e) => {
            input.draft = e.currentTarget.value
            if (demo && setup) talk.openSetup(true)
          }}
          onKeyDown={(e) => {
            if (
              e.key === 'Enter' &&
              !e.nativeEvent.isComposing &&
              (e.ctrlKey || e.metaKey || (desktop && !e.shiftKey))
            ) {
              e.preventDefault()
              if (!asking) send()
            }
          }}
        />
        {canDictate && !capture.phase && (
          <IconButton
            icon={Mic}
            label="Dictate a question"
            onClick={() => {
              void capture.listen((words) => {
                addDictation(input, words)
                field.current?.focus()
              })
            }}
          />
        )}
        {desktop && !asking && !voiceBar && (
          <button
            className="chip voiceButton"
            type="button"
            onClick={() => (narrow ? d.show('askVoice') : d.push('askVoice'))}
            disabled={active}
          >
            {listen.ready ? <Waves /> : <Mic />}
            Voice
          </button>
        )}
        {!desktop && !asking && !input.draft.trim() && !voiceBar ? (
          <IconButton
            icon={listen.ready ? Waves : Mic}
            label="Voice"
            className="mic"
            onClick={() => (narrow ? d.show('askVoice') : d.push('askVoice'))}
            disabled={active}
          />
        ) : (
          <IconButton
            label={asking ? 'Stop' : canSend ? 'Send question' : 'Set up Ask'}
            icon={asking ? Square : ArrowUp}
            className="send"
            onClick={send}
            disabled={
              !asking &&
              (!input.draft.trim() ||
                tooLong ||
                active ||
                !m.checked ||
                (setup && !m.controller) ||
                (m.ready && !!m.controller))
            }
          />
        )}
      </div>
      {tooLong && <small role="status">Shorten the question to send it.</small>}
      {setup && <Setup model={m} queue={queue} />}
      {!hub && !!talk.error && (
        <p className="danger" role="alert">
          {talk.error}
        </p>
      )}
      {!hub && talk.outOfMemory && m.compact && !m.small && !m.switching && (
        <button
          className="soft"
          type="button"
          onClick={() => {
            if (!input.draft)
              input.draft = lines.filter((l) => l.speaker === 'person').at(-1)?.text || ''
            talk.openSetup(true)
            void m.choose(true)
          }}
        >
          Try the compact model
        </button>
      )}
      {(m.speaking || (m.queued && !talk.queued)) && !asking && !hub?.running && (
        <small>
          {talk.controller ? (
            <button
              type="button"
              onClick={() => (openInAsk ? openInAsk(talk.current) : talk.select(talk.current))}
            >
              Return to the active question
            </button>
          ) : talk.hub.running ? (
            'Your home hub is using Ask in this browser.'
          ) : (
            'Another device is using Ask in this browser.'
          )}
        </small>
      )}
    </div>
  )
  const controls = (
    <div className="line chatControls">
      {!showsChatColumn(d) && !narrow && (
        <IconButton
          icon={d.android ? Menu : History}
          className={d.android ? '' : 'pill'}
          label="Chats"
          onClick={() => d.show('chats')}
        />
      )}
      {hub && (
        <button type="button" className="chip" onClick={() => d.show('askSettings')}>
          Through your home hub
        </button>
      )}
      {about && !narrow && (
        <button type="button" className="chip" onClick={() => d.push('entity', { id: about.id })}>
          <Face who={about} />
          {about.name}
        </button>
      )}
      {demo && current && !active && !showsChatColumn(d) && (
        <button type="button" className="chip" onClick={() => talk.newChat(d)}>
          <SquarePen /> More questions
        </button>
      )}
      <span className="grow" />
      {!(demo && current) &&
        (current || input.draft || about || !!hub?.lines.length) &&
        !showsChatColumn(d) &&
        !narrow && (
          <IconButton
            icon={SquarePen}
            className="pill"
            label="New chat"
            onClick={() => talk.newChat(d)}
          />
        )}
    </div>
  )
  const householdFaces = d.android ? [...d.groups.people, ...d.groups.animals] : d.family
  const faceSize = d.android ? (d.layout === 'phone' ? 46 : 40) : desktop ? 44 : 36
  const starters = (
    <div className="stack smallGap questions">
      {suggestions.map(([question, icon]) => (
        <button
          type="button"
          key={question}
          className={narrow ? 'line' : 'card'}
          disabled={!!talk.queued}
          onClick={() => {
            if (hub) {
              if (canSend && !active && !m.controller && !hub.draft.trim()) askHub(question)
              else fill(question)
            } else if (m.ready && !active && !m.controller && !input.draft.trim())
              request(() => talk.send(d, question))
            else if (!narrow && !m.ready && m.available && crossOriginIsolated) {
              input.draft = question
              talk.openSetup(true)
            } else fill(question)
          }}
        >
          {icon}
          {narrow ? (
            <>
              <span className="grow">{question}</span>
              <ChevronRight />
            </>
          ) : (
            question
          )}
        </button>
      ))}
    </div>
  )
  return (
    <div
      className={'chat ' + (!lines.length ? 'emptyChat' : '') + (narrow ? ' narrow' : '')}
      onClickCapture={(e) => {
        if (!desktop && e.target instanceof Element && !e.target.closest('.askCompose'))
          field.current?.blur()
      }}
      onTouchMove={(e) => {
        if (e.target !== field.current) field.current?.blur()
      }}
    >
      {pinnedVoice && voiceBar}
      {!narrow && (!desktop || about) && controls}
      {m.interrupted && !setup && !m.controller && (
        <small role="status" className="card">
          This tab closed while Ask was working. Check any changes before trying again.{' '}
          {m.interrupted === 'standard' && m.small
            ? 'Compact is selected to use less memory.'
            : demo
              ? 'You can still tap a suggested question.'
              : 'Try closing other tabs to free up memory.'}
        </small>
      )}
      {!lines.length && narrow ? (
        <>
          <div className="chatScroll pageChat">
            <div className="stack">
              <h1>Ask about {subject || 'your home'}</h1>
              <p>
                {subject
                  ? 'Look up a detail or describe a change in your own words.'
                  : 'Your calendars, to-dos and the family’s pages. It looks things up and tells you where it looked.'}
              </p>
              {starters}
              <small>Chats stay on this device.</small>
              <Availability model={m} />
            </div>
          </div>
          {composer}
        </>
      ) : !lines.length ? (
        <div className={'chatWelcome stack' + (demo ? ' demoAsk' : '')}>
          <div className="line chatFaces">
            {(about ? [about] : householdFaces.filter((p) => p.lives_here !== false))
              .slice(0, 7)
              .map((p) => (
                <Face key={p.id} who={p} size={faceSize} ring={false} />
              ))}
          </div>
          <h1>Ask about {subject || family}</h1>
          <p>
            {demo
              ? 'You’re Sam Rivera. Tap a question or ask your own.'
              : 'Your calendars, to-dos and the family’s pages.'}
            {hub && (
              <>
                <br />
                Your questions go to your home hub.
              </>
            )}
            {!desktop && (!demo || d.android) && !hub && (
              <>
                <br />
                Chats stay on this device.
              </>
            )}
          </p>
          {d.android && composer}
          {demo && !setup && (
            <SuggestedQuestions
              busy={active || !!m.controller}
              play={(id) => request(() => talk.play(d, id))}
            />
          )}
          {!d.android && composer}
          {demo && !setup && contextual && !input.draft && (
            <button type="button" className="soft" onClick={() => fill(suggestions[0][0])}>
              <SquarePen /> Draft “{suggestions[0][0]}”
            </button>
          )}
          {!setup && !demo && starters}
          {!setup && (!demo || m.controller || m.waiting) && <Availability model={m} />}
        </div>
      ) : (
        <>
          <div
            className="chatScroll"
            ref={listing}
            onScroll={(e) => {
              const el = e.currentTarget
              nearEnd.current = el.scrollHeight - el.scrollTop - el.clientHeight < 90
            }}
          >
            <div className="stack thread" role="log">
              {lines.map((line, i) => (
                <Exchange
                  key={line.id}
                  line={line}
                  chat={current}
                  question={lines[i - 1]?.text}
                  old={i < lines.length - 6}
                />
              ))}
              {closed && (
                <div className="line">
                  <p>Stopped when Homefellow closed.</p>
                  <button
                    type="button"
                    className="soft"
                    onClick={() => {
                      if (d.write('ask_stop', { chat: current }, false)) {
                        talk.repeat(lines.at(-1)!.text)
                        field.current?.focus()
                      }
                    }}
                  >
                    Carry on
                  </button>
                </div>
              )}
              {hub?.problem && (
                <div className="stack smallGap">
                  <p role="status" className={hub.quiet ? 'muted' : 'danger'}>
                    {hub.problem}
                  </p>
                  <button
                    type="button"
                    className="soft"
                    disabled={active && !hub.waiting}
                    onClick={() => (hub.waiting ? hub.resume() : askHub(hub.unsent))}
                  >
                    Try again
                  </button>
                </div>
              )}
              {asking && hub && (
                <p className="muted thinking" role="status">
                  {hub.slow ? 'Still working on it…' : 'Asking your home hub…'}
                </p>
              )}
              {asking && !hub && (
                <div className="stack smallGap">
                  <Activity run={talk.run} />
                  {d.layout !== 'phone' && (
                    <>
                      <Trail items={talk.tools} active />
                      <Records results={talk.run?.results} />
                    </>
                  )}
                  {talk.streaming ? (
                    <div className="prose">{talk.streaming}</div>
                  ) : (
                    <>
                      <p className="muted thinking">{debug ? talk.phase : talk.phase.split(' · ')[0]}</p>
                      {talk.slow && (
                        <small>Still working. You can keep using Homefellow while you wait.</small>
                      )}
                    </>
                  )}
                  {d.layout === 'phone' && (
                    <ReplyActions run={talk.run} lookups={talk.tools} results={talk.run?.results} />
                  )}
                </div>
              )}
            </div>
          </div>
          {!m.ready && !setup && (!demo || m.controller || m.waiting) && <Availability model={m} />}
          {composer}
        </>
      )}
    </div>
  )
}
export function Ask({ voiceBar }: { voiceBar?: ReactNode } = {}) {
  const d = useDevice(),
    talk = conversation(d)
  useModel()
  const desktop = d.layout === 'mac' && d.wide
  const hub = !talk.chat && !talk.anchor && selectedHub(d) ? talk.hub : undefined
  const showChats =
    showsChatColumn(d) && (!desktop || !!offeredHub(d) || d.read('ask_chats').chats.length > 0)
  return (
    <>
      {desktop && showChats && (
        <Header title="Ask" subtitle={hub ? 'Through your home hub' : 'Chats stay on this device.'}>
          {(hub ? hub.lines.length > 0 || hub.draft : talk.chat || talk.draft || talk.about) && (
            <button type="button" className="pill" onClick={() => talk.newChat(d)}>
              <SquarePen />
              New chat
            </button>
          )}
        </Header>
      )}
      <div
        data-active={d.active ? '' : undefined}
        className={'askPage ' + (showChats ? 'withHistory ' : '') + (desktop ? 'askDesktop' : '')}
      >
        {showChats && <Chats desktop={desktop} />}
        <Chat voiceBar={voiceBar} />
      </div>
    </>
  )
}
function About() {
  const d = useDevice(),
    talk = conversation(d),
    id = d.sheet?.fromToday ? householdTopic : d.sheet?.id
  const opening = useRef(false)
  useModel()
  useLayoutEffect(() => {
    // This sheet borrows the device's local engine. Closing it returns
    // to the chat (or unsent question) that was selected in the Ask tab.
    const previous = talk.chat,
      anchor = talk.anchor
    talk.select('', id)
    return () => {
      if (!opening.current) talk.select(previous, anchor)
    }
  }, [talk, id])
  function openInAsk(chat: string) {
    opening.current = true
    talk.select(chat)
    d.openTab('ask', true)
  }
  return (
    <Sheet
      title="Ask"
      trailing={
        d.layout === 'mac' && talk.chat ? (
          <button type="button" onClick={() => openInAsk(talk.chat)}>
            Open in Ask
          </button>
        ) : undefined
      }
    >
      <Chat openInAsk={openInAsk} />
    </Sheet>
  )
}
function EditProposal() {
  const d = useDevice(),
    s = layer(d.sheet, 'editProposal'),
    p = s.card
  const [values, set] = useState<DraftValues>({})
  const fields = editable(p)
  const edit = editChanges(fields, values)
  return (
    <Sheet
      title="Review change"
      label={fields.some(({ key }) => key === 'items') ? 'Confirm' : p.confirm_label}
      disabled={!edit}
      submit={() => {
        if (edit && d.write('ask_confirm_proposal', { ...s.args, today: d.today, edit }, 'Change saved'))
          d.close()
      }}
    >
      {fields.map(({ key, label, type, initial, placeholder }) => (
        <Field
          key={key}
          label={label}
          type={type}
          placeholder={placeholder}
          value={values[key] ?? initial}
          change={(v) => set({ ...values, [key]: v })}
        />
      ))}
    </Sheet>
  )
}
export function AskSheet() {
  const d = useDevice(),
    s = d.sheet!,
    talk = conversation(d)
  const m = useModel()
  switch (s.name) {
    case 'askAbout':
      return <About />
    case 'chats':
      return (
        <Sheet title="Chats">
          <Chats drawer />
        </Sheet>
      )
    case 'replyMenu':
      return <ReplyMenu />
    case 'editProposal':
      return <EditProposal />
    case 'askSettings':
      return <ModelPanel />
    case 'removeModel':
      return (
        <Confirm
          title="Remove the download?"
          text={`Every demo device in this browser uses ${s.model}. The chats and household records stay.`}
          blocked={
            m.release.sha256 !== s.id
              ? 'The selected model changed. Close this message and check the model.'
              : !m.canRemove
                ? 'Close this message and check that the download is still here and Ask is idle.'
                : undefined
          }
          action={() => {
            void m.remove(s.id!)
            d.close()
          }}
        />
      )
    case 'deleteChat':
      return (
        <Confirm
          title="Delete this chat?"
          text="The messages will be removed from this device. Changes you already saved stay in the household."
          label="Delete"
          action={() => {
            const { lines } = d.read('ask_chat', { chat: s.chat })
            if (d.write('ask_delete_chat', { chat: s.chat }, 'Chat deleted')) {
              for (const { id } of lines) {
                talk.runs.delete(id)
              }
              if (s.chat === talk.chat) talk.select()
              talk.seen(s.chat)
              talk.drafts.delete(s.chat)
              talk.topics.delete(s.chat)
              d.close()
            }
          }}
        />
      )
    default:
      return (
        <Sheet title="How Ask works" reading>
          <h2>On this device</h2>
          <p>
            Ask uses a small language model in this browser. It can look up household records, see what’s
            coming up and suggest changes. It can make mistakes.
          </p>
          <p>
            Ask uses eight lookup tools and five tools for proposing changes. Check each card before
            saving. Saved changes sync through this demo’s local mailbox.
          </p>
          <p>
            Models are optional. Ask has no cloud fallback. Voice can transcribe a recording on this
            device. Check the words before sending. Clearing browser data removes your downloads.
          </p>
          <h2>A computer at home</h2>
          <p>
            The preview runs an example in this browser. It won’t contact a computer on your network.
            Test asks for one word and sends no household details.
          </p>
          <h3>What kind of computer</h3>
          <p>
            The native app can use a Mac or PC on your Wi-Fi or a private network. It needs to stay on
            while Ask is running.
          </p>
          <h3>The program it needs</h3>
          <p>
            Programs like Ollama and LM Studio run a language model. The computer receives your
            questions, household names and the information Ask looks up.
          </p>
          <h3>Where to find the address</h3>
          <p>
            Use the computer’s network address with the port shown in the program’s server settings. Copy
            the model name exactly as it appears in the program.
          </p>
        </Sheet>
      )
  }
}
