import { openScenario, test, expect, start, btn, view, dialog, clean } from './helpers'

test('Mac week summary counts occurrences. Paging, shortcuts and both add choices use the date in view', async ({
  page: p,
}) => {
  await start(p, 'mac', 1520, 920)
  const v = view(p),
    cal = v.locator('.calendar'),
    m = dialog(v)
  await btn(v.locator('nav'), 'Planner').click()
  const period = cal.locator('.macPeriod')
  await expect(period).toContainText('9 events · 3 to-dos')
  await expect(btn(cal, 'This week')).toBeDisabled()
  await expect(cal.locator('.timeRail .nowPill')).toHaveText('12:58')
  await expect(cal.locator('.weekHeader [aria-current=date]')).toContainText('Monday, December 14')
  await btn(cal, 'Next week').click()
  await expect(btn(cal, 'This week')).toBeEnabled()
  await expect(cal.locator('.nowPill')).toHaveCount(0)
  await p.keyboard.press('Meta+ArrowRight')
  await expect(period).toContainText('December 27, 2026 – January 2, 2027')
  const plus = btn(cal, 'Add to Monday')
  for (const [name, label] of [
    ['New event', 'Day'],
    ['New to-do', 'Due'],
  ]) {
    const anchor = await plus.boundingBox()
    await plus.click()
    await expect(m).toHaveAccessibleName('Add')
    const menu = await m.boundingBox()
    expect(Math.abs(menu!.x + menu!.width - anchor!.x - anchor!.width)).toBeLessThan(20)
    await btn(m, name).click()
    await expect(btn(m, label + ': Monday, December 28, 2026')).toHaveAttribute('value', '2026-12-28')
    await btn(m, 'Cancel').click()
    await expect(plus).toBeFocused()
  }
  await btn(cal, 'Day').click()
  await expect(period).toContainText('Monday, December 28')
  await p.keyboard.press('Meta+t')
  await expect(period).toContainText('Monday, December 14')
  await expect(btn(cal, 'Today')).toBeDisabled()
  await expect(cal.locator('.macDays')).toContainText('Coming up')
  await expect(cal.locator('.pinnedDay')).toContainText('Pack Eli’s swim bag')
  await btn(cal.locator('.macDays'), 'Tomorrow').click()
  await expect(period).toContainText('Tuesday, December 15')
  await clean(p)
})

test('Mac date context menus open the chosen date or prefill a new event or to-do, with focus restoration', async ({
  page: p,
}) => {
  await start(p, 'mac', 1520, 920)
  const v = view(p),
    cal = v.locator('.calendar'),
    m = dialog(v)
  await btn(v.locator('nav'), 'Planner').click()
  const fri = btn(cal.locator('.weekHeader'), /^Friday, December 18/)
  await fri.click({ button: 'right' })
  await btn(m, 'New event on Friday').click()
  await expect(btn(m, 'Day: Friday, December 18, 2026')).toHaveAttribute('value', '2026-12-18')
  await p.keyboard.press('Escape')
  await expect(fri).toBeFocused()
  await btn(cal, 'Month').click()
  const grid = cal.locator('.macMonth'),
    tue = btn(grid, /^Tuesday, December 15/),
    sun = btn(grid, /^Sunday, December 20/)
  await expect(grid.locator('button')).toHaveCount(31)
  await expect(tue.locator('.tileTitles')).toBeVisible()
  await expect(tue).toHaveAccessibleName(/Tuesday, December 15 .*Biscuit’s grooming/)
  await tue.click()
  await expect(tue).toHaveAttribute('aria-pressed', 'true')
  await expect(cal.locator('.macDays')).toContainText('Biscuit’s grooming')
  await btn(cal.locator('.macDays'), 'Add to tomorrow').click()
  await expect(btn(m, 'Tomorrow')).toHaveAttribute('aria-pressed', 'true')
  await btn(m, 'Cancel').click()
  await p.setViewportSize({ width: 900, height: 640 })
  await expect(tue.locator('.tileTitles')).toBeHidden()
  await expect(tue.locator('.tileDots i').first()).toBeVisible()
  await expect(tue).toHaveAttribute('aria-pressed', 'true')
  await clean(p)
  await sun.press('Shift+F10')
  await expect(m).toBeFocused()
  await p.keyboard.press('End')
  await expect(btn(m, 'New to-do on Sunday')).toBeFocused()
  await p.keyboard.press('Enter')
  await expect(btn(m, 'Due: Sunday, December 20, 2026')).toHaveAttribute('value', '2026-12-20')
  await btn(m, 'Cancel').click()
  await expect(sun).toBeFocused()
  await sun.press('Shift+F10')
  await expect(m).toBeFocused()
  await p.keyboard.press('ArrowUp')
  await expect(btn(m, 'New to-do on Sunday')).toBeFocused()
  await p.keyboard.press('ArrowDown')
  await expect(btn(m, 'Open Sunday')).toBeFocused()
  await p.keyboard.press('Enter')
  await expect(btn(cal, 'Day')).toHaveAttribute('aria-pressed', 'true')
  await expect(cal.locator('.macEmptyDay')).toContainText('Nothing on Sunday.')
  await expect(cal.locator('.macDays')).toHaveCount(0)
  await btn(cal.locator('.macEmptyDay'), 'Add to Sunday').click()
  await expect(btn(m, 'Day: Sunday, December 20, 2026')).toHaveAttribute('value', '2026-12-20')
  await btn(m, 'Cancel').click()
  await btn(cal, 'Week').click()
  await expect(btn(cal.locator('.weekHeader'), /^Sunday, December 20/)).toBeVisible()
  await clean(p)
})

test('Weekly forecast on Mac only shows days inside the sample week, including after paging', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 900, height: 640 })
  await openScenario(p, '/?scene=calendarWeather&layout=mac&fit=1')
  const cal = view(p).locator('.calendar')
  const forecast = cal.locator('.weekWeather')
  await expect(forecast).toHaveCount(6, { timeout: 15000 })
  await expect(forecast.first()).toContainText('Sample')
  await btn(cal, 'Next week').click()
  await expect(forecast).toHaveCount(1)
  await btn(cal, 'This week').click()
  await btn(cal.locator('.weekHeader'), /^Thursday, December 17/).click()
  await expect(cal.locator('.macPeriod')).toContainText('Thursday, December 17')
  await expect(cal.locator('.gridPanel')).toContainText('Eli’s field trip')
  await clean(p)
})
