import { openScenario, test, expect, start, scene, view, dialog, btn, clean } from './helpers'
import type { Page } from '@playwright/test'

const size = (p: Page) => p.getByLabel('Text size', { exact: true })
const layout = (p: Page) => p.getByLabel('Layout', { exact: true })

test('Text size follows the touch layout without restarting a draft or changing Kitchen or Mac', async ({
  page: p,
}) => {
  await start(p, 'phone', 1520, 974)
  const v = view(p),
    m = dialog(v),
    phone = v.locator('.viewport')
  await expect(size(p)).toHaveValue('standard')
  await scene(p, 'newTodo')
  const title = m.getByLabel('Title', { exact: true })
  await title.fill('Order a replacement collar')
  await size(p).selectOption('largest')
  await expect(phone).toHaveAttribute('data-text', 'largest')
  await expect(title).toHaveCSS('font-size', '50px')
  await btn(p, 'Hide controls').click()
  await expect(size(p)).toHaveCount(0)
  await expect(title).toHaveValue('Order a replacement collar')
  await btn(p, 'Preview controls').click()
  await layout(p).selectOption('tablet')
  await expect(title).toHaveValue('Order a replacement collar')
  await size(p).selectOption('large')
  await expect(title).toHaveCSS('font-size', '28px')
  await btn(p, 'Rotate').click()
  await expect(title).toHaveValue('Order a replacement collar')
  await btn(p, 'Side by side').click()
  const frame = p.locator('.pane:visible .viewport.frame')
  await expect(frame).toHaveCount(1)
  await expect(frame).not.toHaveAttribute('data-text')
  await clean(p)
  await layout(p).selectOption('mac')
  await expect(size(p)).toHaveCount(0)
  await expect(phone).not.toHaveAttribute('data-text')
  await expect(title).toHaveValue('Order a replacement collar')
  await layout(p).selectOption('phone')
  await expect(size(p)).toHaveValue('large')
  await expect(title).toHaveValue('Order a replacement collar')
  await size(p).selectOption('standard')
  await expect(title).toHaveCSS('font-size', '21px')
  await btn(m, 'Add to-do').click()
  await expect(m).toHaveCount(0)
  await scene(p, 'todos')
  await expect(btn(v, /^Order a replacement collar/)).toBeVisible()
  await clean(p)
})

test.describe('Large touch targets', () => {
  test.use({ hasTouch: true, isMobile: true, colorScheme: 'dark', reducedMotion: 'reduce' })
  async function direct(p: Page, name: string, width = 320, height = 568, kind = 'phone') {
    await p.setViewportSize({ width, height })
    await openScenario(p, '/?scene=' + name + '&layout=' + kind + '&text=largest&fit=1')
    await expect(view(p).locator('.device')).toBeVisible({ timeout: 16000 })
    await expect(view(p).locator('.viewport')).toHaveAttribute('data-text', 'largest')
  }
  test('Empty Today keeps its first action reachable at the largest size', async ({ page: p }) => {
    await direct(p, 'emptyToday')
    const v = view(p)
    await expect(v.locator('.viewport')).toHaveCSS('color-scheme', 'dark')
    await expect(v).toContainText('What’s coming up first?')
    const add = btn(v, 'Add')
    await add.focus()
    await expect(add).toBeInViewport({ ratio: 0.95 })
    await p.keyboard.press('Enter')
    const task = btn(v.getByRole('dialog', { name: 'Add' }), 'Add a to-do')
    await task.focus()
    await expect(task).toBeInViewport({ ratio: 0.95 })
    await clean(p)
  })

  test('Large family portraits use two columns, with Biscuit and Add in reach', async ({ page: p }) => {
    const v = view(p)
    for (const [width, height] of [
      [402, 874],
      [375, 667],
      [320, 568],
      [834, 1194],
    ]) {
      await direct(p, 'home', width, height, width > 600 ? 'tablet' : 'phone')
      const family = v.locator('.home .cast')
      const people = family.getByRole('button')
      await expect(people).toHaveCount(2)
      await btn(v, 'Show all (5)').tap()
      await expect(people).toHaveCount(6)
      const positions = await people.evaluateAll((buttons) =>
        buttons.map((b) => {
          const box = b.getBoundingClientRect()
          return [box.left, box.top]
        }),
      )
      expect(new Set(positions.map(([x]) => x)).size).toBe(2)
      expect(new Set(positions.map(([, y]) => y)).size).toBe(3)
      if (width >= 375) {
        const labels = await family
          .locator('button > span:last-child')
          .evaluateAll((names) =>
            names
              .filter((el) => el.textContent === 'Biscuit' || el.textContent === 'Sam')
              .map((el) => el.getBoundingClientRect().height),
          )
        expect(labels).toHaveLength(2)
        expect(labels[1]).toBeCloseTo(labels[0], 0)
      }
      expect(await family.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1)
      await btn(family, 'Person or pet').scrollIntoViewIfNeeded()
      await expect(btn(family, 'Person or pet')).toBeInViewport()
      await expect(btn(family, 'Biscuit')).toBeInViewport()
      await btn(family, 'Biscuit').tap()
      await expect(v.locator('.entityPage')).toContainText('Biscuit')
    }
    await clean(p)
  })
  test('Agenda checks stay round and the empty chat drawer grows with its labels', async ({
    page: p,
  }) => {
    await direct(p, 'calendar', 375, 667)
    const v = view(p)
    const checks = v.locator('.agendaList .checkButton span')
    await expect(checks.first()).toBeVisible()
    const shapes = await checks.evaluateAll((nodes) =>
      nodes.map((el) => {
        const r = el.getBoundingClientRect()
        return Math.abs(r.width - r.height) <= 1 && r.width >= 26
      }),
    )
    expect(shapes.every(Boolean)).toBeTruthy()
    await direct(p, 'chats', 375, 667)
    const m = dialog(v)
    const empty = m.getByText('No chats yet.')
    await expect(empty).toBeVisible()
    const history = m.locator('.chatHistory')
    await expect
      .poll(() => history.evaluate((el) => el.scrollHeight - el.clientHeight))
      .toBeLessThanOrEqual(1)
    await expect(empty).toBeInViewport()
    await btn(m, /Ask uses/).tap()
    const settings = v.getByRole('dialog', { name: 'Ask uses' })
    await expect(settings.getByRole('heading', { name: 'Changes on this device' })).toBeVisible()
    await btn(settings, 'Close').tap()
    await expect(empty).toBeVisible()
    await clean(p)
  })
  test('The compact shopping list accepts a typed item and retains it after rotation', async ({
    page: p,
  }) => {
    await direct(p, 'groceries')
    const v = view(p),
      entry = v.getByRole('textbox', { name: 'Add to Groceries' })
    await entry.tap()
    await entry.fill('Stone ground mustard')
    await entry.press('Enter')
    const item = v.getByRole('checkbox', { name: 'Stone ground mustard', exact: true })
    await expect(item).toBeVisible()
    await clean(p)
    await p.setViewportSize({ width: 667, height: 375 })
    await expect(item).toBeVisible()
    await item.tap()
    await expect(v.locator('.shopping')).toContainText('5 ticked off')
    await p.setViewportSize({ width: 375, height: 667 })
    await clean(p)
    await btn(v, /5 ticked off/).tap()
    await expect(item).toHaveAttribute('aria-checked', 'true')
    await clean(p)
  })
  test('The largest iPad Today scrolls as one board and keeps its filter and settings accessible', async ({
    page: p,
  }) => {
    await direct(p, 'today', 834, 1210, 'tablet')
    const v = view(p),
      board = v.locator('.board'),
      people = v.locator('.peopleFilters')
    await expect(board).toHaveClass(/stacked/)
    await btn(people, 'Eli').tap()
    await p.setViewportSize({ width: 1210, height: 834 })
    await expect(btn(people, 'Eli')).toHaveAttribute('aria-pressed', 'true')
    await expect(board).toHaveClass(/stacked/)
    await clean(p)
    await btn(v, 'Customize Today').tap()
    const m = dialog(v)
    await btn(m, /My cards/).tap()
    const toggle = m.getByRole('switch', { name: 'Calendar', exact: true })
    await expect(toggle).toBeChecked()
    await toggle.tap()
    await clean(p)
    await btn(m, 'Save').tap()
    await expect(board.locator('.widget.schedule')).toHaveCount(0)
    await clean(p)
  })
  test('Month and profile dates keep two digits together and the car header grows above its name', async ({
    page: p,
  }) => {
    await direct(p, 'calendarMonth')
    const v = view(p)
    const dates = v.locator('.monthDay .dayNumber')
    await expect(dates).toHaveCount(31)
    expect(
      await dates.evaluateAll((els) =>
        els.every(
          (el) => el.clientWidth >= el.scrollWidth - 1 && el.clientHeight >= el.scrollHeight - 1,
        ),
      ),
    ).toBe(true)
    await btn(v.locator('.monthGrid'), /^Tuesday, December 22/)
      .first()
      .tap()
    await expect(v.locator('.monthDay[aria-pressed=true] .dayNumber')).toHaveText('22')
    await direct(p, 'eli', 375, 667)
    const leaf = v.locator('.dateLeaf').first()
    await expect(leaf).toBeVisible()
    expect(
      await leaf.evaluate((el) => {
        const range = document.createRange()
        range.selectNodeContents(el.lastChild!)
        return range.getClientRects().length
      }),
    ).toBe(1)
    await direct(p, 'carYear', 375, 667)
    const title = dialog(v).locator('.draftTitle')
    await expect(title.locator('h1')).toHaveText('The Pilot')
    expect(
      await title.evaluate(
        (el) =>
          el.firstElementChild!.getBoundingClientRect().bottom <=
          el.querySelector('h1')!.getBoundingClientRect().top,
      ),
    ).toBe(true)
    await clean(p)
  })
  test('A birthday label and date reflow above the menus at 320px', async ({ page: p }) => {
    await direct(p, 'eliBirthday')
    const v = view(p),
      m = dialog(v)
    const label = m.locator('.dateSummary')
    await expect(label).toContainText('May 9, 2018')
    const positions = await label
      .locator('span')
      .evaluateAll((nodes) => nodes.map((el) => el.getBoundingClientRect()))
    expect(positions[0].width).toBeGreaterThan(200)
    expect(positions[1].top).toBeGreaterThanOrEqual(positions[0].bottom)
    await m.getByLabel('Birthday month').selectOption('09')
    await expect(label).toContainText('September 9, 2018')
    await btn(m, 'Save').tap()
    await expect(m).toHaveCount(0)
    await expect(btn(v.locator('.factGrid'), /^Birthday/)).toContainText('September 9, 2018')
    await clean(p)
  })
  test('Calendar and to-do controls reflow at compact width and accept edits', async ({ page: p }) => {
    await direct(p, 'newEvent')
    const v = view(p),
      m = dialog(v)
    await m.getByLabel('Title', { exact: true }).fill('Visit the tulip garden')
    await btn(m, 'Another day').tap()
    await btn(m, 'Friday, December 18, 2026').tap()
    await clean(p)
    const flag = m.getByRole('switch', { name: 'All day' })
    await flag.tap()
    await expect(flag).toBeChecked()
    await clean(p)
    await btn(m, 'Add to Friday').tap()
    await expect(m).toHaveCount(0)
    await btn(p, 'Preview controls').tap()
    await scene(p, 'newTodo')
    await btn(p, 'Hide controls').tap()
    await m.getByLabel('Title', { exact: true }).fill('Print the map')
    await btn(m, 'Again and again').tap()
    await btn(m, 'Every month').tap()
    await btn(m, 'Not sure').tap()
    await btn(m, 'Friday, December 18, 2026').tap()
    await clean(p)
    await btn(m, 'Add to-do').tap()
    await btn(m, 'Not now').tap()
    await clean(p)
  })
})

test('Large tablet text folds the index away and keeps the selected contact, list and photo album', async ({
  page: p,
}) => {
  await start(p, 'tablet', 1500, 1220)
  const v = view(p)
  await scene(p, 'contacts')
  await expect(v.locator('.addressLibrary')).toBeVisible()
  await btn(v.locator('.contactList'), /The Miller Family/).click()
  const title = v.locator('.contactPage h1')
  await expect(title).toHaveText('The Miller Family')
  await size(p).selectOption('largest')
  await expect(v.locator('.contactList')).toHaveCount(0)
  await expect(title).toHaveText('The Miller Family')
  await btn(v, 'Browse Address book').click()
  await expect(btn(v.locator('.contactList'), /^The Miller Family/)).toBeVisible()
  await expect(title).toHaveCount(1)
  await expect(title).toBeHidden()
  await scene(p, 'lists')
  await btn(v, 'Browse Lists').click()
  await btn(v.locator('.listIndex'), /^Groceries/).click()
  await expect(v.locator('.listIndex')).toHaveCount(0)
  const item = v.getByRole('textbox', { name: 'Add to Groceries' })
  await item.fill('One jar of jam')
  await size(p).selectOption('standard')
  await expect(v.locator('.listsSplit')).toBeVisible()
  await expect(item).toHaveValue('One jar of jam')
  await size(p).selectOption('large')
  await expect(item).toHaveValue('One jar of jam')
  await btn(v, 'Browse Lists').click()
  await expect(v.locator('.listIndex')).toBeVisible()
  await scene(p, 'photos')
  await btn(v, 'Browse Photos').click()
  await btn(v, /Summer at the lake/).click()
  const album = v.locator('.photoCollection h1')
  await expect(album).toHaveText('Summer at the lake')
  await size(p).selectOption('standard')
  await expect(v.locator('.photoLibrary')).toBeVisible()
  await size(p).selectOption('largest')
  await expect(album).toHaveText('Summer at the lake')
  await btn(v, 'Browse Photos').click()
  await expect(btn(v, /Summer at the lake/)).toBeVisible()
  await clean(p)
})
