import { test, expect, start, view, dialog, scene, btn, clean } from './helpers'
for (const layout of ['mac', 'tablet'])
  test(
    layout +
      ' selects neighboring tasks without stacking detail sheets or applying Today’s filter to the full list',
    async ({ page: p }) => {
      await start(p, layout, 1536, 1200)
      const v = view(p),
        m = layout === 'mac' ? v.getByRole('region', { name: 'To-do details' }) : dialog(v)
      const bar = v.locator('.peopleFilters')
      await btn(bar, 'Sam').click()
      await expect(v.locator('.widget.todos')).not.toContainText('Book Biscuit')
      await btn(v.locator('.widget.todos'), 'All to-dos').click()
      const list = v.locator('.taskSections')
      await expect(list).toContainText('Book Biscuit')
      const items = list.locator('button[data-origin]')
      const second = items.nth(1)
      const title = await second.evaluate((el) => el.firstChild?.textContent)
      await items.first().click()
      await expect(m).toHaveCount(1)
      await p.keyboard.press('ArrowDown')
      await expect(second).toHaveAttribute('aria-current', 'true')
      await expect(m.locator('h1')).toHaveText(title!)
      await p.keyboard.press('ArrowUp')
      await expect(items.first()).toHaveAttribute('aria-current', 'true')
      await btn(list, /^Buy stamps/).click()
      await expect(m.locator('h1')).toHaveText('Buy stamps')
      if (layout === 'mac') {
        await expect(dialog(v)).toHaveCount(0)
        await expect(v.locator('.taskSplit')).toBeVisible()
      } else {
        await expect(v.locator('.inspector')).toHaveCount(1)
        await btn(m, 'Close').click()
        await expect(m).toHaveCount(0)
      }
      await expect(btn(list, /^Buy stamps/)).toBeFocused()
      await btn(v, layout === 'mac' ? 'Back to Today' : 'Back').click()
      await expect(btn(bar, 'Sam')).toHaveAttribute('aria-pressed', 'true')
      await clean(p)
    },
  )

test('Done lately gives a direct way to reopen a task. Removing an event leaves its linked task with the reason.', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  await scene(p, 'todos')
  const stamps = btn(v, /^Buy stamps/)
  await stamps.click()
  await btn(m, 'Done').click()
  await btn(v, /Done lately/).click()
  await expect(stamps).toContainText('by Sam')
  await v.getByRole('checkbox', { name: /Not done after all .*Buy stamps/ }).click()
  await expect(v.getByRole('checkbox', { name: 'Complete Buy stamps' })).toBeVisible()
  await expect(v).toContainText('Nothing done in the last two weeks.')
  await scene(p, 'calendar')
  await btn(v, /Eli’s field trip/).click()
  await btn(m, 'Remove event').click()
  await btn(m, 'Remove').click()
  await scene(p, 'todos')
  const task = btn(v, /^Pack a lunch for Eli/)
  await expect(task).toContainText('Its event is no longer on the calendar')
  await task.click()
  await expect(m).toContainText('Its event is no longer on the calendar')
  await clean(p)
})
