import standard from '../ui/ask/release.json' with { type: 'json' }
import compact from '../ui/ask/compact.json' with { type: 'json' }
import { readFile } from 'node:fs/promises'
import type { Locator, Page } from '@playwright/test'
import { test, expect, start, btn, view, dialog, device, clean } from './helpers'

const about = async (v: Locator, unlock = true) => {
  await btn(v.locator('nav'), 'Today').click()
  await btn(v, 'Settings').click()
  await btn(v, /^About/).click()
  if (unlock) await btn(dialog(v), /^Version/).click({ clickCount: 7 })
}
const run = (m: Locator) => btn(m, 'Run Ask’s speed check')
test('Thinking is a personal 2B testing setting. Testing without a local file does not download one', async ({
  page: p,
}) => {
  const transfers: string[] = []
  p.on('request', (r) => {
    if (/gguf|\.bin$|ask\/.*\.wasm/.test(r.url())) transfers.push(r.url())
  })
  await p.route('**/ask/available.json', (r) => r.fulfill({ json: { available: true, compact: true } }))
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  const choice = m.getByLabel('Thinking', { exact: true })
  const options = async () => {
    await btn(m, 'Ask’s model').click()
    await btn(m, 'Standard · 2B').click()
    await expect(btn(m, /^Download Ask · 1\./)).toBeEnabled()
  }
  await about(v)
  await expect(run(m)).toBeDisabled()
  await expect(m).toContainText('No model is saved in this browser yet.')
  await options()
  await expect(choice).toHaveValue('short')
  await choice.selectOption('full')
  await expect(m).toContainText('Allow more time')
  await btn(m, 'Compact · 0.8B').click()
  await expect(choice).toHaveCount(0)
  await btn(m, 'Standard · 2B').click()
  await expect(choice).toHaveValue('full')
  await choice.selectOption('off')
  await expect(m).toContainText('Answer without a thinking step.')
  await device(p, 1)
  await about(v)
  await options()
  await expect(choice).toHaveValue('short')
  await p.reload()
  await p.getByLabel('Layout', { exact: true }).selectOption('phone')
  await about(v, false)
  await options()
  await expect(choice).toHaveValue('off')
  expect(transfers).toHaveLength(0)
  await clean(p)
})

if (process.env.ASK_MEASURE === '1') {
  test('Real speed check keeps the three sample questions and answers out of the active household and its shared log', async ({
    page: p,
  }, info) => {
    test.setTimeout(2100000)
    const models: string[] = []
    p.on('request', (r) => {
      if (r.url().endsWith('.gguf')) models.push(r.url())
    })
    await start(p, 'phone', 1440, 960)
    const v = view(p),
      m = dialog(v)
    await about(v)
    await btn(m, 'Ask’s model').click()
    await btn(m, 'Standard · 2B').click()
    await btn(m, /^Download Ask · 1\.[34] GB$/).click()
    const temporary = btn(m, /^Download for this tab/),
      ready = btn(m, 'Open Ask')
    await expect(ready.or(temporary)).toBeVisible({ timeout: 225000 })
    if (await temporary.isVisible()) await temporary.click()
    await expect(ready).toBeEnabled({ timeout: 225000 })
    await btn(m, 'Close').click()
    const stop = btn(m, 'Stop speed check')
    await run(m).click()
    await expect(stop).toBeEnabled()
    await stop.click()
    await expect(m).toContainText('Speed check stopped.', { timeout: 45000 })
    await run(m).click()
    await expect(m).toContainText('Running 0 of 6')
    await expect(m).toContainText('Finished.', { timeout: 1650000 })
    await v.screenshot({ path: info.outputPath('timings.png') })
    const event = p.waitForEvent('download')
    await btn(m, 'Download Ask log').click()
    const log = await readFile(await (await event).path(), 'utf-8')
    expect(log).not.toMatch(/Biscuit|Rivera|dentist|tomorrow|Eli\b|vet\b|Paws|Jo\b|Sam\b/i)
    const [{ kind, rows }] = JSON.parse(log)
    expect(kind).toBe('speed_check')
    expect(rows).toHaveLength(6)
    expect(rows.map((r: any) => r.thinking)).toEqual(['short', 'short', 'short', 'off', 'off', 'off'])
    console.log(
      'Run counts',
      rows.map((r: any) => [r.thinking, r.rounds, r.lookups, r.elapsed, r.answered]),
    )
    for (const row of rows) {
      expect(row.rounds).toBeGreaterThan(0)
      expect(row.generated).toBeGreaterThan(0)
      expect(row.elapsed).toBeGreaterThan(0)
      expect(row.lookups).toBeGreaterThan(0)
      expect(row.answered).toBe(true)
      expect(row.firstText).toBeGreaterThan(0)
    }
    await btn(m, 'Close').click()
    await btn(v, 'Done').click()
    await btn(v.locator('nav'), 'Ask').click()
    await btn(v, 'Chats').click()
    await expect(m).toContainText('No chats yet')
    expect(models).toHaveLength(1)
    await clean(p)
  })
}

for (const [memory, label, defaultTier] of [
  [undefined, 'Not reported', 'Standard · 2B'],
  [4, 'About 4 GiB', 'Compact · 0.8B'],
  [8, 'About 8 GiB', 'Standard · 2B'],
] as const) {
  test(
    'Testing reports ' + label + ' and the browser recommendation without opening a model',
    async ({ page: p }) => {
      const transfers: string[] = []
      p.on('request', (r) => {
        if (/gguf|\.bin$|ask\/.*\.wasm/.test(r.url())) transfers.push(r.url())
      })
      await p.route('**/ask/available.json', (r) =>
        r.fulfill({ json: { available: true, compact: true } }),
      )
      await p.addInitScript((value) => {
        Object.defineProperty(navigator, 'deviceMemory', { value, configurable: true })
      }, memory)
      await start(p, 'phone', 390, 844)
      const v = view(p),
        m = dialog(v)
      await about(v)
      await expect(btn(m, 'Put the model away')).toBeDisabled()
      await btn(m, 'Ask’s model').click()
      await expect(m).toHaveAccessibleName('Ask’s model')
      await expect(m).toContainText(label)
      const tier = m.getByRole('group', { name: 'Model recommendation' })
      await expect(tier).toContainText('Default tier')
      await expect(tier).toContainText(defaultTier)
      await expect(btn(m, defaultTier)).toHaveAttribute('aria-pressed', 'true')
      const above = tier.getByRole('switch', { name: /Show models above/ })
      if (memory === 4) {
        await expect(above).not.toBeChecked()
        await expect(btn(m, 'Standard · 2B')).toHaveCount(0)
        await above.check()
        await expect(tier).toContainText('may close this tab')
        await btn(m, 'Standard · 2B').click()
        await expect(btn(m, 'Standard · 2B')).toHaveAttribute('aria-pressed', 'true')
        await expect(tier).toContainText(defaultTier)
        await btn(m, 'Compact · 0.8B').click()
        await above.uncheck()
        await expect(btn(m, 'Standard · 2B')).toHaveCount(0)
      } else await expect(above).toHaveCount(0)
      await expect(m.getByRole('switch', { name: /Keep Ask ready/ })).toHaveCount(0)
      expect(transfers).toEqual([])
      await clean(p)
    },
  )
}

async function localFiles(p: Page) {
  const requests: string[] = []
  p.on('request', (r) => {
    if (/gguf|\.bin$|ask\/.*\.wasm/.test(r.url())) requests.push(r.url())
  })
  // Exercise file discovery and selection only. The opt-in offline-ask
  // test downloads and loads a verified GGUF before releasing the worker.
  await p.addInitScript(
    ({ standard, compact }) => {
      Object.defineProperty(navigator, 'deviceMemory', { value: 4, configurable: true })
      if (!localStorage.getItem('hf:ask:preferred'))
        localStorage.setItem('hf:ask:preferred', standard.sha256)
      const folder = {
        async getFileHandle(name: string) {
          const entry = [standard, compact].find((e) => name === 'homefellow-ask-' + e.sha256)
          if (!entry || sessionStorage.getItem('omit') === entry.sha256)
            throw new DOMException('Missing', 'NotFoundError')
          return { getFile: async () => ({ size: entry.bytes }) }
        },
        async removeEntry(name: string) {
          const entry = [standard, compact].find((e) => name === 'homefellow-ask-' + e.sha256)
          if (entry) sessionStorage.setItem('omit', entry.sha256)
        },
      }
      Object.defineProperty(Object.getPrototypeOf(navigator.storage), 'getDirectory', {
        value: async () => folder,
      })
    },
    { standard, compact },
  )
  await p.route('**/ask/available.json', (r) =>
    r.fulfill({ json: { available: false, compact: false } }),
  )
  return requests
}
async function localPanel(v: Locator) {
  const m = dialog(v)
  await btn(v.locator('nav'), 'Ask').click()
  await btn(v, 'Chats').click()
  await btn(m, /Ask uses/).click()
  await expect(btn(m, 'Open Ask')).toBeVisible()
}

test('Both saved sizes stay selectable when the server offers neither, and closing a worker keeps the preferred size', async ({
  page: p,
}) => {
  const requests = await localFiles(p)
  await start(p, 'phone', 390, 844)
  const v = view(p),
    m = dialog(v)
  const panel = () => localPanel(v)
  const keep = m.getByRole('switch', { name: /Keep Ask ready/ })
  await panel()
  await expect(btn(m, 'Standard · 2B')).toHaveAttribute('aria-pressed', 'true')
  await btn(m, 'Compact · 0.8B').click()
  await expect(btn(m, 'Compact · 0.8B')).toHaveAttribute('aria-pressed', 'true')
  await keep.uncheck()
  await expect(keep).not.toBeChecked()
  await p.reload()
  await panel()
  await expect(btn(m, 'Compact · 0.8B')).toHaveAttribute('aria-pressed', 'true')
  await expect(keep).not.toBeChecked()
  await btn(m, 'Standard · 2B').click()
  await expect(keep).not.toBeChecked()
  await expect(btn(m, 'Remove download')).toBeEnabled()
  await p.evaluate((hash) => sessionStorage.setItem('omit', hash), standard.sha256)
  await p.reload()
  await panel()
  await expect(btn(m, 'Standard · 2B')).toHaveCount(0)
  await expect(m).toContainText('Ask 0.8B')
  await keep.check()
  await expect(keep).toBeChecked()
  expect(requests).toEqual([])
  await clean(p)
})

test('Removing one download offline leaves the other saved model available without a reload', async ({
  page: p,
}) => {
  const requests = await localFiles(p)
  await start(p, 'phone', 390, 844)
  const v = view(p),
    m = dialog(v)
  await localPanel(v)
  await btn(m, 'Remove download').click()
  await btn(m, 'Remove').click()
  await expect(m).toContainText('Local model removed.')
  await btn(m, 'Compact · 0.8B').click({ timeout: 3000 })
  await expect(m).toContainText('Ask 0.8B')
  await expect(btn(m, 'Open Ask')).toBeEnabled()
  expect(await p.evaluate(() => sessionStorage.getItem('omit'))).toBe(standard.sha256)
  expect(requests).toEqual([])
  await clean(p)
})

test('A removal confirmation cannot remove a different model selected in the other pane', async ({
  page: p,
}) => {
  const requests = await localFiles(p)
  await start(p, 'phone', 1480, 900)
  await btn(p, 'Side by side').click()
  await p.getByLabel('Second device').selectOption('1')
  const sam = view(p),
    jo = p.locator('.pane[data-device="1"]')
  await localPanel(sam)
  await btn(dialog(sam), 'Remove download').click()
  await localPanel(jo)
  await btn(dialog(jo), 'Compact · 0.8B').click()
  await expect(btn(dialog(jo), 'Compact · 0.8B')).toHaveAttribute('aria-pressed', 'true')
  await expect(btn(dialog(sam), 'Remove')).toBeDisabled()
  await expect(dialog(sam)).toContainText('The selected model changed.')
  await btn(dialog(sam), 'Close').click()
  await expect(btn(dialog(sam), 'Compact · 0.8B')).toHaveAttribute('aria-pressed', 'true')
  expect(await p.evaluate(() => sessionStorage.getItem('omit'))).toBeNull()
  expect(requests).toEqual([])
  await clean(p)
})
