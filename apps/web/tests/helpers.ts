import { readFile } from 'node:fs/promises'
import { type Page, type Locator, expect, test as base } from '@playwright/test'
export const test = base.extend<{ audit: (tab: Page) => void }>({
  audit: [
    async ({ page, browserName }, use) => {
      const errors: string[] = []
      const watch = (tab: Page) => {
        tab.on('pageerror', (error) => errors.push(error.message))
        tab.on('console', (msg) => {
          if (msg.type() === 'error') errors.push(msg.text().slice(0, 280))
        })
        tab.on('request', (req) => {
          if (
            /^https?:/.test(req.url()) &&
            new URL(req.url()).origin !==
              new URL(tab.url() === 'about:blank' ? req.url() : tab.url()).origin
          )
            errors.push('Unexpected request ' + new URL(req.url()).origin)
        })
      }
      watch(page)
      // On Linux, WebKit can swap processes before Playwright sees the first
      // request (microsoft/playwright#42957). Pass it through once so Playwright
      // sees it before the response. Keep real headers and subsequent requests.
      if (process.platform === 'linux' && browserName === 'webkit')
        await page.route('**/*', (route) => route.fallback(), { times: 1 })
      await use(watch)
      expect(errors).toEqual([])
    },
    { auto: true },
  ],
})
export { expect }

// The prefix changes with the Rust tool schemas. Compare llama.cpp's first
// cache hit against the exact length recorded by the generator for this build.
export async function expectedToolTokens(): Promise<number> {
  const manifest = JSON.parse(await readFile('.build/ask-tools/manifest.json', 'utf8'))
  expect(Number.isInteger(manifest.tokens)).toBe(true)
  expect(manifest.tokens).toBeGreaterThan(0)
  return manifest.tokens
}

export function btn(page: Page | Locator, name: string | RegExp) {
  return page.getByRole('button', { name, exact: typeof name === 'string' })
}
export const listsTab = /^Lists(?: \d+ items? to get)?$/
export const dialog = (p: Page | Locator) => p.getByRole('dialog')
export const view = (p: Page) => p.locator('.pane:visible').first()
export async function scene(p: Page, name: string) {
  await p.getByLabel('Screen', { exact: true }).selectOption(name)
  // Today has the same grocery items and entry field. Wait for the list before editing it.
  if (name === 'groceries')
    await expect(
      view(p).locator('.shopping').getByRole('heading', { name: 'Groceries', exact: true }),
    ).toBeVisible()
}
export const device = async (p: Page, n: number) =>
  p.getByLabel('Device', { exact: true }).selectOption(String(n))
// A scenario starts a new WASI session, often including four separate
// device enrollments. Wait for that work independently of the UI assertion.
export async function openScenario(p: Page, path: string) {
  await openDemo(p, path.replace('?', '?preview=1&'))
}
export const demoReady = (p: Page) =>
  expect(p.locator('.stage')).toHaveAttribute('aria-busy', 'false', { timeout: 20_000 })
export async function openDemo(p: Page, path: string) {
  await p.goto(path)
  await demoReady(p)
}
// A scenario household is never saved, so a reload repeats its whole start.
export async function reloadDemo(p: Page) {
  await p.reload()
  await demoReady(p)
}
export async function start(p: Page, layout = 'mac', width = 1440, height = 960, empty = false) {
  await p.setViewportSize({ width, height })
  await p.clock.setFixedTime(new Date('2026-12-14T18:58:00Z'))
  await p.goto('/')
  await btn(p, /^Preview( controls)?$/)
    .first()
    .waitFor()
  const hidden = await btn(p, 'Preview controls').isVisible()
  if (hidden) await btn(p, 'Preview controls').click()
  if (layout !== 'auto') await p.getByLabel('Layout', { exact: true }).selectOption(layout)
  if (hidden) await btn(p, 'Hide controls').click()
  if (!empty) await explore(p)
}
// Include the WASM worker and the initial four-device sync in the startup
// wait, even when a test installs a running clock or starts on Welcome.
export async function explore(p: Page) {
  await btn(p, 'Explore the Riveras').click()
  await btn(p, 'Skip intro').click()
  await expect(view(p).getByText('Dentist').first()).toBeVisible({ timeout: 15000 })
}
export async function clean(p: Page | Locator) {
  await expect(p.locator('[role=alert]:visible')).toHaveCount(0)
  await expect(p.getByText('Couldn’t open this screen')).toHaveCount(0)
  for (const stage of await p.locator('.stage:visible').all()) {
    expect(await stage.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(2)
  }
  const over = await p
    .locator('.scroll:visible,.sheetBody:visible,.viewport:visible,.content:visible,.sheet:visible')
    .evaluateAll((els) =>
      els
        .filter((e) => e.scrollWidth > e.clientWidth + 2)
        .map((e) => e.className + ' ' + e.scrollWidth + '/' + e.clientWidth),
    )
  expect(over).toEqual([])
  const shifted = await p
    .locator('.pane:visible,.viewport:visible')
    .evaluateAll((nodes) =>
      nodes
        .filter((el) => el.scrollTop || el.scrollLeft)
        .map((el) => [el.className, el.scrollLeft, el.scrollTop]),
    )
  expect(shifted).toEqual([])
}
// Run in the page. Keep ordinary SIMD, JSPI and the WASM implementation intact.
export function withoutRelaxedSIMD() {
  const validate = WebAssembly.validate
  WebAssembly.validate = (bytes, ...extra) => {
    // Reject only the relaxed_swizzle instruction in Wllama's feature probe.
    if (
      bytes instanceof Uint8Array &&
      bytes.at(-4) === 253 &&
      bytes.at(-3) === 128 &&
      bytes.at(-2) === 2
    )
      return false
    return validate(bytes, ...extra)
  }
}
// Playwright's transient WebKit contexts report an OPFS API but reject
// getDirectory(). Use a fresh real profile and let Playwright remove it.
export const opfsTest = test.extend({
  page: async (
    { browserName, browser, baseURL, page, isMobile, hasTouch, viewport, deviceScaleFactor },
    use,
  ) => {
    if (browserName !== 'webkit') return use(page)
    const context = await browser.browserType().launchPersistentContext('', {
      baseURL,
      timezoneId: 'America/Chicago',
      locale: 'en-US',
      isMobile,
      hasTouch,
      viewport,
      deviceScaleFactor,
    })
    try {
      await use(context.pages()[0] || (await context.newPage()))
    } finally {
      await context.close()
    }
  },
})

// The personal library is one of the five destinations at every width.
export async function openLists(v: Locator, touch = false) {
  const activate = (target: Locator) => (touch ? target.tap() : target.click())
  await activate(btn(v.locator('nav'), 'Apps'))
  await activate(btn(v.locator('.appLibrary'), 'Lists'))
  await expect(v.locator('.listIndex')).toBeVisible()
}

// Use trusted touch input in Chromium and the same path with Playwright's
// pointer in WebKit. Both exercise pointer capture and the click after drag.
export async function drag(p: Page, target: Locator, dx: number, dy = 0) {
  await target.scrollIntoViewIfNeeded()
  const box = (await target.boundingBox())!
  const x = box.x + (dx < 0 ? box.width - 14 : 14)
  const y = Math.min(p.viewportSize()!.height - 125, Math.max(88, box.y + box.height / 2))
  const points = Array.from({ length: 11 }, (_, i) => ({ x: x + (dx * i) / 10, y: y + (dy * i) / 10 }))
  if (p.context().browser()?.browserType().name() === 'chromium') {
    const session = await p.context().newCDPSession(p)
    for (const [i, point] of points.entries())
      await session.send('Input.dispatchTouchEvent', {
        type: i ? 'touchMove' : 'touchStart',
        touchPoints: [point],
      })
    await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
    await session.detach()
  } else {
    await p.mouse.move(x, y)
    await p.mouse.down()
    await p.mouse.move(x + dx, y + dy, { steps: 10 })
    await p.mouse.up()
  }
}
