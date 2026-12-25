import { devices } from '@playwright/test'
import { btn, clean, dialog, expect, openScenario, start, test, view } from './helpers'

const names = [
  'Kitchen',
  'Home systems',
  'Vehicles',
  'Family care',
  'Pets',
  'Insurance',
  'Home services',
  'Utilities',
]

test.describe('Android personal layout', () => {
  test.use({ userAgent: devices['Pixel 7'].userAgent, hasTouch: true, isMobile: true })

  test('Phone opens all eight panels in place, saves from Later, and keeps the search on Back', async ({
    page: p,
  }) => {
    await start(p, 'auto', 390, 844)
    const v = view(p),
      bar = v.getByRole('navigation', { name: 'Main' }),
      m = dialog(v)
    await expect(bar.locator('button')).toHaveText(['Today', 'Planner', 'Ask', 'Household', 'Apps'])
    await btn(bar, 'Household').tap()
    const family = v.getByRole('region', { name: 'Family', exact: true })
    await expect(family.locator('.cast button').first()).toHaveText('Eli')
    await expect(family.locator('.cast .face').nth(2)).toBeInViewport()
    await expect(family.locator('.cast .face').nth(3)).not.toBeInViewport()
    await btn(family, 'Show all (5)').tap()
    await btn(family, 'Biscuit').tap()
    await expect(v.locator('.entityPage')).toContainText('Cocker spaniel')
    await btn(v, 'Back').tap()
    await btn(family, 'Show less').tap()
    const areas = v.locator('.areaPanel')
    await expect(areas).toHaveCount(names.length)
    for (const [i, name] of names.entries()) {
      const panel = areas.nth(i),
        toggle = panel.locator('.areaToggle')
      await expect(panel).toHaveAccessibleName(name)
      await toggle.tap()
      await expect(toggle).toHaveAttribute('aria-expanded', 'true')
      await expect(panel.getByRole('button').nth(1)).toBeVisible()
      await clean(v)
      await toggle.tap()
    }
    const kitchen = areas.first()
    await kitchen.locator('.areaToggle').tap()
    await btn(kitchen, 'Options for Fridge').tap()
    await btn(kitchen, 'Later').tap()
    await kitchen.locator('.areaToggle').tap()
    await expect(kitchen).toContainText('1 for later')
    await btn(v, 'Later (1)').tap()
    await btn(v, 'Add Fridge').tap()
    await btn(m, 'LG').tap()
    await btn(m, 'Save now').tap()
    const fridge = btn(kitchen, /^The fridge LG/)
    await expect(fridge).toBeInViewport()
    await expect(v.locator('.later')).toHaveCount(0)
    await fridge.tap()
    await btn(v, 'Add model number').tap()
    await m.getByRole('textbox').fill('GF-427')
    await btn(m, 'Save').tap()
    await btn(v, 'Back').tap()
    await expect(kitchen.locator('.areaToggle')).toHaveAttribute('aria-expanded', 'true')
    await p.reload()
    await btn(bar, 'Household').tap()
    await btn(v, 'Search Household').tap()
    const query = v.getByRole('searchbox')
    await expect(query).toBeFocused()
    await expect(bar).toBeHidden()
    await expect(v).toContainText('kitchen fridge')
    await query.fill('GF-427')
    await btn(v, /^The fridge/).tap()
    await expect(v.locator('.entityPage')).toContainText('GF-427')
    await btn(v, 'Back').tap()
    await expect(query).toHaveValue('GF-427')
    await btn(v, 'Clear search').tap()
    await expect(query).toHaveValue('')
    await btn(v, 'Close search').tap()
    await expect(btn(bar, 'Household')).toHaveAttribute('aria-current', 'page')
    await clean(p)
  })

  test('Tablet expansion leaves the other column still and survives rotation, keyboard navigation and switching tabs', async ({
    page: p,
  }) => {
    await p.setViewportSize({ width: 834, height: 1194 })
    await openScenario(p, '/?scene=home&fit=1')
    const v = view(p)
    const panel = (name: string) => v.getByRole('region', { name, exact: true })
    const column = (name: string) => panel(name).locator('..')
    const kitchen = panel('Kitchen'),
      systems = panel('Home systems')
    await expect(column('Kitchen')).toContainText('Vehicles')
    await expect(column('Home systems')).toContainText('Family care')
    const before = await panel('Family care').boundingBox()
    await kitchen.locator('.areaToggle').press('Enter')
    await expect(btn(kitchen, 'Fridge')).toBeVisible()
    expect(await panel('Family care').boundingBox()).toEqual(before)
    await systems.locator('.areaToggle').tap()
    await expect(btn(systems, 'Smoke alarms')).toBeVisible()
    await expect(btn(kitchen, 'Fridge')).toBeVisible()
    await p.setViewportSize({ width: 1194, height: 834 })
    await expect(column('Kitchen')).toContainText('Family care')
    await expect(column('Home systems')).toContainText('Pets')
    await btn(v.locator('nav'), 'Today').tap()
    await btn(v.locator('nav'), 'Household').tap()
    await expect(btn(systems, 'Air filter')).toBeVisible()
    await expect(btn(kitchen, 'Oven')).toBeVisible()
    await p.setViewportSize({ width: 360, height: 640 })
    await expect(column('Kitchen')).toContainText('Utilities')
    await expect(btn(kitchen, 'Oven')).toBeVisible()
    await clean(p)
  })

  test('Small phone opens a direct area link, handles largest text and returns to the expanded panel', async ({
    page: p,
  }) => {
    await p.setViewportSize({ width: 320, height: 568 })
    await openScenario(p, '/?scene=homeSystems&fit=1')
    const v = view(p),
      systems = v.getByRole('region', { name: 'Home systems' })
    await expect(btn(systems, /^The furnace/)).toBeInViewport()
    await btn(p, 'Preview controls').tap()
    await p.getByLabel('Text size', { exact: true }).selectOption('largest')
    await btn(p, 'Hide controls').tap()
    await expect(v.locator('.familyPortraits .face')).toHaveCount(2)
    await btn(systems, /^The furnace/).tap()
    await expect(v.locator('.entityPage')).toContainText('16 × 25 × 1')
    await btn(v, 'Back').tap()
    await btn(systems, 'Show all suggestions').tap()
    await expect(btn(systems, 'Home battery')).toBeVisible()
    await clean(p)
  })
})

test('Short kitchen pages start immediately below the phone toolbar inset', async ({ page: p }) => {
  await p.setViewportSize({ width: 390, height: 844 })
  await openScenario(p, '/?scene=homeKitchen&layout=phone&fit=1')
  const v = view(p)
  const top = await v.getByRole('heading', { name: 'Kitchen' }).boundingBox()
  expect(top!.y).toBeLessThan(64)
  await clean(p)
})
