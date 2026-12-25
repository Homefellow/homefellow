// Opt-in test of both full local speech models. Never reads a physical mic.
// Only getUserMedia is replaced, with a Web Audio stream of generated speech.
import { installSyntheticMic, type FakeMic } from './synthetic'
import { type Page } from '@playwright/test'
import {
  test,
  opfsTest,
  expect,
  view,
  start,
  btn,
  dialog,
  device,
  clean,
  listsTab,
  openLists,
} from './helpers'
import native from '../ui/ask/native-examples.json' with { type: 'json' }

const states = (p: Page) => p.evaluate(() => (window as FakeMic).testMic.tracks.map((t) => t.readyState))
if (process.env.VOICE_REAL === '1') {
  opfsTest(
    'Hands-free Ask ignores similar sounds and waits for the separate question',
    async ({ page: p }, info) => {
      test.setTimeout(120_000)
      const transfers: string[] = []
      p.on('request', (req) => {
        const path = new URL(req.url()).pathname
        if (/\.(bin|gguf)$/.test(path) || req.method() !== 'GET')
          transfers.push(req.method() + ' ' + path)
      })
      await installSyntheticMic(p, ['The home fellow', 'Hey Homefellow', 'What do I need to do'])
      await p.addInitScript(() => {
        const matches: boolean[] = []
        Object.assign(window, { matches })
        const Original = Worker
        window.Worker = class extends Original {
          constructor(...args: ConstructorParameters<typeof Worker>) {
            super(...args)
            this.addEventListener('message', ({ data }) => {
              if (typeof data?.matched === 'boolean') matches.push(data.matched)
            })
          }
        }
      })
      await start(p, 'mac', 1280, 860)
      const v = view(p),
        m = dialog(v),
        voice = btn(v, 'Voice')
      await btn(v.locator('nav'), 'Ask').click()
      await voice.click()
      await btn(v, 'Get Voice').click()
      await btn(m, /Download Listen/).click()
      await expect(btn(m, 'Remove Listen')).toBeVisible({ timeout: 45000 })
      const listen = btn(m, 'Listen for “Hey Homefellow”')
      await listen.scrollIntoViewIfNeeded()
      expect(await states(p)).toEqual([])
      await v.screenshot({ path: info.outputPath('hands-free.png') })
      await listen.click()
      const stop = btn(v, 'Stop listening')
      await expect(stop).toBeVisible()
      await expect(v.getByText('Say “Hey Homefellow”')).toBeVisible()
      await v.screenshot({ path: info.outputPath('armed.png') })
      const matches = () => p.evaluate(() => (window as unknown as { matches: boolean[] }).matches)
      await expect.poll(matches, { timeout: 10000 }).toEqual([false])
      await expect(stop).toBeVisible()
      await expect(btn(v, 'Finish recording')).toBeVisible({ timeout: 10000 })
      await expect(v.getByLabel('Transcript', { exact: true })).toHaveValue(/what do i need to do/i, {
        timeout: 15000,
      })
      expect(await matches()).toEqual([false, true])
      expect(await states(p)).toEqual(['ended'])
      await btn(v, 'Back to chat').click()
      await expect(v.locator('.thread .questionBubble')).toHaveCount(0)
      await expect(v.getByLabel('Question', { exact: true })).toHaveValue('')
      await p.evaluate(() => {
        ;(window as FakeMic).testMic.quiet = true
      })
      await voice.click()
      await btn(v, 'Voice settings').click()
      await listen.click()
      await stop.click()
      await expect(voice).toBeVisible()
      expect(await states(p)).toEqual(['ended', 'ended'])
      await voice.click()
      await btn(v, 'Voice settings').click()
      await listen.click()
      await expect(stop).toBeVisible()
      await device(p, 2)
      await expect.poll(() => states(p)).toEqual(['ended', 'ended', 'ended'])
      await expect(stop).toHaveCount(0)
      await btn(v.locator('nav'), listsTab).click()
      await btn(v, 'Say it with voice entry').click()
      await expect(btn(m, 'Listen for items')).toBeVisible()
      await expect(btn(m, 'Voice settings')).toHaveCount(0)
      await expect(m).not.toContainText('Hey Homefellow')
      expect(transfers).toEqual(['GET /voice/listen.bin'])
      await clean(p)
    },
  )
  opfsTest(
    'Talk to Ask ends at a pause and returns words for review without a language model',
    async ({ page: p }, info) => {
      test.setTimeout(120000)
      const transfers: string[] = []
      p.on('request', (req) => {
        const path = new URL(req.url()).pathname
        if (/\.(bin|gguf)$/.test(path) || req.method() !== 'GET')
          transfers.push(req.method() + ' ' + path)
      })
      await installSyntheticMic(p)
      await start(p, 'mac', 1280, 860)
      const v = view(p),
        m = dialog(v)
      await btn(v.locator('nav'), 'Ask').click()
      const question = v.getByLabel('Question', { exact: true })
      await question.fill('Keep this draft')
      await btn(v, 'Voice').click()
      await btn(v, 'Get Voice').click()
      await btn(m, /Download Listen/).click()
      await expect(btn(m, 'Remove Listen')).toBeVisible({ timeout: 45000 })
      await btn(m, 'Close').click()
      const talk = btn(v, 'Talk to Ask')
      await expect(talk).toBeVisible()
      expect(await states(p)).toEqual([])
      await expect(v).toContainText('review')
      await v.screenshot({ path: info.outputPath('talk-ready.png') })
      await p.evaluate(() => {
        ;(window as FakeMic).testMic.deny = true
      })
      await talk.click()
      await expect(v.getByRole('alert')).toContainText('Microphone access is off')
      await p.evaluate(() => {
        ;(window as FakeMic).testMic.deny = false
      })
      await talk.click()
      await expect(btn(v, 'Finish recording')).toBeVisible()
      await v.screenshot({ path: info.outputPath('talk-listening.png') })
      await btn(v, 'Back to chat').click()
      await expect(btn(v, 'Back to voice')).toBeVisible()
      await expect(v.getByText('Review your words')).toBeVisible({ timeout: 20000 })
      await btn(v, 'Back to voice').click()
      await expect(v.getByLabel('Transcript', { exact: true })).toHaveValue(/what do i need to do/i)
      expect(await states(p)).toEqual(['ended'])
      await btn(v, 'Back to chat').click()
      await expect(question).toHaveValue('Keep this draft')
      await btn(v, 'Voice').click()
      await p.evaluate(() => {
        ;(window as FakeMic).testMic.quiet = true
      })
      await talk.click()
      await expect(btn(v, 'Cancel recording')).toBeVisible()
      await expect(v.getByRole('alert')).toContainText('hear', { timeout: 10000 })
      await expect(v.getByLabel('Transcript', { exact: true })).toHaveCount(0)
      expect(await states(p)).toEqual(['ended', 'ended'])
      await talk.click()
      await expect(btn(v, 'Cancel recording')).toBeVisible()
      await p.keyboard.press('Meta+.')
      await expect.poll(() => states(p)).toEqual(['ended', 'ended', 'ended'])
      await talk.click()
      await expect(btn(v, 'Cancel recording')).toBeVisible()
      await device(p, 2)
      await expect.poll(() => states(p)).toEqual(['ended', 'ended', 'ended', 'ended'])
      await expect(talk).toHaveCount(0)
      await expect(btn(v.locator('nav'), 'Ask')).toHaveCount(0)
      expect(transfers).toEqual(['GET /voice/listen.bin'])
      await clean(p)
    },
  )
  opfsTest(
    'Each pause saves one spoken item on Kitchen and the phone receives both',
    async ({ page: p }, info) => {
      test.setTimeout(120000)
      const transfers: string[] = []
      p.on('request', (req) => {
        const path = new URL(req.url()).pathname
        if (/\.(bin|gguf)$/.test(path) || req.method() !== 'GET')
          transfers.push(req.method() + ' ' + path)
      })
      // Use a voice the pinned recognizer understands on both short clips.
      await installSyntheticMic(p, ['Kitchen towels', 'Red apples'])
      await start(p, 'phone', 1280, 942)
      const v = view(p),
        nav = v.locator('nav'),
        m = dialog(v)
      await device(p, 2)
      await btn(nav, listsTab).click()
      await btn(v, 'Say it with voice entry').click()
      await btn(m, 'Voice settings').click()
      await expect(m).not.toContainText('Read aloud')
      expect(await states(p)).toEqual([])
      expect(transfers).toEqual([])
      await btn(m, /Download Listen/).click()
      await expect(btn(m, 'Remove Listen')).toBeVisible({ timeout: 45000 })
      await btn(m, 'Close').click()
      const begin = btn(m, 'Listen for items')
      await expect(begin).toBeVisible()
      await p.evaluate(() => {
        ;(window as FakeMic).testMic.deny = true
      })
      await begin.click()
      await expect(m.getByRole('alert')).toContainText('Microphone access is off')
      await btn(m, 'Type it').click()
      await expect(m.getByRole('textbox', { name: /Add to groceries/i })).toBeFocused()
      await btn(m, 'Close').click()
      await p.evaluate(() => {
        ;(window as FakeMic).testMic.deny = false
      })
      await btn(v, 'Say it with voice entry').click()
      await begin.click()
      await expect(m).toContainText('Each pause adds one thing')
      const saved = m.locator('.heardItems span')
      await expect(saved).toHaveCount(2, { timeout: 32000 })
      expect(await saved.allTextContents()).toEqual([
        expect.stringMatching(/^red apples$/i),
        expect.stringMatching(/^kitchen towels$/i),
      ])
      expect(await states(p)).toEqual(['live'])
      await clean(p)
      await v.screenshot({ path: info.outputPath('adding.png') })
      await btn(m, 'Done').click()
      await expect(m).toHaveCount(0)
      expect(await states(p)).toEqual(['ended'])
      await expect(v.getByRole('checkbox', { name: /kitchen towels/i })).toBeVisible()
      await expect(v.getByRole('checkbox', { name: /red apples/i })).toBeVisible()
      await expect(btn(nav, 'Ask')).toHaveCount(0)
      await device(p, 0)
      await openLists(v)
      await btn(v, /^Groceries/).click()
      for (const name of [/kitchen towels/i, /red apples/i])
        await expect(v.getByRole('checkbox', { name })).toHaveCount(1)
      await btn(v, 'Voice entry').click()
      await begin.click()
      await expect(m.getByRole('meter', { name: 'Microphone level' })).toBeVisible()
      await device(p, 1)
      await expect.poll(() => states(p)).toEqual(['ended', 'ended'])
      await p.reload()
      await expect(btn(nav, 'Apps')).toBeVisible({ timeout: 15000 })
      await openLists(v)
      await btn(v, /^Groceries/).click()
      for (const name of [/kitchen towels/i, /red apples/i])
        await expect(v.getByRole('checkbox', { name })).toHaveCount(1)
      expect(transfers).toEqual(['GET /voice/listen.bin'])
      await clean(p)
    },
  )

  opfsTest(
    'Voice pack and automatic playback use the selected device and never fetch a language model for a recording',
    async ({ page: p }, info) => {
      test.setTimeout(210000)
      const files: string[] = []
      p.on('request', (req) => {
        if (req.url().match(/\.(bin|gguf)$/)) files.push(new URL(req.url()).pathname)
      })
      await installSyntheticMic(p)
      await start(p, 'mac')
      const v = view(p),
        m = dialog(v),
        nav = v.locator('nav')
      await btn(nav, 'Ask').click()
      await btn(v, 'Voice').click()
      await btn(v, 'Get Voice').click()
      await expect(btn(m, /^Download voice pack/)).toBeVisible()
      expect(files).toEqual([])
      await btn(m, /^Download voice pack/).click()
      await expect(m).toContainText('Listen and Read aloud are ready.', { timeout: 90000 })
      await m.getByLabel('Read answers aloud').selectOption('always')
      await v.screenshot({ path: info.outputPath('pack.png') })
      await btn(m, 'Close').click()
      await btn(v, 'Start recording').click()
      await expect(btn(v, 'Finish recording')).toBeVisible()
      await p.keyboard.press('Meta+.')
      await expect.poll(() => states(p)).toEqual(['ended'])
      await expect(btn(v, 'Start recording')).toBeVisible()
      await btn(v, 'Back to chat').click()
      const draft = v.getByLabel('Question', { exact: true })
      await draft.fill('Tomorrow,')
      await btn(v, 'Dictate a question').click()
      await expect(btn(v, 'Stop dictation')).toBeVisible()
      await p.keyboard.press('Escape')
      await expect.poll(() => states(p)).toEqual(['ended', 'ended'])
      await expect(draft).toHaveValue('Tomorrow,')
      await btn(v, 'Dictate a question').click()
      await expect(v.getByRole('meter', { name: 'Microphone level' })).toBeVisible()
      await draft.fill('Today,')
      await expect(v.getByText(/Listening… [345]s/)).toBeVisible({ timeout: 11000 })
      await v.screenshot({ path: info.outputPath('dictation.png') })
      await btn(v, 'Stop dictation').click()
      await expect(draft).toHaveValue(/^Today, what do i need to do/i, { timeout: 21000 })
      await expect(v.locator('.thread .questionBubble')).toHaveCount(0)
      expect(await states(p)).toEqual(['ended', 'ended', 'ended'])
      await draft.clear()
      await btn(v, native.vet.question).click()
      await expect(v.locator('.thread .answer .prose')).toHaveText(native.vet.answer, { timeout: 30000 })
      await expect(v.getByText('Speaking…', { exact: true })).toBeVisible({ timeout: 70000 })
      await v.screenshot({ path: info.outputPath('automatic.png') })
      await btn(v, 'Stop playback').click()
      await expect(btn(v, 'Stop playback')).toHaveCount(0)
      await device(p, 1)
      await btn(nav, 'Ask').click()
      await btn(v, 'Voice').click()
      await btn(v, 'Voice settings').click()
      await expect(m.getByLabel('Read answers aloud')).toHaveValue('voice')
      await btn(m, 'Remove voice downloads').click()
      await btn(m, 'Remove').click()
      await expect(btn(m, /^Download voice pack/)).toBeVisible()
      expect(files.sort()).toEqual(['/voice/listen.bin', '/voice/speak.bin'])
      await clean(p)
    },
  )
  opfsTest(
    'Real speech runs locally, supports permission denial and releases the microphone',
    async ({ page: p }, info) => {
      test.setTimeout(180_000)
      const requests: string[] = []
      p.on('request', (req) => {
        if (req.url().startsWith('http')) requests.push(req.method() + ' ' + new URL(req.url()).pathname)
      })
      await installSyntheticMic(p)
      await start(p, 'phone', 1280, 942)
      const v = view(p),
        m = dialog(v),
        nav = v.locator('nav')
      await btn(nav, 'Ask').click()
      await expect(btn(v, 'Voice')).toBeVisible()
      expect(requests.some((r) => r.includes('/voice/'))).toBeFalsy()
      await btn(v, 'Voice').click()
      await btn(v, 'Get Voice').click()
      expect(await states(p)).toEqual([])
      expect(requests.some((r) => r.endsWith('.bin'))).toBeFalsy()
      await btn(m, /Download Listen/).click()
      await expect(btn(m, 'Remove Listen')).toBeVisible({ timeout: 30000 })
      await btn(m, 'Close').click()
      await p.evaluate(() => {
        ;(window as FakeMic).testMic.deny = true
      })
      await btn(v, 'Start recording').click()
      await expect(v.getByRole('alert')).toContainText('Microphone access is off')
      await p.evaluate(() => {
        ;(window as FakeMic).testMic.deny = false
      })
      await btn(v, 'Start recording').click()
      await expect(btn(v, 'Finish recording')).toBeVisible()
      await btn(v, 'Back to chat').click()
      await expect(btn(v, 'Back to voice')).toBeVisible()
      expect(await states(p)).toEqual(['live'])
      await v.screenshot({ path: info.outputPath('recording-bar.png') })
      await expect(v.getByText(/Listening… [34]s/)).toBeVisible({ timeout: 9000 })
      await btn(v, 'Finish recording').click()
      await btn(v, 'Back to voice').click()
      const words = v.getByLabel('Transcript', { exact: true })
      await expect(words).toHaveValue(/what do i need to do/i, { timeout: 12000 })
      expect(await states(p)).toEqual(['ended'])
      await clean(p)
      await v.screenshot({ path: info.outputPath('transcript.png') })
      await words.fill('What needs doing today?')
      await btn(v, 'Use in chat').click()
      await expect(v.getByLabel('Question', { exact: true })).toHaveValue('What needs doing today?')
      await v.getByLabel('Question', { exact: true }).clear()
      await btn(v, 'Voice').click()
      await btn(v, 'Start recording').click()
      await expect(btn(v, 'Finish recording')).toBeVisible()
      await device(p, 2)
      await expect.poll(() => states(p)).toEqual(['ended', 'ended'])
      await expect(btn(nav, 'Ask')).toHaveCount(0)
      await btn(nav, listsTab).click()
      await btn(v, 'Say it with voice entry').click()
      await btn(m, 'Start recording').click()
      await expect(m.getByText(/Listening… [34]s/)).toBeVisible({ timeout: 9000 })
      await btn(m, 'Finish recording').click()
      await expect(m.getByLabel('Items')).toHaveValue(/what do i need to do/i, { timeout: 12000 })
      await m.getByLabel('Items').fill('Berries')
      await btn(m, 'Add').click()
      await expect(v.getByText('Berries', { exact: true })).toBeVisible()
      expect(await states(p)).toEqual(['ended', 'ended', 'ended'])
      await device(p, 0)
      await btn(v, 'Voice settings').click()
      await btn(m, /Download Read aloud/).click()
      await expect(btn(m, 'Remove Read aloud')).toBeVisible({ timeout: 30000 })
      await m.getByLabel('Speaking voice').selectOption('rms')
      await expect(m.getByLabel('Read answers aloud')).toHaveValue('voice')
      await m.getByLabel('Read answers aloud').selectOption('off')
      await btn(m, 'Try voice').click()
      await expect(btn(m, 'Stop playback')).toBeVisible()
      await btn(m, 'Stop playback').click()
      await expect(btn(m, 'Try voice')).toBeVisible()
      await btn(m, 'Try voice').click()
      await expect(btn(m, 'Stop playback')).toBeVisible()
      await expect(btn(m, 'Try voice')).toBeVisible({ timeout: 30000 })
      await clean(p)
      await btn(m, 'Close').click()
      await p.reload()
      await expect(btn(v.locator('nav'), 'Ask')).toBeVisible({ timeout: 12000 })
      await btn(v.locator('nav'), 'Ask').click()
      await expect(btn(v, 'Dictate a question')).toBeVisible({ timeout: 20000 })
      await btn(v, 'Dictate a question').click()
      await expect(btn(v, 'Stop dictation')).toBeVisible()
      await device(p, 2)
      await expect.poll(() => states(p)).toEqual(['ended'])
      await expect(btn(v, 'Dictate a question')).toHaveCount(0)
      await device(p, 0)
      await expect(v.getByLabel('Question', { exact: true })).toHaveValue('')
      await btn(v, 'Voice').click()
      await btn(v, 'Voice settings').click()
      await expect(btn(m, 'Remove Listen')).toBeVisible({ timeout: 15000 })
      await expect(btn(m, 'Remove Read aloud')).toBeVisible()
      await expect(m.getByLabel('Read answers aloud')).toHaveValue('off')
      await expect(m.getByLabel('Speaking voice')).toHaveValue('rms')
      for (const label of ['Listen', 'Read aloud']) {
        await btn(m, 'Remove ' + label).click()
        await btn(m, 'Remove').click()
        await expect(btn(m, new RegExp('Download ' + label))).toBeVisible()
      }
      const files = await p.evaluate(async () => {
        const dir = await navigator.storage.getDirectory()
        return Promise.all(
          ['listen', 'speak'].map((k) =>
            dir.getFileHandle('homefellow-speech-' + k).then(
              () => true,
              () => false,
            ),
          ),
        )
      })
      expect(files).toEqual([false, false])
      expect(requests.some((r) => !r.startsWith('GET ') || r.endsWith('.gguf'))).toBeFalsy()
      expect(requests.filter((r) => r.endsWith('.bin'))).toEqual([
        'GET /voice/listen.bin',
        'GET /voice/speak.bin',
      ])
      await clean(p)
    },
  )
}
