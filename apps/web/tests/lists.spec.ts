import { readFile } from 'node:fs/promises'
import {
  openScenario,
  test,
  expect,
  view,
  start,
  btn,
  dialog,
  device,
  clean,
  listsTab,
  openLists,
} from './helpers'
import type { Page, Locator } from '@playwright/test'

async function swipe(p: Page, el: Locator) {
  await el.scrollIntoViewIfNeeded()
  const b = (await el.boundingBox())!
  await p.mouse.move(b.x + b.width * 0.84, b.y + b.height / 2)
  await p.mouse.down()
  await p.mouse.move(b.x + b.width * 0.24, b.y + b.height / 2, { steps: 8 })
  await p.mouse.up()
}
test('List provenance, editing, drawer, swipe removal, undo, export and protected Groceries', async ({
  page: p,
}) => {
  await start(p, 'phone', 1320, 962)
  const v = view(p),
    m = dialog(v)
  await openLists(v)
  await btn(v, /^Groceries/).click()
  await expect(v.locator('.shopping')).toContainText('9 to get · 4 ticked off')
  await v.getByRole('checkbox', { name: 'Apples', exact: true }).press('Shift+F10')
  await expect(m).toContainText('Added by Jo')
  await btn(m, 'Edit').click()
  const inline = v.getByRole('form', { name: 'Edit item' })
  await expect(m).toHaveCount(0)
  await inline.getByLabel('Item', { exact: true }).fill('Gala apples')
  await btn(inline, 'Save').click()
  const apples = v.getByRole('checkbox', { name: 'Gala apples', exact: true })
  await swipe(p, apples)
  await btn(v, 'Remove Gala apples').click()
  await expect(apples).toHaveCount(0)
  await btn(v, 'Undo').click()
  await expect(apples).toBeVisible()
  await btn(v, '4 ticked off').click()
  await expect(v.getByRole('checkbox', { name: 'Bread' })).toBeChecked()
  await v.getByRole('checkbox', { name: 'Bread' }).click()
  await expect(v.getByRole('checkbox', { name: 'Bread' })).not.toBeChecked()
  await btn(v, '3 ticked off').click()
  await btn(v, 'Share').click()
  const exportText = await m.getByLabel('List to share').inputValue()
  expect(exportText).toMatch(/^Groceries\n• /)
  expect(exportText).toContain('• Gala apples')
  expect(exportText).toContain('• Bread')
  expect(exportText).not.toMatch(/Butter|Yogurt|Birthday|Bicycle/)
  const downloading = p.waitForEvent('download')
  await btn(m, 'Save as text').click()
  const file = await downloading
  expect(await readFile(await file.path(), 'utf8')).toEqual(exportText)
  await btn(m, 'Close').click()
  await btn(v, 'More').click()
  await expect(btn(m, 'Delete list')).toHaveCount(0)
  await btn(m, 'Edit list').click()
  await expect(m.getByRole('switch')).toHaveCount(0)
  await m.getByLabel('Name', { exact: true }).fill('Market run')
  await btn(m, 'Picture basket').click()
  await btn(m, 'Save').click()
  await expect(v.getByLabel('Add to Market run')).toBeVisible()
  await btn(v.locator('nav'), 'Today').click()
  await expect(v.getByLabel('Add to Market run')).toBeVisible()
  await device(p, 1)
  await expect(v.getByLabel('Add to Market run')).toBeVisible()
  await openLists(v)
  await btn(v, /^Birthday gifts/).click()
  await expect(btn(v, 'Share')).toHaveCount(0)
  await device(p, 3)
  await openLists(v)
  await btn(v, /^Market run/).click()
  await apples.click({ button: 'right' })
  // Core edit_list_item creates an item for the new normalized words.
  await expect(m).toContainText('Added by Sam')
  await expect(btn(m, 'Edit')).toHaveCount(0)
  await expect(btn(m, 'Remove')).toHaveCount(0)
  await btn(m, 'Close').click()
  await expect(v.locator('.swipeRow')).toHaveCount(0)
  await clean(p)
})

test('Mac deletes a list with Undo and the switcher remembers personal and wall orientations', async ({
  page: p,
}) => {
  await start(p, 'mac', 1450, 960)
  const v = view(p),
    nav = v.locator('nav'),
    m = dialog(v)
  await btn(nav, listsTab).click()
  await btn(v, /^Packing for the lake/).click()
  await btn(v.locator('.shopping'), 'More').click()
  await btn(m, 'Delete list').click()
  await expect(m).toContainText('Delete Packing for the lake?')
  await btn(m, 'Delete Packing for the lake').click()
  await expect(v.locator('.listIndex')).not.toContainText('Packing for the lake')
  await btn(v, 'Undo').click()
  await expect(v.locator('.listIndex')).toContainText('Packing for the lake')
  await device(p, 1)
  const layout = p.getByLabel('Layout', { exact: true })
  await layout.selectOption('phone')
  await btn(p, 'Rotate').click()
  await expect(v.locator('.viewport')).toHaveCSS('width', '874px')
  await device(p, 2)
  await expect(layout).toHaveValue('frame')
  await btn(p, 'Rotate').click()
  await expect(v.locator('.viewport')).toHaveCSS('width', '800px')
  await device(p, 1)
  await expect(layout).toHaveValue('phone')
  await expect(v.locator('.viewport')).toHaveCSS('width', '874px')
  await device(p, 2)
  await expect(v.locator('.viewport')).toHaveCSS('width', '800px')
  await layout.selectOption('tablet')
  await expect(p.getByLabel('Device', { exact: true })).toHaveValue('1')
  await clean(p)
})

test('Keyboard access to every grocery above an open drawer in small and large windows', async ({
  page: p,
}) => {
  for (const [layout, width, height] of [
    ['mac', 900, 640],
    ['tablet', 1210, 834],
    ['phone', 375, 667],
  ] as const) {
    await p.setViewportSize({ width, height })
    await openScenario(p, '/?scene=tickedItems&layout=' + layout + '&fit=1')
    const shopping = view(p).locator('.shopping')
    const rows = shopping.locator('.ruled [role=checkbox]')
    await expect(rows).toHaveCount(9, { timeout: 15000 })
    await p.keyboard.press('Tab')
    for (const row of await rows.all()) {
      await row.focus()
      await expect(row).toBeFocused()
      await expect
        .poll(async () =>
          row.evaluate((el) => {
            const target = el.getBoundingClientRect()
            const drawer = el
              .closest('.shopping')!
              .querySelector('.tickedDrawer')!
              .getBoundingClientRect()
            return (
              target.bottom <= drawer.top + 1 &&
              document
                .elementFromPoint(target.left + target.width / 2, target.top + target.height / 2)
                ?.closest('[role=checkbox]') === el
            )
          }),
        )
        .toBe(true)
    }
    await clean(p)
  }
})

test('Successive grocery entries keep focus and highlight the saved item. Children have no Undo for chips or checks', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p)
  const index = async () => {
    await openLists(v)
    await btn(v, /^Groceries/).click()
  }
  await index()
  const field = v.getByRole('textbox', { name: 'Add to Groceries' })
  await field.fill('Pears')
  await btn(v.locator('.addItem'), 'Add').click()
  await expect(field).toBeFocused()
  await expect(field).toHaveValue('')
  await expect(v.locator('.fresh')).toContainText('Pears')
  await expect(v.locator('.toast')).toHaveCount(0)
  await field.fill('Cherries')
  await field.press('Enter')
  await expect(field).toBeFocused()
  await expect(field).toHaveValue('')
  await expect(v.locator('.fresh')).toContainText('Cherries')
  await expect(v.locator('.regulars')).toHaveCount(0)
  await btn(v, '4 ticked off').click()
  await v.getByRole('checkbox', { name: 'Yogurt' }).click()
  await expect(btn(v, '3 ticked off')).toBeVisible()
  await v.getByRole('checkbox', { name: 'Yogurt' }).click()
  await btn(v, 'More').click()
  await btn(dialog(v), 'Clear ticked off').click()
  await expect(v.locator('.regulars button')).toHaveCount(4)
  await btn(v.locator('.regulars'), 'Add Yogurt').click()
  await expect(v.locator('.shopping').getByRole('status')).toContainText('Added Yogurt')
  await expect(v.locator('.toast')).toHaveCount(0)
  await btn(v, 'Undo').click()
  await expect(v.getByRole('checkbox', { name: 'Yogurt' })).toHaveCount(0)
  await device(p, 3)
  await index()
  await btn(v.locator('.regulars'), 'Add Yogurt').click()
  await expect(v.locator('.shopping').getByRole('status')).toContainText('Added Yogurt')
  await expect(btn(v, 'Undo')).toHaveCount(0)
  await expect(btn(v, /ticked off/)).toHaveCount(0)
  await v.getByRole('checkbox', { name: 'Pears' }).click()
  await expect(v.locator('.shopping').getByRole('status')).toContainText('Ticked off Pears')
  await expect(btn(v, 'Undo')).toHaveCount(0)
  await btn(v, '1 ticked off').click()
  await v.getByRole('checkbox', { name: 'Pears' }).click()
  await expect(v.locator('.fresh')).toContainText('Pears')
  await expect(btn(v, 'Undo')).toHaveCount(0)
  await clean(p)
})

test.describe('In-place list editing', () => {
  test.use({ hasTouch: true })
  for (const layout of ['phone', 'tablet']) {
    test(
      layout + ' keeps the edit with a remotely checked item and Undo retains its checkmark',
      async ({ page: p }) => {
        await start(p, layout, 1430, 1070)
        const v = view(p),
          menu = dialog(v)
        const groceries = async () => {
          await openLists(v, true)
          if (layout === 'phone') await btn(v, /^Groceries/).tap()
        }
        await groceries()
        await v.getByRole('checkbox', { name: 'Apples', exact: true }).press('Shift+F10')
        await btn(menu, 'Edit').tap()
        const edit = v.getByRole('form', { name: 'Edit item' })
        const item = edit.getByRole('textbox', { name: 'Item' })
        await expect(menu).toHaveCount(0)
        await expect(item).toBeFocused()
        await item.fill('  ')
        await expect(btn(edit, 'Save')).toBeDisabled()
        await item.fill('Gala apples')
        await btn(p, 'Rotate').tap()
        await expect(item).toHaveValue('Gala apples')
        await device(p, 2)
        await btn(v.locator('nav'), listsTab).tap()
        const checked = (name: string) => v.getByRole('checkbox', { name, exact: true })
        await checked('Apples').tap()
        await device(p, 0)
        await expect(v.locator('.checkedRows input')).toHaveValue('Gala apples')
        await item.press('Enter')
        await expect(checked('Gala apples')).toBeChecked()
        await expect(item).toHaveCount(0)
        await btn(v, 'Undo').tap()
        await expect(checked('Apples')).toBeChecked()
        await checked('Apples').press('Shift+F10')
        await btn(menu, 'Edit').tap()
        await item.fill('Honeycrisp')
        await btn(v, '5 ticked off').tap()
        await expect(item).toHaveCount(0)
        await btn(v, '5 ticked off').tap()
        await expect(item).toHaveValue('Honeycrisp')
        await item.press('Escape')
        await expect(edit).toHaveCount(0)
        await expect(checked('Apples')).toBeChecked()
        await expect(checked('Apples')).toBeFocused()
        await clean(p)
      },
    )
  }
  test('A second phone removing an item closes a stale edit without replacing the removed item', async ({
    page: p,
  }) => {
    await start(p, 'phone')
    const v = view(p)
    for (const person of [0, 1]) {
      await device(p, person)
      await openLists(v, true)
      await btn(v, /^Groceries/).tap()
      await v.getByRole('checkbox', { name: 'Cheddar', exact: true }).press('Shift+F10')
      await btn(dialog(v), person ? 'Remove' : 'Edit').tap()
      if (!person) await v.getByRole('textbox', { name: 'Item', exact: true }).fill('White cheddar')
    }
    await device(p, 0)
    await expect(v.getByRole('status')).toContainText('This item changed on another device')
    await expect(v.getByRole('form', { name: 'Edit item' })).toHaveCount(0)
    await expect(v.getByRole('checkbox', { name: /cheddar/i })).toHaveCount(0)
    await device(p, 1)
    await btn(v, 'Undo').tap()
    await device(p, 0)
    await expect(v.getByRole('checkbox', { name: 'Cheddar', exact: true })).toBeVisible()
    await clean(p)
  })
  test('The last item and both actions stay reachable above checked groceries at largest text', async ({
    page: p,
  }) => {
    await p.setViewportSize({ width: 375, height: 667 })
    await openScenario(p, '/?scene=tickedItems&layout=phone&fit=1&text=largest')
    const v = view(p),
      rows = v.locator('.ruled [data-list-item]')
    await expect(rows).toHaveCount(9, { timeout: 15000 })
    await rows.last().press('Shift+F10')
    await btn(dialog(v), 'Edit').tap()
    const edit = v.getByRole('form', { name: 'Edit item' })
    await expect(edit.locator('input')).toBeFocused()
    for (const control of [edit.locator('input'), btn(edit, 'Cancel'), btn(edit, 'Save')]) {
      await expect(control).toBeInViewport({ ratio: 1 })
      await expect(control).toBeVisible()
      await expect
        .poll(() =>
          control.evaluate((e) => {
            const box = e.getBoundingClientRect()
            return e.contains(document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2))
          }),
        )
        .toBeTruthy()
    }
    await btn(edit, 'Cancel').tap()
    await expect(rows).toHaveCount(9)
    await clean(p)
  })
})

test.describe('Touch shopping actions', () => {
  test.use({ hasTouch: true })
  test('At the largest type a swipe leaves the whole name and both actions above the drawer', async ({
    page: p,
  }) => {
    await p.setViewportSize({ width: 320, height: 568 })
    await openScenario(p, '/?scene=listSwipe&layout=phone&fit=1&text=largest')
    const v = view(p)
    const row = v.locator('.swipeRow').first()
    const name = row.getByRole('checkbox', { name: 'Cheddar' }).getByText('Cheddar')
    await expect(name).toBeVisible()
    const drawer = v.locator('.tickedDrawer')
    for (const control of [name, btn(row, 'Edit Cheddar'), btn(row, 'Remove Cheddar')]) {
      await expect(control).toBeInViewport({ ratio: 0.99 })
      await expect
        .poll(async () => {
          const box = (await control.boundingBox())!
          return box.y + box.height - (await drawer.boundingBox())!.y
        })
        .toBeLessThanOrEqual(1)
      expect(await control.evaluate((e) => e.scrollWidth - e.clientWidth)).toBeLessThanOrEqual(1)
    }
    await btn(row, 'Edit Cheddar').tap()
    await expect(v.getByRole('textbox', { name: 'Item', exact: true })).toHaveValue('Cheddar')
    await expect(row).not.toContainText('Cheddar')
    await expect(v.getByRole('checkbox', { name: 'Apples' })).not.toBeChecked()
    await clean(p)
  })
  for (const layout of ['phone', 'tablet']) {
    test(
      layout + ' holds without ticking, swipes either section, and restores with a tap on the face',
      async ({ page: p }) => {
        await start(p, layout, 1460, 1050)
        const v = view(p),
          m = dialog(v)
        await openLists(v, true)
        if (layout === 'phone') await btn(v, /^Groceries/).tap()
        const shopping = v.locator('.shopping')
        const apple = shopping.locator('.listTick[aria-label="Apples"]')
        await expect(apple).toHaveAccessibleDescription('Added by Jo')
        const touch = {
          pointerType: 'touch',
          pointerId: 2,
          isPrimary: true,
          button: 0,
          clientX: 165,
          clientY: 250,
        }
        await apple.dispatchEvent('pointerdown', touch)
        await expect(m).toContainText('Added by Jo')
        await apple.dispatchEvent('pointerup', touch)
        await apple.dispatchEvent('click', { detail: 1 })
        await p.keyboard.press('Escape')
        await expect(apple).not.toBeChecked()
        await swipe(p, apple)
        await expect(btn(v, 'Remove Apples')).toBeVisible()
        await expect(apple).not.toBeChecked()
        await btn(v, 'Edit Apples').tap()
        const editor = v.getByRole('form', { name: 'Edit item' })
        await expect(editor.locator('input')).toHaveValue('Apples')
        await btn(editor, 'Cancel').tap()
        await apple.getByText('Apples').tap()
        await btn(v, '5 ticked off').tap()
        await expect(apple).toBeChecked()
        await expect(v.locator('.toast')).toHaveCount(0)
        await swipe(p, apple)
        await expect(btn(v, 'Edit Apples')).toBeVisible()
        await expect(apple).toBeChecked()
        await btn(v, 'Remove Apples').tap()
        await expect(apple).toHaveCount(0)
        await btn(v, 'Undo').tap()
        await expect(apple).toBeChecked()
        await apple.locator('.face').tap()
        await expect(apple).not.toBeChecked()
        await expect(btn(v, '4 ticked off')).toBeVisible()
        await clean(p)
      },
    )
  }
  test('One row suggests six absent groceries in the same order on a phone, a Mac, Kitchen and a child’s phone', async ({
    page: p,
  }) => {
    await start(p, 'phone', 1450, 1030)
    const v = view(p)
    const shop = v.locator('.shopping')
    const chips = shop.getByRole('group', { name: 'Add again' }).getByRole('button')
    const names = () =>
      chips.evaluateAll((els) => els.map((el) => el.getAttribute('aria-label')!.slice(4)))
    const sameLine = async (count: number) => {
      await expect(chips).toHaveCount(count)
      const y = await chips.evaluateAll((buttons) =>
        buttons.map((b) => {
          const r = b.getBoundingClientRect()
          return Math.round(r.y + r.height / 2)
        }),
      )
      expect(Math.max(...y) - Math.min(...y)).toBeLessThanOrEqual(1)
      await chips.last().focus()
      await expect(chips.last()).toBeInViewport({ ratio: 0.99 })
    }
    const groceries = async () => {
      await openLists(v, true)
      await btn(v, /^Groceries/).tap()
    }
    await groceries()
    await expect(chips).toHaveCount(0)
    for (const name of ['Apples', 'Cheddar', 'Bananas', 'Milk']) {
      await shop.getByRole('checkbox', { name, exact: true }).tap()
      await expect(chips).toHaveCount(0)
    }
    await btn(v, '8 ticked off').tap()
    await btn(v, 'Clear').tap()
    await sameLine(6)
    const ranked = await names()
    expect(new Set(ranked).size).toBe(6)
    expect(ranked).toContain('Milk')
    await device(p, 1)
    await p.getByLabel('Layout', { exact: true }).selectOption('mac')
    await btn(v.locator('nav'), listsTab).click()
    await sameLine(6)
    expect(await names()).toEqual(ranked)
    await device(p, 2)
    await btn(v.locator('nav'), listsTab).tap()
    await sameLine(6)
    expect(await names()).toEqual(ranked)
    await chips.last().tap()
    await expect(shop.getByRole('checkbox', { name: ranked[5], exact: true })).toBeVisible()
    await sameLine(6)
    expect(await names()).not.toContain(ranked[5])
    await device(p, 3)
    await p.getByLabel('Layout', { exact: true }).selectOption('phone')
    await groceries()
    expect(await names()).not.toContain(ranked[5])
    await expect(shop.locator('.swipeRow')).toHaveCount(0)
    const field = shop.getByRole('textbox', { name: 'Add to Groceries' })
    await field.fill('  ' + ranked[0].toUpperCase() + '  ')
    await field.press('Enter')
    await expect(
      shop.getByRole('checkbox', { name: new RegExp('^' + ranked[0] + '$', 'i') }),
    ).toHaveCount(1)
    expect(await names()).not.toContain(ranked[0])
    await expect(btn(v, 'Undo')).toHaveCount(0)
    await clean(p)
  })

  test('An unnamed list asks for a name and a phone keeps unsent words across Hide keyboard and switching lists', async ({
    page: p,
  }) => {
    await start(p, 'phone', 375, 667)
    const v = view(p),
      m = dialog(v)
    await openLists(v, true)
    await btn(v, 'New list').tap()
    const name = m.getByLabel('Name', { exact: true })
    await expect(name).toBeFocused()
    await expect(btn(m, 'Give it a name')).toBeDisabled()
    await name.fill('Things to pack for the weekend')
    await btn(m, 'Add list').tap()
    const field = v.getByRole('textbox', { name: 'Add to Things to pack for the weekend' })
    await expect(field).toHaveAttribute('placeholder', 'Add')
    await field.fill('Fishing rods')
    await expect(btn(v, 'Voice entry')).toHaveCount(0)
    await btn(v, 'Hide keyboard').tap()
    await expect(field).not.toBeFocused()
    await expect(field).toHaveValue('Fishing rods')
    await field.tap()
    const list = v.locator('.ruled')
    await list.dispatchEvent('touchstart', { touches: [{ identifier: 1, clientX: 155, clientY: 400 }] })
    await list.dispatchEvent('touchmove', { touches: [{ identifier: 1, clientX: 155, clientY: 360 }] })
    await list.dispatchEvent('touchend')
    await expect(field).not.toBeFocused()
    await expect(field).toHaveValue('Fishing rods')
    await btn(v, 'Back').tap()
    await btn(v, /^Groceries/).tap()
    await expect(v.getByRole('textbox', { name: 'Add to Groceries' })).toHaveValue('')
    await btn(v, 'Back').tap()
    await btn(v, /^Things to pack/).tap()
    await expect(field).toHaveValue('Fishing rods')
    await btn(v.locator('.addItem'), 'Add').tap()
    await expect(field).toBeFocused()
    await expect(btn(v, 'Voice entry')).toBeVisible()
    await expect(v.getByRole('checkbox', { name: 'Fishing rods' })).toBeVisible()
    await clean(p)
  })
})
