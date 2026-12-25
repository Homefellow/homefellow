import { speechIndex } from './synthetic'
import { createHash } from 'node:crypto'
import { devices, type Page } from '@playwright/test'
import {
  test,
  expect,
  start,
  view,
  dialog,
  btn,
  clean,
  device,
  listsTab,
  openLists,
  openScenario,
} from './helpers'
import { Interruption, Phrases, spokenItem } from '../ui/voice/phrases'

test('A spoken interruption needs sustained sound and includes the start of the next question', () => {
  const detector = new Interruption()
  const silence = new Float32Array(1600)
  const word = new Float32Array(1600).fill(0.12)
  expect(detector.append(word)).toBeUndefined()
  for (let i = 0; i < 8; i++) expect(detector.append(silence)).toBeUndefined()
  for (const block of [word, word, silence]) expect(detector.append(block)).toBeUndefined()
  const question = detector.append(word)!
  expect(question).toEqual([silence, silence, word, word, silence, word])
  const recorder = new Phrases(30)
  for (const block of question) recorder.append(block)
  expect(recorder.started).toBeTruthy()
  for (let i = question.length; i < 300; i++) expect(recorder.append(word).full).toBe(i === 299)
  expect(recorder.flush()).toHaveLength(30 * 16000)
})

test('List speech separates sustained pauses only and ignores a solitary click', () => {
  const detector = new Phrases()
  const sound = new Float32Array(1600).fill(0.15)
  const quiet = new Float32Array(1600)
  const blocks = (block: Float32Array, n: number) =>
    Array.from({ length: n }, () => detector.append(block))
  expect(blocks(quiet, 400).every((r) => !r.clip && !r.full)).toBeTruthy()
  detector.append(sound)
  expect(blocks(quiet, 8).some((r) => r.clip)).toBeFalsy()
  blocks(sound, 5)
  expect(blocks(quiet, 7).some((r) => r.clip)).toBeFalsy()
  blocks(sound, 3)
  const clip = blocks(quiet, 8).at(-1)!.clip!
  expect(clip.filter((v) => v !== 0)).toHaveLength(8 * 1600)
  expect(detector.flush()).toBeUndefined()
  blocks(sound, 4)
  expect(detector.flush()).toHaveLength(4 * 1600)
  expect(blocks(sound, 200).at(-1)!.full).toBe(true)
  expect(spokenItem(' ..Salt, pepper and tea?! ')).toBe('Salt, pepper and tea')
  expect(spokenItem(' .? ')).toBe('')
})

type Mic = {
  track?: MediaStreamTrack
  input?: MessagePort
  blocked: boolean
  release: () => void
}
type Harness = Window & typeof globalThis & { mic: Mic }
const track = (p: Page) => p.evaluate(() => (window as Harness).mic.track?.readyState)
// Substitute physical input and the recognizer for builds without optional
// assets. local-speech.spec exercises the same UI with both real speech models.
async function install(p: Page, mode: 'list' | 'shared' | 'ask' | 'tablet' = 'list') {
  const data = Buffer.from('Synthetic speech fixture')
  const pack = {
    kind: 'listen',
    id: 'test',
    notice: 'Synthetic test metadata',
    index: speechIndex('listen', data.length),
    bytes: data.length,
    sha256: createHash('sha256').update(data).digest('hex'),
  }
  await p.route('**/voice/available.json', (r) => r.fulfill({ json: { packs: [pack] } }))
  await p.route('**/voice/listen.bin', (r) => r.fulfill({ body: data }))
  await p.route('**/voice/digest.js', async (r) =>
    r.fulfill({ response: await r.fetch({ url: '/ask/digest.js' }) }),
  )
  await p.route('**/voice/worker.js', (r) =>
    r.fulfill({
      contentType: 'text/javascript',
      headers: {
        'Cross-Origin-Embedder-Policy': 'require-corp',
        'Cross-Origin-Resource-Policy': 'same-origin',
      },
      body: "self.onmessage=({data})=>{const v=data.pcm.find(x=>x); self.postMessage({text: v>.3 ? '' : v>.15 ? 'Honey, lime and mint!' : 'Whole grain bread.'}); self.postMessage({done:true})}",
    }),
  )
  await p.addInitScript(() => {
    const mic: Mic = { blocked: false, release: () => {} }
    Object.assign(window, { mic })
    // Chromium fetches worklets outside Playwright's page routes.
    // Send the same 100 ms batches over a real port, without hardware.
    Object.defineProperty(AudioContext.prototype, 'audioWorklet', {
      value: {
        addModule: async (path: string) => {
          if (path !== '/voice/capture.js') throw Error()
        },
      },
    })
    Object.defineProperty(window, 'AudioWorkletNode', {
      value: class extends GainNode {
        port: MessagePort
        constructor(context: AudioContext) {
          super(context)
          const channel = new MessageChannel()
          this.port = channel.port1
          mic.input = channel.port2
        }
      },
    })
    Object.defineProperty(MediaDevices.prototype, 'getUserMedia', {
      value: async () => {
        if (mic.blocked)
          await new Promise<void>((resolve) => {
            mic.release = resolve
          })
        const context = new AudioContext()
        const out = context.createMediaStreamDestination()
        mic.track = out.stream.getAudioTracks()[0]
        return out.stream
      },
    })
  })
  const v = view(p),
    m = dialog(v)
  if (mode === 'shared') {
    await p.setViewportSize({ width: 800, height: 1280 })
    await openScenario(p, '/?layout=frame&scene=today&fit=1&text=largest')
    await btn(v.locator('nav'), listsTab).tap()
    await btn(v, 'Say it with voice entry').tap()
  } else if (mode === 'ask' || mode === 'tablet') {
    const tablet = mode === 'tablet'
    await p.setViewportSize(tablet ? { width: 834, height: 1112 } : { width: 375, height: 680 })
    await openScenario(
      p,
      tablet
        ? '/?layout=tablet&scene=ask&fit=1&theme=dark'
        : '/?layout=phone&scene=ask&fit=1&text=largest',
    )
    await btn(v, 'Voice').click()
  } else {
    await start(p, 'phone', 1260, 934)
    await openLists(v)
    await btn(v, /^Groceries/).click()
    await btn(v, 'Voice entry').click()
  }
  await btn(mode === 'ask' || mode === 'tablet' ? v : m, 'Voice settings').click()
  await btn(m, /Download Listen/).click()
  await expect(btn(m, 'Remove Listen')).toBeVisible()
  await btn(m, 'Close').click()
  const begin = btn(m, 'Listen for items')
  const blocks = (...data: number[]) =>
    p.evaluate((blocks) => {
      const input = (window as Harness).mic.input!
      for (const level of blocks) input.postMessage(new Float32Array(1600).fill(level))
    }, data)
  return { v, m, begin, blocks }
}

test('Talk to Ask keeps a short pause, offers review without Ask and cancels on exit', async ({
  page: p,
}, info) => {
  const { v, blocks } = await install(p, 'ask')
  const talk = btn(v, 'Talk to Ask')
  await expect(talk).toBeVisible()
  await expect(talk).toBeInViewport({ ratio: 0.98 })
  await v.screenshot({ path: info.outputPath('phone-talk.png') })
  expect(await track(p)).toBeUndefined()
  await talk.click()
  const finish = btn(v, 'Finish recording')
  await expect(finish).toBeVisible()
  await finish.scrollIntoViewIfNeeded()
  await expect(finish).toBeInViewport({ ratio: 0.98 })
  await v.screenshot({ path: info.outputPath('phone-recording.png') })
  await blocks(0.2, 0.2, 0.2, ...new Array(7).fill(0), 0.1, 0.1)
  await expect(finish).toBeVisible()
  expect(await track(p)).toBe('live')
  await blocks(...new Array(8).fill(0))
  const words = v.getByLabel('Transcript', { exact: true })
  await expect(words).toHaveValue('Honey, lime and mint!')
  expect(await track(p)).toBe('ended')
  await btn(v, 'Use in chat').click()
  const question = v.getByLabel('Question', { exact: true })
  await expect(question).toHaveValue('Honey, lime and mint!')
  await question.clear()
  await btn(v, 'Voice').click()
  await talk.click()
  await expect(finish).toBeVisible()
  await blocks(0.1, 0.1, 0.1)
  await p.evaluate(() => window.dispatchEvent(new PageTransitionEvent('pagehide')))
  await expect.poll(() => track(p)).toBe('ended')
  await expect(talk).toBeVisible()
  await expect(words).toHaveCount(0)
  await clean(p)
})

test('Return can finish a spoken question before the next pause', async ({ page: p }) => {
  const { v, blocks } = await install(p, 'ask')
  await btn(v, 'Talk to Ask').click()
  await expect(btn(v, 'Finish recording')).toBeVisible()
  await expect(btn(v, 'Finish recording')).toBeFocused()
  // The counter starts at zero before any messages arrive on the audio port.
  // Ten 100 ms blocks advance it without a pause that could finish the question.
  await blocks(...new Array(10).fill(0.1))
  await expect(v.getByText('Listening… 1s')).toBeVisible()
  await p.keyboard.press('Enter')
  await expect(v.getByLabel('Transcript', { exact: true })).toHaveValue('Whole grain bread.')
  expect(await track(p)).toBe('ended')
  await clean(p)
})

test('Moving spoken words to chat keeps newer typing and adds the transcript once', async ({
  page: p,
}) => {
  const { v, blocks } = await install(p, 'ask')
  await btn(v, 'Talk to Ask').click()
  await expect(btn(v, 'Finish recording')).toBeVisible()
  await btn(v, 'Back to chat').click()
  const question = v.getByLabel('Question', { exact: true })
  await question.fill('Already typing')
  await blocks(0.1, 0.1, 0.1, ...new Array(8).fill(0))
  await expect(v.getByText('Review your words')).toBeVisible()
  await expect(question).toHaveValue('Already typing')
  await btn(v, 'Back to voice').click()
  await btn(v, 'Use in chat').click()
  await expect(question).toHaveValue('Already typing Whole grain bread.')
  await expect(v.locator('.thread .questionBubble')).toHaveCount(0)
  await clean(p)
})

test('Listening for the wake phrase is a foreground choice that ends on pause or leaving Ask', async ({
  page: p,
}, info) => {
  const { v, m } = await install(p, 'ask')
  const arm = async () => {
    await btn(v, 'Voice settings').click()
    await btn(m, 'Listen for “Hey Homefellow”').click()
    await expect(btn(v, /tap to talk/i)).toBeVisible()
    await expect(btn(v, 'Stop listening')).toBeInViewport({ ratio: 0.99 })
    expect(await track(p)).toBe('live')
  }
  await arm()
  await v.screenshot({ path: info.outputPath('armed-phone.png') })
  await v.locator('.emptyChat').evaluate((el) => (el.scrollTop = el.scrollHeight))
  await expect(btn(v, 'Stop listening')).toBeInViewport({ ratio: 0.99 })
  await v.screenshot({ path: info.outputPath('armed-scrolled.png') })
  await btn(v, /tap to talk/i).click()
  await expect(btn(v, 'Finish recording')).toBeVisible()
  await btn(v, 'Cancel recording').click()
  await expect.poll(() => track(p)).toBe('ended')
  await arm()
  await btn(v.locator('nav'), 'Household').click()
  await expect.poll(() => track(p)).toBe('ended')
  await btn(v.locator('nav'), 'Ask').click()
  await expect(btn(v, /tap to talk/i)).toHaveCount(0)
  expect(await track(p)).toBe('ended')
  if (await btn(v, 'Voice').isVisible()) await btn(v, 'Voice').click()
  await arm()
  await p.evaluate(() => window.dispatchEvent(new PageTransitionEvent('pagehide')))
  await expect.poll(() => track(p)).toBe('ended')
  await expect(btn(v, 'Stop listening')).toHaveCount(0)
  await clean(p)
})

test.describe('Tablet voice permission', () => {
  test.use({ hasTouch: true })
  test('A late grant cannot arm the wake phrase after Cancel, rotation keeps Stop in reach', async ({
    page: p,
  }, info) => {
    const { v, m } = await install(p, 'tablet')
    const ask = async () => {
      await btn(v, 'Voice settings').tap()
      await btn(m, 'Listen for “Hey Homefellow”').tap()
    }
    await p.evaluate(() => {
      ;(window as Harness).mic.blocked = true
    })
    await ask()
    await expect(v).toContainText('Waiting for permission')
    await btn(v, 'Cancel recording').tap()
    await p.evaluate(() => {
      const mic = (window as Harness).mic
      mic.blocked = false
      mic.release()
    })
    await expect.poll(() => track(p)).toBe('ended')
    const stop = btn(v, 'Stop listening')
    await expect(stop).toHaveCount(0)
    await ask()
    await expect(stop).toBeInViewport({ ratio: 0.98 })
    await v.screenshot({ path: info.outputPath('portrait.png') })
    await p.setViewportSize({ width: 1112, height: 834 })
    await expect(stop).toBeInViewport({ ratio: 0.98 })
    await v.screenshot({ path: info.outputPath('landscape.png') })
    await stop.tap()
    await expect.poll(() => track(p)).toBe('ended')
    await expect(stop).toHaveCount(0)
    await clean(p)
  })
})

test('Say it keeps each phrase together, allows a quick correction and finishes the last item on Done', async ({
  page: p,
}, info) => {
  const { v, m, begin, blocks } = await install(p)
  const field = m.getByLabel('Items')
  await field.fill('Already typed')
  await expect(begin).toHaveCount(0)
  await field.clear()
  await begin.click()
  const done = btn(m, 'Done')
  await expect(done).toBeVisible()
  const pause = new Array(8).fill(0)
  await blocks(0.1, 0.1, 0.1, ...pause, 0.2, 0.2, 0.2, ...pause)
  const chips = m.locator('.heardItems > span')
  await expect(chips).toHaveText(['Honey, lime and mint', 'Whole grain bread'])
  await btn(m, 'Undo adding Whole grain bread').click()
  await expect(chips).toHaveText(['Honey, lime and mint'])
  await blocks(0.1, 0.1, 0.1)
  await expect(m.getByRole('meter')).toHaveAttribute('value', /^0\.4/)
  await clean(p)
  await v.screenshot({ path: info.outputPath('hearing.png') })
  await done.click()
  await expect(m).toHaveCount(0)
  expect(await track(p)).toBe('ended')
  for (const name of ['Honey, lime and mint', 'Whole grain bread'])
    await expect(v.getByRole('checkbox', { name })).toHaveCount(1)
  await device(p, 2)
  await btn(v.locator('nav'), listsTab).click()
  await expect(v.getByRole('checkbox', { name: 'Whole grain bread' })).toBeVisible()
  await btn(v, 'Say it with voice entry').click()
  await begin.click()
  await expect(done).toBeVisible()
  await blocks(0.4, 0.4, 0.4, ...pause)
  await expect(m.getByRole('alert')).toContainText('No words came through')
  await expect(chips).toHaveCount(0)
  await begin.click()
  await expect(done).toBeVisible()
  await blocks(0.1, 0.1, 0.1)
  await btn(m, 'Close').click()
  expect(await track(p)).toBe('ended')
  await clean(p)
})

test('Say it releases a late permission grant and stops at page exit', async ({ page: p }) => {
  const { v, m, begin } = await install(p)
  await p.evaluate(() => {
    ;(window as Harness).mic.blocked = true
  })
  await begin.click()
  await expect(m).toContainText('Waiting for permission')
  await btn(m, 'Close').click()
  await p.evaluate(() => {
    const mic = (window as Harness).mic
    mic.blocked = false
    mic.release()
  })
  await expect.poll(() => track(p)).toBe('ended')
  await btn(v, 'Voice entry').click()
  await begin.click()
  await expect(btn(m, 'Done')).toBeVisible()
  expect(await track(p)).toBe('live')
  await p.evaluate(() => window.dispatchEvent(new PageTransitionEvent('pagehide')))
  await expect.poll(() => track(p)).toBe('ended')
  await expect(begin).toBeVisible()
  await expect(m.getByLabel('Items')).toHaveValue('')
  await clean(p)
})

test.describe('Android Family Screen dictation', () => {
  test.use({ userAgent: devices['Pixel 7'].userAgent, hasTouch: true, isMobile: true })
  test('Kitchen can undo its own words, keeps older entries and releases a quiet microphone', async ({
    page: p,
  }, info) => {
    await p.clock.install({ time: new Date('2026-12-14T18:58:00Z') })
    const { v, m, begin, blocks } = await install(p, 'shared')
    await begin.tap()
    await expect(btn(m, 'Done')).toBeVisible()
    const pause = new Array(8).fill(0)
    await blocks(0.1, 0.1, 0.1, ...pause, 0.2, 0.2, 0.2, ...pause)
    const undo = btn(m, 'Undo adding Whole grain bread')
    await undo.tap()
    await expect(m.locator('.heardItems span')).toHaveText(['Honey, lime and mint'])
    await p.clock.fastForward(5200)
    await expect(btn(m, /Undo/)).toHaveCount(0)
    await clean(p)
    await v.screenshot({ path: info.outputPath('wall.png') })
    await p.setViewportSize({ width: 1120, height: 700 })
    await expect(btn(m, 'Done')).toBeInViewport()
    await v.screenshot({ path: info.outputPath('kitchen.png') })
    await p.clock.fastForward(26000)
    await expect(m.getByRole('alert')).toContainText('30 seconds of quiet')
    expect(await track(p)).toBe('ended')
    await btn(m, 'Done').tap()
    await expect(v.getByRole('checkbox', { name: 'Whole grain bread' })).toHaveCount(0)
    await expect(v.getByRole('checkbox', { name: 'Honey, lime and mint' })).toBeVisible()
    await clean(p)
  })
})
