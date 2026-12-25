import { test, expect, openScenario, view, dialog, clean, btn } from './helpers'

test('A keyboard can read a task title and due date separately and open either task control', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 390, height: 844 })
  await openScenario(p, '/?scene=eli&fit=1')
  const v = view(p),
    m = dialog(v),
    title = 'Pack Eli’s swim bag',
    row = v.locator('.upcoming .activity').filter({ hasText: title })
  const task = btn(row, title),
    leaf = row.locator('.openLeaf')
  await expect(task).toHaveAccessibleName(title)
  await expect(task).toHaveAccessibleDescription('Due today · Sam')
  await expect(leaf).toHaveAccessibleName(/Today.*14/)
  await leaf.press('Enter')
  await expect(m).toContainText(title)
  await p.keyboard.press('Escape')
  await task.press('Space')
  await expect(m).toContainText(title)
  await p.keyboard.press('Escape')
  await expect(row.getByRole('checkbox')).not.toBeChecked()
  await clean(p)
})

test('The seven agenda buttons have full spoken dates and keep the active day and its activity on key navigation', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 390, height: 844 })
  await openScenario(p, '/?scene=calendar&fit=1')
  const v = view(p),
    strip = v.locator('.agendaWeek')
  const monday = btn(strip, 'Go to Monday, December 14, Something on')
  await expect(monday).toHaveAttribute('aria-current', 'date')
  await expect(strip.getByRole('button')).toHaveCount(7)
  await monday.press('ArrowRight')
  const tuesday = btn(strip, /Go to Tuesday, December 15/)
  await expect(tuesday).toBeFocused()
  await tuesday.press('Enter')
  await expect(tuesday).toHaveAttribute('aria-pressed', 'true')
  await clean(p)
})

test('A past Honda model includes its production limit when reviewing the choice by keyboard', async ({
  page: p,
}) => {
  await openScenario(p, '/?scene=hondaModel&layout=phone&fit=1')
  const m = dialog(view(p)),
    model = btn(m, 'Clarity')
  await model.focus()
  const until = await model.locator('small').innerText()
  expect(until).toMatch(/^Until \d{4}$/)
  await expect(model).toHaveAccessibleDescription(until)
  await model.press('Space')
  await expect(model).toHaveAttribute('aria-pressed', 'true')
  await clean(p)
})
for (const [scene, group] of [
  ['smoke', 'What battery do they take?'],
  ['water', 'Fuel'],
  ['service', 'Filter size, if you know it'],
  ['fridgeQuestion', 'Does it have a water filter?'],
]) {
  test(
    'The ' + scene + ' form groups its first questions directly under the item name',
    async ({ page: p }) => {
      await p.setViewportSize({ width: 390, height: 844 })
      await openScenario(p, '/?scene=' + scene + '&fit=1')
      const m = dialog(view(p))
      await expect(m.getByRole('heading', { level: 2, name: group, exact: true })).toBeVisible()
      await expect(m.locator('.entryFlow').getByRole('heading').first()).toHaveJSProperty(
        'tagName',
        'H1',
      )
      await clean(p)
    },
  )
}

test('Apps search leaves the description, shopping count and privacy distinct from each spoken name', async ({
  page: p,
}) => {
  await openScenario(p, '/?scene=apps&layout=phone&fit=1')
  const library = view(p).locator('.appLibrary')
  const lists = btn(library, 'Lists')
  await expect(lists).toHaveAccessibleDescription('Groceries and shared lists')
  const gifts = btn(library, 'Birthday gifts')
  await expect(gifts).toHaveAccessibleDescription('2 to get, private')
  await library.getByRole('searchbox').fill('birth')
  await expect(gifts).toHaveAccessibleName('Birthday gifts')
  await expect(gifts).toHaveAccessibleDescription('2 to get, private')
  await gifts.press('Enter')
  await expect(view(p).locator('.shopping')).toContainText('Birthday gifts')
  await clean(p)
})

test('Keyboard users can reach and scroll all of How Ask works, then return to Close', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 320, height: 568 })
  await openScenario(p, '/?scene=askHelp&layout=phone&fit=1')
  const m = dialog(view(p)),
    close = btn(m, 'Close'),
    article = m.locator('.sheetBody')
  await close.focus()
  await p.keyboard.press('Tab')
  await expect(article).toBeFocused()
  await p.keyboard.press('End')
  await expect
    .poll(() => article.evaluate((el) => el.scrollHeight - el.clientHeight - el.scrollTop))
    .toBeLessThan(2)
  await p.keyboard.press('Shift+Tab')
  await expect(close).toBeFocused()
  await close.press('Enter')
  await expect(m).toHaveCount(0)
  await clean(p)
})
