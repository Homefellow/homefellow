import { test, expect, view, device, clean, btn, listsTab } from './helpers'

test('The large family can use all eight areas, share a busy week and tick a purchase on Kitchen', async ({
  page: p,
}) => {
  test.setTimeout(240000)
  await p.setViewportSize({ width: 1440, height: 960 })
  await p.clock.setFixedTime(new Date('2026-12-14T18:58:00Z'))
  await p.goto('/?layout=mac&fit=1&scene=perfSeed&preview=1')
  await expect(p.locator('.stage')).toHaveAttribute('aria-busy', 'false', { timeout: 180000 })
  const v = view(p),
    nav = v.locator('nav')
  await expect(v).toContainText('Dentist')
  await btn(nav, 'Planner').click()
  const week = v.locator('.timeBlock')
  await expect(week.first()).toBeVisible()
  const count = await week.count()
  expect(count).toBeGreaterThanOrEqual(65)
  await btn(nav, 'Household').click()
  const family = v.locator('.home')
  for (const title of [
    'Gran',
    'Ada',
    'Kitchen',
    'Home systems',
    'Vehicles',
    'Family care',
    'Pets',
    'Insurance',
    'Home services',
    'Utilities',
  ]) {
    await expect(family.getByText(title, { exact: true }).first()).toBeVisible()
  }
  await btn(p, 'Preview controls').click()
  await device(p, 1)
  await btn(nav, 'Planner').click()
  await expect(week).toHaveCount(count)
  await btn(nav, 'Today').click()
  const field = v.getByRole('textbox', { name: 'Add to Groceries' })
  await field.fill('Rye crackers')
  await field.press('Enter')
  await device(p, 2)
  await btn(nav, 'Week').click()
  await expect(v.locator('.weekTask').filter({ hasText: 'Practice to-do' }).first()).toBeVisible()
  expect(await v.locator('.weekEvent').count()).toBeGreaterThanOrEqual(count)
  await expect(btn(nav, 'Household')).toHaveCount(0)
  await btn(nav, listsTab).click()
  const item = v.getByRole('checkbox', { name: 'Rye crackers', exact: true })
  await item.click()
  for (const index of [0, 1]) {
    await device(p, index)
    await btn(nav, 'Apps').click()
    await btn(v.locator('.appLibrary'), 'Lists').click()
    if (!(await v.locator('.shopping').count())) await btn(v.locator('.listIndex'), /^Groceries/).click()
    await expect(item).toBeChecked()
  }
  await clean(p)
})
