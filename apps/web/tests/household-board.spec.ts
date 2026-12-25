import { test, expect, btn, view, dialog, start, clean, device, explore, openScenario } from './helpers'
import type { Page, Locator } from '@playwright/test'

const areas = [
  'Kitchen',
  'Home systems',
  'Vehicles',
  'Family care',
  'Pets',
  'Insurance',
  'Home services',
  'Utilities',
]
const tabs = ['Today', 'Planner', 'Ask', 'Household', 'Apps']
const household = (p: Page) => btn(view(p).locator('nav'), 'Household')
const back = (v: Locator) => btn(v, 'Back').click()
const kitchen = (v: Locator) => btn(v, /^Kitchen /)
async function editor(v: Locator, label: string, value: string) {
  await btn(v, label).click()
  await dialog(v).getByRole('textbox').first().fill(value)
  await btn(dialog(v), 'Save').click()
  await expect(dialog(v)).toHaveCount(0)
}
async function addFridge(v: Locator) {
  await btn(v, 'Fridge').click()
  await btn(dialog(v), 'LG').click()
  await btn(dialog(v), 'Save now').click()
  await expect(dialog(v)).toHaveCount(0)
  await btn(v, /^The fridge LG/).click()
  await editor(v, 'Add model number', '001-A')
  await expect(v.getByText('LG, model 001-A.', { exact: true })).toBeVisible()
  await btn(v, 'Undo').click()
  await editor(v, 'Add model number', '001-A')
  await editor(v, 'Add location', 'Garage')
  await expect(v.locator('.entityPage')).toContainText('Garage')
}

test.describe('Everyday phone launch', () => {
  test.use({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true })
  test('Largest text leaves the full label beside Later and the suggestion menu on a short phone', async ({
    page: p,
  }) => {
    await p.setViewportSize({ width: 320, height: 568 })
    await openScenario(p, '/?scene=homeSystems&layout=phone&fit=1&text=largest')
    const v = view(p),
      saved = v.locator('.areaRow[data-saved]').first(),
      suggestion = v.locator('.suggestion .areaRow').first()
    await expect(saved).toContainText('The furnace')
    await expect(suggestion).toContainText('Air conditioner')
    for (const row of [saved, suggestion]) {
      await expect(row.locator('.row .grow')).toBeVisible()
      expect((await row.locator('.row .grow').boundingBox())!.width).toBeGreaterThan(210)
      await expect(row.locator('.row > :is(.face, svg):visible')).toHaveCount(0)
      expect((await row.locator('button.icon').boundingBox())!.width).toBeGreaterThanOrEqual(44)
    }
    // Let the menu take its own line if keeping it beside the label would
    // split a word that fits on the full line.
    await p.evaluate(() => document.fonts.ready)
    expect(
      await suggestion.locator('.grow').evaluate((el) => {
        const range = document.createRange()
        range.setStart(el.firstChild!, 'Air '.length)
        range.setEnd(el.firstChild!, 'Air conditioner'.length)
        return range.getClientRects().length
      }),
    ).toBe(1)
    await btn(saved, /^Revisit/).tap()
    await expect(btn(saved, /^Remove/)).toHaveAttribute('aria-pressed', 'true')
    await btn(suggestion, /^Options for/).tap()
    await btn(v, 'Later').tap()
    await expect(v.locator('.areaPanel')).toContainText('Later')
    await saved.locator('.row').tap()
    await expect(v.locator('.pageBody')).toContainText('Carrier')
    await clean(p)
  })
  test('Explore, visit eight areas, save a partial fridge and find its model on the other phone after reload', async ({
    page: p,
  }) => {
    await p.goto('/')
    await explore(p)
    const v = view(p)
    await expect(v.locator('nav button')).toHaveText(tabs)
    await household(p).tap()
    await expect(v.locator('.areaTile strong')).toHaveText(areas)
    await expect(v.locator('.areaGrid')).toContainText('1 pet · 1 provider')
    await btn(v, 'Show all (5)').tap()
    await btn(v.locator('.cast'), 'Biscuit').tap()
    await back(v)
    await expect(btn(v, 'Show less')).toHaveAttribute('aria-expanded', 'true')
    for (const title of areas) {
      await v.locator('.areaTile').filter({ hasText: title }).first().tap()
      await expect(v.getByRole('heading', { name: title, exact: true })).toBeVisible()
      await clean(p)
      await back(v)
    }
    await kitchen(v).tap()
    await addFridge(v)
    await back(v)
    await expect(v.getByRole('heading', { name: 'Kitchen' })).toBeVisible()
    await back(v)
    await expect(kitchen(v)).toContainText('LG fridge (Garage)')
    await expect(kitchen(v)).toContainText('1 saved')
    await p.reload()
    await household(p).tap()
    await btn(v, 'Search').tap()
    await v.getByRole('searchbox').fill('Garage fridge')
    await btn(v, /^The fridge/).tap()
    await expect(v.locator('.entityPage')).toContainText('001-A')
    await back(v)
    await expect(v.getByRole('searchbox')).toHaveValue('Garage fridge')
    await household(p).tap()
    await expect(v.getByRole('searchbox')).toHaveCount(0)
    await btn(p, 'Preview controls').tap()
    await device(p, 1)
    await btn(p, 'Hide controls').tap()
    await household(p).tap()
    await btn(v, 'Search').tap()
    await v.getByRole('searchbox').fill('001-A')
    await btn(v, /^The fridge/).tap()
    await expect(v.locator('.entityPage')).toContainText('LG, model 001-A, in the garage.')
    await clean(p)
  })

  test('A new single-person home starts empty and gains Pets when the family adds a dog', async ({
    page: p,
  }) => {
    await p.goto('/')
    await p.getByLabel('Household name').fill('Rivera Studio')
    await btn(p, 'Start a household').tap()
    await btn(p, 'You').tap()
    await p.getByLabel('Your name').fill('Sam')
    await btn(p, 'Add').tap()
    await btn(p, "It's just me").tap()
    await btn(p, 'Not now').tap()
    await btn(p, 'Go to Today').tap()
    const v = view(p)
    await household(p).tap()
    await expect(v.locator('.areaTile strong')).toHaveText(areas.filter((a) => a !== 'Pets'))
    await expect(v).toContainText('Pick an area to start')
    await btn(v, 'Person or pet').tap()
    await btn(v, 'Pet').tap()
    await btn(dialog(v), 'Dog').tap()
    await dialog(v).getByLabel('Name', { exact: true }).fill('Biscuit')
    await btn(dialog(v), 'Add Biscuit').tap()
    await back(v)
    await expect(v.locator('.areaTile strong')).toHaveText(areas)
    await kitchen(v).tap()
    await addFridge(v)
    await clean(p)
  })
})
for (const [layout, width, height] of [
  ['phone', 320, 690],
  ['tablet', 834, 1194],
  ['tablet', 1194, 834],
  ['mac', 1440, 960],
] as const) {
  test.describe(layout + ' ' + width, () => {
    test.use({ hasTouch: layout !== 'mac', isMobile: layout !== 'mac' })
    test(
      'Household board at ' +
        width +
        ' keeps personal Later out of the household and restores suggestions',
      async ({ page: p }) => {
        const v = view(p)
        await start(p, 'auto', width, height)
        await household(p).click()
        await expect(v.locator('.viewport')).toHaveAttribute('data-layout', layout)
        const mac = layout === 'mac'
        const sizes = await v
          .locator('.familyPortraits .face')
          .evaluateAll((els) => els.map((el) => Math.abs(el.clientHeight - el.clientWidth)))
        expect(Math.max(...sizes)).toBeLessThanOrEqual(1)
        if (layout === 'phone')
          expect(
            await household(p)
              .locator('span')
              .evaluate((el) => el.clientHeight),
          ).toBeLessThan(18)
        if (!mac) await kitchen(v).click()
        const panel = v.getByRole('region', { name: 'Kitchen', exact: true })
        await btn(panel, 'Options for Fridge').click()
        await btn(panel, 'Later').click()
        await btn(panel, 'Hide suggestions').click()
        await expect(btn(panel, 'Add Fridge')).toBeVisible()
        await expect(btn(panel, 'Oven')).toHaveCount(0)
        if (!mac) await back(v)
        await btn(v, 'Later (1)').click()
        await btn(v.locator('.later'), 'Add Fridge').click()
        await expect(dialog(v)).toContainText('What brand?')
        await btn(dialog(v), 'Close').click()
        if (!mac) await kitchen(v).click()
        await btn(panel, 'Options for Fridge').click()
        await btn(panel, 'Move to suggestions').click()
        await btn(panel, 'Options for Oven').click()
        await btn(panel, 'Doesn’t apply').click()
        await btn(panel, 'Doesn’t apply (1)').click()
        await btn(panel, 'Restore Oven').click()
        await expect(btn(panel, 'Oven')).toBeVisible()
        if (!mac) {
          await back(v)
          await btn(v, /^Home systems/).click()
        }
        await btn(v, /^Revisit .*furnace.*later/).click()
        if (!mac) await back(v)
        await expect(btn(v, 'Later (1)')).toBeVisible()
        await clean(p)
        await p.reload()
        await household(p).click()
        await expect(btn(v, 'Later (1)')).toBeVisible()
        if (await btn(p, 'Preview controls').isVisible()) await btn(p, 'Preview controls').click()
        await device(p, 1)
        await household(p).click()
        await expect(btn(v, 'Later (1)')).toHaveCount(0)
        await clean(p)
      },
    )
  })
}

test('The filter action edits the existing furnace and reopens from search, with Undo on the same page', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p)
  await household(p).click()
  await btn(v, /^Home systems/).click()
  await btn(v, 'Air filter').click()
  const m = dialog(v)
  const field = m.getByRole('textbox').first()
  const original = await field.inputValue()
  expect(original.length).toBeGreaterThan(0)
  await field.fill('RIV-0025')
  await btn(m, 'Save').click()
  await expect(m).toHaveCount(0)
  await back(v)
  await btn(v, 'Search').click()
  await v.getByRole('searchbox').fill('RIV-0025')
  await btn(v, /^The furnace/).click()
  await expect(v.locator('.entityPage')).toContainText('RIV-0025')
  await btn(v.locator('.pageSupply'), /RIV-0025 Filter size/i).click()
  await field.fill('RIV-0026')
  await btn(m, 'Save').click()
  await btn(v, 'Undo').click()
  await expect(v.locator('.entityPage')).toContainText('RIV-0025')
  await back(v)
  await v.getByRole('searchbox').fill('Furnace')
  await expect(v.locator('.placeResults')).toContainText('Add new')
  await btn(v, 'Furnace').click()
  await expect(m).toContainText('What brand?')
  await expect(btn(m, 'Open The furnace')).toBeVisible()
  await btn(m, 'Close').click()
  await clean(p)
})

test('Large family at largest text expands to show every child and pet and stays expanded on Back', async ({
  page: p,
}) => {
  await start(p, 'phone', 1320, 930)
  const v = view(p),
    m = dialog(v)
  await household(p).click()
  for (const name of ['Luz', 'Theo', 'Rosa']) {
    await btn(v.locator('.pageHeader'), 'Add').click()
    await btn(m, /^Someone In the family/).click()
    await m.getByLabel('Name', { exact: true }).fill(name)
    await btn(m, 'A child').click()
    await btn(m, 'Add ' + name).click()
    await back(v)
  }
  await p.getByLabel('Text size', { exact: true }).selectOption('largest')
  const family = v.getByRole('region', { name: 'Family', exact: true })
  await expect(family.locator('.face')).toHaveCount(2)
  await btn(family, 'Show all (8)').click()
  await expect(family.locator('.face')).toHaveCount(8)
  await btn(family, 'Biscuit').click()
  await back(v)
  await expect(btn(family, 'Show less')).toHaveAttribute('aria-expanded', 'true')
  await expect(btn(family, 'Rosa')).toBeVisible()
  await clean(p)
})
