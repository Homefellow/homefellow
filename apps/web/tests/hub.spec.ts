import { type Page } from '@playwright/test'
import { readFile } from 'node:fs/promises'
import { unzipSync } from 'fflate'
import { openScenario, test, expect, view, btn, clean, start, device, scene, dialog } from './helpers'

async function sample(p: Page, name = 'hub', layout = 'phone') {
  await p.setViewportSize({ width: 1500, height: 1020 })
  await openScenario(p, '/?scene=' + name + '&layout=' + layout)
  await p.locator('.device').first().waitFor({ timeout: 22000 })
  await p.locator('.splash').waitFor({ state: 'hidden' })
  await btn(p, 'Preview controls').click()
  await expect(p.getByLabel('Device', { exact: true }).locator('option')).toHaveCount(4)
}

test('Only the separate example has a hub. Each phone chooses its library and a child cannot grant access', async ({
  page: p,
}) => {
  await start(p, 'phone', 1440, 990)
  const v = view(p),
    m = dialog(v)
  await scene(p, 'devices')
  await expect(m).not.toContainText('Home hub')
  await scene(p, 'photos')
  await expect(v).not.toContainText('Home library')
  const example = p.getByRole('link', { name: 'Home hub example' })
  await expect(example).toHaveAttribute('href', /^\/\?scene=hub&layout=phone/)
  await sample(p)
  await btn(m, /^Home hub/).click()
  const address = m.getByLabel('Address', { exact: true })
  await expect(address).toHaveValue('')
  for (const label of ['Lists', 'Calendars', 'To-dos', 'Home details']) {
    const permission = m.getByRole('switch', { name: new RegExp('^' + label) })
    await expect(permission).not.toBeChecked()
    await permission.check()
    await expect(permission).toBeChecked()
  }
  await address.selectOption('example')
  await scene(p, 'photos')
  await expect(btn(v, /^Home library/)).toBeVisible()
  await device(p, 1)
  await scene(p, 'photos')
  await expect(btn(v, /^Home library/)).toHaveCount(0)
  await scene(p, 'devices')
  await btn(m, /^Home hub/).click()
  await expect(m.getByRole('switch', { checked: true })).toHaveCount(4)
  await expect(address).toHaveValue('')
  await m.getByRole('switch', { name: /^Lists/ }).uncheck()
  await device(p, 3)
  await scene(p, 'devices')
  await btn(m, /^Home hub/).click()
  await expect(m.getByRole('switch')).toHaveCount(0)
  await expect(btn(m, 'Remove Home hub')).toHaveCount(0)
  await address.selectOption('unavailable')
  await scene(p, 'photos')
  await btn(v, /^Home library/).click()
  await expect(v).toContainText('Can’t reach the home hub')
  await btn(v, 'Back to Photos').click()
  await device(p, 2)
  await expect(v).not.toContainText('Home library')
  await device(p, 0)
  await btn(v, /^Home library/).click()
  await expect(v.getByRole('searchbox')).toBeVisible()
  await scene(p, 'devices')
  await btn(m, /^Home hub/).click()
  await expect(m.getByRole('switch', { checked: true })).toHaveCount(3)
  await expect(address).toHaveValue('example')
  await clean(p)
})

test('Filter by album, people together, word, year and favorite, then add several including a duplicate', async ({
  page: p,
}) => {
  await sample(p, 'hubPhotos', 'tablet')
  const v = view(p),
    m = dialog(v),
    lib = v.locator('.hubLibrary')
  await btn(v, /^Home library/).click()
  const shots = lib.locator('.thumbnail')
  await expect(shots).toHaveCount(6)
  await btn(lib, 'Show more').click()
  await expect(shots).toHaveCount(11)
  await btn(lib, /^Family 5/).click()
  await expect(shots).toHaveCount(5)
  await btn(lib, 'All photos').click()
  await btn(lib, 'Jo').click()
  await btn(lib, 'Eli').click()
  await expect(shots).toHaveCount(2)
  await btn(lib, 'Nora').click()
  await expect(shots).toHaveCount(1)
  await expect(shots).toHaveAccessibleName(/Golden hour/)
  await lib.getByRole('searchbox').fill('piano')
  await expect(lib).toContainText('No photos match')
  await btn(lib, 'Clear filters').click()
  await lib.getByLabel('Year').selectOption('2025')
  await expect(shots).toHaveCount(2)
  await lib.getByRole('searchbox').fill('campfire')
  await expect(shots).toHaveCount(1)
  await expect(shots).toHaveAccessibleName(/Night at the cabin/)
  await btn(lib, 'Clear filters').click()
  await btn(lib, 'Favorites').click()
  await expect(shots).toHaveCount(3)
  await btn(lib, 'Select').click()
  await btn(lib, /^Golden hour,/).click()
  await btn(lib, /^Biscuit,/).click()
  await expect(lib).toContainText('2 selected')
  await btn(p, 'Rotate').click()
  await expect(lib).toContainText('2 selected')
  await btn(lib, 'Add to collection').click()
  await expect(btn(m, /^Kitchen frame/)).toContainText('Add 1 photo')
  await btn(m, /^Summer at the lake/).click()
  await expect(v.locator('.libraryDetail')).toContainText('Biscuit')
  await expect(v.locator('.libraryDetail')).toContainText('Golden hour')
  await device(p, 1)
  await scene(p, 'photos')
  await btn(v, /^Summer at the lake/).click()
  await expect(v.locator('.libraryDetail .photoCell')).toHaveCount(4)
  await expect(v.locator('.libraryDetail')).toContainText('Biscuit')
  await clean(p)
})

test('Open a large sample on Mac. An existing duplicate stays single and removal invalidates the open picker', async ({
  page: p,
}) => {
  await sample(p, 'hubLibrary', 'mac')
  const v = view(p),
    m = dialog(v)
  await btn(v, /^Golden hour,/).click()
  await expect(m.getByRole('img', { name: 'Golden hour' })).toBeVisible()
  await btn(m, 'Add to collection').click()
  await expect(m).toContainText('That photo is here already')
  await btn(m, 'Back').click()
  await btn(m, 'Close').click()
  await btn(v, /^Biscuit,/).click()
  await btn(m, 'Add to collection').click()
  await device(p, 1)
  await scene(p, 'devices')
  await btn(v, /^Home hub/).click()
  await btn(m, 'Remove Home hub').click()
  await btn(m, 'Remove').click()
  await device(p, 0)
  await expect(m).toContainText('no longer available')
  await btn(m, 'Close').click()
  await btn(v, 'Back to Photos').click()
  await expect(btn(v, /^Home library/)).toHaveCount(0)
  await clean(p)
})

test('Open a separate hub from the preview controls. Keep it out of the saved household and fit the controls at split widths', async ({
  page: p,
}) => {
  await start(p, 'tablet')
  await btn(p, 'Side by side').click()
  for (const width of [1280, 1180, 1120, 1001, 980]) {
    await p.setViewportSize({ width, height: 840 })
    const toolbar = p.locator('aside.dev')
    if (width === 980) await btn(toolbar, 'Preview').click()
    await expect(toolbar.getByRole('link', { name: 'Home hub example' })).toBeVisible()
    expect(await toolbar.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1)
    await expect(btn(toolbar, 'Hide controls')).toBeInViewport()
  }
  const [popup] = await Promise.all([
    p.waitForEvent('popup'),
    p.getByRole('link', { name: 'Home hub example' }).click(),
  ])
  await expect(btn(view(popup), /^Home hub/)).toBeVisible({ timeout: 20000 })
  await clean(popup)
  await popup.close()
  await p.setViewportSize({ width: 1440, height: 940 })
  await scene(p, 'devices')
  await expect(view(p)).not.toContainText('Home hub')
  await clean(p)
})

test('Short phone shows a selectable row above the docked button and returns to Photos', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 320, height: 568 })
  await openScenario(p, '/?layout=phone&scene=hubSelection')
  const v = view(p),
    lib = v.locator('.hubLibrary')
  await expect(btn(lib, 'Add to collection')).toBeVisible({ timeout: 20000 })
  await expect(btn(lib, /^Biscuit,/)).toBeInViewport({ ratio: 0.5 })
  await btn(lib, /^Biscuit,/).click()
  await expect(lib).toContainText('1 selected')
  await btn(lib, 'Back').click()
  await expect(btn(v, /^Home library/)).toBeVisible()
  await clean(p)
})

test('Back during a slow home library import cancels it without adding to the collection', async ({
  page: p,
}) => {
  await sample(p, 'hubPhoto')
  const v = view(p),
    m = dialog(v)
  await btn(m, 'Add to collection').click()
  await p.evaluate(() => {
    const fetch = window.fetch
    window.fetch = async (path, init) => {
      if (String(path).endsWith('sunset.jpg')) {
        const signal = init?.signal
        signal?.addEventListener('abort', () => (document.body.dataset.importState = 'cancelled'))
        document.body.dataset.importState = 'waiting'
        await new Promise<void>((done) =>
          document.addEventListener('resumePhoto', () => done(), { once: true }),
        )
      }
      return fetch(path, init)
    }
  })
  await btn(m, /^Summer at the lake/).click()
  await expect(p.locator('body')).toHaveAttribute('data-import-state', 'waiting')
  await expect(m).toContainText('Adding 1 of 1…')
  await btn(m, 'Back').click()
  const cancelled = await p.evaluate(() => {
    document.dispatchEvent(new Event('resumePhoto'))
    return document.body.dataset.importState
  })
  expect(cancelled).toBe('cancelled')
  await expect(btn(m, 'Add to collection')).toBeVisible()
  await btn(m, 'Close').click({ timeout: 3000 })
  await device(p, 1)
  await scene(p, 'photos')
  await btn(v, /^Summer at the lake/).click()
  await expect(v.locator('.photoGrid .photoCell')).toHaveCount(2)
  await expect(v.locator('.photoGrid')).not.toContainText('Golden hour')
  await clean(p)
})

test('Only the phone with a working address can replace its saved proof with a print original', async ({
  page: p,
}) => {
  await sample(p, 'hubLibrary')
  const v = view(p),
    m = dialog(v)
  const search = v.getByRole('searchbox')
  await search.fill('p'.repeat(121))
  await search.press('Enter')
  await expect(v).toContainText('Use up to 120 characters')
  await expect(v.locator('.hubLibrary .thumbnail')).toHaveCount(0)
  const words = 'e\u0301'.repeat(59) + '🌱x'
  await search.fill(words)
  await search.press('Enter')
  await expect(v).toContainText('No photos match. Try fewer filters.')
  await search.fill(words + '!')
  await search.press('Enter')
  await expect(v).toContainText('Use up to 120 characters')
  await search.fill('ball')
  await search.press('Enter')
  await btn(v, /^Biscuit,/).click()
  await btn(m, 'Add to collection').click()
  await btn(m, /^2026 holiday cards/).click()
  const photo = v.locator('.photoGrid img[alt="Biscuit"]')
  await expect(photo).toHaveAttribute('src', /^data:image\/jpeg;base64,/)
  const src = (await photo.getAttribute('src'))!
  const proof = Buffer.from(src.split(',')[1], 'base64')
  const original = await readFile('ui/album/biscuit.jpg')
  expect(proof.equals(original)).toBe(false)
  for (const index of [0, 1]) {
    if (index) {
      await device(p, index)
      await scene(p, 'photos')
      await expect(btn(v, /^Home library/)).toHaveCount(0)
      await btn(v, /^2026 holiday cards/).click()
      await expect(photo).toHaveAttribute('src', src)
    }
    await btn(v, 'Export card kit').click()
    for (const name of ['Golden hour', 'Back home', 'Summer days', 'Under the stars'])
      await btn(m, name).click()
    await expect(m).toContainText('Choose a photo or two.')
    await btn(m, 'Biscuit').click()
    await expect(btn(m, 'Download card kit')).toBeEnabled()
    if (index) await expect(m).not.toContainText('print size')
    else await expect(m).toContainText('1 at print size from the home library')
    const download = p.waitForEvent('download')
    await btn(m, 'Download card kit').click()
    const files = unzipSync(new Uint8Array(await readFile(await (await download).path())))
    expect(Buffer.from(files['01-biscuit.jpg']).equals(index ? proof : original)).toBe(true)
  }
  await clean(p)
})

test('Albums-only hubs offer the six recent years and favorites without word or people search', async ({
  page: p,
}) => {
  await sample(p)
  const v = view(p),
    m = dialog(v),
    lib = v.locator('.hubLibrary')
  await btn(m, /^Home hub/).click()
  await m.getByLabel('Address', { exact: true }).selectOption('albums')
  await scene(p, 'photos')
  await btn(v, /^Home library/).click()
  await expect(lib.getByRole('searchbox')).toHaveCount(0)
  await expect(lib.getByRole('group', { name: 'People in every photo' })).toHaveCount(0)
  await btn(lib, /^Family 5/).click()
  const shots = lib.locator('.thumbnail')
  await expect(shots).toHaveCount(5)
  const year = lib.getByLabel('Year')
  await expect(year.locator('option')).toHaveCount(7)
  await year.selectOption({ index: 6 })
  await expect(lib).toContainText('No photos match')
  await btn(lib, 'Clear filters').click()
  await expect(btn(lib, /^Family 5/)).toHaveAttribute('aria-pressed', 'true')
  await expect(shots).toHaveCount(5)
  await btn(lib, 'Favorites').click()
  await expect(shots).toHaveCount(1)
  await expect(shots).toHaveAccessibleName(/Biscuit/)
  await clean(p)
})

test('At the largest text size the library title and result count keep room for whole words', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 320, height: 568 })
  await openScenario(p, '/?layout=phone&scene=hubLibrary&text=largest')
  const lib = view(p).locator('.hubLibrary')
  await expect(btn(lib, 'Select')).toBeVisible({ timeout: 20000 })
  for (const label of [lib.getByRole('heading', { name: 'Home library' }), lib.getByRole('status')]) {
    const lines = await label.evaluate(
      (el) => el.getBoundingClientRect().height / parseFloat(getComputedStyle(el).fontSize),
    )
    expect(lines).toBeLessThan(3.3)
  }
  await btn(lib, 'Select').click()
  await btn(lib, /^Biscuit,/).click()
  await expect(btn(lib, 'Add to collection')).toBeInViewport()
  await clean(p)
})
