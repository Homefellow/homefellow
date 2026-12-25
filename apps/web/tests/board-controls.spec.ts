import { test, expect, btn, view, dialog, clean, start, device, openScenario, explore } from './helpers'
import type { Locator } from '@playwright/test'

const stripe = (row: Locator) => row.evaluate((el) => getComputedStyle(el, '::before').backgroundColor)

test('Today releases local ticks at household midnight even if the board stays open', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 390, height: 844 })
  await p.clock.install({ time: new Date('2026-12-14T18:58:00Z') })
  await p.goto('/')
  await explore(p)
  const v = view(p),
    tasks = v.locator('.widget.todos')
  await tasks.getByRole('checkbox', { name: 'Complete Buy stamps' }).click()
  await expect(tasks.getByRole('checkbox', { name: /Not done after all .*Buy stamps/ })).toBeChecked()
  await p.clock.setSystemTime(new Date('2026-12-15T06:00:00Z'))
  await p.clock.fastForward('00:30')
  await expect(v.locator('.dateTitle h1')).toHaveText('Tuesday')
  await expect(tasks).not.toContainText('Buy stamps')
  await clean(p)
})

test('Turning both cards off keeps Calendar and All to-dos on Today and respects Planner history', async ({
  page: p,
}) => {
  await start(p, 'phone', 390, 844)
  const v = view(p),
    m = dialog(v),
    nav = v.locator('nav'),
    header = v.locator('.boardHeader')
  await btn(v, 'Customize Today').click()
  for (const name of ['Calendar', 'To-dos']) await m.getByRole('switch', { name, exact: true }).click()
  await btn(m, 'Save').click()
  await expect(v.locator('.widget.schedule,.widget.todos')).toHaveCount(0)
  await btn(header, 'Calendar').click()
  await btn(v, 'Month').click()
  await btn(v, 'To-dos').click()
  await expect(btn(nav, 'Planner')).toHaveAttribute('aria-current', 'page')
  await expect(v.locator('.taskSections')).toContainText('Buy stamps')
  await btn(v, 'Back').click()
  await expect(btn(v, 'Month')).toHaveAttribute('aria-pressed', 'true')
  await btn(nav, 'Today').click()
  await btn(header, 'All to-dos').click()
  await expect(btn(nav, 'Planner')).toHaveAttribute('aria-current', 'page')
  await btn(nav, 'Ask').click()
  await btn(nav, 'Planner').click()
  await expect(v.locator('.taskSections')).toBeVisible()
  await btn(v, 'Back').click()
  await expect(btn(v, 'Month')).toHaveAttribute('aria-pressed', 'true')
  await btn(nav, 'Today').click()
  await p.reload()
  await expect(btn(header, 'All to-dos')).toBeVisible()
  await btn(v, 'Customize Today').click()
  await btn(m, /^Automatic/).click()
  await btn(m, 'Save').click()
  await expect(btn(header, 'All to-dos')).toHaveCount(0)
  await expect(btn(v.locator('.widget.todos'), 'All to-dos')).toBeVisible()
  await clean(p)
})

test('The schedule uses the calendar colour. Busy sharing hides the title and uses only its owner', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v),
    board = v.locator('.schedule')
  const dentist = btn(board, /Dentist/)
  await expect(dentist).toContainText('Eli')
  expect(await stripe(dentist)).toBe('rgb(63, 138, 78)')
  expect(await stripe(btn(board, /Soccer/))).toBe('rgb(224, 122, 46)')
  await btn(v, 'Settings').click()
  await btn(v, 'Connected calendars').click()
  await m.getByLabel('Share Family').selectOption('busy_only')
  for (const id of [1, 2]) {
    await device(p, id)
    const busy = btn(board, /Sam is busy/).first()
    await expect(dentist).toHaveCount(0)
    await expect(busy).toBeVisible()
    expect(await stripe(busy)).not.toBe('rgb(63, 138, 78)')
    await btn(v.locator('.peopleFilters'), 'Eli').click()
    await expect(busy).toHaveCount(0)
    await btn(v.locator('.peopleFilters'), 'Sam').click()
    await expect(busy).toBeVisible()
    await expect(board).not.toContainText('Dentist')
    await clean(p)
  }
})

test('A small phone and the Family Screen show current weather and daily highs, lows and rain on the same scale', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 320, height: 568 })
  await openScenario(p, '/?layout=phone&scene=weatherToday&text=largest&fit=1')
  const v = view(p),
    m = dialog(v)
  await btn(v, /Sample weather for Chicago/).click()
  await expect(m.getByRole('region', { name: 'Current conditions' })).toContainText('68°F')
  await expect(m.locator('.forecastNow')).toContainText('Partly cloudy')
  await expect(m.getByRole('region', { name: 'Hourly weather' }).locator('.stack')).toHaveCount(8)
  await expect(m.locator('.dayHeat')).toHaveCount(7)
  const wet = m.locator('.dayHeat').filter({ hasText: 'Wednesday' })
  await expect(wet).toContainText('70%')
  const range = wet.locator('.temperatures')
  await expect(range.getByText('Low 49°')).toBeVisible()
  await expect(range.getByText('High 60°')).toBeVisible()
  const spoken = await range.ariaSnapshot()
  expect(spoken).toContain('Low 49°')
  expect(spoken).toContain('High 60°')
  const bars = m.locator('.temperatureBar i')
  await expect(bars).toHaveCount(7)
  const widths = await bars.evaluateAll((bars) => bars.map((el) => el.getBoundingClientRect().width))
  expect(widths[0]).toBeGreaterThan(widths[2])
  await clean(p)
  await p.setViewportSize({ width: 1194, height: 834 })
  await openScenario(p, '/?layout=frame&scene=weatherToday&fit=1')
  await btn(v, /Sample weather for Chicago/).click()
  await expect(m.locator('.forecastNow')).toContainText('68°F')
  await expect(m.locator('.temperatureBar')).toHaveCount(7)
  await expect(btn(m, 'Weather settings')).toHaveCount(0)
  await clean(p)
})

test('Family Screen month gives the initial a full name and a keyboard filter state', async ({
  page: p,
}) => {
  for (const [width, height] of [
    [1194, 834],
    [1920, 1080],
  ]) {
    await p.setViewportSize({ width, height })
    await openScenario(p, '/?layout=frame&scene=calendarMonth&fit=1')
    const face = btn(view(p).locator('.monthFaces'), 'Nora')
    await expect(face).toHaveAccessibleName('Nora')
    await expect(face.locator('.faceLetter')).toHaveText('N')
    await expect(face).toHaveAttribute('aria-pressed', 'false')
    await face.focus()
    await p.keyboard.press('Space')
    await expect(face).toHaveAttribute('aria-pressed', 'true')
    await p.keyboard.press('Enter')
    await expect(face).toHaveAttribute('aria-pressed', 'false')
    await clean(p)
  }
})
