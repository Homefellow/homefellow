import type { Page } from '@playwright/test'
import { opfsTest, test, btn, view, start, openDemo, expect, clean } from './helpers'
import examples from '../ui/ask/native-examples.json' with { type: 'json' }

async function about(p: Page) {
  const v = view(p)
  await btn(v, 'Settings').click()
  await btn(v, /^About/).click()
  return v.getByRole('region', { name: 'Offline app' })
}
const keys = (p: Page) =>
  p.evaluate(async () =>
    (await caches.keys()).filter((k) => k.startsWith('homefellow-preview-static-v1-')),
  )

for (const phone of [false, true]) {
  opfsTest.describe(phone ? 'Touch phone' : 'Desktop', () => {
    opfsTest.use({ isMobile: phone, hasTouch: phone })
    opfsTest(
      'Opt in to an offline app, open the trip link offline, save, reopen and remove only app files',
      async ({ page: p }, info) => {
        opfsTest.setTimeout(120000)
        const forbidden: string[] = []
        p.context().on('request', (r) => {
          if (/\.(?:gguf|bin)(\?|$)/.test(new URL(r.url()).pathname)) forbidden.push(r.url())
        })
        await start(p, 'auto', phone ? 390 : 1440, phone ? 844 : 960)
        const section = await about(p)
        await expect(btn(section, 'Save app for offline use')).toBeEnabled()
        expect(await keys(p)).toEqual([])
        await btn(section, 'Save app for offline use').click()
        await expect(section).toContainText('Ready to open offline', { timeout: 30000 })
        await expect(btn(section, 'Check for Updates…')).toHaveCount(phone ? 0 : 1)
        await p.screenshot({ path: info.outputPath('ready.png') })
        expect(await keys(p)).toHaveLength(1)
        const paths = await p.evaluate(
          async (name) => (await (await caches.open(name)).keys()).map((request) => request.url),
          (await keys(p))[0],
        )
        expect(paths.some((path) => path.endsWith('/core.wasm'))).toBeTruthy()
        for (const path of ['worker.js', 'text.wasm', 'eng.traineddata', 'code.wasm'])
          expect(paths.some((url) => url.endsWith('/reader/' + path))).toBeTruthy()
        expect(paths.some((path) => path.includes('/art/album/'))).toBeTruthy()
        expect(
          paths.some((path) =>
            /\?|\.bin|\.gguf|\.sqlite|demo\.hfbackup|device-|mailbox|gallery/.test(path),
          ),
        ).toBeFalsy()
        await p.context().setOffline(true)
        try {
          await openDemo(p, '/?scene=tryAsk&example=trip&inspect=1')
          const v = view(p)
          await btn(v, examples.trip.question).click()
          await expect(v.locator('.thread .answer .prose')).toHaveText(examples.trip.answer, {
            timeout: 20000,
          })
          const sources = v.locator(phone ? '.thread .askSteps li' : '.thread .trail button')
          await expect(sources).toHaveCount(examples.trip.run.steps.length)
          await expect(sources.first()).toContainText('Eli field trip')
          await expect(sources.last()).toContainText('Eli')
          await btn(v.locator('nav'), 'Household').click()
          await expect(v).toContainText('Home systems')
          await btn(v.locator('nav'), 'Today').click()
          const add = v.getByPlaceholder('Add to Groceries')
          await add.fill('Offline pears')
          await add.press('Enter')
          await expect(p.locator('.stage')).toHaveAttribute('aria-busy', 'false')
          await openDemo(p, '/')
          await expect(v.getByRole('checkbox', { name: 'Offline pears' })).toHaveCount(1)
          await openDemo(p, '/?scene=photos')
          await btn(v, /holiday cards/i)
            .first()
            .click()
          await expect(v.locator('.photoGrid img')).toHaveCount(6)
          await v
            .locator('.photoGrid img')
            .evaluateAll((photos) =>
              Promise.all(photos.map((img) => (img as HTMLImageElement).decode())),
            )
          await clean(p)
        } finally {
          await p.context().setOffline(false)
        }
        await openDemo(p, '/')
        await about(p)
        await btn(section, 'Remove offline app files').click()
        await expect(btn(section, 'Save app for offline use')).toBeEnabled()
        expect(await keys(p)).toEqual([])
        await p.reload()
        await expect(view(p).getByRole('checkbox', { name: 'Offline pears' })).toHaveCount(1)
        expect(forbidden).toEqual([])
        await clean(p)
      },
    )
  })
}

opfsTest(
  'Removing one cached app file offers repair and preserves unrelated browser caches',
  async ({ page: p }) => {
    opfsTest.setTimeout(120000)
    await start(p)
    const section = await about(p)
    const save = btn(section, 'Save app for offline use')
    await save.click()
    await expect(section).toContainText('Ready to open offline', { timeout: 30000 })
    const [name] = await keys(p)
    expect(
      await p.evaluate(async (name) => {
        await caches.open('another-feature')
        return (await caches.open(name)).delete('/core.wasm', { ignoreVary: true })
      }, name),
    ).toBeTruthy()
    await p.reload()
    await about(p)
    await expect(section).toContainText('Some app files are missing')
    await expect(btn(section, 'Check for Updates…')).toHaveCount(0)
    await save.click()
    await expect(section).toContainText('Ready to open offline', { timeout: 30000 })
    expect(
      await p.evaluate(
        async (name) => !!(await caches.match('/core.wasm', { ignoreVary: true, cacheName: name })),
        name,
      ),
    ).toBeTruthy()
    await btn(section, 'Remove offline app files').click()
    await expect(save).toBeEnabled()
    expect(await keys(p)).toEqual([])
    expect(await p.evaluate(() => caches.has('another-feature'))).toBeTruthy()
    await clean(p)
  },
)

test('Browser with offline files disabled can still save household edits, with no silent installation', async ({
  page: p,
}) => {
  await p.addInitScript(() => Object.defineProperty(navigator, 'serviceWorker', { value: undefined }))
  await start(p)
  const v = view(p),
    section = await about(p)
  await expect(section).toContainText('Keep this tab open')
  await expect(btn(section, 'Check for Updates…')).toHaveCount(0)
  await expect(btn(section, 'Save app for offline use')).toHaveCount(0)
  await p.reload()
  await v.getByPlaceholder('Add to Groceries').fill('Offline pears')
  await v.getByPlaceholder('Add to Groceries').press('Enter')
  await expect(p.locator('.stage')).toHaveAttribute('aria-busy', 'false')
  await p.reload()
  await expect(v.getByRole('checkbox', { name: 'Offline pears' })).toHaveCount(1)
  await clean(p)
})
