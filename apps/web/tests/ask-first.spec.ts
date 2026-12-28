import { devices } from '@playwright/test'
import { test, opfsTest, view, btn, start, clean, expect, device, dialog } from './helpers'

test('The regular household offers only matching runs and respects a changed list', async ({
  page: p,
}) => {
  await start(p, 'auto', 390, 844)
  const v = view(p),
    nav = v.locator('nav')
  await btn(nav, 'Ask').click()
  // After adding the groceries the fourth recorded question takes its place.
  await btn(v, /Add avocados/).click()
  await btn(v, 'Add 3 items').click({ timeout: 15000 })
  await btn(v, 'More questions').click()
  const choose = btn(v, /What’s still on the packing list/)
  await choose.click()
  await expect(v.locator('.thread .answer')).toContainText('swimsuits', { timeout: 10000 })
  await expect(v.locator('.askSteps li')).toContainText('Packing for the lake')
  await btn(v, 'Sources').click()
  await btn(v.locator('.askRecords'), /Packing for the lake/).click()
  await v.getByRole('checkbox', { name: 'Swimsuits', exact: true }).click()
  await btn(nav, 'Ask').click()
  await btn(v, 'More questions').click()
  await expect(choose).toHaveCount(0)
  await expect(btn(v, /Biscuit’s vet, and/)).toBeVisible()
  await clean(p)
})

test('Inline consent leaves drafts editable and respects per-device access, mobile and network state', async ({
  page: p,
}) => {
  const requests: string[] = []
  p.on('request', (r) => {
    if (/gguf|tools.bin|compact.bin/.test(r.url())) requests.push(r.url())
  })
  await p.route('**/ask/available.json', (r) => r.fulfill({ json: { available: true, compact: true } }))
  await p.addInitScript(() => {
    Object.defineProperty(navigator, 'maxTouchPoints', { value: 1 })
    Object.defineProperty(navigator, 'connection', {
      value: Object.assign(new EventTarget(), { type: 'cellular' }),
    })
  })
  await start(p, 'phone')
  const v = view(p),
    nav = v.locator('nav')
  await btn(nav, 'Ask').click()
  await expect(v.locator('.modelLink')).toHaveCount(0)
  await v.getByLabel('Question', { exact: true }).fill('Who’s Biscuit’s vet?')
  await btn(v, 'Set up Ask').click()
  await expect(btn(v, /Download & ask · [56]\d\d MB/)).toBeDisabled()
  await expect(v.locator('.askModels')).toHaveCount(0)
  await btn(v, 'Download options').click()
  await btn(dialog(v), /Standard · 2B/).click()
  await btn(dialog(v), 'Close').click()
  await expect(btn(v, /Download & ask · 1\.[34] GB/)).toBeDisabled()
  await btn(v, 'Cancel').click()
  await expect(v.getByLabel('Question', { exact: true })).toHaveValue('Who’s Biscuit’s vet?')
  await btn(v, 'Set up Ask').click()
  await expect(dialog(v)).toHaveCount(0)
  await device(p, 1)
  await btn(nav, 'Ask').click()
  await expect(v.getByLabel('Question', { exact: true })).toHaveValue('')
  await expect(v.locator('.askSetup')).toHaveCount(0)
  // A connection change can redraw Ask before it receives the edited question.
  await p.evaluate(() => {
    const connection = (navigator as Navigator & { connection: EventTarget }).connection
    window.addEventListener(
      'input',
      () => {
        Object.assign(connection, { type: 'wifi' })
        connection.dispatchEvent(new Event('change'))
      },
      { capture: true, once: true },
    )
  })
  const question = v.getByLabel('Question', { exact: true })
  await question.fill('When is the dentist?')
  await expect(question).toHaveValue('When is the dentist?')
  await btn(v, 'Set up Ask').click()
  await expect(btn(v, /Download & ask/)).toBeEnabled()
  await device(p, 2)
  await expect(btn(nav, 'Ask')).toHaveCount(0)
  expect(requests).toEqual([])
  await clean(p)
})

if (process.env.ASK_FIRST === '1') {
  const mobileData = process.env.ASK_METERED === '1'
  opfsTest.use({ hasTouch: true, viewport: { width: 390, height: 844 }, isMobile: true })
  opfsTest(
    mobileData
      ? 'One mobile transfer leaves the first question unsent until Send, then returns the real sources'
      : 'First question runs once after compact setup, shows real sources and signals completion off-tab',
    async ({ page: p }, info) => {
      opfsTest.setTimeout(650_000)
      const requests: string[] = []
      const iphone = process.env.ASK_IPHONE === '1'
      if (mobileData && !iphone)
        await p.addInitScript(
          (value) => Object.defineProperty(navigator, 'userAgent', { value }),
          devices['Pixel 7'].userAgent,
        )
      const assets: string[] = []
      if (mobileData)
        await p.addInitScript(() =>
          Object.defineProperty(navigator, 'connection', {
            value: Object.assign(new EventTarget(), { type: 'cellular' }),
          }),
        )
      if (iphone) {
        await p.addInitScript(() => {
          Object.defineProperty(navigator, 'userAgent', {
            value: 'Mozilla/5.0 (iPhone) AppleWebKit Mobile Safari',
          })
          Object.defineProperty(WebAssembly, 'Suspending', { value: undefined, configurable: true })
        })
        p.on('request', (r) => {
          if (r.method() === 'GET' && /\/ask\/.*\.(bin|wasm)$/.test(r.url()))
            assets.push(new URL(r.url()).pathname)
        })
      }
      const started = Date.now()
      const mark = (label: string) =>
        console.log(Math.round((Date.now() - started) / 1000) + ' s · ' + label)
      p.on('request', (r) => {
        if (r.url().endsWith('.gguf')) requests.push(new URL(r.url()).pathname)
      })
      await p.addInitScript(() => Object.defineProperty(navigator, 'maxTouchPoints', { value: 1 }))
      await start(p, 'auto', 390, 844)
      const v = view(p),
        nav = v.locator('nav'),
        tab = btn(nav, 'Ask')
      await tab.click()
      await v.getByLabel('Question', { exact: true }).fill('Who’s Biscuit’s vet?')
      await btn(v, 'Set up Ask').click()
      const download = btn(v, /Download & ask · [56]\d\d MB/)
      if (mobileData) {
        await expect(download).toBeDisabled()
        expect(requests).toEqual([])
        await btn(v, 'Use mobile data').tap()
        await expect(v.getByRole('progressbar')).toBeVisible()
        const send = btn(v, 'Send question')
        await expect(send).toBeEnabled({ timeout: 200000 })
        await expect(v.getByLabel('Question', { exact: true })).toHaveValue('Who’s Biscuit’s vet?')
        await expect(v.locator('.questionBubble')).toHaveCount(0)
        expect(requests).toEqual(['/ask/ask-08b-v1.gguf'])
        await send.tap()
      } else {
        await download.click()
        await expect(v.getByRole('progressbar')).toBeVisible()
      }
      await btn(nav, 'Today').click()
      await expect(tab).toHaveAttribute('data-activity', 'working')
      await tab.click()
      await expect(btn(v, 'Stop')).toBeVisible({ timeout: 200000 })
      mark('Verified, running the first question')
      if (iphone)
        expect(await p.evaluate(() => sessionStorage.getItem('hf:ask:in-flight'))).toBe('compact')
      await expect(v.locator('.askInspector')).toHaveCount(0)
      await expect(btn(p, 'Preview controls')).not.toBeVisible()
      const sources = btn(v, 'Sources')
      await expect(sources).toBeVisible({ timeout: 420000 })
      mark('Sources available')
      await expect(v.locator('.askRecords, .trail, .askInspector')).toHaveCount(0)
      await expect(sources).toHaveAttribute('aria-expanded', 'false')
      await v.screenshot({ path: info.outputPath('working.png') })
      await btn(nav, 'Today').click()
      await expect(tab).toHaveAttribute('data-activity', 'ready', { timeout: 160000 })
      await tab.click()
      await expect(v.locator('.questionBubble')).toHaveCount(1)
      await expect(v.locator('.thread .prose')).toContainText(/Paws & Claws/i)
      mark('Answered')
      if (iphone) {
        expect(assets).toEqual(['/ask/compat.wasm'])
        expect(await p.evaluate(() => sessionStorage.getItem('hf:ask:in-flight'))).toBeNull()
      }
      await expect(v.locator('.thread .prose')).toBeInViewport()
      await expect(v.locator('.askRecords, .trail, .askInspector')).toHaveCount(0)
      await expect(sources).toHaveAttribute('aria-expanded', 'false')
      await expect(tab).not.toHaveAttribute('data-activity', 'ready')
      await v.screenshot({ path: info.outputPath('compact.png') })
      await sources.click()
      await expect(v.locator('.askRecords').first()).toContainText('Paws & Claws')
      await expect(v.locator('.trail')).toContainText('Biscuit')
      await sources.click()
      await expect(v.locator('.askRecords, .trail')).toHaveCount(0)
      await btn(v, 'Chats').click()
      await btn(dialog(v), /Ask uses/).click()
      await expect(v.getByRole('switch', { name: /Show agent details/ })).toHaveCount(0)
      await btn(dialog(v), 'Open Ask').click()
      await expect(dialog(v)).toHaveCount(0)
      await expect(v.locator('.askSteps')).toContainText('Biscuit')
      await sources.click()
      await v.locator('.askRecords button').first().click()
      await expect(v.locator('.entityPage')).toContainText('Biscuit')
      expect(requests).toEqual(['/ask/ask-08b-v1.gguf'])
      await clean(p)
    },
  )
}

test('Ask offers the selected list and the last open Home page as starting points', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    nav = v.locator('nav')
  await btn(nav, 'Apps').click()
  await btn(v.locator('.appLibrary'), 'Lists').click()
  await btn(v, /Costco/)
    .first()
    .click()
  await btn(nav, 'Ask').click()
  const choices = v.getByRole('group', { name: 'Suggested questions' })
  await expect(choices.getByRole('button')).toHaveCount(3)
  await expect(choices).not.toContainText('Costco')
  await btn(v, 'Draft “What’s on the Costco list?”').click()
  await expect(v.getByLabel('Question', { exact: true })).toHaveValue('What’s on the Costco list?')
  await expect(v.locator('.askSetup,.questionBubble')).toHaveCount(0)
  await btn(nav, 'Household').click()
  await btn(v, 'Eli').first().click()
  await btn(v, 'Ask about Eli').click()
  await expect(btn(dialog(v), 'About Eli')).toBeVisible()
  await expect(btn(dialog(v), 'Any upcoming events or to-dos?')).toBeVisible()
  await expect(dialog(v).getByRole('textbox', { name: 'Question' })).toHaveValue('')
  await expect(btn(v, /Costco list/)).toHaveCount(0)
  await btn(dialog(v), 'Close').click()
  await btn(v.locator('.entityBar'), 'Back').click()
  await btn(nav, 'Ask').click()
  await expect(v.getByLabel('Question', { exact: true })).toHaveValue('What’s on the Costco list?')
  await clean(p)
})
