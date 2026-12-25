import { useEffect, useLayoutEffect, useState, useRef, type CSSProperties, type ReactNode } from 'react'
import { ArrowUp, History, Keyboard, SlidersHorizontal, Square, Volume2, Waves, X } from 'lucide-react'
import { IconButton } from '../toolbar'
import { Sheet } from '../actionSheet'
import { useDevice } from '../deviceContext'
import { usePageCommands, usePageState } from '../pageState'
import { Trail } from '../ask/lookupChips'
import { conversation, useModel } from '../ask/controller'
import { useHub } from '../ask/hub'
import { useVoicePacks } from './packages'
import { useAudio } from './audio'
import { addDictation, Recorder, readMode, startListening } from './controls'

export function VoiceStage({
  modal = false,
  chat,
}: {
  modal?: boolean
  chat?: (bar: ReactNode) => ReactNode
}) {
  const d = useDevice(),
    talk = conversation(d),
    model = useModel()
  const { listen, speak, checked } = useVoicePacks()
  const audio = useAudio(d.active && (modal || !d.sheet))
  const [recorded, record] = useState<string | null>(null)
  const words = recorded ?? ''
  const [sent, setSent] = useState('')
  const [behind, showChat] = useState(false)
  const activeChat = useRef('')
  const caption = useRef<HTMLDivElement>(null)
  const node = useHub(d, talk.hub, !!(talk.chat || talk.anchor || modal), behind)
  const hub = node ? talk.hub : undefined
  const input = hub || talk
  const asking = hub ? hub.working : !!talk.controller && talk.chat === talk.current
  const family =
    d.entity(talk.about || '')?.name || d.household.name?.replace(/^The /, 'the ') || 'your home'
  const last = hub
    ? hub.lines.at(-1)
    : sent && talk.chat
      ? d.read('ask_chat', { chat: talk.chat }).lines.at(-1)
      : undefined
  const answer = last && last.speaker !== 'person' ? last : undefined
  const talking = audio.phase === 'prepare' || audio.phase === 'speak'
  const followUp = audio.handsFree && !!sent && (audio.phase === 'listen' || audio.phase === 'recognize')
  const speakWith = useRef('')
  const destination = () => node || talk.draftKey
  useLayoutEffect(() => {
    if (audio.handsFree && speakWith.current !== destination()) audio.stop()
  }, [audio.handsFree, node, talk.draftKey])
  useEffect(() => {
    if (d.active && answer && !asking) talk.seen()
  }, [d.active, answer, asking, talk, talk.unread])
  const state = asking ? 'think' : audio.phase
  const back = () => (modal ? d.close() : d.route.direct ? d.go('ask') : d.back())
  const toChat = () => {
    if (chat && (asking || audio.phase)) {
      activeChat.current = talk.chat
      showChat(true)
    } else back()
  }
  const stop = () => {
    audio.stop()
    if (asking) hub ? hub.stop() : talk.stop()
  }
  useEffect(() => {
    const el = caption.current
    if (el) el.scrollTop = el.scrollHeight
  }, [talk.streaming, answer?.text, behind])
  useEffect(() => {
    if (!behind || !d.active || d.sheet) return
    if (audio.error) {
      showChat(false)
      return
    }
    // When a reply completes, leave the written conversation in place.
    // A fresh transcript still needs a review before it can be sent.
    if (activeChat.current !== talk.chat || (!asking && !audio.phase && (!!sent || recorded === null))) {
      const id = requestAnimationFrame(back)
      return () => cancelAnimationFrame(id)
    }
  }, [behind, d.active, d.sheet, talk.chat, asking, audio.phase, audio.error, sent, recorded])
  usePageCommands(modal ? null : d.layout, (key) => {
    if (key === 'escape' && !behind) {
      toChat()
      return true
    }
    if (key === '.' && (audio.phase || asking)) {
      stop()
      return true
    }
    return false
  })
  const send = async () => {
    if (
      !words.trim() ||
      audio.phase ||
      model.speaking ||
      model.queued ||
      model.switching ||
      model.controller
    )
      return
    if (!model.ready) {
      if (hub) {
        addDictation(hub, words)
        back()
      } else if (!modal && model.available && crossOriginIsolated) {
        addDictation(talk, words)
        talk.openSetup(true)
        back()
      } else d.show('askSettings', { fromPage: modal })
      return
    }
    const play = speak.ready && readMode(d) !== 'off' ? audio.player(d.pref('voice', 'slt')) : undefined
    setSent(words)
    // The conversation consumes the draft when starting a text turn.
    // A separately reviewed voice turn leaves a typed question in place.
    const typed = input.draft
    const reply = node ? talk.throughHub(d, node, words) : talk.send(d, words)
    if (typed && !input.draft) input.draft = typed
    play?.(await reply)
  }
  const busy = !!model.speaking || !!model.queued || model.switching || !!model.controller
  const currentModel = useRef(model)
  useLayoutEffect(() => {
    currentModel.current = model
  })
  const canSend = () => model.ready && !input.draft.trim() && !d.shared
  function converse(arm = false) {
    const sendNow = canSend()
    speakWith.current = destination()
    const voice = speak.ready && readMode(d) !== 'off' ? d.pref('voice', 'slt') : undefined
    void audio.talk(
      async (text) => {
        if (speakWith.current !== destination()) return
        const now = currentModel.current
        if (
          !sendNow ||
          !canSend() ||
          !now.ready ||
          model.release !== now.release ||
          now.speaking ||
          now.queued ||
          now.switching ||
          now.controller
        ) {
          setSent('')
          record(text)
          return
        }
        setSent(text)
        const reply = node ? talk.throughHub(d, node, text) : talk.send(d, text)
        activeChat.current = talk.chat
        speakWith.current = destination()
        return reply
      },
      voice,
      arm
        ? (armed) => {
            setSent('')
            record(null)
            activeChat.current = talk.chat
            showChat(armed)
          }
        : undefined,
    )
  }
  const [requested, consume] = usePageState('voice.listenOnce', d.route.start === startListening)
  useLayoutEffect(() => {
    if (!requested || modal) return
    consume(false)
    if (d.active && !d.shared && !d.sheet && chat && listen.ready && !busy && !asking) converse(true)
  }, [requested, modal])
  useLayoutEffect(() => {
    if (audio.phase === 'wake' && (busy || asking || !listen.ready)) audio.stop()
  }, [busy, asking, listen.ready, audio.phase])
  const interrupt = talking && audio.handsFree && (
    <button type="button" className="chip" onClick={audio.interrupt}>
      Interrupt and ask
    </button>
  )
  if (behind && chat) {
    if (audio.phase === 'wake')
      return chat(
        <div className="voiceBar wakePhrase line card">
          <button type="button" className="line grow" onClick={audio.finish}>
            <span className="wakeLight" aria-hidden="true" />
            <span className="stack smallGap">
              <span role="status">Say “Hey Homefellow”</span>
              <small>Pause for the light or {d.layout === 'mac' ? 'click' : 'tap'} to talk</small>
            </span>
          </button>
          <IconButton icon={X} label="Stop listening" onClick={audio.stop} />
        </div>,
      )
    const detail = asking
      ? 'Thinking…'
      : talking
        ? state === 'speak'
          ? 'Speaking…'
          : 'Preparing audio…'
        : audio.phase === 'listen'
          ? 'Listening… ' + audio.elapsed + 's'
          : audio.phase === 'request'
            ? 'Waiting for permission…'
            : audio.phase === 'recognize'
              ? 'Understanding…'
              : 'Review your words'
    return chat(
      <div className="voiceBar stack smallGap card">
        <small role="status">
          {detail}
          {audio.duplex && ' Speak to interrupt.'}
        </small>
        <div className="wrap">
          <button type="button" className="chip" onClick={() => showChat(false)}>
            <Waves />
            Back to voice
          </button>
          {audio.phase === 'listen' && (
            <button type="button" className="chip" onClick={audio.finish}>
              {audio.handsFree && canSend() ? 'Send' : 'Finish recording'}
            </button>
          )}
          {interrupt}
          {audio.phase && !asking && (
            <button type="button" className="chip" onClick={stop}>
              {talking ? 'Stop playback' : 'Cancel recording'}
            </button>
          )}
        </div>
      </div>,
    )
  }
  const content = (
    <section
      className={'voiceStage stack ' + state + (listen.ready ? ' canTalk' : '')}
      onKeyDown={(e) => {
        if (e.key === '.' && (e.ctrlKey || e.metaKey)) {
          e.preventDefault()
          stop()
        }
        if (
          e.key === 'Enter' &&
          audio.phase === 'listen' &&
          !e.nativeEvent.isComposing &&
          !(e.target instanceof HTMLButtonElement)
        ) {
          e.preventDefault()
          audio.finish()
        }
      }}
    >
      {!modal && d.layout === 'phone' && (
        <div className="line voiceTop voiceHistory">
          <IconButton icon={History} className="pill" label="Chats" onClick={() => d.show('chats')} />
        </div>
      )}
      <div className="line voiceTop">
        <button type="button" onClick={toChat} className="chip">
          <Keyboard />
          Back to chat
        </button>
        <span className="grow" />
        <IconButton
          icon={SlidersHorizontal}
          className="pill"
          label="Voice settings"
          onClick={() => d.show('voiceSettings')}
        />
      </div>
      <div className="lightWrap">
        <div
          aria-hidden="true"
          className="voiceLight"
          style={{ '--pulse': audio.level } as CSSProperties}
        >
          <i />
          <i />
          <i />
          <span />
        </div>
      </div>
      <div className="voiceWords stack">
        {asking || sent ? (
          <>
            <p className="voiceQuestion">“{sent || hub?.question || talk.draft}”</p>
            {asking ? (
              <div role="status">
                {hub ? (
                  hub.slow ? (
                    'Still working on it…'
                  ) : (
                    'Asking your home hub…'
                  )
                ) : talk.streaming ? (
                  <div className="prose" ref={caption}>
                    {talk.streaming}
                  </div>
                ) : !talk.tools.length ? (
                  'Thinking…'
                ) : null}
                {!hub && !!talk.tools.length && !talk.streaming && <Trail items={talk.tools} active />}
              </div>
            ) : (
              <>
                {answer?.text && (
                  <div className="prose" ref={caption}>
                    {answer.text}
                  </div>
                )}
                {!!answer?.proposals?.length && (
                  <button type="button" className="soft" onClick={back}>
                    Review changes in chat
                  </button>
                )}
                {!answer?.text && !answer?.proposals?.length && (
                  <p>{hub?.problem || talk.error || 'Stopped.'}</p>
                )}
                {talking && (
                  <small role="status">{state === 'prepare' ? 'Preparing audio…' : 'Speaking…'}</small>
                )}
                {audio.duplex && <small>Speak to interrupt.</small>}
              </>
            )}
          </>
        ) : (
          <>
            <h1>Ask about {family}</h1>
            {!checked ? (
              <small>Checking this browser…</small>
            ) : !listen.ready ? (
              <>
                <p>
                  {listen.release
                    ? 'Download Listen to speak a question.'
                    : 'On-device speech is unavailable in this build.'}{' '}
                  You can also type in chat.
                </p>
                {listen.release && (
                  <button type="button" className="solid" onClick={() => d.show('voiceSettings')}>
                    Get Voice
                  </button>
                )}
              </>
            ) : (
              !audio.phase &&
              !words &&
              recorded === null && (
                <>
                  <p>
                    {canSend() ? 'A pause sends your question.' : 'Pause to review your words.'}
                    {canSend() &&
                      speak.ready &&
                      readMode(d) !== 'off' &&
                      ' Ask listens for five seconds after each spoken reply.'}
                  </p>
                  <button
                    type="button"
                    className="solid talkNow"
                    disabled={busy || !model.checked}
                    onClick={() => converse()}
                  >
                    <Waves />
                    Talk to Ask
                  </button>
                  <small>Or record and edit first</small>
                </>
              )
            )}
          </>
        )}
        {talking || asking ? (
          <div className="wrap">
            {interrupt}
            <button type="button" className="solid" onClick={stop}>
              <Square />
              Stop
            </button>
          </div>
        ) : followUp ? (
          <Recorder audio={audio} autoSend={canSend()} accept={record} />
        ) : sent ? (
          <>
            <div className="wrap">
              <button
                type="button"
                className="solid"
                onClick={() => {
                  setSent('')
                  record(null)
                }}
              >
                Another question
              </button>
              {speak.ready && answer?.text && (
                <button
                  type="button"
                  className="chip"
                  onClick={() => audio.player(d.pref('voice', 'slt'))?.(answer.text)}
                >
                  <Volume2 />
                  Read aloud
                </button>
              )}
            </div>
            {audio.error && <small role="alert">{audio.error}</small>}
          </>
        ) : (
          listen.ready && (
            <>
              {!audio.phase && recorded !== null && (
                <textarea
                  rows={3}
                  aria-label="Transcript"
                  value={words}
                  maxLength={2000}
                  onChange={(e) => record(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) {
                      e.preventDefault()
                      void send()
                    }
                  }}
                />
              )}
              <Recorder
                audio={audio}
                hasWords={recorded !== null}
                autoSend={canSend()}
                accept={record}
              />
              {!audio.phase && !!words.trim() && (
                <div className="wrap">
                  <button
                    type="button"
                    className="chip"
                    onClick={() => {
                      addDictation(input, words)
                      back()
                    }}
                  >
                    Use in chat
                  </button>
                  <button
                    type="button"
                    className="solid"
                    disabled={
                      !!model.speaking ||
                      !!model.queued ||
                      model.switching ||
                      !!model.controller ||
                      !model.checked
                    }
                    onClick={() => void send()}
                  >
                    <ArrowUp />
                    {model.ready ? 'Send' : 'Set up Ask'}
                  </button>
                </div>
              )}
            </>
          )
        )}
      </div>
    </section>
  )
  return modal ? (
    <Sheet center title="Voice">
      {content}
    </Sheet>
  ) : (
    content
  )
}
