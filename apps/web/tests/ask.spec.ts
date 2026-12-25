import { watchTurn } from '../ui/ask/turn'
import {
  test,
  opfsTest,
  expect,
  view,
  start,
  btn,
  scene,
  dialog,
  device,
  clean,
  withoutRelaxedSIMD,
} from './helpers'
import type { Locator, Page } from '@playwright/test'

test('Ask is optional, drafts are personal, and a Home page supplies the topic', async ({ page: p }) => {
  const weights: string[] = []
  p.on('request', (r) => {
    if (r.url().match(/gguf|ask-prefix|runtime.wasm|compat.wasm/)) weights.push(r.url())
  })
  await p.route('**/ask/available.json', (r) => r.fulfill({ json: { available: false } }))
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v),
    nav = v.locator('nav')
  await btn(nav, 'Ask').click()
  const question = v.getByRole('textbox', { name: 'Question' })
  await question.fill('Who’s Biscuit’s vet?')
  await expect(question).toHaveValue('Who’s Biscuit’s vet?')
  await btn(v, 'Set up Ask').click()
  await expect(m).toContainText('no model file available')
  await m.getByLabel('When Ask suggests a change').selectOption('auto_add')
  await expect(m).toContainText('Calendar events, edits and removals always need your approval.')
  await btn(m, 'How Ask works').click()
  await expect(m).toContainText('eight lookup tools')
  await btn(m, 'Close').click()
  await btn(m, 'Close').click()
  await btn(nav, 'Today').click()
  await btn(nav, 'Ask').click()
  await expect(question).toHaveValue('Who’s Biscuit’s vet?')
  await btn(v, 'Chats').click()
  await expect(m).toContainText('No chats yet.')
  await btn(m, 'Close').click()
  await device(p, 1)
  await btn(nav, 'Ask').click()
  await expect(question).toHaveValue('')
  await btn(v, 'About local Ask').click()
  await expect(m.getByLabel('When Ask suggests a change')).toHaveValue('confirm_all')
  await btn(m, 'Close').click()
  await btn(nav, 'Household').click()
  await btn(v, 'Biscuit').click()
  await btn(v, 'Ask about Biscuit').click()
  await expect(m.getByPlaceholder('Ask about Biscuit')).toBeVisible()
  await btn(m, 'Any upcoming events or to-dos?').click()
  await expect(m.getByRole('textbox')).toHaveValue('Any upcoming events or to-dos?')
  await device(p, 2)
  await expect(btn(nav, 'Ask')).toHaveCount(0)
  await expect(p.getByLabel('Screen', { exact: true }).locator('option[value=ask]')).toHaveCount(0)
  await device(p, 0)
  await expect(question).toHaveValue('Who’s Biscuit’s vet?')
  await btn(v, 'Set up Ask').click()
  await expect(m.getByLabel('When Ask suggests a change')).toHaveValue('auto_add')
  expect(weights).toEqual([])
  await clean(p)
})

async function fakeDownload(p: Page) {
  await p.route('**/ask/available.json', (r) => r.fulfill({ json: { available: true } }))
  // Model bytes only. Do not simulate a question, an answer or an inference runtime.
  await p.addInitScript(() => {
    const link = Object.assign(new EventTarget(), {
      type: 'cellular',
      saveData: false,
      metered: false,
      effectiveType: '4g',
    })
    Object.defineProperty(navigator, 'connection', { value: link })
    const probe = ((window as any).probe = {
      ranges: [] as string[],
      tags: [] as string[],
      invalid: false,
      quota: 2e9,
    })
    // The WebKit test profile has a 1 GiB quota. Exercise real OPFS writes
    // of a few MiB while simulating space for the full published model.
    Object.defineProperty(Object.getPrototypeOf(navigator.storage), 'estimate', {
      value: async () => ({ usage: 0, quota: probe.quota }),
    })
    const fetchReal = window.fetch
    window.fetch = async (url, init) => {
      if (!String(url).endsWith('.gguf')) return fetchReal(url, init)
      const headers = new Headers(init?.headers)
      const range = headers.get('Range') || ''
      probe.ranges.push(range)
      probe.tags.push(headers.get('If-Range') || '')
      const offset = Number(range.slice(6, -1))
      const stream = new ReadableStream({
        start(c) {
          const timer = setInterval(() => {
            try {
              c.enqueue(new Uint8Array(512 * 1024))
            } catch {
              clearInterval(timer)
            }
          }, 40)
          init?.signal?.addEventListener('abort', () => {
            clearInterval(timer)
            try {
              c.error(new DOMException('Stop', 'AbortError'))
            } catch {}
          })
        },
      })
      return new Response(stream, {
        status: range ? 206 : 200,
        headers: {
          ETag: probe.invalid ? '"changed"' : '"fixture-one"',
          'Content-Range': 'bytes ' + offset + '-1285207935/1285207936',
        },
      })
    }
  })
}
async function network(p: Page, type: string, saveData = false, metered = false) {
  await p.evaluate(
    (link) => {
      const conn = Object.assign((navigator as any).connection, link)
      conn.dispatchEvent(new Event('change'))
    },
    { type, saveData, metered },
  )
}
const ranges = (p: Page) => p.evaluate(() => (window as any).probe.ranges as string[])
test('Cellular, Data Saver, metering and unknown networks do not auto-download', async ({ page: p }) => {
  await fakeDownload(p)
  await start(p, 'phone')
  await scene(p, 'askModel')
  const m = dialog(view(p)),
    download = btn(m, /^Download Ask · 1\.[34] GB$/)
  await expect(download).toBeDisabled()
  if (await m.getByRole('switch', { name: /Download on Wi-Fi/ }).count())
    await m.getByRole('switch', { name: /Download on Wi-Fi/ }).click()
  await network(p, 'wifi', true)
  await expect(download).toBeDisabled()
  await network(p, 'wifi', false, true)
  await expect(download).toBeDisabled()
  await network(p, 'unknown')
  await expect(download).toBeEnabled()
  await network(p, 'ethernet')
  await expect(download).toBeEnabled()
  expect(await ranges(p)).toEqual([])
  if (await m.getByRole('switch', { name: /Download on Wi-Fi/ }).count())
    await m.getByRole('switch', { name: /Download on Wi-Fi/ }).click()
  await network(p, 'wifi')
  await expect(download).toBeEnabled()
  expect(await ranges(p)).toEqual([])
  await clean(p)
})
opfsTest(
  'Wi-Fi change pauses the stream, cancel saves a checkpoint, If-Range controls resuming and rejects changed files',
  async ({ page: p }) => {
    await fakeDownload(p)
    await start(p, 'phone')
    await scene(p, 'askModel')
    const m = dialog(view(p)),
      bar = m.getByRole('progressbar')
    await m.getByRole('switch', { name: /Download on Wi-Fi/ }).click()
    await network(p, 'wifi')
    await expect(bar).toBeVisible()
    await expect.poll(async () => Number(await bar.getAttribute('value'))).toBeGreaterThan(2e6)
    await network(p, 'wifi', true)
    await expect(bar).toHaveCount(0)
    await expect(m).toContainText('saved so far')
    await expect(btn(m, 'Resume download')).toBeDisabled()
    await network(p, 'wifi')
    await expect.poll(() => ranges(p)).toHaveLength(2)
    const offset = Number((await ranges(p))[1].slice(6, -1))
    expect(offset).toBeGreaterThan(0)
    await expect.poll(async () => Number(await bar.getAttribute('value'))).toBeGreaterThan(offset + 1e6)
    await btn(m, 'Stop download').click()
    await expect(m).toContainText('Download paused')
    await p.reload()
    await scene(p, 'askModel')
    await network(p, 'wifi')
    await expect(btn(m, 'Resume download')).toBeEnabled()
    expect(await ranges(p)).toEqual([])
    await p.evaluate(() => {
      ;(window as any).probe.invalid = true
    })
    await btn(m, 'Resume download').click()
    await expect(m).toContainText('Invalid partial response')
    const startAt = Number((await ranges(p))[0].slice(6, -1))
    expect(startAt).toBeGreaterThan(offset)
    expect(await p.evaluate(() => (window as any).probe.tags[0])).toBe('"fixture-one"')
    await expect(btn(m, /^Download Ask · 1\.[34] GB$/)).toBeEnabled()
    await clean(p)
  },
)

opfsTest('Insufficient local space stops Ask before a model request', async ({ page: p }) => {
  await fakeDownload(p)
  await start(p, 'phone')
  await scene(p, 'askModel')
  const m = dialog(view(p))
  await p.evaluate(() => {
    ;(window as any).probe.quota = 1e8
  })
  await network(p, 'wifi')
  await btn(m, /^Download Ask · 1\.[34] GB$/).click()
  await expect(m).toContainText('Not enough space')
  expect(await ranges(p)).toEqual([])
  const temporary = btn(m, /^Download for this tab · 1\.[34] GB$/)
  await expect(temporary).toBeEnabled()
  await expect(m).toContainText('reload or close the tab')
  await network(p, 'cellular')
  await expect(temporary).toBeDisabled()
  await network(p, 'wifi', true)
  await expect(temporary).toBeDisabled()
  await network(p, 'wifi', false, true)
  await expect(temporary).toBeDisabled()
  await network(p, 'wifi')
  await expect(temporary).toBeEnabled()
  expect(await ranges(p)).toEqual([])
  await temporary.click()
  const progress = m.getByRole('progressbar')
  await expect.poll(async () => Number(await progress.getAttribute('value'))).toBeGreaterThan(1e6)
  await network(p, 'wifi', true)
  await expect(progress).toHaveCount(0)
  await expect(m).toContainText('Download paused')
  await expect(btn(m, 'Resume download')).toHaveCount(0)
  await expect(btn(m, /^Download Ask · 1\.[34] GB$/)).toBeDisabled()
  expect(await ranges(p)).toEqual([''])
  await clean(p)
})

test('Mac Ask waits for a first chat, keeps topic drafts separate and uses Return to send', async ({
  page: p,
}) => {
  await p.route('**/ask/available.json', (r) => r.fulfill({ json: { available: false } }))
  await start(p, 'mac', 1520, 920)
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Ask').click()
  await expect(v.locator('.chats')).toHaveCount(0)
  await expect(btn(v, 'Voice')).toBeVisible()
  await expect(btn(v, 'Set up Ask')).toBeDisabled()
  const q = v.getByRole('textbox', { name: 'Question' })
  await q.fill('What is on the calendar?')
  await q.press('Shift+Enter')
  await expect(q).toHaveValue('What is on the calendar?\n')
  await q.press('Enter')
  await expect(m).toContainText('no model file available')
  await btn(m, 'Close').click()
  await btn(v.locator('nav'), 'Household').click()
  await btn(v, 'Biscuit').click()
  await btn(v, 'Ask about Biscuit').click()
  await expect(q).toHaveValue('')
  await q.fill('When was the last vet visit?')
  await btn(m, 'Close').click()
  await btn(v.locator('nav'), 'Ask').click()
  await expect(q).toHaveValue('What is on the calendar?\n')
  await expect(btn(v, 'About Biscuit')).toHaveCount(0)
  await p.keyboard.press('Meta+n')
  await expect(q).toHaveValue('')
  await p.getByLabel('Layout', { exact: true }).selectOption('tablet')
  await expect(btn(v, 'Chats')).toBeVisible()
  await btn(p, 'Rotate').click()
  await expect(v.locator('.chats')).toContainText('No chats yet.')
  await expect(btn(v, 'New chat')).toHaveCount(1)
  await q.fill('What needs doing this week?')
  await btn(v, 'New chat').first().click()
  await expect(q).toHaveValue('')
  await clean(p)
})

for (const [layout, width, height] of [
  ['phone', 375, 667],
  ['tablet', 1210, 834],
  ['mac', 900, 640],
  ['mac', 1520, 920],
] as const) {
  test(`${layout} ${width} can remove a page topic without losing either draft`, async ({ page }) => {
    const engines: string[] = []
    page.on('request', (r) => {
      if (/\/ask\/.*\.(gguf|wasm)$/.test(r.url())) engines.push(r.url())
    })
    await page.route('**/ask/available.json', (r) => r.fulfill({ json: { available: false } }))
    await start(page, layout, width, height)
    const v = view(page),
      m = dialog(v),
      topic = btn(m, 'About Biscuit'),
      question = v.getByRole('textbox', { name: 'Question' })
    await btn(v.locator('nav'), 'Ask').click()
    await question.fill('What is on the calendar?')
    await btn(v.locator('nav'), 'Household').click()
    await btn(v, 'Biscuit').click()
    await btn(v, 'Ask about Biscuit').click()
    await expect(btn(m, 'Open in Ask')).toHaveCount(0)
    await expect(topic).toBeInViewport({ ratio: 0.99 })
    await expect(question).toHaveValue('')
    await expect(question).toHaveAttribute('placeholder', 'Ask about Biscuit')
    const input = await question.boundingBox()
    const panel = await m.boundingBox()
    expect(input!.y).toBeGreaterThan(panel!.y + panel!.height * 0.65)
    await expect(m.getByRole('heading', { name: 'Ask about Biscuit' })).toBeVisible()
    await expect(m).toContainText('Look up a detail or describe a change in your own words.')
    await btn(m, 'Any upcoming events or to-dos?').click()
    await expect(question).toHaveValue('Any upcoming events or to-dos?')
    await question.fill('When was the last visit?')
    await topic.click()
    await expect(topic).toHaveCount(0)
    await expect(question).toHaveValue('When was the last visit?')
    await expect(question).toHaveAttribute('placeholder', /^Ask about your home/)
    await expect(btn(m, 'What needs doing this week?')).toBeVisible()
    await expect(question).toBeFocused()
    if (layout === 'mac') {
      await question.press('Shift+Enter')
      await expect(question).toHaveValue('When was the last visit?\n')
      await question.press('Enter')
    } else await btn(m, 'Set up Ask').click()
    await expect(m).toContainText('no model file available')
    await btn(m, 'Close').click()
    await expect(topic).toHaveCount(0)
    await btn(m, 'Close').click()
    if (layout === 'phone') await btn(v.locator('.entityBar'), 'Back').click()
    await btn(v.locator('nav'), 'Ask').click()
    await expect(question).toHaveValue('What is on the calendar?')
    await btn(v.locator('nav'), 'Household').click()
    if (layout === 'phone') await btn(v, 'Biscuit').click()
    await btn(v, 'Ask about Biscuit').click()
    await expect(question).toHaveValue(/^When was the last visit\?/)
    await expect(topic).toHaveCount(0)
    expect(engines).toEqual([])
    await clean(page)
  })
}

opfsTest(
  'With JSPI disabled the local compatibility engine is checked before downloading any model bytes',
  async ({ page: p }) => {
    await fakeDownload(p)
    await p.addInitScript(() =>
      Object.defineProperty(WebAssembly, 'Suspending', { value: undefined, configurable: true }),
    )
    const requests: string[] = []
    p.on('request', (request) => {
      if (request.url().endsWith('.wasm'))
        requests.push(request.method() + ' ' + new URL(request.url()).pathname)
    })
    await p.route('**/ask/compat.wasm', (route) =>
      route.fulfill({ contentType: 'text/plain', body: 'Missing engine' }),
    )
    await start(p, 'phone')
    await scene(p, 'askModel')
    const m = dialog(view(p))
    await network(p, 'wifi')
    const download = btn(m, /^Download Ask · 1\.[34] GB$/)
    await download.click()
    await expect(m).toContainText('local Ask compatibility engine')
    expect(requests).toContain('HEAD /ask/compat.wasm')
    expect(requests.some((r) => r.endsWith('runtime.wasm'))).toBe(false)
    expect(await ranges(p)).toEqual([])
    await p.unroute('**/ask/compat.wasm')
    await download.click()
    await expect.poll(() => ranges(p)).toHaveLength(1)
    await btn(m, 'Stop download').click()
    await expect(m.getByRole('progressbar')).toHaveCount(0)
    await clean(p)
  },
)

opfsTest(
  'An unsupported inference runtime explains the feature requirement before fetching weights',
  async ({ page: p }) => {
    await fakeDownload(p)
    await start(p, 'phone')
    await scene(p, 'askModel')
    await network(p, 'wifi')
    const m = dialog(view(p))
    await p.evaluate(() => {
      WebAssembly.validate = () => false
    })
    await btn(m, /^Download Ask · 1\.[34] GB$/).click()
    await expect(m).toContainText('WebAssembly SIMD and exception handling')
    expect(await ranges(p)).toHaveLength(0)
    await btn(m, 'Close').click()
    await btn(view(p).locator('nav'), 'Today').click()
    await expect(view(p).getByText('Dentist').first()).toBeVisible()
    await clean(p)
  },
)

test('A slow answer keeps its turn while advancing, a stalled turn stops, and a finished turn releases both timers', () => {
  let now = 0,
    id = 0
  const timers = new Map<number, { when: number; run: () => void }>()
  const clock = {
    setTimeout(run: () => void, ms: number) {
      timers.set(++id, { when: now + ms, run })
      return id
    },
    clearTimeout(n: number) {
      timers.delete(n)
    },
    advance(minutes: number) {
      now += minutes * 60_000
      for (const [n, { when, run }] of timers) {
        if (when <= now) {
          timers.delete(n)
          run()
        }
      }
    },
  }
  for (const kind of ['idle', 'timeout', 'finish']) {
    const c = new AbortController()
    const w = watchTurn(c, clock)
    clock.advance(5)
    w.progress()
    clock.advance(5)
    expect(c.signal.aborted).toBe(false)
    if (kind === 'idle') clock.advance(1)
    if (kind === 'timeout') {
      w.progress()
      clock.advance(5)
    }
    w.stop()
    clock.advance(16)
    expect(c.signal.reason).toBe(kind === 'finish' ? undefined : kind)
    expect(timers.size).toBe(0)
  }
})

opfsTest(
  'Relaxed SIMD unavailable with JSPI present also selects the local engine',
  async ({ page: p }) => {
    await fakeDownload(p)
    await start(p, 'phone')
    await scene(p, 'askModel')
    await network(p, 'wifi')
    const m = dialog(view(p))
    await p.evaluate(() => {
      if (!('Suspending' in WebAssembly))
        Object.defineProperty(WebAssembly, 'Suspending', { value: class {}, configurable: true })
    })
    await p.evaluate(withoutRelaxedSIMD)
    const head = p.waitForRequest((r) => r.method() === 'HEAD' && r.url().endsWith('/ask/compat.wasm'))
    await btn(m, /^Download Ask · 1\.[34] GB$/).click()
    await head
    await expect.poll(() => ranges(p)).toHaveLength(1)
    await btn(m, 'Stop download').click()
    await expect(m.getByRole('progressbar')).toHaveCount(0)
    await clean(p)
  },
)

async function openQuestionSetup(v: Locator) {
  await btn(v.locator('nav'), 'Ask').click()
  // On a phone the empty composer shows Voice in place of the submit button.
  const field = v.getByRole('textbox', { name: 'Question', exact: true })
  await field.click()
  await expect(field).toBeFocused()
  await field.pressSequentially('Who’s Biscuit’s vet?')
  await expect(field).toHaveValue('Who’s Biscuit’s vet?')
  await btn(v, 'Set up Ask').click()
  return field
}

opfsTest(
  'Cancel question keeps the transfer separate. Stop download leaves the draft and a checkpoint.',
  async ({ page: p }) => {
    await fakeDownload(p)
    await start(p, 'phone')
    const v = view(p)
    await network(p, 'wifi')
    await openQuestionSetup(v)
    await btn(v, /Download & ask/).click()
    await expect(v.getByRole('progressbar')).toBeVisible()
    await expect
      .poll(async () => Number(await v.getByRole('progressbar').getAttribute('value')))
      .toBeGreaterThan(2e6)
    await btn(v, 'Cancel question').click()
    await expect(v.getByRole('progressbar')).toBeVisible()
    await btn(v, 'Send when ready').click()
    await expect(btn(v, 'Cancel question')).toBeVisible()
    await btn(v, 'Stop download').click()
    await expect(btn(v, /Resume & ask/)).toBeEnabled()
    await expect(v.getByLabel('Question', { exact: true })).toHaveValue('Who’s Biscuit’s vet?')
    await expect(v.locator('.questionBubble')).toHaveCount(0)
    await expect(v.locator('nav [data-activity]')).toHaveCount(0)
    expect(await ranges(p)).toHaveLength(1)
    await clean(p)
  },
)

test('Returning to Welcome cancels sending a pending question even when the public weights continue downloading', async ({
  page: p,
}) => {
  await fakeDownload(p)
  await start(p, 'phone')
  await network(p, 'wifi')
  const v = view(p)
  await openQuestionSetup(v)
  await btn(v, /Download & ask/).click()
  await expect(btn(v, 'Cancel question')).toBeVisible()
  await p.getByLabel('Household', { exact: true }).selectOption('welcome')
  await btn(p, 'Explore the Riveras').click()
  await btn(p, 'Skip intro').click()
  await btn(v.locator('nav'), 'Ask').click()
  await expect(v.getByLabel('Question', { exact: true })).toHaveValue('')
  await expect(v.locator('nav [data-activity]')).toHaveCount(0)
  await btn(v, 'Stop download').click()
  await expect(v.getByRole('progressbar')).toHaveCount(0)
  await expect(v).not.toContainText('Another device is using Ask')
  await clean(p)
})

opfsTest(
  'Use mobile data starts one transfer. Sending is separate and stopping keeps the question',
  async ({ page: p }, info) => {
    await fakeDownload(p)
    await start(p, 'phone', 320, 568)
    const v = view(p)
    const field = await openQuestionSetup(v)
    const once = btn(v, 'Use mobile data')
    await expect(btn(v, /Download & ask/)).toBeDisabled()
    await expect(once).toHaveAccessibleDescription(/Ask once \(1\.[34] GB\).*draft/)
    await once.scrollIntoViewIfNeeded()
    await expect(once).toBeInViewport()
    await v.screenshot({ path: info.outputPath('mobile.png') })
    expect(await ranges(p)).toEqual([])
    await once.click()
    await expect(btn(v, 'Send when ready')).toBeVisible()
    await expect(v.locator('.questionBubble')).toHaveCount(0)
    await expect
      .poll(async () => Number(await v.getByRole('progressbar').getAttribute('value')))
      .toBeGreaterThan(2e6)
    await btn(v, 'Send when ready').click()
    await expect(btn(v, 'Cancel question')).toBeVisible()
    await btn(v, 'Stop download').click()
    const resume = btn(v, /Resume & ask/)
    await expect(resume).toBeDisabled()
    await expect(field).toHaveValue('Who’s Biscuit’s vet?')
    await expect(v.locator('.questionBubble')).toHaveCount(0)
    await expect(once).toBeEnabled()
    expect(await ranges(p)).toHaveLength(1)
    await once.click()
    await expect.poll(() => ranges(p)).toHaveLength(2)
    expect((await ranges(p))[1]).toMatch(/^bytes=[1-9]\d+-$/)
    await network(p, 'none')
    await expect(v).toContainText('The connection changed')
    await expect(once).toHaveCount(0)
    await expect(resume).toBeDisabled()
    await network(p, 'wifi')
    await expect(resume).toBeEnabled()
    await expect(once).toHaveCount(0)
    await network(p, 'cellular')
    await expect(resume).toBeDisabled()
    expect(await ranges(p)).toHaveLength(2)
    await clean(p)
  },
)

opfsTest(
  'Ask settings limit a Data Saver exception to one network and forget mobile consent after cancel',
  async ({ page: p }, info) => {
    await fakeDownload(p)
    await start(p, 'tablet', 960, 1180)
    const v = view(p),
      m = dialog(v)
    async function settings() {
      await btn(v.locator('nav'), 'Ask').click()
      if (!(await btn(v, /Ask uses/).isVisible())) await btn(v, 'Chats').click()
      await btn(v, /Ask uses/).click()
    }
    await settings()
    const cellular = btn(m, 'Download now on mobile data')
    const limited = btn(m, 'Download once on this connection')
    await expect(cellular).toBeEnabled()
    await network(p, 'wifi', true)
    await expect(cellular).toHaveCount(0)
    await expect(limited).toBeEnabled()
    await limited.scrollIntoViewIfNeeded()
    await v.screenshot({ path: info.outputPath('saver.png') })
    expect(await ranges(p)).toEqual([])
    await limited.click()
    await expect.poll(() => ranges(p)).toHaveLength(1)
    await network(p, 'cellular')
    await expect(m).toContainText('The connection changed')
    await expect(limited).toHaveCount(0)
    await expect(btn(m, /^(Download Ask|Resume download)/)).toBeDisabled()
    await cellular.click()
    await expect.poll(() => ranges(p)).toHaveLength(2)
    await btn(m, 'Stop download').click()
    await expect(cellular).toBeEnabled()
    await expect(btn(m, /^(Download Ask|Resume download)/)).toBeDisabled()
    await p.reload()
    await settings()
    await expect(cellular).toBeEnabled()
    expect(await ranges(p)).toEqual([])
    await clean(p)
  },
)

opfsTest('Mac waits for a connection without offering a mobile transfer', async ({ page: p }) => {
  await fakeDownload(p)
  await start(p, 'mac')
  await scene(p, 'askModel')
  const v = view(p),
    m = dialog(v)
  await expect(btn(m, /^Download Ask ·/)).toBeDisabled()
  await expect(btn(m, /mobile data|once on this connection/)).toHaveCount(0)
  await m.getByRole('switch', { name: /Download on Wi-Fi/ }).click()
  await btn(m, 'Close').click()
  await btn(v.locator('nav'), 'Ask').click()
  await expect(btn(v, /Waiting for a connection/)).toBeVisible()
  await expect(btn(v, /mobile data/)).toHaveCount(0)
  expect(await ranges(p)).toEqual([])
  await clean(p)
})
