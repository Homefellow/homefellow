import { installSyntheticMic, nextRecording, type FakeMic } from './synthetic'
import release from '../ui/ask/release.json' with { type: 'json' }
// Opt-in. Copies the pinned 1.3 GB GGUF to a fresh local profile. No external requests.
import {
  opfsTest as test,
  expect,
  view,
  start,
  btn,
  dialog,
  device,
  clean,
  listsTab,
  withoutRelaxedSIMD,
  expectedToolTokens,
} from './helpers'
const modelPath = '/ask/ask-2b-v1.gguf'
const mobile = process.env.ASK_MOBILE === '1'
if (mobile)
  test.use({
    isMobile: true,
    hasTouch: true,
    deviceScaleFactor: 2,
    viewport: { width: 390, height: 844 },
  })
if (process.env.ASK_REAL === '1') {
  test('Real Ask looks up edited data, proposes, confirms, discards, persists and undoes', async ({
    page: p,
    browserName,
  }, info) => {
    test.setTimeout(1_350_000)
    const startTime = Date.now()
    const mark = (label: string) =>
      console.log(Math.round((Date.now() - startTime) / 1000) + ' s · ' + label)
    const requests: URL[] = []
    p.on('request', (r) => {
      if (r.url().startsWith('http')) requests.push(new URL(r.url()))
    })
    const useSaved = process.env.ASK_COMPAT === 'saved'
    const checkResume = useSaved && process.env.ASK_RESUME === '1'
    const noRelaxedSIMD = process.env.ASK_COMPAT === 'simd'
    const forceCompat = useSaved || noRelaxedSIMD || process.env.ASK_COMPAT === '1'
    const engines: string[] = []
    let compatFrom = 0
    p.on('request', (r) => {
      if (r.url().includes('/ask/') && r.url().endsWith('.wasm'))
        engines.push(r.method() + ' ' + new URL(r.url()).pathname)
    })
    if (noRelaxedSIMD) await p.addInitScript(withoutRelaxedSIMD)
    else if (forceCompat && !useSaved)
      await p.addInitScript(() =>
        Object.defineProperty(WebAssembly, 'Suspending', { value: undefined, configurable: true }),
      )
    const withSpeech = process.env.VOICE_REAL === '1'
    const fromPage = process.env.ASK_PAGE === '1'
    const duplex = browserName === 'webkit'
    if (withSpeech) await installSyntheticMic(p, undefined, duplex)
    if (mobile) {
      await start(p, 'auto', 390, 844)
      await expect.poll(() => p.evaluate(() => [innerWidth, devicePixelRatio])).toEqual([390, 2])
      await expect(view(p).locator('.viewport.phone')).toBeVisible()
    } else await start(p, fromPage ? 'mac' : 'phone', 1440, 942)
    if (noRelaxedSIMD) {
      expect(await p.evaluate(() => typeof Reflect.get(WebAssembly, 'Suspending'))).toBe('function')
      mark('JSPI available, relaxed SIMD feature probe disabled')
    }
    const v = view(p),
      m = dialog(v),
      nav = v.locator('nav')
    const question = v.getByLabel('Question', { exact: true })
    const generalDraft = 'What is on the calendar?'
    if (fromPage) {
      await btn(nav, 'Ask').click()
      await question.fill(generalDraft)
    }
    if (mobile) {
      // Linux WebKit reports maxTouchPoints=0, even when a real touch
      // sequence is delivered. Observe a trusted event during navigation.
      const [trusted] = await Promise.all([
        p.evaluate(
          () =>
            new Promise<boolean>((resolve) =>
              addEventListener('touchstart', (e) => resolve(e.isTrusted), { once: true, passive: true }),
            ),
        ),
        btn(nav, 'Household').tap(),
      ])
      expect(trusted).toBe(true)
    } else await btn(nav, 'Household').click()
    await btn(v, 'Biscuit').click()
    await btn(v.locator('.entityPage'), 'Edit').click()
    await m.getByLabel('Breed', { exact: true }).fill('Border collie')
    await btn(m, 'Save').click()
    await expect(v).toContainText('Border collie')
    if (fromPage) {
      await btn(v, 'Ask about Biscuit').click()
      await expect(question).toHaveValue('')
      await expect(btn(m, 'About Biscuit')).toBeVisible()
      await expect(btn(m, 'Open in Ask')).toHaveCount(0)
    } else {
      await btn(v.locator('.entityBar'), 'Back').click()
      await btn(nav, 'Ask').click()
    }
    if (fromPage) await btn(v, /^Get Ask for this browser/).click()
    else {
      await btn(v, 'Chats').click()
      await btn(m, /Ask uses/).click()
    }
    expect(requests.filter((u) => u.pathname === modelPath)).toHaveLength(0)
    // Observe llama.cpp's own counter without substituting a model or tool result.
    const measurePrefix = process.env.ASK_CHECK_PREFIX === '1' && !useSaved
    if (measurePrefix)
      await p.evaluate(async () => {
        const path = '/ask/runtime.js'
        const { Wllama } = await import(path)
        const original = Wllama.prototype.createChatCompletion
        const metrics: number[] = []
        ;(window as any).askPromptHits = metrics
        Wllama.prototype.createChatCompletion = function (options: any) {
          const next = options.onData
          return original.call(this, {
            ...options,
            onData(chunk: any) {
              if (chunk.timings) metrics.push(chunk.timings.cache_n)
              next(chunk)
            },
          })
        }
      })
    // This suite verifies the standard model even on a touch device.
    const standard = btn(m, 'Standard · 2B')
    if (await standard.isVisible()) await standard.click()
    const download = btn(m, /^Download Ask · 1\.[34] GB$/)
    if (mobile) await download.tap()
    else await download.click()
    const progress = m.getByRole('progressbar'),
      temporary = btn(m, /^Download for this tab · 1\.[34] GB$/)
    await expect(progress.or(temporary)).toBeVisible()
    if (checkResume) {
      // Stop a real stream and measure the committed file. The progress bar
      // counts received bytes, which can be ahead of the file on disk.
      await expect
        .poll(async () => Number(await progress.getAttribute('value')), {
          intervals: [25, 50, 100],
        })
        .toBeGreaterThan(2e6)
      await btn(m, 'Stop download').click()
      await expect(m).toContainText('Download paused')
      await expect(m).toContainText('saved so far')
      const offset = await p.evaluate(async (name) => {
        const root = await navigator.storage.getDirectory()
        const partial = await root.getFileHandle(name)
        return (await partial.getFile()).size
      }, 'homefellow-ask-' + release.sha256)
      expect(offset).toBeGreaterThan(0)
      expect(offset).toBeLessThan(release.bytes)
      await p.reload()
      await p.getByLabel('Layout', { exact: true }).selectOption('phone')
      await btn(nav, 'Ask').click()
      await btn(v, 'Chats').click()
      await btn(m, /Ask uses/).click()
      await expect(m).toContainText('saved so far')
      expect(requests.filter((u) => u.pathname === modelPath)).toHaveLength(1)
      const partial = p.waitForResponse((r) => new URL(r.url()).pathname === modelPath)
      await btn(m, 'Resume download').click()
      const response = await partial
      expect(response.status()).toBe(206)
      const headers = await response.request().allHeaders()
      expect(headers.range).toBe('bytes=' + offset + '-')
      expect(headers['if-range']).toBe('"' + release.sha256 + '"')
      expect(await response.headerValue('etag')).toBe(headers['if-range'])
      expect(await response.headerValue('content-range')).toBe(
        'bytes ' + offset + '-' + (release.bytes - 1) + '/' + release.bytes,
      )
      mark('Resumed verified byte range from ' + offset + ' after reloading')
    }
    const open = btn(m, 'Open Ask')
    await expect(open.or(temporary)).toBeVisible({ timeout: 180000 })
    if (await temporary.isVisible()) {
      await expect(m).toContainText('Not enough space')
      expect(requests.filter((u) => u.pathname === modelPath)).toHaveLength(0)
      mark('Browser quota too small, using tab memory')
      await temporary.click()
      await expect(progress).toBeVisible()
      await expect(open).toBeVisible({ timeout: 225000 })
      await expect(m).toContainText('Ready until you reload or close this tab')
    }
    mark('Download verified')
    if (useSaved) {
      // Reopen a normal download with a different engine on the same origin.
      // No compatibility-specific model copy or cache migration is needed.
      await expect(m).not.toContainText('Ready until you reload')
      await p.addInitScript(() =>
        Object.defineProperty(WebAssembly, 'Suspending', { value: undefined, configurable: true }),
      )
      // A verified file can already be warming up in the original document.
      // Test both sides of the reload that disables JSPI independently.
      const boundary = p
        .waitForRequest((r) => r.isNavigationRequest() && r.frame() === p.mainFrame())
        .then(() => {
          compatFrom = engines.length
        })
      await Promise.all([p.reload(), boundary])
      expect(engines.slice(0, compatFrom)).toContain('HEAD /ask/runtime.wasm')
      expect(engines.slice(0, compatFrom)).not.toContain('GET /ask/compat.wasm')
      await p.getByLabel('Layout', { exact: true }).selectOption('phone')
      await btn(nav, 'Ask').click()
      await expect(v.getByLabel('Question', { exact: true })).toBeVisible()
      await expect(btn(v, /^Get Ask for this browser/)).toHaveCount(0)
      mark('Reopened saved weights with JSPI disabled')
    } else {
      if (forceCompat) expect(engines).toContain('HEAD /ask/compat.wasm')
      await btn(m, 'Open Ask').click()
    }
    if (fromPage) await expect(btn(m, 'About Biscuit')).toBeVisible()
    else await expect(m).toHaveCount(0)
    if (useSaved) {
      // Exercise cancellation in the interval before wllama starts streaming.
      // With the engine GET held, Stop must release the task independently.
      const engine = '**/ask/compat.wasm'
      let resume!: () => void
      const pause = new Promise<void>((resolve) => {
        resume = resolve
      })
      await p.route(engine, async (r) => {
        await pause
        await r.continue().catch(() => {})
      })
      try {
        await question.fill('What is next today?')
        const waiting = p.waitForRequest(
          (r) => r.method() === 'GET' && r.url().endsWith('/ask/compat.wasm'),
          { timeout: 75000 },
        )
        if (mobile) await btn(v, 'Send question').tap()
        else await btn(v, 'Send question').click()
        await waiting
        const stop = btn(v, 'Stop')
        await stop.click()
        await expect(stop).toHaveCount(0, { timeout: 8000 })
        await expect(v.locator('.thread')).toContainText('Stopped.')
        await btn(v, 'More questions').click()
        mark('Stopped during engine startup')
      } finally {
        resume()
        await p.unroute(engine)
      }
    }
    const ask = async (text: string) => {
      await question.fill(text)
      if (fromPage && (await m.isVisible())) await question.press('Enter')
      else if (mobile) await btn(v, 'Send question').tap()
      else await btn(v, 'Send question').click()
      await expect(btn(v, 'Stop')).toBeVisible()
      await expect(btn(v, 'Stop')).toHaveCount(0, { timeout: 930_000 })
      await expect(v.locator('[role=alert]')).toHaveCount(0)
      await expect(v.locator('.thread .answer').last()).not.toContainText('couldn’t finish')
      mark(text)
    }
    if (withSpeech) {
      await btn(v, 'Voice').click()
      await btn(v, 'Get Voice').click()
      for (const label of ['Listen', 'Read aloud']) {
        await btn(m, new RegExp('Download ' + label)).click()
        await expect(btn(m, 'Remove ' + label)).toBeVisible({ timeout: 80000 })
      }
      await btn(m, 'Close').click()
      await btn(v, 'Start recording').click()
      await expect(btn(v, 'Finish recording')).toBeVisible()
      await btn(v, 'Back to chat').click()
      await question.fill('A question for later')
      await btn(v, 'Back to voice').click()
      await expect(v.getByText(/Listening… [34]s/)).toBeVisible({ timeout: 12000 })
      await btn(v, 'Finish recording').click()
      await expect(v.getByLabel('Transcript')).toHaveValue(/what do i need to do/i, { timeout: 15000 })
      await v.getByLabel('Transcript').fill('What breed is Biscuit?')
      await btn(v, 'Send').click()
      await expect(btn(v, 'Stop')).toBeVisible()
      await btn(v, 'Back to chat').click()
      await expect(v.locator('.thread .questionBubble')).toHaveText('What breed is Biscuit?')
      await expect(question).toHaveValue('A question for later')
      await expect(btn(v, 'Back to voice')).toBeVisible()
      await btn(v, 'Back to voice').click()
      await expect(v.locator('.voiceWords .trail')).toContainText('Biscuit', { timeout: 480000 })
      await expect(v.getByText('Speaking…', { exact: true })).toBeVisible({ timeout: 930_000 })
      await expect(v.locator('.voiceWords .prose')).toContainText(/border collie/i)
      await v.locator('.viewport').screenshot({ path: info.outputPath('spoken.png') })
      await btn(v, 'Back to chat').click()
      await expect(btn(v, 'Stop playback')).toBeVisible()
      await btn(v, 'Back to voice').click()
      await expect(btn(v, 'Stop')).toHaveCount(0, { timeout: 100000 })
      await btn(v, 'Back to chat').click()
      await btn(v, 'Read aloud').click()
      await btn(v, 'Stop playback').click()
      await expect(question).toHaveValue('A question for later')
      await question.clear()
      mark('Spoken turn recorded, edited, sent, read and persisted')
    } else await ask(fromPage ? 'What breed is this dog?' : 'What breed is Biscuit?')
    await expect(v.locator('.thread .prose').last()).toContainText(/border collie/i)
    expect(requests.some((u) => u.pathname === '/agent/oi-kit_bg.wasm')).toBe(true)
    if (measurePrefix) {
      expect(requests.filter((r) => r.pathname === '/ask/tools.bin')).toHaveLength(1)
      const hits = await p.evaluate(() => (window as any).askPromptHits)
      mark('Tokens reused on first lookup · ' + hits[0])
      expect(hits[0]).toBe(await expectedToolTokens())
    }
    if (!fromPage) await btn(v, 'Sources').first().click()
    await expect(v.locator('.trail')).toContainText('Biscuit')
    await v.screenshot({ path: info.outputPath('answer.png') })
    if (fromPage) {
      await expect(m.locator('.questionBubble')).toHaveText('About Biscuit: What breed is this dog?')
      await question.fill('Tell me more.')
      await btn(m, 'Open in Ask').click()
      await expect(m).toHaveCount(0)
      await expect(v.locator('.askDesktop .thread .prose').last()).toContainText(/border collie/i)
      await expect(question).toHaveValue('Tell me more.')
      await btn(v, 'About Biscuit').click()
      await expect(question).toHaveValue('Tell me more.')
      await expect(question).toHaveAttribute('placeholder', 'Ask another question')
      await expect(btn(v, 'About Biscuit')).toHaveCount(0)
      await btn(v, 'New chat').click()
      await expect(question).toHaveValue(generalDraft)
      await p.keyboard.press('Meta+n')
      await expect(question).toHaveValue('')
      await btn(nav, 'Today').click()
      await p.keyboard.press('Meta+k')
      await expect(btn(m, 'About The Riveras')).toBeVisible()
      await ask('What breed is Biscuit?')
      await expect(m.locator('.questionBubble')).toHaveText('About The Riveras: What breed is Biscuit?')
      await expect(m.locator('.answer .prose').last()).toContainText(/border collie/i)
      await question.fill('A follow-up from Today')
      await btn(m, 'Open in Ask').click()
      await expect(m).toHaveCount(0)
      await expect(v.locator('.askDesktop .thread .prose').last()).toContainText(/border collie/i)
      await expect(question).toHaveValue('A follow-up from Today')
      await btn(v, 'New chat').click()
      await expect(question).toHaveValue('')
      mark('Today asked about the local household and continued in the same chat')
      await p.getByLabel('Layout', { exact: true }).selectOption('phone')
      mark('Opened the same conversation from the Mac inspector and recovered both drafts')
    } else await btn(v, 'More questions').click()
    if (withSpeech) {
      await btn(v, 'Voice').click()
      await expect(v).toContainText('A pause sends your question.')
      await btn(v, 'Talk to Ask').click()
      await expect(btn(v, 'Send')).toBeVisible()
      await expect(v.locator('.voiceQuestion')).toContainText(/what do i need to do/i, {
        timeout: 30000,
      })
      await expect(v.getByLabel('Transcript', { exact: true })).toHaveCount(0)
      await expect(v.getByText('Speaking…', { exact: true })).toBeVisible({ timeout: 930_000 })
      await expect(v.locator('.voiceWords .prose')).not.toBeEmpty()
      await v.locator('.viewport').screenshot({ path: info.outputPath('conversation.png') })
      if (duplex) {
        await expect(v.getByText('Speak to interrupt.')).toBeVisible()
        await p.evaluate(() => (window as FakeMic).testMic.repeat())
        await expect(btn(v, 'Send')).toBeVisible()
        await btn(v, 'Cancel recording').click()
      } else {
        await expect(v.getByText('Speak to interrupt.')).toHaveCount(0)
        await btn(v, 'Interrupt and ask').click()
        await expect(btn(v, 'Send')).toBeVisible()
      }
      await expect(btn(v, 'Another question')).toBeVisible({ timeout: 12000 })
      const tracks = await p.evaluate(() =>
        (window as FakeMic).testMic.tracks.map((track) => track.readyState),
      )
      expect(tracks).toEqual(['ended', 'ended'])
      await btn(v, 'Back to chat').click()
      await expect(v.locator('.thread .questionBubble')).toHaveCount(1)
      await expect(v.locator('.thread .questionBubble')).toContainText(/what do i need to do/i)
      await btn(v, 'More questions').click()
      mark(
        duplex
          ? 'Spoken interruption and cancellation ended capture'
          : 'Playback interrupted and quiet follow-up released capture',
      )
      await nextRecording(p, ['Hey Homefellow', 'What do I need to do'])
      await btn(v, 'Voice').click()
      await btn(v, 'Voice settings').click()
      await m.getByLabel('Read answers aloud').selectOption('off')
      await btn(m, 'Listen for “Hey Homefellow”').click()
      const pause = btn(v, 'Stop listening')
      await expect(pause).toBeVisible()
      await expect(v.locator('.voiceQuestion')).toContainText(/what do i need to do/i, {
        timeout: 30000,
      })
      await expect(pause).toBeVisible({ timeout: 930000 })
      await expect(v.locator('.thread .questionBubble')).toHaveCount(1)
      await expect(v.locator('.thread .questionBubble')).not.toContainText(/Hey|Homefellow/i)
      await expect(v.locator('.thread .answer .prose')).not.toBeEmpty()
      await pause.click()
      await expect(btn(v, 'Voice')).toBeVisible()
      expect(
        await p.evaluate(() => (window as FakeMic).testMic.tracks.map((t) => t.readyState)),
      ).toEqual(['ended', 'ended', 'ended'])
      await btn(v, 'More questions').click()
      mark('Heard the wake phrase, asked only the question, returned to listening and paused')
    }
    await ask('Add pears to Groceries.')
    const card = v.locator('.proposed').last()
    await expect(card).toContainText(/pears/i)
    if (mobile) {
      await clean(p)
      await p.setViewportSize({ width: 844, height: 390 })
      await expect(btn(card, /^Add item/)).toBeVisible()
      await clean(p)
      await p.setViewportSize({ width: 1440, height: 942 })
      await btn(p, 'Preview controls').click()
      await p.getByLabel('Layout', { exact: true }).selectOption('phone')
      mark('Touch-sized lookup and pending proposal survived resize')
    }
    await btn(p, 'Side by side').click()
    const frame = p.locator('[data-device="2"]')
    await btn(frame.locator('nav'), listsTab).click()
    await expect(frame).not.toContainText(/pears/i)
    await btn(card, /^Add item/).click()
    await expect(frame).toContainText(/pears/i)
    await expect(card).toContainText('Saved')
    await btn(v, 'More questions').click()
    await ask('Add lemons to Groceries.')
    await expect(card).toContainText(/lemons/i)
    await btn(card, 'Discard').click()
    await expect(card).toContainText('Discarded')
    await expect(frame).not.toContainText(/lemons/i)
    await btn(p, 'Side by side').click()
    const macStop = process.env.ASK_MAC_STOP === '1'
    if (macStop) await p.getByLabel('Layout', { exact: true }).selectOption('mac')
    await question.fill('What else is coming up?')
    await btn(v, 'Send question').click()
    if (macStop) {
      await expect(btn(v, 'Stop')).toBeVisible()
      await question.press('Meta+.')
    } else await btn(v, 'Stop').click()
    await expect(v.locator('.thread')).toContainText('Stopped.', { timeout: 35000 })
    if (macStop) await p.getByLabel('Layout', { exact: true }).selectOption('phone')
    await device(p, 1)
    await btn(nav, 'Ask').click()
    await btn(v, 'Chats').click()
    await expect(m).toContainText('No chats yet.')
    await p.reload()
    await p.getByLabel('Layout', { exact: true }).selectOption('phone')
    await btn(nav, 'Ask').click()
    await btn(v, 'Chats').click()
    await btn(m, /^Add pears to Groceries/).click()
    await expect(card).toContainText('Saved')
    await btn(card, 'Undo').click()
    await expect(card).toContainText('Undone')
    await p.getByLabel('Layout', { exact: true }).selectOption('mac')
    const notice = v.locator('.toast')
    await expect(notice).toContainText('Undone')
    const fieldBox = await question.boundingBox()
    const noticeBox = await notice.boundingBox()
    expect(fieldBox!.y + fieldBox!.height).toBeLessThanOrEqual(noticeBox!.y)
    const history = v.locator('.chatHistory')
    const filter = v.getByRole('searchbox', { name: 'Search chats' })
    await expect(history).toContainText('Biscuit')
    await question.focus()
    await p.keyboard.press('Meta+f')
    await expect(filter).toBeFocused()
    await filter.fill('breed')
    await expect(history).not.toContainText('pears')
    await expect(history.locator('.chatWhen .face').first()).toBeVisible()
    await btn(history, fromPage ? /^About Biscuit: What breed/ : /^What breed is Biscuit/).click()
    await expect(v.locator('.thread .prose').last()).toContainText(/border collie/i)

    if (fromPage) {
      await btn(v, 'Ask again').click()
      await expect(question).toHaveValue('About Biscuit: What breed is this dog?')
      await expect(btn(v, 'About Biscuit')).toHaveCount(0)
    }
    await v.screenshot({ path: info.outputPath('mac-lookup.png') })
    await filter.fill('lemons')
    const rejected = btn(history, /^Add lemons to Groceries/)
    await rejected.press('Delete')
    await btn(m, 'Close').click()
    await expect(rejected).toBeVisible()
    await rejected.click({ button: 'right' })
    await btn(m, 'Delete').click()
    await expect(history).toContainText('No matching chats')
    await device(p, 2)
    await btn(nav, listsTab).click()
    await expect(v).not.toContainText(/pears|lemons/i)
    expect(requests.filter((u) => u.pathname === modelPath)).toHaveLength(checkResume ? 2 : 1)
    expect(requests.filter((u) => u.search)).toHaveLength(0)
    mark('Engines used: ' + engines.join(', '))
    if (forceCompat) {
      const compat = engines.slice(compatFrom)
      expect(compat).toContain('GET /ask/compat.wasm')
      expect(compat.filter((e) => e.startsWith('GET ')).every((e) => e.endsWith('/compat.wasm'))).toBe(
        true,
      )
    }
    expect([...new Set(requests.map((url) => url.origin))]).toEqual([new URL(p.url()).origin])
    await clean(p)
  })
}
