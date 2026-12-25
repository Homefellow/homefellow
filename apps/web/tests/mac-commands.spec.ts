import { test, expect, start, btn, view, dialog, clean } from './helpers'

test('Mac modal editors keep the draft through global commands and handle Back and Save locally', async ({
  page: p,
}) => {
  await start(p, 'mac', 1480, 960)
  const v = view(p),
    m = dialog(v)
  await p.keyboard.press('Meta+Shift+e')
  const title = m.getByLabel('Title', { exact: true })
  await title.fill('Field trip draft')
  for (const key of [
    'Meta+k',
    'Control+1',
    'Meta+n',
    'Meta+Shift+t',
    'Meta+Alt+t',
    'Meta+,',
    'Meta+f',
  ]) {
    await p.keyboard.press(key)
    await expect(m).toHaveAccessibleName('New event')
    await expect(title).toHaveValue('Field trip draft')
    await expect(title).toBeFocused()
  }
  await p.keyboard.press('Meta+[')
  await expect(m).toHaveAccessibleName('Discard this event?')
  await p.keyboard.press('Meta+k')
  await btn(m, 'Keep editing').click()
  await expect(title).toHaveValue('Field trip draft')
  await title.press('Meta+Enter')
  await expect(m).toHaveCount(0)
  await expect(btn(v, 'Undo')).toBeVisible()
  await btn(v, 'Undo').click()
  await clean(p)
})

test('Mac commands use the active Home, page, Settings and All To-Dos destinations', async ({
  page: p,
}) => {
  await start(p, 'mac', 1480, 960)
  const v = view(p),
    m = dialog(v),
    home = v.locator('.home'),
    menu = v.locator('.settingsMenu'),
    detail = v.locator('.settingsDetail')
  const press = (key: string) => p.keyboard.press('Meta+' + key)
  await press('4')
  await expect(home).toBeVisible()
  await press('f')
  const find = home.getByRole('searchbox')
  await expect(find).toBeFocused()
  await find.fill('Biscuit')
  await press('f')
  await expect(find).toBeFocused()
  await expect(find).toHaveValue('Biscuit')
  await expect(m).toHaveCount(0)
  await btn(home, /^Biscuit/)
    .first()
    .click()
  await expect(v.locator('.entityPage')).toContainText('Cocker spaniel')
  await press('e')
  await expect(m.getByLabel('Name', { exact: true })).toHaveValue('Biscuit')
  await press('[')
  await expect(m).toHaveCount(0)
  await press('[')
  await expect(find).toHaveValue('Biscuit')
  await p.keyboard.press('Escape')
  await expect(find).toHaveCount(0)
  await expect(home.locator('.cast')).toBeVisible()
  await press('n')
  await expect(m.getByRole('searchbox')).toBeFocused()
  await p.keyboard.press('Escape')
  await press(',')
  await expect(menu).toBeVisible()
  await press('f')
  await expect(menu.getByRole('searchbox')).toBeFocused()
  await btn(menu, 'Weather').click()
  await expect(btn(menu, 'Weather')).toHaveAttribute('aria-current', 'page')
  await press('[')
  await expect(detail).toContainText('First day of the week')
  await press(']')
  await expect(btn(menu, 'Weather')).toHaveAttribute('aria-current', 'page')
  await press('[')
  await btn(menu, 'Devices').click()
  await press(']')
  await expect(btn(menu, 'Devices')).toHaveAttribute('aria-current', 'page')
  await expect(btn(detail, 'Next setting')).toBeDisabled()
  await btn(detail, 'Done').click()
  await p.keyboard.press('Meta+Alt+t')
  await expect(v.locator('.taskSections')).toContainText('Biscuit')
  await press('[')
  await expect(btn(v.locator('nav'), 'Today')).toHaveAttribute('aria-current', 'page')
  await clean(p)
})

test('Mac Back during setup returns through the name entry and family steps without losing a saved person', async ({
  page: p,
}) => {
  await start(p, 'mac', 1480, 960, true)
  const v = view(p)
  await v.getByLabel('Household name').fill('The Riveras')
  await btn(v, 'Start a household').click()
  await expect(v.getByLabel('Your name')).toBeFocused()
  await v.getByLabel('Your name').fill('Sam')
  await btn(v, 'Add').click()
  await btn(v, 'Add a grown-up').click()
  await p.keyboard.press('Meta+[')
  await expect(btn(v, 'Sam You')).toBeVisible()
  await btn(v, 'Sam You').focus()
  await p.keyboard.press('Meta+[')
  await expect(v.getByLabel('Household name')).toHaveValue('The Riveras')
  await btn(v, 'Start a household').click()
  await expect(btn(v, 'Sam You')).toBeVisible()
  await clean(p)
})
