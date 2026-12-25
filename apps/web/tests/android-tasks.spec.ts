import { devices } from '@playwright/test'
import { btn, test, expect, start, view, dialog, clean, openScenario, device } from './helpers'

test.use({ userAgent: devices['Pixel 7'].userAgent, isMobile: true, hasTouch: true })

test('All to-dos keeps its Android origin, the Planner date and an item added from Today', async ({
  page: p,
}) => {
  await start(p, 'auto', 390, 844)
  const v = view(p),
    nav = v.locator('nav'),
    list = v.locator('.taskIndex'),
    m = dialog(v)
  await btn(v, 'All to-dos').tap()
  await expect(btn(nav, 'Today')).toHaveAttribute('aria-current', 'page')
  await expect(list.locator('.sectionTitle small')).toHaveText(['3', '2', '1', '1'])
  await btn(list, 'New to-do').tap()
  await m.getByLabel('Title').fill('Return the library books')
  await btn(m, 'Add to-do').tap()
  await expect(btn(list, 'Return the library books')).toBeVisible()
  await btn(list, 'Back').tap()
  await expect(v.locator('.today')).toBeVisible()
  await btn(nav, 'Planner').tap()
  await btn(v, 'Next week').tap()
  await btn(v, 'Month').tap()
  await btn(v, 'To-dos').tap()
  await expect(btn(nav, 'Planner')).toHaveAttribute('aria-current', 'page')
  await btn(list, 'Search').tap()
  await list.getByRole('searchbox').fill('library books')
  await btn(list, /Return the library books/).tap()
  await expect(m).toContainText('Return the library books')
  await btn(m, 'Close').tap()
  await btn(list, 'Cancel').tap()
  await btn(list, 'Back').tap()
  await expect(btn(v, 'Month')).toHaveAttribute('aria-pressed', 'true')
  await expect(btn(v, /^Sunday, December 20/)).toHaveAttribute('aria-pressed', 'true')
  await clean(p)
})

test('The expanded Android to-do index stays put on selection and release, and an assigned task follows rotation', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 834, height: 1194 })
  await openScenario(p, '/?scene=todos&fit=1')
  const v = view(p),
    index = v.locator('.taskIndex'),
    pane = v.locator('.inspector')
  await expect(pane).toHaveCount(0)
  await expect(btn(index, 'New to-do')).toHaveText('New to-do')
  await p.setViewportSize({ width: 840, height: 590 })
  await expect(pane).toContainText(/Renew the Honda/)
  await expect(v.locator('.content')).toHaveCSS('width', '360px')
  await btn(index, 'Pack Eli’s swim bag').tap()
  await expect(pane).toContainText('Pack Eli’s swim bag')
  const who = pane.getByLabel('Who’s doing it', { exact: true })
  await who.selectOption({ label: 'Nora' })
  await btn(pane, 'Close').tap()
  await expect(pane).toHaveCount(0)
  await expect(v.locator('.content')).toHaveCSS('width', '360px')
  await btn(index, 'Pack Eli’s swim bag').tap()
  await expect(who.locator('option:checked')).toHaveText('Nora')
  await p.setViewportSize({ width: 834, height: 1194 })
  await expect(v.locator('.overlay')).toContainText('Pack Eli’s swim bag')
  await p.setViewportSize({ width: 1280, height: 800 })
  await expect(v.locator('.content')).toHaveCSS('width', '412px')
  await expect(who.locator('option:checked')).toHaveText('Nora')
  await btn(index, 'Back').tap()
  await expect(v.locator('.today')).toBeVisible()
  await expect(pane).toHaveCount(0)
  await clean(p)
})

test('The Android chart adds a chore directly, keeps earned stars through a change of reward and hides both tools from Eli', async ({
  page: p,
}) => {
  await start(p, 'auto', 360, 640)
  const v = view(p),
    chart = v.locator('.choresPage'),
    head = chart.locator('.pageHeader'),
    m = dialog(v)
  await btn(v.locator('nav'), 'Apps').tap()
  await btn(v, 'Chores').tap()
  await btn(head, 'New chore').tap()
  await btn(m, 'Water the plants').tap()
  await btn(m, 'Eli').tap()
  await btn(m, 'Once a week').tap()
  await btn(m, '2 stars').tap()
  await btn(m, 'Add chore').tap()
  const eli = v.getByRole('region', { name: 'Eli’s chores' })
  await btn(eli, /Water the plants/).tap()
  await expect(eli.locator('.stars')).toHaveText('14')
  await btn(head, 'New reward').tap()
  await btn(m, 'Eli').tap()
  await m.getByLabel('Name').fill('Skating day')
  await btn(m, 'Add reward').tap()
  await expect(v.getByRole('group', { name: 'Skating day' })).toContainText('14 of 15')
  await expect(chart.locator('.goals .indexCount')).toHaveText('3')
  await btn(p, 'Preview controls').tap()
  await device(p, 3)
  await btn(p, 'Hide controls').tap()
  await btn(v.locator('nav'), 'Apps').tap()
  await btn(v, 'Chores').tap()
  await expect(btn(eli, /Water the plants/)).toHaveAttribute('aria-pressed', 'true')
  await expect(btn(head, /New (chore|reward)/)).toHaveCount(0)
  await clean(p)
})
