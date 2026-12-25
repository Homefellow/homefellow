// Exercise a real IndexedDB handoff across two static builds. Only the
// private copy of the link in this test moves. The review service, the
// checkpoint links and existing browser profiles are never touched.
import { chromium, webkit, expect } from '@playwright/test'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { mkdirSync, mkdtempSync, renameSync, rmSync, symlinkSync } from 'node:fs'
import { join } from 'node:path'

import { verify } from './client-state.mjs'
import { sha } from './review-state.mjs'
import { retained, transition } from './upgrade-state.mjs'

const args = process.argv.slice(2)
const reinstall = args[0] === '--reinstall'
if (reinstall) args.shift()
const [from = reinstall ? 'dist' : 'preview/current/app', to = 'dist'] = args
const earlier = await retained(from)
const candidate = await retained(to)
transition(earlier, candidate, process.env.HF_PREVIOUS_WEB_REVISION, await verify(), reinstall)
const mode = reinstall ? 'reinstall' : 'upgrade'
console.log(mode, earlier.revision, earlier.app, 'to', candidate.revision, candidate.app)

mkdirSync('.build', { recursive: true })
const work = mkdtempSync('.build/upgrade-')
const active = join(work, 'active')
function swap(path) {
  symlinkSync(path, join(work, 'next'))
  renameSync(join(work, 'next'), active)
}
const button = (root, name) => root.getByRole('button', { name, exact: true })
async function handoff(engine, baseURL) {
  swap(earlier.dir)
  const browser = await engine.launch()
  try {
    const page = await browser.newPage({
      baseURL,
      timezoneId: 'America/Chicago',
      locale: 'en-US',
      viewport: { width: 1360, height: 930 },
    })
    const errors = []
    page.on('pageerror', (error) => errors.push(error.message))
    page.on('console', (message) => {
      if (message.type() === 'error') errors.push(message.text())
    })
    page.on('request', (request) => {
      const url = new URL(request.url())
      if (url.protocol.startsWith('http') && url.origin !== baseURL) errors.push('Unexpected origin')
      if (/^\/(ask|voice)\//.test(url.pathname)) errors.push('Unexpected optional download')
    })
    const saved = () => expect(page.locator('.stage')).toHaveAttribute('aria-busy', 'false')
    const select = (n) => page.getByLabel('Device', { exact: true }).selectOption(String(n))
    await page.clock.setFixedTime(new Date('2026-12-14T18:58:00Z'))
    // Verify the files used by each navigation, including after the origin switches.
    async function load(build, navigate) {
      const bodies = ['/main.js', '/core.wasm'].map(async (path) => {
        const response = await page.waitForResponse(baseURL + path, { timeout: 20000 })
        expect(response.ok()).toBe(true)
        expect(sha(await response.body())).toBe(path === '/main.js' ? build.main : build.wasm)
      })
      await Promise.all([...bodies, navigate()])
    }
    await load(earlier, () => page.goto('/'))
    await page.getByLabel('Layout', { exact: true }).selectOption('phone')
    await button(page, 'Explore the Riveras').click()
    // Earlier builds may predate the introduction.
    const skip = button(page, 'Skip intro')
    if (await skip.isVisible()) await skip.click()
    await page.getByText('Dentist').first().waitFor()
    await button(page, 'Pause sync').click()
    const view = page.locator('.pane:visible').first()
    const shelf = view.getByPlaceholder('Add to Groceries')
    const pears = view.getByRole('checkbox', { name: 'Dried pears', exact: true })
    await shelf.fill('Dried pears')
    await shelf.press('Enter')
    await expect(pears).toBeVisible()
    await saved()
    await select(1)
    await expect(pears).toHaveCount(0)
    await select(0)
    await expect(pears).toBeVisible()

    // Resume the local mailbox with the candidate client. Verify both directions.
    swap(candidate.dir)
    await load(candidate, () => page.reload())
    await expect(pears).toBeVisible({ timeout: 20000 })
    await select(1)
    await expect(pears).toBeVisible()
    await pears.click()
    await select(0)
    await expect(pears).toHaveCount(0)
    await saved()

    await page.getByLabel('Screen', { exact: true }).selectOption('photos')
    await view
      .getByRole('button', { name: /holiday cards/ })
      .first()
      .click()
    const photos = view.locator('.photoGrid img')
    await expect(photos).toHaveCount(6)
    const uris = await photos.evaluateAll((imgs) =>
      Promise.all(
        imgs.map(async (e) => {
          await e.decode()
          return e.src
        }),
      ),
    )
    expect(uris.every((u) => u.includes('/art/album/'))).toBe(true)
    await page.getByLabel('Screen', { exact: true }).selectOption('today')
    console.log(engine.name(), 'old album references now resolve to all six photographs')
    // Add a new binary file to the restored store. The other phone must
    // recover the same bytes from its own copy after another restart.
    await button(view.locator('nav'), 'Household').click()
    await button(view.locator('.home .cast'), 'Biscuit').click()
    await button(view, 'Change picture').click()
    const sheet = view.getByRole('dialog')
    await button(sheet, 'Choose a sample photo').click()
    await button(sheet, 'Biscuit').click()
    await button(sheet, 'Use photo').click()
    const jpeg = await sheet.getByAltText('Fitted picture').getAttribute('src')
    expect(jpeg).toMatch(/^data:image\/jpeg/)
    await button(sheet, 'Save').click()
    const portrait = view.locator('.entityPage .profile img')
    await expect(portrait).toHaveAttribute('src', jpeg)
    await saved()
    await load(candidate, () => page.reload())
    await select(1)
    await page.getByLabel('Screen', { exact: true }).selectOption('biscuit')
    await expect(portrait).toHaveAttribute('src', jpeg)
    await expect(page.locator('[role=alert]:visible')).toHaveCount(0)
    expect(errors).toEqual([])
    console.log(
      engine.name(),
      'passed offline edit, ' + mode + ', delivery, return tick, portrait sync and reload',
    )
  } finally {
    await browser.close()
  }
}
const server = spawn(process.execPath, ['scripts/serve.mjs'], {
  env: {
    ...process.env,
    BUILD_DIR: active,
    GALLERY_DIR: join(work, 'unused'),
    HF_ASK_GGUF: '',
    PORT: '0',
  },
})
server.stderr.pipe(process.stderr)
try {
  const port = await Promise.race([
    once(server.stdout, 'data').then(([data]) => data.toString().trim().split(' ').pop()),
    once(server, 'exit').then(() => {
      throw Error('The upgrade test server stopped.')
    }),
  ])
  for (const engine of [chromium, webkit]) await handoff(engine, 'http://127.0.0.1:' + port)
} finally {
  server.kill()
  rmSync(work, { recursive: true, force: true })
}
