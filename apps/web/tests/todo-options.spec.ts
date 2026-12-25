import {
  drag,
  test,
  expect,
  start,
  btn,
  view,
  dialog,
  device,
  scene,
  clean,
  openScenario,
} from './helpers'

test.describe('To-do row gestures', () => {
  test.use({ hasTouch: true, isMobile: true })
  test('Swipe Done, take back the tick, and let the next strike finish without leaving All to-dos', async ({
    page: p,
  }) => {
    await start(p, 'phone', 390, 844)
    const v = view(p),
      m = dialog(v),
      today = v.locator('.widget.todos')
    const stamps = btn(today, /Buy stamps/)
    await drag(p, stamps, 68)
    await btn(today.locator('.taskSwipeActions'), 'Done').tap()
    const held = today.getByRole('checkbox', { name: /Not done after all .*Buy stamps/ })
    await expect(held).toBeChecked()
    await expect(m).toHaveCount(0)
    await held.tap()
    await expect(today.getByRole('checkbox', { name: 'Complete Buy stamps' })).not.toBeChecked()
    await btn(today, 'All to-dos').tap()
    const list = v.locator('.taskSections')
    const task = btn(list, /Buy stamps/)
    await drag(p, task, 223)
    await expect(list.getByRole('checkbox', { name: /Not done after all .*Buy stamps/ })).toBeChecked()
    await expect(task).toHaveCount(0)
    await btn(list, /Done lately/).tap()
    await btn(list.locator('.recentTask'), /Buy stamps/).press('Shift+F10')
    await btn(m, 'Not done after all').tap()
    await expect(list.getByRole('checkbox', { name: 'Complete Buy stamps' })).not.toBeChecked()
    await clean(p)
  })
  test('A horizontal swipe on a Day task exposes Not needed without paging or losing Undo', async ({
    page: p,
  }) => {
    await start(p, 'phone', 390, 844)
    const v = view(p),
      m = dialog(v)
    await btn(v.locator('nav'), 'Planner').tap()
    await btn(v.locator('.personalAgenda'), 'Today').tap()
    const list = v.locator('.pinnedDay')
    const bag = btn(list, /Pack Eli/)
    await drag(p, bag, -98)
    await expect(btn(list, 'Skip this time')).toHaveCount(0)
    await btn(list, 'Not needed').tap()
    await expect(bag).toHaveCount(0)
    await expect(v.locator('.dayTools h1')).toHaveText('Mon, Dec 14')
    await btn(v, 'Undo').tap()
    await expect(bag).toBeVisible()
    await bag.press('Shift+F10')
    await btn(m, 'Edit').tap()
    await m.getByLabel('Title', { exact: true }).fill('Pack Eli’s towel')
    await btn(m, 'Save').tap()
    await expect(btn(list, /Pack Eli’s towel/)).toBeVisible()
    await clean(p)
  })
  test('At maximum type a repeat exposes both actions, requires confirmation to stop, and advances on Skip', async ({
    page: p,
  }) => {
    await p.setViewportSize({ width: 320, height: 568 })
    await openScenario(p, '/?scene=todos&layout=phone&fit=1&text=largest')
    const v = view(p),
      m = dialog(v),
      list = v.locator('.taskSections')
    const task = btn(list, /^Take Biscuit/)
    await drag(p, task, -112)
    const stop = btn(list, 'Not needed')
    const skip = btn(list, 'Skip this time')
    await expect(stop).toBeInViewport()
    await expect(skip).toBeInViewport()
    await stop.tap()
    await expect(m).toContainText('Stop repeating?')
    await btn(m, 'Cancel').tap()
    await expect(task).toContainText('December 19')
    await drag(p, task, -108)
    await skip.tap()
    await expect(v.getByRole('status')).toContainText('Skipped')
    await expect(task).not.toContainText('December 19')
    await btn(v, 'Undo').tap()
    await expect(task).toContainText('December 19')
    await task.press('Shift+F10')
    await btn(m, 'Not needed').tap()
    await btn(m, 'Stop repeating').tap()
    await expect(task).toHaveCount(0)
    await btn(v, 'Undo').tap()
    await expect(task).toContainText('December 19')
    await clean(p)
  })
})

for (const layout of ['phone', 'tablet', 'mac'])
  test(
    layout + ' menu credits another person and a remote untick restores the task',
    async ({ page: p }) => {
      await start(p, layout, 1480, 990)
      const v = view(p),
        m = dialog(v),
        list = v.locator('.taskSections')
      await scene(p, 'todos')
      const stamps = btn(list, /Buy stamps/)
      if (layout === 'mac') await stamps.click({ button: 'right' })
      else if (layout === 'tablet') await stamps.press('Shift+F10')
      else {
        await stamps.scrollIntoViewIfNeeded()
        const touch = {
          pointerType: 'touch',
          pointerId: 7,
          isPrimary: true,
          button: 0,
          clientX: 145,
          clientY: 175,
        }
        await stamps.dispatchEvent('pointerdown', touch)
        await expect(m).toHaveAccessibleName('To-do options')
        await stamps.dispatchEvent('pointerup', touch)
        await stamps.dispatchEvent('click', { detail: 1 })
      }
      await btn(m, 'Done by').click()
      await btn(m, 'Nora').click()
      await expect(list.getByRole('checkbox', { name: /Not done after all .*Buy stamps/ })).toBeChecked()
      await device(p, 1)
      await scene(p, 'todos')
      await btn(list, /Done lately/).click()
      const recent = btn(list.locator('.recentTask'), /Buy stamps/)
      await expect(recent).toContainText('by Nora')
      await recent.press('Shift+F10')
      await btn(m, 'Not done after all').click()
      await device(p, 0)
      await expect(list.getByRole('checkbox', { name: 'Complete Buy stamps' })).not.toBeChecked()
      await clean(p)
    },
  )

test('A menu for a previous occurrence cannot skip the next one. Kitchen keeps its who-did-it control', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v),
    list = v.locator('.taskSections')
  const task = btn(list, /^Take Biscuit/)
  await scene(p, 'todos')
  await task.press('Shift+F10')
  await expect(btn(m, 'Skip this time')).toBeVisible()
  await device(p, 1)
  await scene(p, 'todos')
  await task.press('Shift+F10')
  await btn(m, 'Skip this time').click()
  await device(p, 0)
  await expect(m).toContainText('This to-do has changed')
  await expect(btn(m, 'Skip this time')).toHaveCount(0)
  await btn(m, 'Close').click()
  await device(p, 2)
  await scene(p, 'today')
  const row = btn(v.locator('.widget.todos'), /Buy stamps/)
  await row.press('Shift+F10')
  await expect(m).toHaveCount(0)
  await row.click()
  await expect(m).toContainText('Who')
  await expect(btn(m, /Edit|Not needed/)).toHaveCount(0)
  await clean(p)
})
