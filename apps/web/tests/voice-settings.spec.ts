import { speechIndex } from './synthetic'
import {
  test,
  opfsTest,
  expect,
  start,
  view,
  btn,
  dialog,
  clean,
  openScenario,
  listsTab,
} from './helpers'
import type { Page } from '@playwright/test'

opfsTest(
  'Voice downloads from an older build stay removable without starting the runtime or touching unrelated files',
  async ({ page: p }) => {
    const transfers: string[] = []
    p.on('request', (r) => {
      if (r.url().match(/voice\/.+\.(bin|js)$|gguf/)) transfers.push(r.url())
    })
    await p.route('**/voice/available.json', (r) => r.fulfill({ json: { packs: [] } }))
    await start(p, 'mac')
    await p.evaluate(async () => {
      const dir = await navigator.storage.getDirectory()
      for (const name of ['homefellow-speech-listen', 'homefellow-speech-speak', 'keep-this-file']) {
        const f = await dir.getFileHandle(name, { create: true })
        const w = await f.createWritable()
        await w.write('earlier installation')
        await w.close()
      }
    })
    const files = () =>
      p.evaluate(async () => {
        const dir = await navigator.storage.getDirectory()
        return Promise.all(
          ['homefellow-speech-listen', 'homefellow-speech-speak', 'keep-this-file'].map((n) =>
            dir.getFileHandle(n).then(
              () => true,
              () => false,
            ),
          ),
        )
      })
    const v = view(p),
      m = dialog(v)
    await btn(v.locator('nav'), 'Ask').click()
    await btn(v, 'Voice').click()
    await expect(v).toContainText('speech is unavailable')
    await btn(v, 'Voice settings').click()
    await expect(m).toContainText('earlier build')
    await btn(m, 'Remove voice downloads').click()
    await btn(m, 'Close').click()
    expect(await files()).toEqual([true, true, true])
    await btn(m, 'Remove voice downloads').click()
    await btn(m, 'Remove').click()
    await expect.poll(files).toEqual([false, false, true])
    await expect(m).not.toContainText('earlier build')
    await expect(btn(m, /^Download/)).toHaveCount(0)
    expect(transfers).toHaveLength(0)
    await clean(p)
  },
)

async function holdDownloads(p: Page) {
  const requests: string[] = []
  const parts = ['listen', 'speak'].map((kind, i) => ({
    kind,
    id: 'pack' + i,
    sha256: '0'.repeat(64),
    bytes: 51000000 + i * 20000000,
    index: speechIndex(kind, 51000000 + i * 20000000),
    notice: 'Example',
  }))
  await p.route('**/voice/available.json', (r) => r.fulfill({ json: { packs: parts } }))
  await p.route('**/ask/available.json', (r) => r.fulfill({ json: { available: true, compact: false } }))
  let release!: () => void
  const gate = new Promise<void>((r) => {
    release = r
  })
  await p.route(/\/voice\/(listen|speak)\.bin$|\.gguf$/, async (r) => {
    requests.push(new URL(r.request().url()).pathname)
    await gate
    await r.fulfill({ body: 'wrong' })
  })
  return { requests, release }
}

test('Voice pack requests are opt-in. A person can cancel both speech components and the Ask file together', async ({
  page: p,
}) => {
  const { requests, release } = await holdDownloads(p)
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Ask').click()
  await btn(v, 'Voice').click()
  await btn(v, 'Get Voice').click()
  const both = btn(m, /^Download Homefellow Ask 2B and Voice/)
  await expect(both).toBeEnabled()
  await expect(btn(m, 'Download voice pack · 122 MB')).toBeVisible()
  expect(requests).toEqual([])
  try {
    await both.click()
    await expect.poll(() => requests.length).toBe(3)
    await expect(m).toContainText('Getting Ask ready')
    await btn(m, 'Stop all downloads').click()
    await expect(m.getByText('Download stopped.', { exact: true })).toHaveCount(2)
    await expect(m).toContainText('Download paused.')
    await expect(both).toBeEnabled()
    expect(requests).toContain('/voice/listen.bin')
    expect(requests).toContain('/voice/speak.bin')
    expect(requests.some((x) => x.endsWith('.gguf'))).toBeTruthy()
    await clean(p)
  } finally {
    release()
  }
})

test('One mobile data choice gets Voice alone and cannot be made on a shared screen', async ({
  page: p,
}, info) => {
  const { requests, release } = await holdDownloads(p)
  await p.addInitScript(() =>
    Object.defineProperty(navigator, 'connection', {
      value: Object.assign(new EventTarget(), { type: 'cellular' }),
    }),
  )
  try {
    await p.setViewportSize({ width: 800, height: 1280 })
    await openScenario(p, '/?layout=frame&scene=today&fit=1&text=largest')
    const v = view(p),
      m = dialog(v)
    const mobile = btn(m, 'Download now on mobile data')
    await btn(v.locator('nav'), listsTab).click()
    await btn(v, 'Say it with voice entry').click()
    await btn(m, 'Voice settings').click()
    await expect(btn(m, /Download Listen/)).toBeDisabled()
    await expect(mobile).toHaveCount(0)
    await expect(btn(m, /Download voice pack/)).toHaveCount(0)
    await clean(p)
    await p.setViewportSize({ width: 375, height: 680 })
    await openScenario(p, '/?layout=phone&scene=ask&fit=1&text=largest')
    await btn(v, 'Voice').click()
    await btn(v, 'Get Voice').click()
    await expect(btn(m, /Download voice pack/)).toBeDisabled()
    await expect(btn(m, /^Download Homefellow Ask 2B and Voice/)).toBeDisabled()
    await expect(mobile).toHaveAccessibleDescription(/voice pack once \(122 MB\)/)
    await mobile.scrollIntoViewIfNeeded()
    await v.screenshot({ path: info.outputPath('voice.png') })
    await clean(p)
    expect(requests).toEqual([])
    await mobile.click()
    await expect.poll(() => requests.length).toBe(2)
    await btn(m, 'Stop all downloads').click()
    await expect(m.getByText('Download stopped.', { exact: true })).toHaveCount(2)
    await expect(btn(m, /Download voice pack/)).toBeDisabled()
    await expect(mobile).toBeEnabled()
    expect([...requests].sort()).toEqual(['/voice/listen.bin', '/voice/speak.bin'])
    await clean(p)
  } finally {
    release()
  }
})

opfsTest(
  'A failed Listen replacement preserves the previous installation for an older client',
  async ({ page: p }) => {
    const name = 'homefellow-speech-listen'
    const old = 'earlier installation'
    const data = Buffer.from('unverified replacement')
    const pack = {
      kind: 'listen',
      id: 'test',
      bytes: data.length,
      index: speechIndex('listen', data.length),
      sha256: '0'.repeat(64),
      notice: 'Synthetic test metadata',
    }
    await p.route('**/voice/available.json', (r) => r.fulfill({ json: { packs: [pack] } }))
    await p.route('**/voice/listen.bin', (r) => r.fulfill({ body: data }))
    await p.route('**/voice/digest.js', (r) =>
      r.fulfill({
        contentType: 'text/javascript',
        body: "self.onmessage=()=>postMessage({digest:'broken'})",
      }),
    )
    await start(p, 'mac')
    await p.evaluate(
      async ({ name, old }) => {
        const file = await (await navigator.storage.getDirectory()).getFileHandle(name, { create: true })
        const writer = await file.createWritable()
        await writer.write(old)
        await writer.close()
      },
      { name, old },
    )
    const v = view(p),
      m = dialog(v)
    await btn(v.locator('nav'), 'Ask').click()
    await btn(v, 'Voice').click()
    await btn(v, 'Get Voice').click()
    await expect(m).toContainText('A different or incomplete version was saved')
    await btn(m, /Download Listen/).click()
    await expect(m).toContainText('couldn’t be downloaded and verified')
    const saved = await p.evaluate(
      async (name) =>
        (await (await (await navigator.storage.getDirectory()).getFileHandle(name)).getFile()).text(),
      name,
    )
    expect(saved).toBe(old)
    await clean(p)
  },
)
