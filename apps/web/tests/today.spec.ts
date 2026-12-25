import {
  test,
  expect,
  view,
  start,
  btn,
  dialog,
  device,
  scene,
  clean,
  listsTab,
  openScenario,
} from './helpers'
import type { Locator } from '@playwright/test'

const card = (v: Locator, name: string) => v.getByRole('region', { name, exact: true })
const preset = (v: Locator, name: string) => btn(dialog(v), new RegExp('^' + name))
const starter = (v: Locator, name: string) =>
  btn(dialog(v).getByRole('group', { name: 'Starter layouts' }), new RegExp('^' + name))
async function apply(v: Locator, name: string) {
  await btn(v, 'Customize Today').click()
  await preset(v, name).click()
  await expect(dialog(v).getByRole('switch')).toHaveCount(0)
  await btn(dialog(v), 'Save').click()
  await expect(dialog(v)).toHaveCount(0)
}

test('Four Today layouts, per-person groups, shared filters and a remote layout change', async ({
  page: p,
}) => {
  await start(p, 'tablet', 1460, 1280)
  const v = view(p),
    m = dialog(v),
    board = v.locator('.board')
  await apply(v, 'By person')
  for (const name of ['Sam', 'Jo', 'Eli', 'Nora'])
    await expect(board.getByRole('heading', { name, exact: true })).toBeVisible()
  await expect(board.locator('.scheduleColumns').getByText('Dentist')).toBeVisible()
  await btn(v.locator('.filters'), 'Nora').click()
  await expect(board.locator('.scheduleColumns h3')).toHaveCount(1)
  await expect(board.getByRole('heading', { name: 'Nora', exact: true })).toBeVisible()
  await expect(board).not.toContainText('Dentist')
  await expect(board).toContainText('Soccer')
  await btn(v.locator('.filters'), 'All').click()
  await btn(p, 'Rotate').click()
  await apply(v, 'Three days')
  await expect(board).toContainText('Next 3 days')
  await expect(board).toContainText('Parent-teacher evening')
  await expect(board.locator('.choreDot.named')).toHaveCount(4)
  await device(p, 1)
  await expect(board).not.toContainText('Next 3 days')
  await device(p, 0)
  await expect(board).toContainText('Next 3 days')
  await apply(v, 'Just the basics')
  await expect(board.locator('.chores')).toHaveCount(0)
  await apply(v, 'Young family')
  await expect(board.locator('.chores')).toBeVisible()
  await apply(v, 'Automatic')
  await expect(board.locator('.schedule.size6x2')).toBeVisible()
  await btn(v.locator('nav'), 'Settings').click()
  await btn(v, 'Devices').click()
  await btn(v, /^Kitchen/).click()
  await btn(m, 'Today layout').click()
  await preset(v, 'Three days').click()
  await btn(m, 'Save').click()
  await device(p, 2)
  await expect(board).toContainText('Next 3 days')
  await btn(v.locator('.filters'), 'Eli').click()
  await expect(board.locator('.schedule')).not.toContainText('Soccer')
  await expect(board.locator('.schedule')).toContainText('Dentist')
  await device(p, 0)
  await btn(m, 'Close').click()
  await btn(v, 'Done').click()
  await expect(board).not.toContainText('Next 3 days')
  await expect(board).toContainText('Soccer')
  await clean(p)
})

test('Custom board keeps styles, size, order, note and visibility after reload', async ({ page: p }) => {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v),
    board = v.locator('.board')
  const custom = () => btn(v, 'Customize Today').click()
  await custom()
  const switches = m.getByRole('switch')
  await expect(switches).toHaveCount(6)
  for (const sw of await switches.all()) if (await sw.isChecked()) await sw.click()
  await expect(btn(m, 'Save')).toBeDisabled()
  await btn(m, 'Cancel').click()
  await custom()
  await card(m, 'Family photo').getByRole('switch').click()
  await card(m, 'Family note').getByRole('switch').click()
  await card(m, 'Groceries').getByLabel('Style').selectOption({ label: 'Two columns' })
  await card(m, 'Groceries').getByLabel('Size').selectOption({ label: 'Medium' })
  await card(m, 'To-dos').getByLabel('Style').selectOption({ label: 'Compact' })
  await btn(m, 'Move To-dos').click()
  await btn(m, 'Move To-dos up').click()
  await btn(m, 'Save').click()
  await expect(board.locator('.widget').first()).toHaveAttribute('data-origin', 'today:todos')
  await expect(board.locator('.widget').first()).toHaveAccessibleName('To-dos')
  await expect(board.locator('.groceries.size6x1 .twocol')).toBeVisible()
  await expect(board.locator('.photo')).toHaveCount(0)
  await expect(board.locator('.todoRow small')).toHaveCount(0)
  await board.getByRole('textbox', { name: 'Family note', exact: true }).fill('For the phone')
  await p.reload()
  await p.getByLabel('Layout', { exact: true }).selectOption('phone')
  await expect(board.getByRole('textbox', { name: 'Family note', exact: true })).toHaveValue(
    'For the phone',
  )
  await expect(board.locator('.widget').first()).toHaveAttribute('data-origin', 'today:todos')
  await expect(board.locator('.widget').first()).toHaveAccessibleName('To-dos')
  await clean(p)
})

test('A personal tablet keeps the private sticky note and grocery draft off its public layout', async ({
  page: p,
}) => {
  await start(p, 'mac')
  const v = view(p),
    m = dialog(v),
    note = v.locator('.board').getByRole('textbox', { name: 'Family note', exact: true })
  const detail = v.locator('.settingsDetail')
  await scene(p, 'pair')
  await btn(detail, 'Jo').click()
  await detail.getByLabel('Device type').selectOption('tablet')
  await detail.getByLabel('Device name').fill('Kitchen tablet')
  await btn(detail, 'Join local device').click()
  await btn(detail, 'Open this device').click()
  await btn(v, 'Customize').click()
  await card(m, 'Family note').getByRole('switch').click()
  await expect(note).toBeVisible()
  await btn(m, 'Done').click()
  await note.fill('A private idea')
  await v.getByLabel('Add to Groceries').fill('A surprise')
  await expect(v.getByLabel('Add to Groceries')).toHaveValue('A surprise')
  await scene(p, 'settings')
  await btn(v, 'Devices').click()
  await btn(v, /^Kitchen tablet/).click()
  await m.getByRole('switch', { name: 'Family Screen' }).click()
  await expect(v).not.toContainText('A private idea')
  await btn(v, 'Add to Groceries').click()
  await expect(m.getByRole('textbox')).toHaveValue('')
  await btn(m, 'Close').click()
  await btn(v, 'Leave a note on this device').click()
  await m.getByLabel('Note on this device').fill('Welcome home')
  await btn(m, 'Save').click()
  await expect(v.locator('.widget.note')).toContainText('Welcome home')
  await btn(v.locator('nav'), listsTab).click()
  await expect(v).not.toContainText('Birthday gifts')
  await btn(v, 'Back to the app').click()
  await expect(note).toHaveValue('A private idea')
  await expect(v.getByLabel('Add to Groceries')).toHaveValue('A surprise')
  await clean(p)
})

test('Mac Customize applies a preset, changes a style on the card and keeps the live layout after Escape and reload', async ({
  page: p,
}) => {
  await start(p, 'mac', 1512, 982)
  const v = view(p),
    m = dialog(v),
    board = v.locator('.board'),
    customize = btn(v, 'Customize')
  await customize.click()
  await expect(m).toHaveAccessibleName('Customize Today')
  for (const name of ['Groceries', 'Chores']) {
    await expect(card(board, name + ' preview')).toBeVisible()
    await expect(card(v, name)).toHaveCount(1)
  }
  await expect(customize).toHaveAttribute('aria-expanded', 'true')
  await expect(btn(m, 'Reset to default')).toHaveCount(0)
  await expect(starter(v, 'Young family')).toHaveAttribute('aria-pressed', 'true')
  await starter(v, 'Three days').click()
  await expect(board).toContainText('Next 3 days')
  await expect(starter(v, 'Three days')).toHaveAttribute('aria-pressed', 'true')
  const calendar = card(m, 'Calendar')
  await p.setViewportSize({ width: 800, height: 600 })
  await btn(board, 'Switch Calendar style, Three days').click()
  await expect(btn(calendar, 'Timeline')).toHaveAttribute('aria-pressed', 'true')
  await p.setViewportSize({ width: 1512, height: 982 })
  await expect(board).not.toContainText('Next 3 days')
  await expect(btn(calendar, 'Timeline')).toHaveAttribute('aria-pressed', 'true')
  await expect(starter(v, 'Three days')).toHaveAttribute('aria-pressed', 'false')
  await btn(calendar, 'By person').click()
  await expect(board.locator('.byPersonSchedule')).toBeVisible()
  await btn(card(m, 'Groceries'), 'Two columns').click()
  await btn(card(m, 'Groceries'), 'Medium').click()
  await expect(board.locator('.groceries.size6x1 .twocol')).toBeVisible()
  await btn(m, 'Move Chores up').press('Enter')
  await expect(btn(m, 'Move Chores down')).toBeFocused()
  await expect(m.getByRole('region').first()).toHaveAccessibleName('Chores')
  await p.keyboard.press('Escape')
  await expect(m).toHaveCount(0)
  await expect(customize).toBeFocused()
  await expect(btn(board, /Switch .* style/)).toHaveCount(0)
  await p.reload()
  await expect(board.locator('.byPersonSchedule')).toBeVisible({ timeout: 15000 })
  await expect(board.locator('.groceries.size6x1 .twocol')).toBeVisible()
  await customize.click()
  await expect(m.getByRole('region').first()).toHaveAccessibleName('Chores')
  await btn(m, 'Reset to default').click()
  await expect(board.locator('.byPersonSchedule')).toHaveCount(0)
  await expect(board.locator('.schedule.size6x2')).toBeVisible()
  await expect(btn(m, 'Reset to default')).toHaveCount(0)
  await expect(starter(v, 'Young family')).toHaveAttribute('aria-pressed', 'true')
  // Reload restores automatic layout. Folding to a handheld closes the
  // live drawer and returns to the Save and Cancel controls.
  await p.setViewportSize({ width: 608, height: 700 })
  await expect(m).toHaveCount(0)
  await expect(btn(board, /Switch .* style/)).toHaveCount(0)
  await btn(v, 'Customize Today').click()
  await expect(btn(m, 'Save')).toBeVisible()
  await btn(m, 'Cancel').click()
  await clean(p)
})

test('A narrow Mac window keeps the weekday, the live controls and each style on the board in reach', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 800, height: 600 })
  await p.clock.setFixedTime(new Date('2026-12-14T18:58:00Z'))
  await openScenario(p, '/?scene=today&layout=mac&fit=1')
  const v = view(p),
    m = dialog(v),
    board = v.locator('.board'),
    calendar = card(m, 'Calendar'),
    customize = btn(v, 'Customize')
  await customize.click()
  await expect(btn(board, 'Switch Calendar style, Timeline')).toBeVisible()
  await expect(v.locator('.viewport')).toHaveJSProperty('clientWidth', 800)
  await p.setViewportSize({ width: 608, height: 700 })
  await expect(v.locator('.viewport')).toHaveJSProperty('clientWidth', 608)
  const heading = v.locator('.dateTitle h1')
  await expect(heading).toHaveText('Monday')
  expect(await heading.evaluate((el) => el.clientHeight)).toBeLessThan(45)
  await btn(board, 'Switch Calendar style, Timeline').click()
  await expect(btn(calendar, 'By person')).toHaveAttribute('aria-pressed', 'true')
  await btn(m, 'Reset to default').click()
  await customize.click()
  await expect(m).toHaveCount(0)
  await clean(p)
})

test('Closing Customize finishes rearranging cards before a person can start typing a grocery draft', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 1380, height: 960 })
  await openScenario(p, '/?scene=today&layout=mac&fit=1')
  const v = view(p),
    m = dialog(v)
  await btn(v, 'Customize').click()
  await card(m, 'Family note').getByRole('switch').click()
  await expect(v.locator('.boardRows.tight')).toHaveCount(1)
  // WebKit can deliver focus and the first input between layout and the
  // observer callback. Confirm the first field after closing survives it.
  const stable = await btn(m, 'Done').evaluate(async (button) => {
    const pane = button.closest('.pane')!
    ;(button as HTMLButtonElement).click()
    await Promise.resolve()
    const field = pane.querySelector<HTMLInputElement>('.board .groceries input')
    if (!field || button.isConnected) return false
    field.focus()
    await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))
    return document.activeElement === field && field.isConnected
  })
  expect(stable).toBe(true)
  await expect(v.locator('.boardRows.tight')).toHaveCount(0)
  await p.keyboard.type('Apples')
  await expect(v.getByLabel('Add to Groceries')).toHaveValue('Apples')
  await clean(p)
})

test('The Mac board stays local to the selected device and a shared copy still asks for its code', async ({
  page: p,
}) => {
  await start(p, 'mac', 1280, 800)
  const v = view(p),
    m = dialog(v),
    board = v.locator('.board')
  await device(p, 3)
  await btn(v, 'Customize').click()
  await starter(v, 'Three days').click()
  await expect(board).toContainText('Next 3 days')
  await btn(m, 'Close Customize').click()
  await device(p, 0)
  await expect(board).not.toContainText('Next 3 days')
  await device(p, 3)
  await expect(board).toContainText('Next 3 days')
  await btn(v, 'Customize').click()
  await device(p, 2)
  await expect(btn(v, 'Reset to default')).toHaveCount(0)
  await expect(btn(board, /Switch .* style/)).toHaveCount(0)
  await btn(v, 'Customize Today').click()
  await expect(m.getByLabel('Grown-up code')).toBeVisible()
  await preset(v, 'Three days').click()
  await expect(btn(m, 'Save')).toBeDisabled()
  await btn(m, 'Cancel').click()
  await expect(board).not.toContainText('Next 3 days')
  await clean(p)
})

test('Today shows my assignments, keeps my ticks until leaving and keeps All to-dos household-wide', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p)
  const tasks = v.locator('.widget.todos')
  const check = (name: string) => tasks.getByRole('checkbox', { name: 'Complete ' + name })
  const stamps = check('Buy stamps')
  await expect(tasks).toContainText('Pack Eli’s swim bag')
  await expect(tasks).not.toContainText('Book Biscuit')
  await stamps.click()
  const held = tasks.getByRole('checkbox', { name: /Not done after all .*Buy stamps/ })
  await expect(held).toBeChecked()
  await device(p, 1)
  await expect(tasks).not.toContainText('Buy stamps')
  await expect(tasks).toContainText('Book Biscuit')
  await expect(tasks).not.toContainText('Pack Eli’s swim bag')
  await device(p, 2)
  await expect(tasks).not.toContainText('Buy stamps')
  await expect(tasks).toContainText('Book Biscuit')
  await expect(tasks).toContainText('Pack Eli’s swim bag')
  await device(p, 0)
  await expect(held).toBeChecked()
  await held.click()
  await expect(stamps).not.toBeChecked()
  await stamps.click()
  await btn(v, 'Undo').click()
  await expect(stamps).not.toBeChecked()
  await stamps.click()
  await btn(tasks, 'All to-dos').click()
  await expect(v.locator('.taskSections')).toContainText('Book Biscuit')
  await expect(btn(v.locator('nav'), 'Planner')).toHaveAttribute('aria-current', 'page')
  await btn(v, 'Back').click()
  await expect(v.locator('.calendar')).toBeVisible()
  await btn(v.locator('nav'), 'Today').click()
  await expect(tasks).not.toContainText('Buy stamps')
  await clean(p)
})
test('A repeating completion announces the next week, can be taken back and clears after another person takes it back', async ({
  page: p,
}) => {
  await start(p, 'tablet', 1512, 1180)
  const v = view(p)
  const tasks = v.locator('.widget.todos')
  const groom = tasks.getByRole('checkbox', { name: 'Complete Take Biscuit to the groomer' })
  await groom.click()
  await expect(v.getByRole('status')).toContainText('Next is the week of February 7')
  await expect(tasks.getByRole('checkbox', { name: /Not done after all .*groomer/ })).toBeChecked()
  await device(p, 1)
  await scene(p, 'todos')
  const section = v.locator('.taskSections')
  const appointment = btn(section, /^Take Biscuit to the groomer/)
  await expect(appointment).toContainText('next the week of February 7')
  await expect(appointment).toContainText('Target date February 8')
  await appointment.click()
  await btn(dialog(v), 'Not done after all').click()
  await device(p, 0)
  await expect(groom).not.toBeChecked()
  await groom.click()
  await btn(v, 'Undo').click()
  await expect(groom).not.toBeChecked()
  await clean(p)
})
