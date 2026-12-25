import type { Page } from '@playwright/test'
import { test, btn, view, dialog, openScenario, clean, expect, start } from './helpers'

async function guard(p: Page, vin: string) {
  const origin = new URL(p.url()).origin
  const unexpected: string[] = []
  await p.route('**/*', (r) => {
    const req = r.request()
    if (
      new URL(req.url()).origin !== origin ||
      req.url().includes(vin) ||
      req.postData()?.includes(vin)
    ) {
      unexpected.push(req.url())
      return r.abort()
    }
    return r.continue()
  })
  return unexpected
}

for (const [vin, model, year] of [
  ['1HGCM82633A004352', 'Accord', '2003'],
  ['5FNYF6H59KB047312', 'Pilot', '2019'],
]) {
  test('Find the ' + model + ' from the example VIN locally, review and reload', async ({ page: p }) => {
    await start(p, 'auto', 390, 844)
    const v = view(p),
      m = dialog(v)
    const unexpected = await guard(p, vin)
    await btn(v.locator('nav'), 'Household').click()
    await btn(v.locator('.home .pageHeader'), 'Add').click()
    await btn(m, /^A car or bike/).click()
    await btn(m, 'Enter a VIN').click()
    await m.getByLabel('VIN', { exact: true }).fill(vin)
    await btn(m, 'Use this').click()
    await expect(m).toContainText('example VINs')
    await btn(m, 'Find the model').click()
    await expect(btn(m, year)).toHaveAttribute('aria-pressed', 'true')
    await btn(m, year).click()
    await expect(m).toContainText(model)
    await btn(m, 'Save').click()
    await expect(v.locator('.entityPage')).toContainText(vin)
    await p.reload()
    await btn(v.locator('nav'), 'Household').click()
    await btn(v, /^Vehicles /).click()
    await btn(v, new RegExp('^The ' + model))
      .first()
      .click()
    const item = v.locator('.entityPage')
    for (const value of [vin, model, year]) await expect(item).toContainText(value)
    expect(unexpected).toEqual([])
    await clean(p)
  })
}

test('An unknown maker can be supplied by hand. A missing local match keeps the VIN and year through model choice', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 320, height: 568 })
  await openScenario(p, '/?scene=vin&fit=1&text=largest')
  const vin = 'ZZZAAAAAXKA000001'
  const unexpected = await guard(p, vin)
  const m = dialog(view(p))
  await m.getByLabel('VIN', { exact: true }).fill(vin)
  await btn(m, 'Use this').click()
  await btn(m, 'Ford').click()
  await btn(m, 'Find the model').click()
  await expect(m.getByRole('status')).toContainText('No local match')
  await btn(m, 'Mustang').click()
  await expect(btn(m, '2019')).toHaveAttribute('aria-pressed', 'true')
  await btn(m, '2019').click()
  await btn(m, 'Save').click()
  const item = view(p).locator('.entityPage')
  for (const value of [vin, 'Mustang', '2019']) await expect(item).toContainText(value)
  expect(unexpected).toEqual([])
  await clean(p)
})

test('Cancel and retry Search more. Narrow the extended list, choose an additional Ford, save it and undo', async ({
  page: p,
}, info) => {
  await p.setViewportSize({ width: 390, height: 844 })
  await openScenario(p, '/?scene=carMake&fit=1')
  const unexpected = await guard(p, 'Ford')
  const v = view(p),
    m = dialog(v)
  await btn(m, 'Ford').click()
  await expect(btn(m, /^Expedition EL/)).toHaveCount(0)
  await btn(m, 'Search more').click()
  await expect(m).toContainText('Nothing is sent')
  const region = m.getByRole('region', { name: 'More models' })
  await btn(region, 'Not now').click()
  await expect(region).toHaveCount(0)
  await expect(btn(m, 'Search more')).toBeFocused()
  await btn(m, 'Search more').click()
  await btn(region, 'Search').click()
  await expect(region.getByRole('status')).toBeFocused()
  await expect(region.getByRole('status')).toBeInViewport({ ratio: 0.99 })
  await expect(btn(region, /^Expedition From/)).toHaveCount(0)
  const filter = region.getByLabel('Filter additional models')
  await filter.fill('no match here')
  await expect(region).toContainText('No match')
  await filter.fill('expedition')
  const row = btn(region, /^Expedition EL/)
  await expect(row).toBeVisible()
  await row.scrollIntoViewIfNeeded()
  await p.screenshot({ path: info.outputPath('additional.png') })
  await clean(p)
  await row.click()
  await btn(m, '2017').click()
  await btn(m, 'Save').click()
  await expect(v.locator('.entityPage')).toContainText('Expedition EL')
  await btn(v, 'Undo').click()
  await expect(v).not.toContainText('Expedition EL')
  expect(unexpected).toEqual([])
  await clean(p)
})

test('No extended matches keeps the typed path. Motorcycles use their own kinds', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 834, height: 1194 })
  await openScenario(p, '/?scene=car&fit=1')
  const m = dialog(view(p))
  await btn(m, 'Motorcycle').click()
  await btn(m, 'Honda').click()
  await expect(btn(m, 'Search more')).toHaveCount(0)
  for (let i = 0; i < 2; i++) await btn(m, 'Back').click()
  await btn(m, 'Car').click()
  await btn(m, 'Other').click()
  await m.getByLabel('Make', { exact: true }).fill('Rivera Motors')
  await btn(m, 'Next').click()
  await btn(m, 'Search more').click()
  await btn(m.getByRole('region', { name: 'More models' }), 'Search').click()
  await expect(m).toContainText('Nothing more for Rivera Motors')
  await btn(m, 'Type it').click()
  await m.getByLabel('Model', { exact: true }).fill('Family One')
  await btn(m, 'Next').click()
  await btn(m, '2024').click()
  await btn(m, 'Save').click()
  const item = view(p).locator('.entityPage')
  await expect(item).toContainText('Family One')
  await expect(item).toContainText('Rivera Motors')
  await clean(p)
})
