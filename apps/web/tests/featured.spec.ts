import type { Page } from '@playwright/test'
import { test, expect, btn, dialog, view, start, clean } from './helpers'

async function first(p: Page, layout: string) {
  const width = layout === 'phone' ? 390 : layout === 'tablet' ? 834 : 1440
  await start(p, layout, width, layout === 'tablet' ? 1194 : 880, true)
  await p.getByLabel('Household name').fill('Rivera Studio')
  await btn(p, 'Start a household').click()
  if (layout !== 'mac') await btn(p, 'You').click()
  await p.getByLabel('Your name').fill('Sam')
  await btn(p, 'Add').click()
  await btn(p, "It's just me").click()
  await btn(p, 'Not now').click()
  await btn(p, layout === 'mac' ? 'Enter your home' : 'Go to Today').click()
  const v = view(p)
  const nav = v.locator('nav')
  await expect(v.locator('.board')).toBeVisible()
  await expect(v.locator('.photoButton')).toHaveCount(0)
  await btn(nav, 'Apps').click()
  await btn(v, 'Set up Photos').click()
  await btn(dialog(v), 'Turn On').click()
  await expect(btn(v.locator('.appLibrary'), 'Photos')).toBeVisible()
  await btn(nav, 'Today').click()
  return { v, m: dialog(v), photo: v.locator('button.photoButton'), nav: v.locator('nav') }
}

for (const layout of ['phone', 'tablet']) {
  test(
    layout + ' personal Today shows the house paintings by household time and opens the photo library',
    async ({ page: p }) => {
      const { v, photo } = await first(p, layout)
      await expect(photo).toBeVisible()
      for (const [time, file] of [
        ['04:59', 'ending-night'],
        ['05:00', 'hero-plate'],
        ['09:59', 'hero-plate'],
        ['10:00', 'plate-day'],
        ['13:00', 'plate-midday'],
        ['17:00', 'golden-plate'],
        ['20:59', 'golden-plate'],
        ['21:00', 'ending-night'],
      ]) {
        const date = Date.parse('2026-12-14T' + time + ':00-06:00')
        await p.clock.setFixedTime(new Date(date))
        await p.evaluate(() => document.dispatchEvent(new Event('visibilitychange')))
        const painting = photo.locator('img')
        await expect(painting).toHaveAttribute('src', '/art/paintings/' + file + '.jpg')
        await expect(painting).toHaveAttribute('alt', '')
        await expect
          .poll(() => painting.evaluate((img: HTMLImageElement) => img.naturalWidth))
          .toBeGreaterThan(100)
        await expect(photo).toHaveAccessibleName('Photos')
        // PaintingView.placement uses a 32pt gap below the lit window.
        const crop = await painting.evaluate((image) => {
          const button = image.closest('button')!
          const card = button.getBoundingClientRect()
          const scale = card.height / button.offsetHeight
          const frame = image.getBoundingClientRect()
          const desired = Math.min(
            0,
            Math.max(card.height - frame.height, card.height - 32 * scale - frame.height * 0.74),
          )
          return {
            wide: card.height <= card.width * 0.8,
            delta: Math.abs(frame.top - card.top - desired),
          }
        })
        if (crop.wide) expect(crop.delta).toBeLessThan(1)
      }
      await photo.click()
      await expect(btn(v, 'New collection').first()).toBeVisible()
      await clean(p)
    },
  )
}
for (const layout of ['phone', 'tablet', 'mac'])
  test(
    layout + ' prefers the first collection when no frame exists and returns to Photos after reload',
    async ({ page: p }) => {
      const { v, m, photo, nav } = await first(p, layout)
      await photo.click()
      await btn(v, 'New collection').first().click()
      await m.getByLabel('Title', { exact: true }).fill('Rivera weekend')
      await btn(m, 'Create').click()
      await btn(v, layout === 'mac' ? 'From Photos' : 'Add photos')
        .first()
        .click()
      await btn(m, /Golden hour Choose/).click()
      await m.getByLabel('Caption for Golden hour').fill('An evening walk')
      await btn(m, 'Add 1').click()
      await expect(v.locator('.photoGrid img')).toHaveCount(1)
      const file = await v.locator('.photoGrid img').first().getAttribute('src')
      await btn(nav, 'Today').click()
      await expect(photo).toContainText('An evening walk')
      await expect(photo.locator('img')).toHaveAttribute('src', file!)
      await p.reload()
      await expect(photo).toContainText('An evening walk', { timeout: 15000 })
      await photo.click()
      await expect(btn(v, /^Rivera weekend/).first()).toBeVisible()
      await clean(p)
    },
  )

for (const layout of ['phone', 'tablet', 'mac'])
  test(
    layout +
      ' Rivera Today favors Kitchen frame, opens the Photos index and keeps the full library accessible',
    async ({ page: p }) => {
      await start(p, layout)
      const v = view(p),
        photo = v.locator('.photoButton')
      await expect(photo).toContainText('Eli')
      if (layout === 'mac') await expect(photo).toContainText('Taken July 27, 2026')
      await expect(photo).toHaveAccessibleName(
        layout === 'mac' ? 'Eli Taken July 27, 2026 Photos' : 'Eli Photos',
      )
      await expect(photo.locator('img')).toHaveAttribute('src', /eli\.jpg$/)
      await photo.click()
      const albums = v.locator('.collectionList')
      await expect(btn(albums, /^Kitchen frame/)).toBeVisible()
      await expect(btn(albums, /^Summer at the lake/)).toBeVisible()
      await btn(albums, /^Summer at the lake/).click()
      await expect(v.locator('.photoGrid img')).toHaveCount(2)
      await clean(p)
    },
  )

test('Switching to Kitchen never inherits the personal featured photo or its caption', async ({
  page: p,
}) => {
  await start(p, 'tablet')
  const v = view(p),
    photo = v.locator('.photoButton')
  await expect(photo).toContainText('Eli')
  const layout = p.getByLabel('Layout', { exact: true })
  await layout.selectOption('frame')
  await expect(photo.locator('img')).toHaveAttribute('src', '/art/paintings/plate-day.jpg')
  await expect(photo).toHaveAccessibleName('Photos · Rest')
  await expect(photo).not.toContainText('Eli')
  await expect(v.locator('.personalPhoto')).toHaveCount(0)
  await layout.selectOption('tablet')
  await expect(photo).toContainText('Eli')
  await clean(p)
})
