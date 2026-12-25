import { devices, type Locator, type Page } from '@playwright/test'
import { test, expect, btn, view, clean, start, dialog, device } from './helpers'

const work = (v: Locator) => v.locator('.entityPage')
const prompts = (v: Locator) => work(v).locator('.vehicleInvites')
async function addTrailer(p: Page, layout: string) {
  await start(p, layout)
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Household').click()
  await btn(v.locator('.home .pageHeader'), /^Add( to Household)?$/).click()
  await btn(m, /^A car or bike/).click()
  await btn(m, 'Trailer').click()
  await btn(m, 'Another name').click()
  await m
    .getByRole('textbox', { name: layout === 'mac' ? 'Another name' : 'Call it', exact: true })
    .fill('The trailer')
  await btn(m, 'Save').click()
  if (!(await work(v).isVisible())) await btn(v.locator('.home'), /^The trailer/).click()
  await expect(work(v).locator('h1')).toHaveText('The trailer')
  return { v, m }
}

for (const layout of ['phone', 'tablet', 'mac']) {
  test(
    layout +
      ' offers a picture and plate on a trailer saved by name alone, and brings them back on Undo',
    async ({ page: p }) => {
      const { v, m } = await addTrailer(p, layout)
      const actions = prompts(v)
      await expect(btn(actions, 'Plate')).toBeVisible()
      await expect(btn(actions, /Who helps with/)).toHaveCount(layout === 'mac' ? 1 : 0)
      await btn(actions, 'Picture').click()
      await expect(btn(m, 'Choose a sample photo')).toBeVisible()
      await p.keyboard.press('Escape')
      await btn(actions, 'Plate').click()
      const field = m.getByLabel('Plate', { exact: true })
      await field.fill('RIVERA')
      await btn(m, 'Save').click()
      await expect(actions).toHaveCount(0)
      await expect(work(v).locator('.factGrid')).toContainText('RIVERA')
      await btn(v, 'Undo').click()
      await expect(actions).toBeVisible()
      await expect(work(v).locator('.factGrid')).not.toContainText('RIVERA')
      await btn(actions, 'Plate').click()
      await field.fill('SAMPLE')
      await btn(m, 'Save').click()
      await device(p, 1)
      await btn(v.locator('nav'), 'Household').click()
      if (layout !== 'mac') await btn(v, /^Vehicles /).click()
      await btn(v, /^The trailer/).click()
      await expect(work(v).locator('.factGrid')).toContainText('SAMPLE')
      await expect(actions).toHaveCount(0)
      await clean(p)
    },
  )
}

test.describe('Android reminders', () => {
  test.use({ userAgent: devices['Pixel 7'].userAgent, isMobile: true, hasTouch: true })
  test('An Android trailer offers a helper and puts the first linked task above the directory', async ({
    page: p,
  }) => {
    const { v, m } = await addTrailer(p, 'phone')
    await btn(prompts(v), 'Who helps').tap()
    await expect(btn(m, /^Paws & Claws/)).toBeVisible()
    await p.keyboard.press('Escape')
    await btn(v, 'Add to page').tap()
    await btn(m, /To-do about the trailer/).tap()
    await m.getByLabel('Title', { exact: true }).fill('Check the hitch')
    await btn(m, 'Add to-do').tap()
    if (await btn(m, 'Not now').isVisible()) await btn(m, 'Not now').tap()
    await expect(prompts(v)).toHaveCount(0)
    const task = work(v).locator('.nextUp')
    await expect(task).toContainText('Check the hitch')
    const bottom = await task.evaluate((e) => e.getBoundingClientRect().bottom)
    expect(bottom).toBeLessThan(
      await work(v)
        .locator('.pageLinks')
        .evaluate((e) => e.getBoundingClientRect().top),
    )
    await clean(p)
  })
})
