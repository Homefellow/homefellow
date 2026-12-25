import { openScenario, test, expect, view, dialog, btn, clean, start, device } from './helpers'
import type { Page, Locator } from '@playwright/test'

// Emulate just the visual viewport change, including the offset some phone
// browsers use when scrolling a text field above the keyboard.
async function visibleArea(p: Page, height: number, top = 0, scale = 1) {
  await p.evaluate(
    ({ height, top, scale }) => {
      const v = visualViewport!
      Object.defineProperties(v, {
        height: { configurable: true, value: height },
        offsetTop: { configurable: true, value: top },
        scale: { configurable: true, value: scale },
      })
      v.dispatchEvent(new Event('resize'))
      v.dispatchEvent(new Event('scroll'))
    },
    { height, top, scale },
  )
}
async function reachable(field: Locator, top: number, height: number) {
  await expect
    .poll(() =>
      field.evaluate(
        (el, { top, height }) => {
          const b = el.getBoundingClientRect()
          const x = b.left + b.width / 2,
            y = b.top + b.height / 2
          const hit = document.elementFromPoint(x, y)
          return b.height > 0 && y >= top && y <= top + height && !!hit && el.contains(hit)
        },
        { top, height },
      ),
    )
    .toBe(true)
}

test.use({ hasTouch: true, isMobile: true, reducedMotion: 'reduce' })
test('Adding groceries from Today keeps the field above the keyboard and the date and filter row pinned', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 390, height: 844 })
  await openScenario(p, '/?scene=today&layout=phone&fit=1')
  const v = view(p),
    head = v.locator('.boardHeader'),
    entry = v.getByRole('textbox', { name: 'Add to Groceries' })
  const panel = v.locator('.scroll')
  await expect(btn(head, 'Sam')).toBeVisible()
  await entry.tap()
  await reachable(entry, 0, 844)
  await expect(head).toBeInViewport({ ratio: 1 })
  await expect(v.locator('.connect')).not.toBeInViewport()
  await visibleArea(p, 364, 50)
  await expect(p.locator('#root')).toHaveAttribute('data-keyboard', 'open')
  for (const text of ['Apricots', 'Muesli', 'Strawberries', 'Buns']) {
    await entry.fill(text)
    await entry.press('Enter')
    await expect(entry).toHaveValue('')
    await expect(entry).toBeFocused()
    await reachable(entry, 50, 364)
    await reachable(btn(head, 'Eli'), 50, 364)
  }
  await visibleArea(p, 844)
  await expect(p.locator('#root')).not.toHaveAttribute('data-keyboard', 'open')
  await reachable(entry, 0, 844)
  await expect.poll(() => head.evaluate((e) => e.getBoundingClientRect().top)).toBe(0)
  await expect(v.locator('.widget.groceries')).toContainText('Apricots')
  await entry.fill('Maple syrup')
  await btn(v.locator('nav'), 'Today').tap()
  await expect.poll(() => panel.evaluate((e) => e.scrollTop)).toBe(0)
  await expect(entry).toHaveValue('Maple syrup')
  await expect(v.locator('.connect')).toBeInViewport()
  await clean(p)
})
test('A batch of groceries from the other phone keeps Today’s draft focused and reachable', async ({
  page: p,
}) => {
  await start(p, 'phone', 1400, 940)
  const v = view(p),
    entry = v.getByRole('textbox', { name: 'Add to Groceries' })
  await btn(p, 'Pause sync').click()
  await device(p, 1)
  for (const item of ['Pineapple', 'Carrots', 'Garlic', 'Vanilla']) {
    await entry.fill(item)
    await entry.press('Enter')
  }
  await device(p, 0)
  await expect(v.locator('.widget.groceries')).not.toContainText('Pineapple')
  await entry.fill('Maple syrup')
  await reachable(entry, 0, 940)
  // Resume delivery without a pointer press taking focus out of Sam's field.
  await btn(p, 'Resume sync').evaluate((button: HTMLButtonElement) => button.click())
  await expect(v.locator('.widget.groceries')).toContainText('Pineapple')
  await expect(entry).toBeFocused()
  await expect(entry).toHaveValue('Maple syrup')
  await reachable(entry, 0, 940)
  await entry.press('Enter')
  await device(p, 1)
  await expect(v.locator('.widget.groceries')).toContainText('Maple syrup')
  await clean(p)
})
test('The setup field stays above a panned keyboard at the largest text size', async ({ page: p }) => {
  await p.setViewportSize({ width: 375, height: 667 })
  await openScenario(p, '/?scene=naming&layout=phone&text=largest&fit=1')
  const v = view(p),
    field = v.getByLabel('Household name')
  await expect(field).toBeFocused()
  await reachable(field, 0, 667)
  await reachable(btn(v, 'Start a household'), 0, 667)
  await visibleArea(p, 268, 44)
  await expect(p.locator('#root')).toHaveAttribute('data-keyboard', 'open')
  await field.fill('The Riveras')
  await reachable(field, 44, 268)
  await field.press('Enter')
  await visibleArea(p, 667)
  await expect(btn(v, 'You')).toBeVisible()
  await clean(p)
})
test('A panned keyboard leaves the event field and Save reachable, and pinch zoom remains independent', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 390, height: 844 })
  await openScenario(p, '/?scene=newEvent&layout=phone&fit=1')
  const v = view(p),
    m = dialog(v)
  await m.getByLabel('Title').fill('Visit the park')
  const place = m.getByLabel('Place')
  await place.tap()
  await visibleArea(p, 342, 36)
  await expect(p.locator('#root')).toHaveAttribute('data-keyboard', 'open')
  await place.fill('Pond')
  await reachable(place, 36, 342)
  await reachable(btn(m, 'Add to today'), 36, 342)
  await expect(v.locator('nav')).toBeHidden()
  await visibleArea(p, 275, 100, 1.6)
  await expect(p.locator('#root')).not.toHaveAttribute('data-keyboard', 'open')
  await visibleArea(p, 844)
  await expect(place).toHaveValue('Pond')
  await btn(m, 'Add to today').tap()
  await expect(v).toContainText('Visit the park')
  await clean(p)
})

test('A question stays editable with a phone keyboard and through rotation', async ({ page: p }) => {
  await p.setViewportSize({ width: 375, height: 667 })
  await p.goto('/')
  const v = view(p)
  await btn(v, 'Explore the Riveras').tap()
  await btn(p, 'Skip intro').tap()
  await btn(v.locator('nav'), 'Ask').tap({ timeout: 15000 })
  const question = v.getByRole('textbox', { name: 'Question' })
  await question.tap()
  await visibleArea(p, 305)
  await expect(p.locator('#root')).toHaveAttribute('data-keyboard', 'open')
  await question.fill('What is on the calendar today?')
  await reachable(question, 0, 305)
  await visibleArea(p, 667)
  await question.blur()
  await expect(v.locator('nav')).toBeVisible()
  await p.setViewportSize({ width: 667, height: 375 })
  await expect(v.locator('.viewport')).toHaveAttribute('data-layout', 'phone')
  await expect(question).toHaveValue('What is on the calendar today?')
  await clean(p)
})

for (const [width, height, visible] of [
  [320, 568, 244],
  [375, 667, 305],
  [667, 375, 157],
  [844, 390, 190],
]) {
  test('Topic, question and send button stay above the keyboard at ' + width, async ({ page }) => {
    await page.setViewportSize({ width, height })
    await openScenario(page, '/?scene=askAbout&layout=phone&fit=1')
    const sheet = dialog(view(page))
    const question = sheet.getByRole('textbox', { name: 'Question' })
    const topic = btn(sheet, 'About Biscuit')
    await question.tap()
    await visibleArea(page, visible, 22)
    await expect(page.locator('#root')).toHaveAttribute('data-keyboard', 'open')
    const words = 'When was the last visit?\nWhat should we bring?\n'.repeat(3)
    await question.fill(words)
    await reachable(question, 22, visible)
    await reachable(topic, 22, visible)
    await reachable(btn(sheet, 'Set up Ask'), 22, visible)
    await expect(btn(sheet, 'Set up Ask')).toBeInViewport({ ratio: 0.99 })
    await expect(question).toBeInViewport({ ratio: 0.99 })
    const title = sheet.getByRole('heading', { name: 'Ask about your home' })
    if (await title.isVisible()) await expect(title).toBeInViewport({ ratio: 0.99 })
    expect(await topic.locator('span').evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true)
    await topic.tap()
    await expect(question).toHaveValue(words)
    await reachable(question, 22, visible)
    await reachable(btn(sheet, 'Set up Ask'), 22, visible)
    await visibleArea(page, height)
    await expect(title).toBeVisible()
    await clean(page)
  })
}

for (const scene of [
  'newEvent',
  'newTodo',
  'newReward',
  'newChore',
  'editBiscuit',
  'groceries',
  'editItem',
]) {
  test(
    'In landscape the field and commit action stay reachable above a panned keyboard · ' + scene,
    async ({ page: p }) => {
      await p.setViewportSize({ width: 667, height: 375 })
      const v = view(p),
        m = dialog(v)
      await openScenario(p, '/?scene=' + scene + '&layout=phone&fit=1')
      const list = scene === 'groceries' || scene === 'editItem'
      const parent = list ? v : m
      const field = parent.getByLabel(
        list
          ? scene === 'editItem'
            ? 'Item'
            : 'Add to Groceries'
          : ['newEvent', 'newTodo'].includes(scene)
            ? 'Title'
            : 'Name',
        { exact: true },
      )
      await expect(field).toBeVisible()
      if (scene === 'groceries')
        await reachable(v.getByRole('checkbox', { name: 'Cheddar', exact: true }), 0, 375)
      if (scene === 'editItem') await reachable(field, 0, 375)
      await field.tap()
      await visibleArea(p, 157, 22)
      await expect(p.locator('#root')).toHaveAttribute('data-keyboard', 'open')
      await field.fill('Visit the garden')
      await reachable(field, 22, 157)
      if (!list) {
        await reachable(btn(m, 'Cancel'), 22, 157)
        await reachable(scene === 'editBiscuit' ? btn(m, 'Save') : m.locator('.sheetSave'), 22, 157)
      }
      if (scene === 'editItem')
        await reachable(btn(v.getByRole('form', { name: 'Edit item' }), 'Save'), 22, 157)
      await visibleArea(p, 375)
      await expect(p.locator('#root')).not.toHaveAttribute('data-keyboard', 'open')
      await expect(field).toHaveValue('Visit the garden')
      await clean(p)
    },
  )
}
