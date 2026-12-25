import { devices } from '@playwright/test'
import { openingHour, weekHours } from '../ui/planner'
import { test, expect, view, dialog, start, btn, clean, openScenario } from './helpers'

test.use({ userAgent: devices['Pixel 7'].userAgent, isMobile: true, hasTouch: true })

test('A tablet month day has its own target above a birthday and adds to that date', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 1194, height: 834 })
  await openScenario(p, '/?scene=calendarMonth&layout=tablet&fit=1')
  const v = view(p),
    cal = v.locator('.calendar'),
    grid = cal.locator('.monthGrid'),
    m = dialog(v)
  const saturday = btn(grid, 'Saturday, December 19')
  const birthday = btn(grid, /Nora.s birthday/)
  await saturday.tap()
  await expect(saturday).toHaveAttribute('aria-pressed', 'true')
  await expect(m).toHaveCount(0)
  const day = cal.getByRole('complementary', { name: 'Selected day' })
  await expect(btn(day, 'Add to Saturday')).toBeVisible()
  await birthday.tap()
  await expect(m).toContainText(/Nora.s birthday/)
  await btn(m, 'Close').tap()
  await btn(day, 'Add to Saturday').tap()
  await m.getByLabel('Title', { exact: true }).fill('Pick up cake')
  await btn(m, 'Add to Saturday').tap()
  await expect(day).toContainText('Pick up cake')
  const bounds = await saturday.boundingBox()
  const eventBounds = await grid
    .locator('.monthDateTarget[aria-pressed=true] + .monthTitles button')
    .first()
    .boundingBox()
  expect(bounds!.y + bounds!.height).toBeLessThanOrEqual(eventBounds!.y + 1)
  await btn(cal, 'Today').tap()
  await saturday.tap()
  await expect(day).toContainText('Pick up cake')
  await clean(p)
})
test('Phone starts on Week and keeps the chosen day through Month, Agenda, Add, and Back', async ({
  page: p,
}) => {
  await start(p, 'auto', 360, 640)
  const v = view(p),
    m = dialog(v),
    cal = v.locator('.calendar')
  await btn(v.locator('nav'), 'Planner').tap()
  await expect(cal.locator('.segments button')).toHaveText(['Day', 'Week', 'Month', 'Agenda'])
  await expect(btn(cal, 'Week')).toHaveAttribute('aria-pressed', 'true')
  await btn(cal, 'Next week').tap()
  await btn(cal, 'Month').tap()
  await expect(btn(cal, /^Sunday, December 20/)).toHaveAttribute('aria-pressed', 'true')
  await btn(cal, 'Agenda').tap()
  await expect(btn(cal, /^Go to Sunday, December 20/)).toHaveAttribute('aria-pressed', 'true')
  await btn(cal, 'Add').tap()
  await btn(m, 'New event').tap()
  await m.getByLabel('Title').fill('Put up lights')
  await btn(m, 'Add to Sunday').tap()
  await expect(btn(cal, /Put up lights/)).toBeVisible()
  await btn(cal, 'Day').tap()
  await expect(cal.locator('h1')).toHaveAccessibleName('Sunday, December 20')
  await expect(cal).toContainText('Put up lights')
  await btn(cal, 'Next day').tap()
  await expect(cal.locator('h1')).toHaveAccessibleName('Monday, December 21')
  await btn(cal, 'Back').tap()
  await expect(btn(cal, 'Agenda')).toHaveAttribute('aria-pressed', 'true')
  await btn(cal, 'Week').tap()
  await expect(cal.locator('.weekRows')).toContainText('Put up lights')
  await btn(cal, 'Search').tap()
  await m.getByRole('searchbox').fill('Put up lights')
  await btn(m, /Put up lights/).tap()
  await expect(m).toContainText('December 20')
  await clean(p)
})

test('Tablet keeps event details and the chosen date across portrait, landscape and the expanded rail', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 1194, height: 834 })
  await openScenario(p, '/?scene=calendar&fit=1')
  const v = view(p),
    cal = v.locator('.calendar'),
    m = dialog(v),
    day = cal.getByRole('complementary', { name: 'Selected day' })
  const head = cal.locator('.weekHeader')
  await expect(day).toContainText('Pack Eli’s swim bag')
  await btn(head, 'Thursday, December 17').tap()
  await expect(day.locator('.agendaDay').first()).toContainText('Piano')
  const width = await head.evaluate((el) => el.clientWidth)
  await btn(cal.locator('.gridBody'), /Piano/).tap()
  await expect(v.locator('.inspector')).toContainText('Piano')
  await expect(day).toHaveCount(0)
  expect(Math.abs((await head.evaluate((el) => el.clientWidth)) - width)).toBeLessThanOrEqual(2)
  await p.setViewportSize({ width: 834, height: 1194 })
  await expect(v.locator('.overlay')).toContainText('Piano')
  await expect(head).toBeVisible()
  await btn(m, 'Close').tap()
  await btn(cal, 'Month').tap()
  const grid = cal.locator('.monthGrid')
  await expect(btn(grid, 'Thursday, December 17')).toHaveAttribute('aria-pressed', 'true')
  const digits = grid.locator('.monthDateTarget>span:first-child')
  expect(await digits.count()).toBeGreaterThanOrEqual(35)
  expect(
    await digits.evaluateAll((nodes) => nodes.filter((n) => n.scrollHeight > n.clientHeight + 1).length),
  ).toBe(0)
  await btn(grid, 'Dentist').tap()
  await expect(m).toContainText('Dr. Lee')
  await btn(m, 'Close').tap()
  await btn(grid, 'Saturday, December 19').tap()
  await expect(cal.locator('.dayTools')).toContainText('December 19')
  await btn(cal, 'Back').tap()
  await p.setViewportSize({ width: 1194, height: 834 })
  await expect(day).toContainText('Nora')
  await btn(v, 'Expand sidebar').tap()
  await expect(day).toBeVisible()
  await btn(cal, 'Week').tap()
  await btn(cal, 'Next week').tap()
  await btn(cal, 'Day').tap()
  await expect(cal.locator('h1')).toHaveAccessibleName('Sunday, December 20')
  await btn(cal, 'Back').tap()
  await btn(cal, 'Today').tap()
  await expect(day).toContainText('Pack Eli’s swim bag')
  await clean(p)
})

test('Large type on a small Android screen keeps Planner search, Day and to-do creation reachable', async ({
  page: p,
}) => {
  await start(p, 'auto', 320, 568)
  const v = view(p),
    cal = v.locator('.calendar'),
    m = dialog(v)
  await btn(v.locator('nav'), 'Planner').tap()
  await btn(p, 'Preview controls').tap()
  await p.getByLabel('Text size', { exact: true }).selectOption('largest')
  await btn(p, 'Hide controls').tap()
  await btn(cal, 'Agenda').tap()
  await clean(p)
  await btn(cal, 'Week').tap()
  await btn(cal.locator('.weekRows'), /Thursday, December 17/).tap()
  await expect(cal.locator('.dayAsList')).toContainText('Piano')
  await clean(p)
  await btn(cal, 'Add to Thursday').tap()
  await btn(m, 'New to-do').tap()
  await expect(m.getByLabel('Due', { exact: true })).toHaveValue('2026-12-17')
  await clean(p)
})

test('Week keeps early and overnight blocks, opens at the first event after hours and ignores the following week', () => {
  const day = '2026-12-14'
  const days = [day]
  const events = [
    { starts: day + 'T09:00', ends: day + 'T10:00' },
    { starts: day + 'T17:30', ends: day + 'T20:00' },
    { starts: '2026-12-21T03:15', ends: '2026-12-21T23:30' },
  ]
  const hours = weekHours(events, days)
  expect(hours).toEqual({ first: 7, end: 21 })
  expect(openingHour(events, days, day + 'T22:45', 6, hours)).toBe(9)
  expect(openingHour(events, days, day + 'T20:20', 6, hours)).toBe(15)
  expect(
    weekHours(
      [
        ...events,
        { starts: day + 'T04:45', ends: day + 'T06:00' },
        { starts: day + 'T23:30', ends: '2026-12-15T00:30' },
      ],
      days,
    ),
  ).toEqual({ first: 4, end: 24 })
})
