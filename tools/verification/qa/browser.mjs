// Run from apps/web in a trusted checkout, including when using an older build.
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { createRequire } from 'node:module'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'

const { chromium } = createRequire(resolve('package.json'))('@playwright/test')
const { compare, verify } = await import(pathToFileURL(resolve('scripts/client-state.mjs')))
const build = await verify()
console.error('QA_STEP 1')
const preview = spawn(process.execPath, ['scripts/serve.mjs'], {
  env: { PORT: '0', PATH: process.env.PATH },
  stdio: ['ignore', 'pipe', 'ignore'],
})

async function exercise(browser, origin) {
  const context = await browser.newContext({
    viewport: { width: 1440, height: 960 },
    timezoneId: 'America/Chicago',
    locale: 'en-US',
    serviceWorkers: 'block',
  })
  let interrupt = false
  let interrupted = false
  let external = false
  await context.route('**/*', (route) => {
    const url = new URL(route.request().url())
    if (url.origin !== origin) {
      external = true
      return route.abort()
    }
    if (interrupt && url.pathname === '/prepare.js') {
      interrupt = false
      interrupted = true
      return route.abort()
    }
    return route.continue()
  })
  const page = await context.newPage()
  const errors = []
  page.on('pageerror', (error) => errors.push(error.name))
  page.setDefaultTimeout(15000)
  await page.clock.setFixedTime(new Date('2026-12-14T18:58:00Z'))
  const button = (name) => page.getByRole('button', { name, exact: true })
  const item = page.getByRole('checkbox', { name: 'Golden pears', exact: true })
  const stage = page.locator('.stage[aria-busy="false"]')
  const today = page.locator('.today:visible').getByText('Dentist', { exact: true }).first()
  await page.goto(origin)
  await page.getByLabel('Layout', { exact: true }).selectOption('mac')
  await button('Explore the Riveras').click()
  await button('Skip intro').click()
  await today.waitFor()
  console.error('QA_STEP 2')
  const input = page.getByPlaceholder('Add to Groceries')
  await input.fill('Golden pears')
  await input.press('Enter')
  await item.waitFor()
  await stage.waitFor()

  async function reset(accept) {
    await Promise.all([
      page.waitForEvent('dialog').then(async (confirm) => {
        assert.equal(confirm.type(), 'confirm')
        assert.match(confirm.message(), /^Reset the Riveras /)
        if (accept) await confirm.accept()
        else await confirm.dismiss()
      }),
      button('Reset').click(),
    ])
  }

  console.error('QA_STEP 3')
  await reset(false)
  await item.waitFor()
  console.error('QA_STEP 4')
  interrupt = true
  await reset(true)
  const alert = page.getByRole('alert').filter({ hasText: 'Unable to open the example worker.' })
  await alert.waitFor()
  assert(interrupted)
  await stage.waitFor()
  // The loading overlay can still cover the alert during its fade.
  await page.locator('.launch').waitFor({ state: 'hidden' })
  await page.screenshot({ path: process.argv[2] })
  const stale = await item.isVisible()
  if (!stale) {
    console.error('QA_STEP 5')
    await alert.getByText('The old copy was erased.', { exact: true }).waitFor()
    assert(await button('Reset').isDisabled())
    assert.equal(await input.count(), 0)
    assert.equal(await today.count(), 0)
    await button('Try again').click()
    await today.waitFor()
    await stage.waitFor()
    await input.waitFor()
    assert.equal(await item.count(), 0)
    assert.equal(await alert.count(), 0)
  }
  assert(!external, 'Unexpected external request')
  assert.deepEqual(errors, [])
  return stale ? 'stale' : 'fresh'
}

try {
  const line = await Promise.race([
    once(preview.stdout, 'data', { signal: AbortSignal.timeout(15000) }).then(([data]) =>
      data.toString().trim(),
    ),
    once(preview, 'exit').then(() => ''),
  ])
  const port = /^Local preview on port (\d+)$/.exec(line)?.[1]
  assert(port, 'Loopback preview unavailable')
  const browser = await chromium.launch()
  try {
    const state = await exercise(browser, 'http://127.0.0.1:' + port)
    console.error('QA_STEP 6')
    compare(build, await verify())
    console.log(JSON.stringify({ state, version: browser.version(), app: build.app }))
  } finally {
    await browser.close()
  }
} finally {
  preview.kill()
}
