import standard from '../ui/ask/release.json' with { type: 'json' }
import compact from '../ui/ask/compact.json' with { type: 'json' }
import { test, expect, btn, view, dialog, clean, openScenario, openDemo, reloadDemo } from './helpers'

test.use({ viewport: { width: 393, height: 852 }, hasTouch: true, isMobile: true })

test('An old Standard download remains selectable on iPhone, while Compact is the default', async ({
  page: p,
}) => {
  const transfers: string[] = []
  p.on('request', (r) => {
    if (/\/ask\/.*\.(bin|gguf|wasm)$/.test(r.url())) transfers.push(r.url())
  })
  await p.route('**/ask/available.json', (r) => r.fulfill({ json: { available: true, compact: true } }))
  await p.addInitScript(({ sha256, bytes }) => {
    Object.defineProperty(navigator, 'userAgent', {
      value: 'Mozilla/5.0 (iPhone) AppleWebKit Mobile Safari',
    })
    // This test only probes cache metadata. No bytes or model responses are simulated.
    const root = {
      async getFileHandle(name: string) {
        if (name === 'homefellow-ask-' + sha256) return { getFile: async () => ({ size: bytes }) }
        throw new DOMException('Missing', 'NotFoundError')
      },
    }
    Object.defineProperty(Object.getPrototypeOf(navigator.storage), 'getDirectory', {
      value: async () => root,
    })
  }, standard)
  const v = view(p)
  await openScenario(p, '/?scene=askDemo')
  await btn(v, /Get Ask for this browser · 535 MB/).click()
  await expect(dialog(v)).toContainText('Standard is still saved.')
  await btn(dialog(v), /Standard · 2B/).click()
  await expect(dialog(v)).toContainText('Standard needs more memory')
  await expect(btn(dialog(v), 'Open Ask')).toBeVisible()
  await reloadDemo(p)
  await expect(btn(v, 'Ask is saved on this device')).toBeVisible()
  await p.evaluate((hash) => {
    sessionStorage.setItem('hf:ask:in-flight', 'standard')
    localStorage.setItem('hf:ask:wifi:' + hash, 'true')
  }, compact.sha256)
  await reloadDemo(p)
  await expect(v).toContainText('Compact is selected to use less memory.')
  await expect(btn(v, /Get Ask for this browser · 535 MB/)).toBeVisible()
  await expect(v.locator('.questionBubble')).toHaveCount(0)
  expect(await p.evaluate(() => sessionStorage.getItem('hf:ask:in-flight'))).toBeNull()
  expect(await p.evaluate(() => localStorage.getItem('hf:ask:preferred'))).toBe(compact.sha256)
  await clean(p)
  await reloadDemo(p)
  await expect(btn(v, /Get Ask for this browser · 535 MB/)).toBeVisible()
  await expect(v).not.toContainText('This tab closed')
  expect(transfers).toEqual([])
})

test('Desktop-style iPad handles an interrupted Compact turn without restarting inference', async ({
  page: p,
}) => {
  await p.route('**/ask/available.json', (r) => r.fulfill({ json: { available: true, compact: true } }))
  await p.addInitScript(() => {
    Object.defineProperty(navigator, 'userAgent', {
      value: 'Mozilla/5.0 (Macintosh) AppleWebKit Safari',
    })
    Object.defineProperty(navigator, 'maxTouchPoints', { value: 5 })
    sessionStorage.setItem('hf:ask:in-flight', 'compact')
  })
  await openDemo(p, '/?scene=tryAsk')
  const v = view(p)
  await expect(v).toContainText('You can still tap a suggested question')
  await expect(v.locator('.modelLink,.askSetup')).toHaveCount(0)
  await btn(v, /Biscuit’s vet, and/).click()
  await expect(v.locator('.thread .answer')).toContainText('Paws & Claws', { timeout: 16000 })
  await clean(p)
})

test('An incomplete temporary download on iPhone cannot start or repeat the queued question', async ({
  page: p,
}) => {
  const transfers: string[] = []
  p.on('request', (r) => {
    if (r.method() === 'GET' && /\/ask\/.*\.(bin|gguf|wasm)$/.test(r.url()))
      transfers.push(new URL(r.url()).pathname)
  })
  await p.addInitScript(() => {
    Object.defineProperty(navigator, 'userAgent', {
      value: 'Mozilla/5.0 (iPhone) AppleWebKit Mobile Safari',
    })
    Object.defineProperty(Object.getPrototypeOf(navigator.storage), 'getDirectory', { value: undefined })
    Object.defineProperty(WebAssembly, 'Suspending', { value: undefined, configurable: true })
  })
  await p.route('**/ask/available.json', (r) => r.fulfill({ json: { available: true, compact: true } }))
  // Cross a blob boundary, then end the transfer well short of the pinned size.
  await p.route('**/ask/ask-08b-v1.gguf', (r) => r.fulfill({ body: Buffer.alloc(5 * 1024 * 1024) }))
  await openDemo(p, '/?scene=ask')
  const v = view(p)
  await v.getByLabel('Question', { exact: true }).fill('Who’s Biscuit’s vet?')
  await btn(v, 'Set up Ask').click()
  await btn(v, 'Download & ask · 535 MB').click()
  await expect(v).toContainText('Download interrupted.')
  await expect(v.getByLabel('Question', { exact: true })).toHaveValue('Who’s Biscuit’s vet?')
  await expect(v.locator('.questionBubble')).toHaveCount(0)
  expect(await p.evaluate(() => sessionStorage.getItem('hf:ask:in-flight'))).toBeNull()
  expect(transfers).toEqual(['/ask/ask-08b-v1.gguf'])
  await clean(p)
})
