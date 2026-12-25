import {
  test,
  expect,
  view,
  btn,
  clean,
  start,
  scene,
  device,
  dialog,
  listsTab,
  openLists,
} from './helpers'

test('A shared screen goes to Nora. Switching back hides her open list and Ask until it is hers again', async ({
  page: p,
}) => {
  await start(p, 'phone', 1540, 960)
  await btn(p, 'Side by side').click()
  const own = p.locator('[data-device="0"]'),
    wall = p.locator('[data-device="2"]'),
    m = dialog(own)
  const shared = m.getByRole('switch', { name: /^Shared by the household/ })
  await scene(p, 'devices')
  await btn(m, /^Kitchen/).click()
  await expect(m).toContainText('Always on')
  await shared.uncheck()
  await expect(wall).toContainText('Which one are you?')
  await expect(btn(wall, 'Sam')).toHaveCount(0)
  await expect(btn(wall, 'Jo')).toHaveCount(0)
  await btn(wall, 'Nora').click()
  await expect(btn(wall, 'Ask')).toBeVisible()
  await openLists(wall)
  await expect(wall).toContainText('Birthday gifts')
  await shared.check()
  await expect(wall).not.toContainText('Birthday gifts')
  await expect(btn(wall, 'Ask')).toHaveCount(0)
  await expect(btn(wall, 'Back to the app')).toHaveCount(0)
  await btn(wall.locator('nav'), listsTab).click()
  await expect(wall).toContainText('Groceries')
  await expect(wall).not.toContainText('Birthday gifts')
  await expect(m).toContainText('return it to Nora')
  await shared.uncheck()
  await expect(btn(wall, 'Ask')).toBeVisible()
  await expect(m).toContainText('Belongs toNora')
  await p.reload()
  await device(p, 2)
  await scene(p, 'settings')
  await expect(view(p)).toContainText('Nora · This device')
  await clean(p)
})

test('Make an existing child tablet shared while it is offline. Phones cannot be shared and a child cannot choose a different role', async ({
  page: p,
}) => {
  await start(p, 'tablet')
  const v = view(p),
    m = dialog(v),
    shared = m.getByRole('switch', { name: /^Shared by the household/ })
  await scene(p, 'pair')
  const detail = v.locator('.settingsDetail')
  await btn(detail, /A child’s phone/).click()
  await btn(detail, 'Eli').click()
  await detail.getByLabel('Device type').selectOption('tablet')
  await detail.getByLabel('Device name').fill('Den tablet')
  await btn(detail, 'Join local device').click()
  await btn(detail, 'Open this device').click()
  await scene(p, 'devices')
  await expect(v).toContainText('A grown-up can remove a phone')
  await expect(btn(v, /Set up a new phone/)).toHaveCount(0)
  await expect(btn(v, /Jo’s phone/)).toHaveCount(0)
  await btn(v, /Family Screen on this tablet/).click()
  await expect(shared).toHaveCount(0)
  await expect(btn(m, 'Remove device')).toHaveCount(0)
  await m.getByRole('switch', { name: 'Family Screen' }).click()
  await btn(v, 'Back to the app').click()
  await device(p, 0)
  await scene(p, 'devices')
  for (const name of [/^Eli’s phone/, /^Jo’s phone/]) {
    await btn(v, name).click()
    await expect(shared).toHaveCount(0)
    await expect(m.getByRole('switch', { name: 'Family Screen' })).toHaveCount(0)
    await btn(m, 'Close').click()
  }
  await btn(p, 'Pause sync').click()
  await btn(v, /^Den tablet/).click()
  await shared.check()
  await device(p, 4)
  await expect(btn(v, 'Ask')).toBeVisible()
  await btn(p, 'Resume sync').click()
  await expect(btn(v, 'Ask')).toHaveCount(0)
  await expect(btn(v, 'Back to the app')).toHaveCount(0)
  await expect(p.getByLabel('Layout', { exact: true })).toHaveValue('frame')
  await device(p, 0)
  await shared.uncheck()
  await device(p, 4)
  await expect(btn(v, 'Ask')).toBeVisible()
  await expect(btn(v, 'Back to the app')).toHaveCount(0)
  await clean(p)
})

test('A second phone comes across as mine. Confirm before swipe removal and return to the old Home while disconnected', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  await scene(p, 'devices')
  await expect(btn(m, /^Sam’s phone/)).toContainText('Here today')
  await btn(m, 'Set up a new phone of mine').click()
  await expect(m).not.toContainText('Who’s it for?')
  await expect(m).toContainText('Sam')
  await m.getByLabel('Device name').fill('Sam’s new phone')
  await btn(m, 'Join local device').click()
  await btn(m, 'Open this device').click()
  await expect(v).toContainText('Dentist')
  await scene(p, 'devices')
  const row = btn(m, /^Sam’s new phone/)
  await expect(row).toContainText('This device')
  await row.scrollIntoViewIfNeeded()
  const b = (await row.boundingBox())!
  await p.mouse.move(b.x + b.width * 0.83, b.y + b.height / 2)
  await p.mouse.down()
  await p.mouse.move(b.x + b.width * 0.28, b.y + b.height / 2, { steps: 9 })
  await p.mouse.up()
  await btn(m, 'Remove Sam’s new phone').click()
  await expect(m).toContainText('recovery code will change')
  await btn(m, 'Remove').click()
  await expect(v).toContainText('This device was removed')
  await btn(v, 'See what’s here').click()
  await expect(v).toContainText('Biscuit')
  await device(p, 0)
  await btn(v, 'Devices').click()
  await expect(m).not.toContainText('Sam’s new phone')
  await btn(m, 'Show removed devices').click()
  await expect(m).toContainText('Sam’s new phone')
  await clean(p)
})

test('Mac secondary click and keyboard both open device actions. Removal needs a connection and can be cancelled', async ({
  page: p,
}) => {
  await start(p)
  const v = view(p),
    m = dialog(v)
  await scene(p, 'devices')
  const jo = btn(v, /^Jo’s phone/)
  await jo.click({ button: 'right' })
  const menu = v.getByRole('group', { name: 'Actions for Jo’s phone' })
  await expect(btn(menu, 'Open')).toBeFocused()
  await p.keyboard.press('Escape')
  await expect(jo).toBeFocused()
  await jo.press('Shift+F10')
  await btn(menu, 'Open').click()
  await expect(m).toContainText('A grown-up’s own')
  await btn(m, 'Close').click()
  await btn(p, 'Pause sync').click()
  await jo.click({ button: 'right' })
  await btn(menu, 'Remove').click()
  await expect(btn(m, 'Remove')).toBeDisabled()
  await btn(p, 'Resume sync').click()
  await expect(btn(m, 'Remove')).toBeEnabled()
  await btn(m, 'Cancel').click()
  await expect(jo).toBeVisible()
  await clean(p)
})
