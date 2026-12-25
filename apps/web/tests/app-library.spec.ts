import { test, expect, view, btn, dialog, start, clean, device, openScenario } from './helpers'
import type { Locator } from '@playwright/test'

const places = ['Today', 'Planner', 'Ask', 'Household', 'Apps']
const names = ['Lists', 'Chores', 'Address book', 'Photos']
const nav = (v: Locator) => v.locator('nav')
const library = (v: Locator) => v.locator('.appLibrary')
const links = (v: Locator) => v.locator('.appLinks')
const search = (v: Locator) => library(v).getByRole('searchbox')
async function changeApps(v: Locator, names: string[]) {
  await btn(library(v), 'Manage apps').click()
  const mac = await v.locator('.viewport.mac').count()
  const m = mac ? v.locator('.settingsDetail') : dialog(v)
  if (mac) await expect(m.locator('header h2')).toHaveText('Household apps')
  else await expect(m).toHaveAccessibleName('Household apps')
  for (const name of names) await m.getByRole('switch', { name, exact: true }).click()
  await btn(m, 'Done').click()
}

test('Mac keeps Settings over a withdrawn app and balances enabled and setup tiles as the sidebar folds', async ({
  page: p,
}) => {
  await start(p, 'mac', 960, 860)
  const v = view(p)
  const columns = () =>
    library(v)
      .locator('.appTiles')
      .evaluate((el) => getComputedStyle(el).gridTemplateColumns.split(' ').length)
  await btn(nav(v), 'Apps').click()
  await expect.poll(columns).toBe(2)
  await btn(nav(v), 'Toggle sidebar').click()
  await expect.poll(columns).toBe(4)
  await btn(nav(v), 'Toggle sidebar').click()
  await btn(links(v), 'Groceries').click()
  await expect(v.locator('.shopping')).toBeVisible()
  await p.keyboard.press('Meta+,')
  await btn(v.locator('.settingsMenu'), 'Household apps').click()
  const settings = v.locator('.settingsDetail')
  for (const name of names) await settings.getByRole('switch', { name, exact: true }).uncheck()
  await btn(settings, 'Done').click()
  await expect(library(v).locator('.appSetup')).toHaveCount(4)
  await expect.poll(columns).toBe(2)
  await changeApps(v, names)
  await expect(library(v).locator('.appTile')).toHaveCount(4)
  await expect(btn(links(v), 'Groceries')).toHaveAccessibleDescription('9 to get')
  await clean(p)
})

for (const [layout, width, height] of [
  ['phone', 320, 640],
  ['tablet', 834, 1194],
  ['tablet', 1194, 834],
  ['mac', 1280, 800],
] as const) {
  test.describe(layout + ' ' + width, () => {
    test.use({ hasTouch: layout !== 'mac' })
    test('Uses five permanent destinations, searches descriptions and lists and resumes the selected list', async ({
      page: p,
    }) => {
      await start(p, 'auto', width, height)
      const v = view(p),
        apps = btn(nav(v), 'Apps')
      await expect(v.locator('.viewport')).toHaveClass(new RegExp(layout))
      const main = nav(v).locator('[data-place]').filter({ hasNotText: 'Settings' })
      await expect(main.locator('span:not(.badge,.craneMark,.srOnly)').first()).toHaveText('Today')
      await expect
        .poll(() => main.evaluateAll((els) => els.slice(0, 5).map((el) => el.getAttribute('title'))))
        .toEqual(places)
      await apps.click()
      await expect(library(v).locator('.appTiles strong')).toHaveText(names)
      await expect(links(v).locator('.grow')).toHaveText(['Groceries', 'Birthday gifts', 'Costco'])
      await expect(btn(links(v), 'Birthday gifts')).toHaveAccessibleDescription('2 to get, private')
      for (const [term, app] of [
        [' contacts  ', 'Address book'],
        ['HOLIDAY CARDS', 'Address book'],
        ['shared lists', 'Lists'],
        ['Rewards', 'Chores'],
        ['frames', 'Photos'],
      ]) {
        await search(v).fill(term)
        await expect(library(v).locator('.appTiles strong')).toHaveText([app])
      }
      await p.keyboard.press('Control+f')
      await expect(search(v)).toBeFocused()
      await p.keyboard.insertText('LAKE')
      await expect(library(v).locator('.appTile')).toHaveCount(0)
      const packing = btn(links(v), 'Packing for the lake')
      await expect(packing).toHaveAccessibleDescription('5 to get')
      await packing.click()
      const entry = v.getByRole('textbox', { name: 'Add to Packing for the lake' })
      await entry.fill('Family camera')
      if (layout !== 'mac') await expect(apps).toHaveAttribute('aria-current', 'page')
      else await expect(nav(v).locator('[data-place=lists]')).toHaveAttribute('aria-current', 'page')
      await btn(nav(v), 'Household').click()
      await expect(v.locator('.home')).toBeVisible()
      await apps.click()
      await expect(entry).toHaveValue('Family camera')
      if (layout === 'phone') {
        await btn(v, 'Back').click()
        await expect(v.locator('.listIndex')).toBeVisible()
        await btn(v, 'Back').click()
        await expect(search(v)).toHaveValue('LAKE')
      }
      await apps.click()
      await expect(search(v)).toHaveValue('')
      await expect(links(v).locator('button')).toHaveCount(3)
      await clean(p)
    })
  })
}

test('Even a list with nothing left to buy is searchable. Retapping Apps clears the query and Back goes through the index', async ({
  page: p,
}) => {
  await start(p, 'phone', 375, 720)
  const v = view(p),
    apps = btn(nav(v), 'Apps')
  await apps.click()
  await btn(links(v), 'Birthday gifts').click()
  const remaining = v.locator('.shopping [role=checkbox][aria-checked=false]')
  await expect(remaining).toHaveCount(2)
  await remaining.first().click()
  await remaining.first().click()
  await apps.click()
  await expect(links(v).locator('.grow')).toHaveText(['Groceries', 'Costco', 'Packing for the lake'])
  await search(v).fill('birthday')
  await expect(btn(links(v), 'Birthday gifts')).toHaveAccessibleDescription('Nothing to get, private')
  await btn(links(v), 'Birthday gifts').click()
  await btn(v, 'Back').click()
  await expect(v.locator('.listIndex')).toContainText('Nothing to get')
  await btn(v, 'Back').click()
  await expect(search(v)).toHaveValue('birthday')
  await apps.click()
  await expect(search(v)).toHaveValue('')
  await clean(p)
})

test('A grown-up can discover and confirm an app, preserve its original contents, and keep setup off child and shared copies', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    apps = btn(nav(v), 'Apps')
  await apps.click()
  await btn(links(v), 'Groceries').click()
  const field = v.getByRole('textbox', { name: 'Add to Groceries' })
  await field.fill('Blue napkins')
  await field.press('Enter')
  await expect(v.getByRole('checkbox', { name: 'Blue napkins', exact: true })).toBeVisible()
  await apps.click()
  await changeApps(v, names)
  await expect(nav(v).locator('button')).toHaveText(places)
  await expect(library(v).locator('.appTile')).toHaveCount(0)
  await expect(library(v).locator('.appSetup')).toHaveCount(4)
  await expect(links(v)).toHaveCount(0)
  await expect(search(v)).toHaveAccessibleName('Search apps')
  await search(v).fill('holiday cards')
  await btn(library(v), 'Set up Address book').click()
  await expect(dialog(v)).toContainText('Contacts stay off shared devices and Family Screens.')
  await btn(dialog(v), 'Cancel').click()
  await expect(btn(library(v), 'Set up Address book')).toBeVisible()
  await device(p, 3)
  await apps.click()
  await expect(library(v)).toContainText('No apps enabled')
  await expect(btn(library(v), 'Manage apps')).toHaveCount(0)
  await expect(library(v).locator('.appSetup')).toHaveCount(0)
  await device(p, 2)
  await expect(library(v)).toHaveCount(0)
  await expect(nav(v)).not.toContainText(/Address book|Photos|Lists|Chores/)
  await device(p, 0)
  await btn(library(v), 'Set up Address book').click()
  await btn(dialog(v), 'Turn On').click()
  await expect(search(v)).toHaveValue('')
  await expect(btn(library(v), 'Address book')).toBeVisible()
  await expect(btn(library(v), 'Photos')).toHaveCount(0)
  await device(p, 1)
  await apps.click()
  await btn(library(v), 'Set up Lists').click()
  await btn(dialog(v), 'Turn On').click()
  await expect(btn(links(v), 'Groceries')).toHaveAccessibleDescription('10 to get')
  await btn(links(v), 'Groceries').click()
  await expect(v.getByRole('checkbox', { name: 'Blue napkins', exact: true })).toBeVisible()
  await device(p, 0)
  await btn(links(v), 'Groceries').click()
  await expect(v.getByRole('checkbox', { name: 'Blue napkins', exact: true })).toBeVisible()
  await device(p, 3)
  await expect(library(v).locator('.appTiles strong')).toHaveText(['Lists', 'Address book'])
  await expect(btn(library(v), 'Set up Photos')).toHaveCount(0)
  await expect(btn(library(v), 'Manage apps')).toHaveCount(0)
  await clean(p)
})

test('Concurrent setup closes an obsolete prompt and withdrawing the open app clears the detail and its sheet', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    apps = btn(nav(v), 'Apps')
  await apps.click()
  await changeApps(v, ['Lists'])
  await btn(library(v), 'Set up Lists').click()
  await expect(dialog(v)).toContainText('Turn on Lists?')
  await device(p, 1)
  await apps.click()
  await changeApps(v, ['Lists'])
  await device(p, 0)
  await expect(dialog(v)).toHaveCount(0)
  await btn(links(v), 'Groceries').click()
  await v.getByRole('checkbox', { name: 'Apples', exact: true }).press('Shift+F10')
  await expect(dialog(v)).toContainText('Added by Jo')
  await device(p, 1)
  await changeApps(v, ['Lists'])
  await device(p, 0)
  await expect(dialog(v)).toHaveCount(0)
  await expect(v.locator('.shopping')).toHaveCount(0)
  await expect(btn(library(v), 'Set up Lists')).toBeVisible()
  await clean(p)
})

test('Deep list links and Today’s grocery shortcut have the same two Back steps', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 390, height: 844 })
  const v = view(p),
    apps = btn(nav(v), 'Apps')
  for (const path of ['groceries', 'today']) {
    await openScenario(p, '/?scene=' + path + '&layout=phone')
    if (path === 'today') await btn(v.locator('.widget.groceries'), 'Open list').click()
    await expect(v.locator('.shopping')).toBeVisible()
    await expect(apps).toHaveAttribute('aria-current', 'page')
    await btn(v, 'Back').click()
    await expect(v.locator('.listIndex')).toBeVisible()
    await btn(v, 'Back').click()
    await expect(library(v)).toBeVisible()
  }
  await clean(p)
})

test('Mac and tablet numeric shortcuts open the right destination, skip disabled apps and restore the sidebar choice', async ({
  page: p,
}) => {
  await start(p, 'mac')
  const v = view(p)
  const press = async (n: number) => {
    await v.locator('.device').focus()
    await p.keyboard.press('Meta+' + n)
  }
  for (const n of [2, 3, 4, 5, 6, 7, 8, 9, 1]) {
    await press(n)
    await expect(nav(v).locator('[aria-current=page]')).toHaveAttribute(
      'title',
      [...places, ...names][n - 1],
    )
  }
  await btn(nav(v), 'Edit shortcuts').click()
  await btn(dialog(v), 'Chores').click()
  await btn(dialog(v), 'Close').click()
  await expect(nav(v).locator('[data-place=chores]')).toBeVisible()
  await press(5)
  await expect(v.locator('.collectionList')).toBeVisible()
  await press(5)
  await expect(library(v).locator('.appTiles strong')).toHaveText([
    'Chores',
    'Lists',
    'Address book',
    'Photos',
  ])
  await changeApps(v, ['Photos'])
  await press(9)
  await expect(library(v)).toBeVisible()
  await btn(nav(v), 'Toggle sidebar').click()
  await expect(nav(v).locator('[data-place=lists]')).toHaveCount(0)
  await press(6)
  await expect(v.locator('.listIndex')).toBeVisible()
  await expect(btn(nav(v), 'Apps')).toHaveAttribute('aria-current', 'page')
  await p.getByLabel('Layout', { exact: true }).selectOption('tablet')
  await press(3)
  await expect(btn(nav(v), 'Ask')).toHaveAttribute('aria-current', 'page')
  await press(8)
  await expect(v.locator('.contactList')).toBeVisible()
  await press(9)
  await expect(v.locator('.contactList')).toBeVisible()
  await clean(p)
})
