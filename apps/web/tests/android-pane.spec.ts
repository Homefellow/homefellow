import { devices } from '@playwright/test'
import { btn, clean, dialog, expect, openScenario, test, view } from './helpers'

test.use({ userAgent: devices['Pixel 7'].userAgent, isMobile: true, hasTouch: true })

test('An upright tablet keeps its dock while reading an event and a to-do from Today', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 834, height: 1194 })
  await openScenario(p, '/?scene=today&fit=1')
  const v = view(p),
    nav = v.locator('nav'),
    m = dialog(v)
  const event = btn(v.locator('.schedule'), /Dentist/)
  await event.tap()
  await expect(m).toContainText('Dr. Lee')
  await expect(m).toHaveAttribute('aria-modal', 'false')
  await expect(btn(nav, 'Household')).toBeInViewport()
  const rect = await m.boundingBox()
  expect(rect!.y).toBeLessThan(54)
  expect(rect!.width).toBe(560)
  expect(rect!.height).toBeLessThan(1000)
  await p.touchscreen.tap(80, 800)
  await expect(m).toContainText('Dentist')
  await expect(btn(m, 'Close')).toBeVisible()
  await p.keyboard.press('Escape')
  await expect(m).toBeHidden()
  await expect(event).toBeFocused()
  await btn(v.locator('.widget.todos'), /Pack Eli/).tap()
  await expect(m).toContainText('Pack Eli’s swim bag')
  await expect(m).toHaveAttribute('aria-modal', 'false')
  await btn(nav, 'Household').tap()
  await expect(v.locator('.areaPanel')).toHaveCount(8)
  await expect(m).toBeHidden()
  await btn(nav, 'Today').tap()
  await expect(event).toBeVisible()
  await expect(m).toBeHidden()
  await clean(p)
})

test('Planner keeps its date when the tablet changes from a card to a supporting pane and back', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 1194, height: 834 })
  await openScenario(p, '/?scene=calendar&fit=1')
  const v = view(p),
    nav = v.locator('nav'),
    cal = v.locator('.calendar'),
    m = dialog(v)
  await btn(cal.locator('.weekHeader'), 'Thursday, December 17').tap()
  await p.setViewportSize({ width: 960, height: 700 })
  await expect(cal.getByRole('complementary', { name: 'Selected day' })).toHaveCount(0)
  await btn(cal.locator('.gridBody'), /Piano/).tap()
  await expect(m).toContainText('Piano')
  await expect(m).toHaveAttribute('aria-modal', 'false')
  await expect(btn(nav, 'Ask')).toBeInViewport()
  const card = await m.boundingBox(),
    rail = await nav.boundingBox()
  expect(Math.abs(card!.x + card!.width / 2 - (960 + rail!.width) / 2)).toBeLessThan(2)
  await p.setViewportSize({ width: 1194, height: 834 })
  await expect(v.locator('.inspector')).toContainText('Piano')
  await expect(btn(cal.locator('.weekHeader'), 'Thursday, December 17')).toHaveAttribute(
    'aria-pressed',
    'true',
  )
  await p.setViewportSize({ width: 390, height: 844 })
  await expect(m).toHaveAttribute('aria-modal', 'true')
  await expect(nav).toHaveJSProperty('inert', true)
  await p.setViewportSize({ width: 834, height: 1194 })
  await expect(m).toHaveAttribute('aria-modal', 'false')
  await btn(nav, 'Ask').tap()
  await expect(m).toBeHidden()
  await btn(nav, 'Planner').tap()
  await btn(cal, 'Add').tap()
  await btn(m, 'New event').tap()
  await expect(btn(m, 'Thu 17')).toHaveAttribute('aria-pressed', 'true')
  await expect(m.getByLabel('End date')).toHaveValue('2026-12-17')
  await expect(m.getByLabel('Title', { exact: true })).toHaveAccessibleDescription('Give it a title')
  await expect(btn(m, 'Add to Thursday')).toBeDisabled()
  await expect(m).toHaveAttribute('aria-modal', 'true')
  await expect(nav).toHaveJSProperty('inert', true)
  await btn(m, 'Cancel').tap()
  await btn(cal, 'Day').tap()
  await p.setViewportSize({ width: 1194, height: 834 })
  await btn(cal.locator('.gridBody'), /Piano/).tap()
  await expect(m).toHaveAttribute('aria-modal', 'true')
  await expect(nav).toHaveJSProperty('inert', true)
  await btn(m, 'Close').tap()
  await btn(cal, 'Back').tap()
  await btn(cal, 'Agenda').tap()
  await expect(cal.getByRole('heading', { name: 'Agenda', exact: true })).toHaveCount(1)
  await clean(p)
})

test('An expanded tablet sidebar reflows Household panels and leaves both choices open', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 1194, height: 834 })
  await openScenario(p, '/?scene=home&fit=1')
  const v = view(p),
    nav = v.locator('nav'),
    cols = v.locator('.areaColumns > .stack')
  await expect(cols).toHaveCount(3)
  for (const name of ['Kitchen', 'Home systems'])
    await v.getByRole('region', { name, exact: true }).locator('.areaToggle').tap()
  await btn(nav, 'Expand sidebar').tap()
  await expect(cols).toHaveCount(2)
  await expect(btn(cols.first(), 'Oven')).toBeVisible()
  await expect(btn(cols.last(), 'Smoke alarms')).toBeVisible()
  await expect(cols.first()).toContainText('Vehicles')
  await btn(nav, 'Collapse sidebar').tap()
  await expect(cols).toHaveCount(3)
  await expect(btn(cols.first(), 'Oven')).toBeVisible()
  await expect(btn(cols.nth(1), 'Smoke alarms')).toBeVisible()
  await clean(p)
})
