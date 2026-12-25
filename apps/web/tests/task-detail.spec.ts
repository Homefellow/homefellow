import { test, expect, start, btn, view, dialog, scene, device, clean } from './helpers'

test('Direct assignment, about and privacy edits persist on a second phone. Correct attribution without moving the date.', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  const stamps = btn(v.locator('.taskSections'), /^Buy stamps/)
  await scene(p, 'todos')
  await stamps.click()
  await m.getByLabel('Who’s doing it', { exact: true }).selectOption({ label: 'Eli' })
  await btn(m, 'Nothing yet').click()
  await btn(m, 'Biscuit').click()
  await btn(m, 'Save').click()
  await m.getByRole('switch', { name: /Private/ }).click()
  await device(p, 1)
  await scene(p, 'todos')
  await stamps.click()
  await expect(m.getByLabel('Who’s doing it', { exact: true }).locator('option:checked')).toHaveText(
    'Eli',
  )
  await expect(btn(m, 'Biscuit')).toBeVisible()
  await expect(m.getByRole('switch', { name: /Private/ })).toBeChecked()
  await btn(m, 'Done by').click()
  await m.getByLabel('Done on').fill('2026-12-13')
  await btn(m, 'Jo').click()
  await btn(v, /^Done lately/).click()
  await stamps.click()
  await expect(m).toContainText('Done December 13 by Jo')
  await btn(m, 'Done by someone else…').click()
  await btn(m, 'Nora').click()
  await expect(m).toContainText('Done December 13 by Nora')
  await device(p, 0)
  await expect(m).toContainText('Done December 13 by Nora')
  await device(p, 1)
  await btn(v, 'Undo').click()
  await expect(m).toContainText('Done December 13 by Jo')
  await device(p, 0)
  await expect(m).toContainText('Done December 13 by Jo')
  await m.getByLabel('Who’s doing it', { exact: true }).selectOption({ label: 'Anyone' })
  await expect(m.getByLabel('Who’s doing it', { exact: true })).toHaveValue('')
  await clean(p)
})

test('Simultaneous completions retain both people through correction and Undo', async ({ page: p }) => {
  await start(p, 'tablet')
  const v = view(p),
    m = dialog(v)
  await btn(p, 'Pause sync').click()
  for (const i of [0, 1]) {
    await device(p, i)
    await scene(p, 'todos')
    await btn(v, /^Buy stamps/).click()
    await btn(m, 'Done').click()
  }
  await btn(p, 'Resume sync').click()
  await btn(v, /^Done lately/).click()
  await btn(v, /^Buy stamps/).click()
  const both = /Done December 14 by (Jo and Sam|Sam and Jo)/
  await expect(m).toContainText(both)
  // The bottom bar spans both columns on a portrait tablet.
  const detail = v.locator('.inspector')
  await expect(detail).toBeVisible()
  const clearOfTabs = async () =>
    detail.evaluate((el) => {
      const dock = el.closest('.device')!.querySelector('.dock')!
      return el.getBoundingClientRect().bottom <= dock.getBoundingClientRect().top
    })
  await expect.poll(clearOfTabs).toBe(true)
  await btn(m, 'Done by someone else…').click()
  await btn(m, 'Nora').click()
  await expect(m).toContainText('Done December 14 by Nora')
  await btn(v, 'Undo').click()
  await expect(m).toContainText(both)
  await btn(m, 'Not done after all').click()
  await expect(btn(v, /^Buy stamps/)).toContainText('No date')
  await device(p, 0)
  await expect(btn(v, /^Buy stamps/)).toContainText('No date')
  await clean(p)
})

test('Task options support removal and Undo, stopping and reopening, and navigating to the linked task', async ({
  page: p,
}) => {
  await start(p, 'mac')
  const v = view(p),
    m = dialog(v),
    pane = v.getByRole('region', { name: 'To-do details' })
  await scene(p, 'todos')
  await btn(v, /^Book Biscuit/).click()
  await btn(pane, /Take Biscuit to the groomer/).click()
  await expect(m).toContainText('Booked?')
  await btn(m, 'More').click()
  await btn(m, 'Not needed').click()
  await btn(m, 'Stop repeating').click()
  await expect(m).toHaveCount(0)
  await btn(v, /^Not needed/).click()
  await btn(v, /^Take Biscuit to the groomer/).click()
  await btn(pane, 'Reopen').click()
  await expect(btn(v, /^Take Biscuit to the groomer/)).toContainText('December 19')
  await btn(v, /^Buy stamps/).click()
  await btn(pane, 'More').click()
  await btn(pane, 'Remove to-do').click()
  await btn(pane, 'Cancel').click()
  await expect(pane).toContainText('Buy stamps')
  await btn(pane, 'More').click()
  await btn(pane, 'Remove to-do').click()
  await btn(pane, 'Remove').click()
  await expect(btn(v, /^Buy stamps/)).toHaveCount(0)
  await btn(v, 'Undo').click()
  await expect(btn(v, /^Buy stamps/)).toBeVisible()
  await clean(p)
})
