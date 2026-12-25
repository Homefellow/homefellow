import { devices } from '@playwright/test'
import { test, expect, btn, clean, dialog, start, view, openScenario } from './helpers'

test.use({ userAgent: devices['Pixel 7'].userAgent, hasTouch: true, isMobile: true })

test('Creating a task shows one timing picker. Switch to a tablet, link a trip, then reopen the saved choice', async ({
  page: p,
}) => {
  await start(p, 'auto', 360, 640)
  const v = view(p),
    m = dialog(v)
  await btn(v, 'All to-dos').tap()
  await btn(v.locator('.taskIndex'), 'New to-do').tap()
  await expect(m.getByRole('heading', { name: 'New to-do' })).toBeInViewport()
  await expect(btn(m, 'Give it a title')).toBeInViewport()
  const choice = m.getByRole('combobox', { name: 'When?' })
  await expect(choice).toHaveValue('none')
  await expect(choice.locator('option')).toHaveText([
    'No particular day',
    'By a day',
    'Before something on the calendar',
    'Before another to-do',
    'Again and again',
  ])
  await m.getByLabel('Title').fill('Make the permission slip copy')
  await choice.selectOption('before_event')
  const current = m.locator('.timingValue')
  await expect(current).toHaveText('Before something on the calendar')
  expect(await current.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1)
  await expect(btn(m, 'Choose something on the calendar')).toBeDisabled()
  await p.setViewportSize({ width: 834, height: 1194 })
  await expect(btn(m, 'Add to-do')).toBeDisabled()
  await expect(m.getByText('Choose something on the calendar', { exact: true })).toBeVisible()
  await expect(m.getByLabel('Title')).toHaveValue('Make the permission slip copy')
  await btn(m, /^Eli’s field trip/).tap()
  await expect(choice).toHaveValue('before_event')
  const save = btn(m, 'Add to-do')
  await expect(save).toBeEnabled()
  await expect(save).toBeInViewport()
  const bar = (await save.boundingBox())!
  const body = (await m.locator('.sheetBody').boundingBox())!
  expect(bar.y + bar.height).toBeLessThanOrEqual(body.y + 1)
  await m.getByLabel('Title').scrollIntoViewIfNeeded()
  await expect(m.getByLabel('Title')).toBeInViewport()
  const rect = await m.getByLabel('Title').boundingBox()
  expect((await save.boundingBox())!.y).toBeLessThan(rect!.y)
  await save.tap()
  if (await btn(m, 'Not now').isVisible()) await btn(m, 'Not now').tap()
  await p.setViewportSize({ width: 390, height: 844 })
  await btn(v.locator('.taskIndex'), /Make the permission slip copy/).tap()
  await expect(m).toContainText('Eli’s field trip')
  await btn(m, 'Edit').tap()
  await expect(choice).toHaveValue('before_event')
  await expect(btn(m, /^Eli’s field trip/)).toBeVisible()
  await choice.selectOption('before_todo')
  await expect(btn(m, 'Choose a to-do')).toBeDisabled()
  await choice.selectOption('before_event')
  await btn(m, 'Cancel').tap()
  await expect(m).toHaveAccessibleName('To-do')
  await clean(p)
})

test('Tablet event keeps a named action in the bar. A compact draft keeps it underneath and an unsaved title stays put', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 1194, height: 834 })
  await openScenario(p, '/?scene=calendar&fit=1')
  const v = view(p),
    m = dialog(v)
  await btn(v, 'Next week').tap()
  await btn(v.locator('.calendar'), 'Add').tap()
  await btn(m, 'New event').tap()
  await expect(m.getByText('Give it a title', { exact: true })).toBeVisible()
  await expect(btn(m, 'Add to Sunday')).toBeDisabled()
  const field = m.getByLabel('Title', { exact: true })
  await expect(field).toHaveAccessibleDescription('Give it a title')
  await field.fill('Rivera picnic')
  const save = btn(m, 'Add to Sunday')
  await expect(save).toBeInViewport()
  expect((await save.boundingBox())!.y).toBeLessThan((await field.boundingBox())!.y)
  await p.setViewportSize({ width: 360, height: 640 })
  await expect(field).toHaveValue('Rivera picnic')
  await expect(save).toBeInViewport()
  expect((await save.boundingBox())!.y).toBeGreaterThan((await field.boundingBox())!.y)
  const from = m.getByLabel('Starts', { exact: true })
  const to = m.getByLabel('Ends', { exact: true })
  await from.fill('09:15')
  await to.fill('10:45')
  await p.setViewportSize({ width: 600, height: 500 })
  await expect(field).toHaveValue('Rivera picnic')
  await expect(from).toHaveValue('09:15')
  await expect(to).toHaveValue('10:45')
  await expect(save).toBeInViewport()
  await save.tap()
  await expect(m).toBeHidden()
  await expect(v.locator('.calendar')).toContainText('Rivera picnic')
  await clean(p)
})

test('The phone Done split control supports hold and keyboard attribution without an early tick', async ({
  page: p,
}) => {
  await start(p, 'auto', 390, 844)
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('.widget.todos'), /Pack Eli/).tap()
  const done = btn(m, 'Done')
  expect((await done.boundingBox())!.width).toBeGreaterThan(240)
  await expect(btn(m, 'Done by')).toBeInViewport()
  const press = {
    pointerId: 1,
    pointerType: 'touch',
    isPrimary: true,
    button: 0,
    clientX: 54,
    clientY: 320,
  }
  await done.dispatchEvent('pointerdown', press)
  await expect(m).toHaveAccessibleName('Done by')
  await btn(m, 'Back').tap()
  await expect(done).toBeVisible()
  await done.press('Shift+F10')
  await expect(m).toHaveAccessibleName('Done by')
  await btn(m, 'Jo').tap()
  await expect(v.getByRole('status')).toContainText('Done')
  await btn(v, 'Undo').tap()
  await expect(btn(v.locator('.widget.todos'), /Pack Eli/)).toBeVisible()
  await clean(p)
})

test('Largest type on a small phone still lets a new to-do choose a repeat, return and cancel', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 320, height: 568 })
  await openScenario(p, '/?scene=newTodo&text=largest&fit=1')
  const m = dialog(view(p))
  await m.getByLabel('Title').fill('Water the plants')
  const picker = m.getByRole('combobox', { name: 'When?' })
  await picker.selectOption('before_event')
  const value = m.locator('.timingValue')
  await value.scrollIntoViewIfNeeded()
  await expect(value).toHaveText('Before something on the calendar')
  expect(await value.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1)
  await expect(btn(m, 'Choose something on the calendar')).toBeInViewport()
  await picker.selectOption('repeats')
  await expect(value).toContainText('Again and again')
  await picker.selectOption('none')
  await expect(btn(m, 'Add to-do')).toBeEnabled()
  await btn(m, 'Cancel').tap()
  await btn(m, 'Discard').tap()
  await expect(m).toBeHidden()
  await clean(p)
})
