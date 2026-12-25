import { undoEntries } from '../undoActions'
import { itemDelivery } from '../listActions'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { CircleCheck, Download, Mic, Square, Undo2, Volume2, Waves } from 'lucide-react'
import { Choice, Field } from '../formControls'
import { Confirm, Sheet } from '../actionSheet'
import { IconButton } from '../toolbar'
import { useDevice, type DeviceState } from '../deviceContext'
import { useModel } from '../ask/controller'
import { DownloadOnce } from '../mobileData'
import type { LimitedNetwork } from '../network'
import { useAudio, type AudioTurn } from './audio'
import { packs, useVoicePacks, type VoicePack } from './packages'

// A deliberate gesture on one personal device, never a preference,
// a scenario parameter or a piece of saved navigation.
export const startListening = Symbol('Listen in Ask')

function DownloadCard({ pack, blocked }: { pack: VoicePack; blocked: boolean }) {
  const d = useDevice()
  const mb = Math.round(pack.bytes / 1e6)
  return (
    <section className="card stack voicePack">
      <div className="line">
        <span className="tileIcon">{pack.kind === 'listen' ? <Mic /> : <Volume2 />}</span>
        <div className="grow">
          <h2>{pack.label}</h2>
          <small>
            {pack.kind === 'listen' ? 'Moonshine Tiny' : 'Pocket TTS'} · English · {mb} MB
          </small>
        </div>
        {pack.ready && <CircleCheck aria-label="Ready" />}
      </div>
      <p>
        {pack.kind === 'listen'
          ? d.shared
            ? 'Speak a list one item at a time. Choose whether to review the words first.'
            : 'Dictate a question for review, or add spoken items to a list.'
          : 'Hear replies from Ask with a synthetic voice.'}
      </p>
      {pack.ready ? (
        <div className="line">
          <small className="grow">
            {pack.temporary ? 'Ready until the tab closes' : 'Ready on this browser'}
          </small>
          <button
            type="button"
            className="danger"
            onClick={() => d.show('removeVoice', { kind: pack.kind })}
          >
            Remove {pack.label}
          </button>
        </div>
      ) : pack.abort ? (
        <>
          <div className="line" role="status">
            <span className="grow">
              {pack.phase} · {Math.floor((pack.progress * 100) / pack.bytes)}%
            </span>
            <button type="button" className="chip" onClick={() => pack.abort?.abort('cancel')}>
              Stop download
            </button>
          </div>
          <progress value={pack.progress} max={pack.bytes} aria-label={'Getting ' + pack.label} />
        </>
      ) : (
        <button type="button" className="solid" disabled={blocked} onClick={() => void pack.download()}>
          <Download />
          Download {pack.label} · {mb} MB
        </button>
      )}
      {pack.problem && <small role="status">{pack.problem}</small>}
      <small>
        {pack.release?.notice}{' '}
        <a target="_blank" rel="noreferrer" href={'/voice/' + pack.kind + '-license.txt'}>
          License
        </a>
      </small>
    </section>
  )
}

// Read the draft at completion. Typing during recognition should survive,
// whether the words came from dictation or from the Voice review screen.
export function addDictation(input: { draft: string }, words: string) {
  input.draft = input.draft + (input.draft && !/\s$/.test(input.draft) ? ' ' : '') + words
}
export function readMode(d: DeviceState) {
  return d.pref<string>('voice.read', d.pref('voiceReplies', true) ? 'voice' : 'off')
}

function PackOptions({ blocked }: { blocked: boolean }) {
  const d = useDevice()
  const m = useModel()
  const parts = [packs.listen, packs.speak]
  const missing = parts.filter((p) => !p.ready)
  const total = missing.reduce((n, p) => n + p.bytes, 0)
  const ask = m.total - m.progress + m.extra
  const size = (n: number) => (n >= 1e9 ? (n / 1e9).toFixed(1) + ' GB' : Math.ceil(n / 1e6) + ' MB')
  const download = (once?: LimitedNetwork) => missing.forEach((p) => void p.download(once))
  const canGetAsk =
    m.checked &&
    m.available &&
    !m.ready &&
    !m.controller &&
    !m.switching &&
    !m.queued &&
    !m.speaking &&
    crossOriginIsolated
  if (!packs.speak.release)
    return blocked && !packs.listen.ready && !packs.listen.abort ? (
      <DownloadOnce
        file="Listen"
        size={size(packs.listen.bytes)}
        start={(once) => void packs.listen.download(once)}
      />
    ) : null
  if (parts.some((p) => p.abort) || m.controller) {
    return (
      <div className="stack smallGap card">
        <h3>Downloads in progress</h3>
        {m.controller && (
          <small role="status">Getting Ask ready · {Math.floor((100 * m.progress) / m.total)}%</small>
        )}
        <button
          type="button"
          className="chip"
          onClick={() => {
            parts.forEach((p) => p.abort?.abort('cancel'))
            if (m.controller) m.stopDownload()
          }}
        >
          Stop all downloads
        </button>
      </div>
    )
  }
  return (
    <section className="stack smallGap card">
      <h3>Voice on this browser</h3>
      {missing.length === 2 ? (
        <button type="button" className="solid" disabled={blocked} onClick={() => download()}>
          Download voice pack · {size(total)}
        </button>
      ) : !missing.length ? (
        <small>Listen and Read aloud are ready.</small>
      ) : (
        <small>One file left to complete the voice pack.</small>
      )}
      {blocked && missing.length > 0 && (
        <DownloadOnce
          file={missing.length === 2 ? 'the voice pack' : missing[0].label}
          size={size(total)}
          start={download}
        />
      )}
      {canGetAsk && missing.length > 0 && (
        <button
          type="button"
          className="soft"
          disabled={blocked || m.blocked}
          onClick={() => {
            download()
            void m.download()
          }}
        >
          Download {m.release.model} and Voice · {size(total + ask)}
        </button>
      )}
      {m.status && !m.ready && <small role="status">{m.status}</small>}
      {parts.some((p) => p.ready || p.stored) && (
        <button type="button" className="danger" onClick={() => d.show('removeVoice', { kind: 'all' })}>
          Remove voice downloads
        </button>
      )}
    </section>
  )
}

export function VoiceSettings() {
  const d = useDevice()
  const { listen, speak, checked, blocked } = useVoicePacks()
  const voice = d.pref('voice', 'slt')
  const audio = useAudio(d.active)
  const remove = d.sheet?.name === 'removeVoice'
  if (remove) {
    const all = d.sheet?.kind === 'all' && !d.shared
    const pack = d.sheet?.kind === 'speak' && !d.shared ? speak : listen
    return (
      <Confirm
        title={all ? 'Remove voice downloads?' : 'Remove ' + pack.label + '?'}
        text="This removes the selected voice files for every demo device in this browser. It keeps your lists and chats."
        action={() => {
          audio.stop()
          void pack.remove()
          if (all) void speak.remove()
          d.close()
        }}
      />
    )
  }
  return (
    <Sheet title="Voice settings">
      <p>
        Speech stays in this browser. The microphone turns on only when you start listening or recording.
        Recordings are discarded after transcription.
      </p>
      {!checked ? (
        <small>Checking this browser…</small>
      ) : !listen.release ? (
        <>
          <small>Speech files aren’t included in this build. You can type instead.</small>
          {!d.shared && (listen.stored || speak.stored) && (
            <section className="stack card">
              <p>There are voice downloads from an earlier build on this browser.</p>
              <button
                type="button"
                className="danger"
                onClick={() => d.show('removeVoice', { kind: 'all' })}
              >
                Remove voice downloads
              </button>
              {(listen.problem || speak.problem) && (
                <small role="status">{listen.problem || speak.problem}</small>
              )}
            </section>
          )}
        </>
      ) : (
        <>
          {blocked &&
            !listen.abort &&
            !speak.abort &&
            (!listen.ready || (!d.shared && speak.release && !speak.ready)) && (
              <p>Waiting for an unmetered connection with Data Saver off.</p>
            )}
          {!d.shared && <PackOptions blocked={blocked} />}
          <DownloadCard pack={listen} blocked={blocked} />
          {!d.shared && listen.ready && (
            <section className="stack card voicePack">
              <h3>Hands-free</h3>
              <p>
                The microphone stays on while Ask is open. Say “Hey Homefellow”, pause for the light,
                then ask. If Ask is ready and your draft is empty, a pause sends your question.
              </p>
              <small>
                Similar sounds can start a question. Stop listening in chat or leave Ask to turn the mic
                off.
              </small>
              <button
                type="button"
                className="soft"
                disabled={!d.active}
                onClick={() => {
                  audio.stop()
                  d.openTab('ask', true, { name: 'askVoice', start: startListening })
                }}
              >
                <Waves /> Listen for “Hey Homefellow”
              </button>
            </section>
          )}
          {!d.shared && (
            <>
              {speak.release && <DownloadCard pack={speak} blocked={blocked} />}
              {speak.ready && (
                <section className="card stack">
                  <Choice
                    label="Speaking voice"
                    value={voice}
                    options={[
                      ['slt', 'Voice 1'],
                      ['rms', 'Voice 2'],
                    ]}
                    change={(value) => {
                      audio.stop()
                      d.setPref('voice', value)
                    }}
                  />
                  <button
                    type="button"
                    className="soft"
                    onClick={() =>
                      audio.phase
                        ? audio.stop()
                        : audio.player(voice)?.('There’s time for a walk before dinner.')
                    }
                  >
                    {audio.phase ? (
                      <>
                        <Square />
                        Stop playback
                      </>
                    ) : (
                      <>
                        <Volume2 />
                        Try voice
                      </>
                    )}
                  </button>
                  {audio.error && <small role="alert">{audio.error}</small>}
                  <Choice
                    label="Read answers aloud"
                    value={readMode(d)}
                    options={[
                      ['off', 'Off'],
                      ['voice', 'When I ask out loud'],
                      ['always', 'Always'],
                    ]}
                    change={(v) => d.setPref('voice.read', v)}
                  />
                </section>
              )}
            </>
          )}
          <small>
            Each download is shared by demo devices in this browser. You can remove it here.{' '}
            <a target="_blank" rel="noreferrer" href="/voice/onnxruntime-web.txt">
              ONNX Runtime
            </a>{' '}
            ·{' '}
            <a target="_blank" rel="noreferrer" href="/voice/ort-notices.txt">
              Notices
            </a>{' '}
            ·{' '}
            <a target="_blank" rel="noreferrer" href="/voice/flite.txt">
              Flite
            </a>
          </small>
        </>
      )}
    </Sheet>
  )
}

export function Recorder({
  audio,
  accept,
  hasWords = false,
  autoSend = false,
}: {
  audio: AudioTurn
  accept: (text: string) => void
  hasWords?: boolean
  autoSend?: boolean
}) {
  const { phase } = audio
  const finish = useRef<HTMLButtonElement>(null)
  useLayoutEffect(() => {
    if (audio.handsFree && phase === 'listen') finish.current?.focus()
  }, [audio.handsFree, phase])
  return (
    <>
      {phase ? (
        <div className="wrap recording">
          <span role="status">
            {phase === 'listen'
              ? 'Listening… ' + audio.elapsed + 's'
              : phase === 'request'
                ? 'Waiting for permission…'
                : 'Understanding…'}
          </span>
          <button type="button" className="chip" onClick={audio.stop}>
            Cancel recording
          </button>
          {phase === 'listen' && (
            <button ref={finish} type="button" className="solid" onClick={audio.finish}>
              <Square />
              {audio.handsFree && autoSend ? 'Send' : 'Finish recording'}
            </button>
          )}
        </div>
      ) : (
        <button type="button" className="solid" onClick={() => void audio.listen(accept)}>
          <Mic />
          {hasWords ? 'Record again' : 'Start recording'}
        </button>
      )}
      {audio.error && <p role="alert">{audio.error}</p>}
    </>
  )
}
type SpokenItem = { text: string; entry?: string; key: number }
function Confirmation({ item, undone }: { item: SpokenItem; undone: () => void }) {
  const d = useDevice()
  const [recent, allow] = useState(true)
  const { entry, text } = item
  useEffect(() => {
    if (!entry) return
    const timer = window.setTimeout(() => allow(false), 5000)
    return () => clearTimeout(timer)
  }, [entry])
  return (
    <span>
      <CircleCheck aria-label="Added" />
      {text}
      {entry && recent && (
        <IconButton
          icon={Undo2}
          label={'Undo adding ' + text}
          onClick={() => {
            if (undoEntries(d, entry)) undone()
          }}
        />
      )}
    </span>
  )
}
export function VoiceEntry({ list, name }: { list: string; name: string }) {
  const [deliver] = useState(itemDelivery)
  const d = useDevice(),
    s = d.sheet!
  const [text, set] = useState('')
  const [saved, remember] = useState<SpokenItem[]>([])
  const sequence = useRef(0)
  const { listen, checked } = useVoicePacks()
  const audio = useAudio(d.active && listen.ready)
  const current = useRef(d)
  useLayoutEffect(() => {
    current.current = d
  })
  function begin() {
    void audio.listenForItems((text) => {
      const device = current.current
      if (!device.active || device.sheet !== s || document.hidden) return false
      const result = deliver(device, list, text)
      if (!result) {
        set(text)
        return false
      }
      const entry = device.status.role === 'child' ? undefined : (result.entry ?? undefined)
      const item = { text, entry, key: sequence.current++ }
      remember((items) => [item, ...items])
      device.touched()
      return true
    }, d.close)
  }
  const additions = saved.length > 0 && (
    <div className="wrap heardItems" aria-live="polite" aria-label="Added">
      {saved.map((item) => (
        <Confirmation
          key={item.key}
          item={item}
          undone={() => remember((items) => items.filter((v) => v !== item))}
        />
      ))}
    </div>
  )
  function typeInstead() {
    d.close()
    d.show('type', { id: list })
  }
  const failed = d.shared && !!audio.error && !text && listen.ready
  if (audio.perItem || failed)
    return (
      <Sheet
        title={'Adding to ' + name.toLowerCase()}
        bottomAction={
          audio.phase === 'listen' || failed ? (
            <div className="wrap sayActions">
              {failed && (
                <>
                  <button type="button" className="soft" onClick={typeInstead}>
                    Type it
                  </button>
                  <button type="button" className="soft" onClick={begin}>
                    Listen for items
                  </button>
                </>
              )}
              <button type="button" className="solid" onClick={failed ? d.close : audio.finish}>
                Done
              </button>
            </div>
          ) : undefined
        }
      >
        <section className="stack sayItems">
          <div className={'sayLight ' + audio.phase} aria-hidden="true">
            <Mic />
          </div>
          <h2 role={failed ? 'alert' : 'status'}>
            {failed
              ? audio.error
              : audio.phase === 'request'
                ? 'Waiting for permission…'
                : audio.phase === 'recognize'
                  ? 'Finishing…'
                  : saved.length
                    ? 'Say the next thing, or tap Done.'
                    : 'Listening…'}
          </h2>
          <p>Each pause adds one thing. Your audio stays in this browser.</p>
          {audio.phase === 'listen' && (
            <meter className="voiceLevel" aria-label="Microphone level" value={audio.level} />
          )}
          {!!audio.pending && <small role="status">Understanding…</small>}
          {additions}
        </section>
      </Sheet>
    )
  const submit = () => {
    const texts = text
      .split('\n')
      .map((s) => s.trim())
      .filter(Boolean)
    if (texts.length && deliver(d, list, texts, 'Added to the list')) d.close()
  }
  return (
    <Sheet title="Add a few things" label="Add" submit={submit} disabled={!text.trim() || !!audio.phase}>
      {additions}
      {listen.ready ? (
        <>
          {!text && !audio.phase && (
            <div className="stack smallGap">
              <button type="button" className="solid" onClick={begin}>
                <Mic /> Listen for items
              </button>
              <small>
                Each pause saves one item to {name} immediately. Check the words as they appear. Audio
                stays here.
              </small>
            </div>
          )}
          <p>To review first, record one item at a time or type one item per line.</p>
          <Recorder audio={audio} accept={(words) => set((v) => (v ? v + '\n' + words : words))} />
        </>
      ) : (
        <>
          {!checked ? (
            <small>Checking this browser…</small>
          ) : (
            <p>
              {listen.release
                ? 'Optional speech needs a local download.'
                : 'On-device speech is unavailable in this build.'}{' '}
              Use a local transcript example or type one item per line.
            </p>
          )}
          {listen.release && (
            <button type="button" className="soft" onClick={() => d.show('voiceSettings')}>
              <Waves />
              Voice settings
            </button>
          )}
        </>
      )}
      <Field type="textarea" label="Items" value={text} change={set} />
      {!text && !audio.phase && (
        <>
          {d.shared && (
            <button type="button" className="soft" onClick={typeInstead}>
              Type it
            </button>
          )}
          <button type="button" className="soft" onClick={() => set('Bananas\nApples\nPeanut butter')}>
            Use sample transcript
          </button>
        </>
      )}
    </Sheet>
  )
}

export function ReadAction({ text }: { text: string }) {
  const d = useDevice()
  const audio = useAudio(d.active && (!d.sheet || d.sheet.name === 'askAbout'))
  const read = () => {
    if (audio.phase) {
      audio.stop()
      return
    }
    if (!packs.speak.ready) {
      d.show('voiceSettings')
      return
    }
    audio.player(d.pref('voice', 'slt'))?.(text)
  }
  return (
    <>
      <IconButton
        icon={audio.phase ? Square : Volume2}
        label={audio.phase ? 'Stop playback' : 'Read aloud'}
        onClick={read}
      />
      {audio.phase && (
        <small role="status">{audio.phase === 'prepare' ? 'Preparing audio…' : 'Speaking…'}</small>
      )}
      {audio.error && <small role="alert">{audio.error}</small>}
    </>
  )
}
