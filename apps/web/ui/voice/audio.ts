import { useLayoutEffect, useRef, useState } from 'react'
import { packs } from './packages'
import {
  capture as block,
  speech,
  voiceTask,
  speaker,
  type VoiceTask,
  type VoiceMessage,
} from '../contracts/voice'
import { Interruption, Phrases, spokenItem } from './phrases'

type Phase = '' | 'request' | 'wake' | 'listen' | 'recognize' | 'think' | 'prepare' | 'speak'
type Turn = {
  close: () => void
  finish?: () => void
  interrupt?: () => void
  context?: AudioContext
  worker?: Worker
  track?: MediaStream
  input?: AudioWorkletNode
  timeout?: number
  silence?: number
  frame?: number
}
// The two-device preview shares one physical microphone and one audio output.
let running: Turn | undefined
function releaseInput(turn: Turn) {
  turn.track?.getTracks().forEach((t) => {
    t.onended = null
    t.stop()
  })
  turn.track = undefined
  if (turn.input) {
    turn.input.onprocessorerror = null
    turn.input.port.onmessage = turn.input.port.onmessageerror = null
    turn.input.port.close()
    turn.input.disconnect()
    turn.input = undefined
  }
}
function releaseAudio(turn: Turn) {
  releaseInput(turn)
  void turn.context?.close().catch(() => {})
  turn.context = undefined
}
function run(turn: Turn, task: VoiceTask, onData: (data: VoiceMessage) => void, failure: () => void) {
  try {
    if (!voiceTask(task)) return failure()
    const worker = (turn.worker = new Worker('/voice/worker.js', { type: 'module' }))
    worker.onerror = worker.onmessageerror = () => {
      if (running === turn && turn.worker === worker) failure()
    }
    worker.onmessage = ({ data }: MessageEvent<unknown>) => {
      if (running !== turn || turn.worker !== worker) return
      if (!speech(task.kind, data)) {
        failure()
        return
      }
      if (data.done) worker.terminate()
      onData(data)
    }
    worker.postMessage(task)
  } catch {
    failure()
  }
}
export function useAudio(active: boolean) {
  const [phase, set] = useState<Phase>('')
  const [error, report] = useState('')
  const [level, levelTo] = useState(0)
  const [elapsed, duration] = useState(0)
  const [pending, waiting] = useState(0)
  const [perItem, setPerItem] = useState(false)
  const [handsFree, setHandsFree] = useState(false)
  const [duplex, setDuplex] = useState(false)
  const turnRef = useRef<Turn | undefined>(undefined)
  const visible = () => active && !document.hidden
  function stop() {
    turnRef.current?.close()
  }
  useLayoutEffect(() => {
    if (!active) {
      stop()
      return
    }
    const hide = () => {
      if (document.hidden) stop()
    }
    window.addEventListener('pagehide', stop)
    document.addEventListener('visibilitychange', hide)
    return () => {
      stop()
      window.removeEventListener('pagehide', stop)
      document.removeEventListener('visibilitychange', hide)
    }
  }, [active])

  function start() {
    running?.close()
    const turn: Turn = {
      close() {
        if (running !== turn) return
        running = undefined
        turnRef.current = undefined
        clearTimeout(turn.timeout)
        clearTimeout(turn.silence)
        if (turn.frame !== undefined) cancelAnimationFrame(turn.frame)
        releaseAudio(turn)
        turn.finish = undefined
        turn.interrupt = undefined
        turn.worker?.terminate()
        set('')
        levelTo(0)
        waiting(0)
        setPerItem(false)
        setHandsFree(false)
        setDuplex(false)
      },
    }
    running = turnRef.current = turn
    duration(0)
    report('')
    return turn
  }
  async function microphone(items: boolean) {
    const pack = packs.listen.state
    if (!pack || !visible()) return
    const turn = start()
    const fail = (reason: string) => {
      if (turn === running) {
        turn.close()
        report(reason)
      }
    }
    set('request')
    setPerItem(items)
    try {
      if (!navigator.mediaDevices?.getUserMedia || !window.AudioWorkletNode) throw Error()
      const context = (turn.context = new AudioContext({ sampleRate: 16000 }))
      void context.resume().catch(() => {})
      const stream = await navigator.mediaDevices.getUserMedia({
        audio: { channelCount: 1, echoCancellation: true, noiseSuppression: true },
        video: false,
      })
      if (turn !== running) {
        stream.getTracks().forEach((t) => t.stop())
        return
      }
      turn.track = stream
      await context.audioWorklet.addModule('/voice/capture.js')
      if (turn !== running) return
      await context.resume()
      if (turn !== running) return
      const node = (turn.input = new AudioWorkletNode(context, 'microphone', {
        numberOfInputs: 1,
        numberOfOutputs: 0,
      }))
      set('listen')
      node.onprocessorerror = () => fail('Couldn’t record here. Try again or type instead.')
      stream.getAudioTracks()[0].onended = () => {
        if (turn.track) fail('The microphone disconnected. Try again or type instead.')
      }
      context.createMediaStreamSource(stream).connect(node)
      const capture = (consume: (data: Float32Array, peak: number) => void, meter = true) => {
        node.port.onmessageerror = () => fail('Couldn’t record here. Try again or type instead.')
        node.port.onmessage = ({ data }: MessageEvent<unknown>) => {
          if (running !== turn || !turn.input) return
          if (!block(data)) return fail('Couldn’t record here. Try again or type instead.')
          let peak = 0
          for (const value of data) peak = Math.max(peak, Math.abs(value))
          if (meter) levelTo(Math.min(1, peak * 4))
          consume(data, peak)
        }
      }
      const understand = (pcm: Float32Array, accept: (text: string) => void) => {
        turn.timeout = window.setTimeout(
          () => fail('This took too long. Try a shorter recording.'),
          45000,
        )
        let words = ''
        run(
          turn,
          { ...pack, kind: 'listen', pcm },
          (data) => {
            if (data.text) words = items ? spokenItem(data.text) : data.text
            if (!data.done) return
            clearTimeout(turn.timeout)
            if (!words) return fail('No words came through. Try recording again.')
            accept(words)
          },
          () => fail('Couldn’t understand this recording. Try again or type instead.'),
        )
      }
      return { turn, fail, capture, understand, track: stream.getAudioTracks()[0] }
    } catch (e) {
      fail(
        (e as Error).name === 'NotAllowedError'
          ? 'Microphone access is off. Allow it in your browser, or type instead.'
          : 'Couldn’t open the microphone. Try again or type instead.',
      )
    }
  }
  async function listen(accept: (text: string) => void) {
    const mic = await microphone(false)
    if (!mic || running !== mic.turn) return
    const { turn, fail, capture, understand } = mic
    const samples = new Float32Array(20 * 16000)
    let size = 0,
      peak = 0
    turn.finish = () => {
      if (running !== turn || !turn.input) return
      clearTimeout(turn.timeout)
      releaseAudio(turn)
      if (size < 4000 || peak < 0.008) {
        fail('I couldn’t hear anything. Try speaking closer to the microphone.')
        return
      }
      set('recognize')
      understand(samples.slice(0, size), (words) => {
        turn.close()
        accept(words)
      })
    }
    capture((data, maximum) => {
      peak = Math.max(maximum, peak)
      samples.set(data.subarray(0, samples.length - size), size)
      size = Math.min(samples.length, size + data.length)
      duration(Math.floor(size / 16000))
      if (size >= samples.length) turn.finish?.()
    })
    // Release the microphone even if a suspended device stops delivering frames.
    turn.timeout = window.setTimeout(turn.finish, 21000)
  }

  async function listenForItems(save: (text: string) => boolean, done: () => void) {
    const mic = await microphone(true)
    if (!mic || running !== mic.turn) return
    const { turn, fail, capture, understand } = mic
    const phrases = new Phrases()
    const queue: Float32Array[] = []
    let recognizing = false
    let idle = false
    // Run one decoder at a time. On a slow device, stop the microphone
    // and finish the items already heard instead of growing the queue.
    function next() {
      if (running !== turn || recognizing) return
      waiting(queue.length)
      const pcm = queue.shift()
      if (!pcm) {
        if (!turn.input) {
          turn.close()
          if (idle) report('Listening stopped after 30 seconds of quiet.')
          else done()
        }
        return
      }
      recognizing = true
      understand(pcm, (words) => {
        if (!save(words)) return fail('Couldn’t add this item. Check it below and try again.')
        recognizing = false
        next()
      })
    }
    const reset = () => {
      clearTimeout(turn.silence)
      turn.silence = window.setTimeout(() => {
        idle = true
        turn.finish?.()
      }, 30000)
    }
    turn.finish = () => {
      if (running !== turn || !turn.input) return
      clearTimeout(turn.silence)
      releaseAudio(turn)
      set('recognize')
      const clip = phrases.flush()
      if (clip) queue.push(clip)
      next()
    }
    capture((data) => {
      const { speech, clip, full } = phrases.append(data)
      if (full) return fail('Try a shorter item and pause before the next one.')
      if (speech) reset()
      if (clip) {
        queue.push(clip)
        waiting(queue.length + Number(recognizing))
        if (queue.length >= 3) turn.finish?.()
        else next()
      }
    })
    reset()
  }
  // A separate, explicit action from making an editable recording. One
  // foreground session owns the mic and speaker. Mute the input while
  // transcribing and thinking. No transcription runs on a silent timeout.
  async function talk(
    ask: (words: string) => Promise<string | undefined>,
    voice?: string,
    activation?: (armed: boolean) => void,
  ) {
    const mic = await microphone(false)
    if (!mic || running !== mic.turn) return
    const { turn, fail, capture, understand, track } = mic
    setHandsFree(true)
    const quiet = 'I couldn’t hear anything. Try speaking closer to the microphone.'
    // In the armed state score only a short, isolated sound. Keep at
    // most one candidate in flight and one second of lead-in while the
    // encoder decides. A long stretch of room noise doesn't queue work.
    function arm() {
      if (turn !== running) return
      const pack = packs.listen.state
      if (!pack || !activation || document.hidden) return turn.close()
      set('wake')
      activation(true)
      track.enabled = true
      const phrases = new Phrases(3)
      let pending = false
      let silence = 0
      const leading: Float32Array[] = []
      turn.finish = () => {
        if (turn !== running) return
        clearTimeout(turn.timeout)
        turn.worker?.terminate()
        turn.worker = undefined
        activation(false)
        question(false, pending ? leading : [])
      }
      const failWake = () => fail('Couldn’t start hands-free listening. Tap Talk to Ask instead.')
      capture((data) => {
        if (pending) {
          if (leading.length === 10) leading.shift()
          leading.push(data)
          return
        }
        const { clip, full, speech } = phrases.append(data)
        if (full) {
          phrases.flush()
          silence = 8
          return
        }
        if (silence) {
          silence = speech ? 8 : silence - 1
          if (!silence) phrases.flush()
          return
        }
        if (!clip || clip.length < 11200 || clip.length > 38400) return
        pending = true
        turn.timeout = window.setTimeout(failWake, 8000)
        run(
          turn,
          { ...pack, kind: 'activation', pcm: clip },
          (data) => {
            if (!data.done) return
            clearTimeout(turn.timeout)
            if (data.matched) turn.finish?.()
            else {
              pending = false
              leading.length = 0
            }
          },
          failWake,
        )
      }, false)
    }
    function question(followUp: boolean, leading: Float32Array[] = []) {
      if (turn !== running) return
      const phrases = new Phrases(30)
      let frames = 0
      duration(0)
      set('listen')
      track.enabled = true
      function submit(clip?: Float32Array) {
        if (turn !== running || !turn.finish) return
        turn.finish = undefined
        clearTimeout(turn.timeout)
        clearTimeout(turn.silence)
        track.enabled = false
        if (turn.input) turn.input.port.onmessage = () => {}
        levelTo(0)
        if (!clip) {
          if (activation) arm()
          else if (followUp) turn.close()
          else fail(quiet)
          return
        }
        set('recognize')
        understand(clip, (words) => {
          if (turn !== running || document.hidden) return turn.close()
          set('think')
          void ask(words).then(
            (text) => {
              if (turn !== running) return
              if (!text || document.hidden) return turn.close()
              if (!voice) return arm()
              let heard: Float32Array[] | undefined
              const play = player(voice, {
                turn,
                start() {
                  // Without confirmed echo cancellation, offer a button to
                  // interrupt. Never feed the speaker back to recognition.
                  if (track.getSettings?.().echoCancellation !== true) return
                  const interruption = new Interruption()
                  track.enabled = true
                  setDuplex(true)
                  capture((data) => {
                    heard = interruption.append(data)
                    if (heard) turn.interrupt?.()
                  }, false)
                },
                end: () => {
                  setDuplex(false)
                  question(true, heard)
                },
              })
              if (play) play(text)
              else turn.close()
            },
            () => fail('Couldn’t finish the question. Try again in chat.'),
          )
        })
      }
      turn.finish = () => submit(phrases.flush())
      turn.silence = window.setTimeout(() => submit(), followUp ? 5000 : 6000)
      turn.timeout = window.setTimeout(turn.finish, 30000)
      function hear(data: Float32Array) {
        const { clip, full } = phrases.append(data)
        if (phrases.started) clearTimeout(turn.silence)
        duration(Math.floor(++frames / 10))
        if (clip) submit(clip)
        else if (full) turn.finish?.()
      }
      capture(hear)
      leading.forEach(hear)
    }
    if (activation) arm()
    else question(false)
  }
  // Reserve the audio context on the user's gesture, even when the answer
  // arrives much later. No recording or speech recognition occurs here.
  function player(voice: string, followUp?: { turn: Turn; start: () => void; end: () => void }) {
    const pack = packs.speak.state
    if (!pack || !visible() || !speaker(voice)) return
    const turn = followUp?.turn ?? start()
    const fail = () => {
      if (turn !== running) return
      turn.close()
      report('Couldn’t play the voice. Check your sound settings or try again.')
    }
    try {
      const context = (turn.context ??= new AudioContext())
      void context.resume().catch(fail)
      const meter = context.createAnalyser()
      meter.fftSize = 1024
      meter.connect(context.destination)
      const samples = new Float32Array(meter.fftSize)
      let previous = 0
      const measure = (now: number) => {
        if (turn !== running) return
        if (now - previous >= 75) {
          previous = now
          meter.getFloatTimeDomainData(samples)
          let peak = 0
          for (const sample of samples) peak = Math.max(peak, Math.abs(sample))
          levelTo(Math.min(1, peak * 3))
        }
        turn.frame = requestAnimationFrame(measure)
      }
      let until = 0,
        done = false
      const pending = new Set<AudioBufferSourceNode>()
      function end() {
        if (turn !== running) return
        if (!followUp) return turn.close()
        turn.worker?.terminate()
        turn.worker = undefined
        turn.interrupt = undefined
        clearTimeout(turn.timeout)
        if (turn.frame !== undefined) cancelAnimationFrame(turn.frame)
        turn.frame = undefined
        for (const source of pending) {
          source.onended = null
          source.stop()
        }
        pending.clear()
        meter.disconnect()
        levelTo(0)
        followUp.end()
      }
      return (text?: string) => {
        if (turn !== running) return
        if (!text) {
          turn.close()
          return
        }
        if (followUp) turn.interrupt = end
        set('prepare')
        turn.timeout = window.setTimeout(fail, 90000)
        run(
          turn,
          { ...pack, kind: 'speak', text, voice },
          (data) => {
            if (data.pcm?.length) {
              try {
                clearTimeout(turn.timeout)
                turn.timeout = window.setTimeout(fail, 90000)
                const clip = context.createBuffer(1, data.pcm.length, 24000)
                clip.copyToChannel(Float32Array.from(data.pcm), 0)
                const source = context.createBufferSource()
                source.buffer = clip
                source.connect(meter)
                if (turn.frame === undefined) {
                  turn.frame = requestAnimationFrame(measure)
                  followUp?.start()
                }
                source.onended = () => {
                  pending.delete(source)
                  if (!pending.size && done) end()
                }
                pending.add(source)
                until = Math.max(until, context.currentTime)
                source.start(until)
                until += clip.duration
                set('speak')
              } catch {
                fail()
              }
            }
            if (data.done) {
              done = true
              clearTimeout(turn.timeout)
              if (!pending.size) end()
            }
          },
          fail,
        )
      }
    } catch {
      fail()
    }
  }
  return {
    listen,
    talk,
    handsFree,
    duplex,
    interrupt: () => turnRef.current?.interrupt?.(),
    listenForItems,
    pending,
    perItem,
    player,
    stop,
    finish: () => turnRef.current?.finish?.(),
    phase,
    level,
    elapsed,
    error,
  }
}
export type AudioTurn = ReturnType<typeof useAudio>
