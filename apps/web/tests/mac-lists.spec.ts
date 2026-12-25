import { test, expect, view, start, btn, dialog, device, clean, listsTab } from './helpers'

test('Mac creates a private list under +, keeps its draft through resize and leaves it off the shared screen', async ({
  page: p,
}) => {
  await start(p, 'mac', 1520, 920)
  const v = view(p),
    m = dialog(v),
    index = v.locator('.listIndex'),
    plus = btn(index, 'New list')
  await btn(v.locator('nav'), listsTab).click()
  await plus.click()
  const name = m.getByLabel('Name')
  await expect(name).toBeFocused()
  await expect(btn(m, 'Picture list')).toHaveAttribute('aria-pressed', 'true')
  await expect(btn(m, 'Add list')).toBeDisabled()
  await m.evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)))
  const add = await plus.boundingBox(),
    pop = await m.boundingBox()
  expect(Math.abs(pop!.x + pop!.width / 2 - add!.x - add!.width / 2)).toBeLessThan(4)
  expect(pop!.y - add!.y - add!.height).toBeGreaterThan(2)
  expect(pop!.y - add!.y - add!.height).toBeLessThan(18)
  await p.keyboard.press('Escape')
  await expect(plus).toBeFocused()
  await p.keyboard.press('Meta+n')
  await expect(name).toBeFocused()
  await name.fill('The Riveras’ very long birthday shopping list for the lake')
  await btn(m, 'Picture gift').click()
  await m.getByRole('switch', { name: /Private/ }).check()
  await p.setViewportSize({ width: 900, height: 640 })
  await expect(name).toHaveValue(/Riveras/)
  await expect(m).toBeInViewport({ ratio: 0.99 })
  await expect(btn(m, 'Add list')).toBeInViewport()
  await btn(m, 'Add list').click()
  const current = btn(index, /^The Riveras/)
  await expect(current).toHaveAttribute('aria-pressed', 'true')
  await expect(current).toBeInViewport()
  const input = v.getByRole('textbox', { name: /Add to The Riveras/ })
  await expect(v.locator('.listEmpty')).toContainText('Nothing on this list yet')
  await input.fill('Teal ribbon')
  await input.press('Enter')
  await expect(v.getByRole('checkbox', { name: 'Teal ribbon', exact: true })).toBeVisible()
  await v.getByRole('checkbox', { name: 'Teal ribbon', exact: true }).click()
  await expect(v.locator('.listEmpty')).toContainText('All clear')
  await expect(v.locator('.listEmpty')).toContainText('Type above to add the next thing.')
  await btn(v.locator('.shopping'), 'Clear').click()
  await expect(v.locator('.listEmpty')).toContainText('add something again with one click')
  await btn(v, 'Add Teal ribbon').click()
  await expect(v.locator('.listEmpty')).toHaveCount(0)
  await expect(btn(v, 'Share')).toHaveCount(0)
  await clean(p)
  await device(p, 2)
  await btn(v.locator('nav'), listsTab).click()
  await expect(v).not.toContainText('birthday shopping list')
  await expect(v).not.toContainText('Teal ribbon')
  await device(p, 0)
  await p.setViewportSize({ width: 1520, height: 920 })
  await expect(current).toBeInViewport()
  await expect(v.getByRole('checkbox', { name: 'Teal ribbon', exact: true })).toBeVisible()
  await clean(p)
})

test('Mac grocery names tick and restore, contextual actions edit, and only cleared items return as chips', async ({
  page: p,
}) => {
  await start(p, 'mac', 1520, 920)
  const v = view(p),
    m = dialog(v),
    shop = v.locator('.shopping'),
    open = shop.locator('.ruled'),
    done = shop.locator('.checkedRows')
  await btn(v.locator('nav'), listsTab).click()
  await expect(done.locator('.listRow')).toHaveCount(4)
  await expect(shop.locator('.regulars')).toHaveCount(0)
  await open.getByRole('checkbox', { name: 'Cheddar', exact: true }).locator('.face').click()
  await expect(done.locator('.listRow')).toHaveCount(5)
  await done.getByRole('checkbox', { name: 'Cheddar', exact: true }).click()
  await expect(open.getByRole('checkbox', { name: 'Cheddar', exact: true })).toBeVisible()
  await open.getByRole('checkbox', { name: 'Cheddar', exact: true }).press('Shift+F10')
  await expect(m).toContainText('Added by Jo')
  await btn(m, 'Edit').click()
  await m.getByLabel('Item', { exact: true }).fill('Sharp cheddar')
  await btn(m, 'Save').click()
  await expect(open.getByRole('checkbox', { name: 'Sharp cheddar', exact: true })).toBeVisible()
  // The core replaces an item whose words change in the same log entry.
  await btn(open, 'Details for Sharp cheddar').click()
  await expect(m).toContainText('Added by Sam')
  await p.keyboard.press('Escape')
  await open.getByRole('checkbox', { name: 'Sharp cheddar', exact: true }).click({ button: 'right' })
  await expect(m).toContainText('Added by Sam')
  await p.keyboard.press('Escape')
  await btn(shop, 'Clear').click()
  await expect(done).toHaveCount(0)
  await btn(shop.locator('.regulars'), 'Add Yogurt').click()
  await expect(open.getByRole('checkbox', { name: 'Yogurt', exact: true })).toBeVisible()
  await expect(btn(shop.locator('.regulars'), 'Add Yogurt')).toHaveCount(0)
  await clean(p)
})

test('Mac keyboard selection, menu on another list, delete confirmation and Undo preserve the open list', async ({
  page: p,
}) => {
  await start(p, 'mac', 1520, 920)
  const v = view(p),
    m = dialog(v),
    index = v.locator('.listIndex'),
    shop = v.locator('.shopping')
  await btn(v.locator('nav'), listsTab).click()
  const groc = btn(index, /^Groceries/),
    gifts = btn(index, /^Birthday gifts/),
    costco = btn(index, /^Costco/)
  await groc.press('ArrowDown')
  await expect(gifts).toBeFocused()
  await expect(shop.locator('h1')).toContainText('Birthday gifts')
  await gifts.press('ArrowDown')
  await expect(costco).toBeFocused()
  await expect(shop.locator('h1')).toHaveText('Costco')
  await groc.click({ button: 'right' })
  await expect(btn(m, 'Edit list')).toBeVisible()
  await expect(btn(m, 'Delete list')).toHaveCount(0)
  await p.keyboard.press('Escape')
  await expect(groc).toBeFocused()
  await expect(costco).toHaveAttribute('aria-pressed', 'true')
  await btn(index, 'Manage Packing for the lake').click()
  await btn(m, 'Delete list').click()
  await expect(m).toContainText('Delete Packing for the lake?')
  await btn(m, 'Cancel').click()
  await expect(m).toHaveCount(0)
  await expect(index).toContainText('Packing for the lake')
  await btn(index, /^Packing for/).press('Shift+F10')
  await btn(m, 'Delete list').click()
  await btn(m, 'Delete Packing for the lake').click()
  await expect(index).not.toContainText('Packing for the lake')
  await expect(shop.locator('h1')).toHaveText('Costco')
  await btn(v, 'Undo').click()
  await expect(index).toContainText('Packing for the lake')
  await expect(shop.locator('h1')).toHaveText('Costco')
  await clean(p)
})
