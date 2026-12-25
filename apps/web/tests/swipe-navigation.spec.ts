import { openScenario, test, expect, btn, view, clean, dialog, start, device, scene } from './helpers'
import type { Locator, Page } from '@playwright/test'

test.use({ hasTouch: true, isMobile: true })

// Chromium accepts trusted touch sequences. Playwright WebKit only exposes
// tap, so replay the same coordinates on its DOM listeners for drags.
async function swipe(page: Page, surface: Locator, left: number, dx: number, dy = 0) {
  const box = (await surface.boundingBox())!
  const scale = box.width / (await surface.evaluate((e) => (e as HTMLElement).offsetWidth))
  const x = box.x + left * scale,
    y = box.y + box.height * 0.45
  const path = Array.from({ length: 9 }, (_, i) => ({
    x: x + (dx * i * scale) / 8,
    y: y + (dy * i * scale) / 8,
  }))
  if (page.context().browser()?.browserType().name() === 'chromium') {
    const session = await page.context().newCDPSession(page)
    for (const [i, point] of path.entries())
      await session.send('Input.dispatchTouchEvent', {
        type: i ? 'touchMove' : 'touchStart',
        touchPoints: [point],
      })
    await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
    await session.detach()
  } else {
    await surface.evaluate((el, path) => {
      for (let i = 0; i <= path.length; i++) {
        const end = i === path.length
        const { x, y } = path[Math.min(i, path.length - 1)]
        const point = { clientX: x, clientY: y, identifier: 1 }
        const e = new Event(end ? 'touchend' : i ? 'touchmove' : 'touchstart', {
          bubbles: true,
          cancelable: true,
        })
        Object.defineProperties(e, {
          touches: { value: end ? [] : [point] },
          changedTouches: { value: [point] },
        })
        el.dispatchEvent(e)
      }
    }, path)
  }
}

for (const layout of ['phone', 'tablet']) {
  test(
    layout +
      ' pulls a list down for one encrypted sync, preserves unchecked rows and keeps preview paused',
    async ({ page: p }) => {
      await start(p, layout)
      const v = view(p),
        surface = v.locator('.scroll')
      const item = (name: string) => v.getByRole('checkbox', { name, exact: true })
      await btn(p, 'Pause sync').tap()
      await scene(p, 'groceries')
      const edit = v.getByRole('textbox', { name: 'Add to Groceries' })
      await edit.fill('Golden pears')
      await edit.press('Enter')
      await expect(item('Golden pears')).toBeVisible()
      await device(p, 1)
      await scene(p, 'groceries')
      await expect(item('Apples')).toBeVisible()
      await expect(item('Golden pears')).toHaveCount(0)
      await swipe(p, surface, 158, 0, 36)
      await expect(item('Golden pears')).toHaveCount(0)
      await swipe(p, surface, 158, 1, 120)
      await expect(item('Golden pears')).toHaveCount(1)
      await expect(item('Apples')).not.toBeChecked()
      await expect(btn(p, 'Resume sync')).toBeVisible()
      await expect(v.locator('.pullSync')).toHaveCount(0)
      await expect(v).toContainText('Local copies synced')
      await item('Golden pears').tap()
      await device(p, 0)
      await expect(item('Golden pears')).not.toBeChecked()
      await btn(p, 'Resume sync').tap()
      await expect(item('Golden pears')).toHaveCount(0)
      await clean(p)
    },
  )
}

test('Leading swipe opens Chats above the tabs, scrolling and typing preserve the draft', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 390, height: 844 })
  await openScenario(p, '/?scene=ask&layout=phone&fit=1')
  const v = view(p),
    m = dialog(v),
    nav = v.locator('nav'),
    surface = v.locator('.scroll')
  const question = v.getByRole('textbox', { name: 'Question' })
  await question.fill('What time is the trip?')
  await question.blur()
  await swipe(p, surface, 90, 130)
  await swipe(p, surface, 12, 22, 100)
  await swipe(p, surface, 8, 31)
  await expect(m).toHaveCount(0)
  await swipe(p, surface, 11, 95)
  await expect(m).toHaveAccessibleName('Chats')
  await expect(m).toHaveAttribute('aria-modal', 'false')
  await expect(btn(nav, 'Today')).toBeVisible()
  await expect(btn(nav, 'Today')).toBeInViewport({ ratio: 1 })
  await expect.poll(async () => Math.round((await m.boundingBox())!.x)).toBe(0)
  const bounds = (await m.boundingBox())!
  expect(bounds.width).toBeCloseTo(390 * 0.85, 0)
  expect(bounds.y + bounds.height).toBeLessThanOrEqual((await nav.boundingBox())!.y + 2)
  await clean(p)
  await swipe(p, m, 230, -92)
  await expect(m).toHaveCount(0)
  await expect(question).toHaveValue('What time is the trip?')
  await btn(v, 'Chats').tap()
  await btn(nav, 'Today').tap()
  await expect(m).toHaveCount(0)
  await expect(btn(v, /Dentist/)).toBeVisible()
  await btn(nav, 'Ask').tap()
  await expect(question).toHaveValue('What time is the trip?')
  await btn(v, 'Chats').tap()
  await p.keyboard.press('Escape')
  await expect(btn(v, 'Chats')).toBeFocused()
  await clean(p)
})

test('Turning iPad with the drawer open moves history beside the conversation', async ({ page: p }) => {
  await p.setViewportSize({ width: 834, height: 1210 })
  await openScenario(p, '/?scene=ask&layout=tablet&fit=1')
  const v = view(p),
    m = dialog(v),
    question = v.getByRole('textbox', { name: 'Question' })
  await question.fill('Who is on the list?')
  await btn(v, 'Chats').tap()
  await expect(m).toContainText('No chats yet.')
  await expect(btn(v.locator('nav'), 'Household')).toBeVisible()
  await clean(p)
  await p.setViewportSize({ width: 1210, height: 834 })
  await expect(m).toHaveCount(0)
  await expect(v.locator('.withHistory .chats')).toContainText('No chats yet.')
  await expect(question).toHaveValue('Who is on the list?')
  await clean(p)
  await p.setViewportSize({ width: 834, height: 1210 })
  await expect(btn(v, 'Chats')).toBeVisible()
  await expect(question).toHaveValue('Who is on the list?')
  await clean(p)
})

test('Only a deliberate edge swipe goes back from a pushed Home page', async ({ page: p }) => {
  await p.setViewportSize({ width: 375, height: 667 })
  await openScenario(p, '/?scene=home&layout=phone&fit=1')
  const v = view(p),
    surface = v.locator('.scroll')
  await btn(v, 'Biscuit').tap()
  await expect(btn(v, 'Ask about Biscuit')).toBeVisible()
  await swipe(p, surface, 105, 95)
  await swipe(p, surface, 11, 18, 85)
  await expect(btn(v, 'Ask about Biscuit')).toBeVisible()
  await swipe(p, surface, 11, 100)
  await expect(btn(v, 'Biscuit')).toBeVisible()
  await expect(btn(v.locator('nav'), 'Household')).toHaveAttribute('aria-current', 'page')
  await clean(p)
})

for (const [scene, name, index] of [
  ['photoGroups', '2026 holiday cards', 'Photos'],
  ['contact', 'The Miller Family', 'Address book'],
])
  test(
    'An edge swipe on a named ' + scene + ' opens its index before going back to Apps',
    async ({ page: p }) => {
      await p.setViewportSize({ width: 390, height: 844 })
      await openScenario(p, '/?scene=' + scene + '&layout=phone&fit=1')
      const v = view(p),
        surface = v.locator('.scroll')
      await expect(v.getByRole('heading', { name, exact: true })).toBeVisible()
      await swipe(p, surface, 11, 103)
      await expect(v.getByRole('heading', { name: index, exact: true })).toBeVisible()
      await swipe(p, surface, 11, 92)
      await expect(v.getByRole('heading', { name: 'Apps', exact: true })).toBeVisible()
      await expect(btn(v.locator('nav'), 'Apps')).toHaveAttribute('aria-current', 'page')
      await btn(v.locator('nav'), 'Household').tap()
      await expect(btn(v, 'Biscuit')).toBeVisible()
      await clean(p)
    },
  )

test('Swiping from the edge keeps a grocery draft and returns to Lists once it is saved', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 390, height: 844 })
  await openScenario(p, '/?scene=groceries&layout=phone&fit=1')
  const v = view(p),
    surface = v.locator('.scroll')
  await v.getByRole('checkbox', { name: 'Apples', exact: true }).press('Shift+F10')
  await btn(dialog(v), 'Edit').tap()
  const edit = v.getByRole('form', { name: 'Edit item' })
  const item = edit.getByLabel('Item', { exact: true })
  await item.fill('Gala apples')
  await swipe(p, surface, 10, 108)
  await expect(item).toHaveValue('Gala apples')
  await btn(edit, 'Save').tap()
  await expect(v.getByRole('checkbox', { name: 'Gala apples', exact: true })).toBeVisible()
  await swipe(p, surface, 10, 107)
  await expect(btn(v, /^Groceries/)).toBeVisible()
  await btn(v, /^Groceries/).tap()
  await expect(v.getByRole('checkbox', { name: 'Gala apples', exact: true })).toBeVisible()
  await clean(p)
})

test('An edge swipe returns from a pushed day to its month without paging the date', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 390, height: 844 })
  await openScenario(p, '/?scene=calendarMonth&layout=phone&fit=1')
  const v = view(p),
    surface = v.locator('.scroll'),
    day = btn(v.locator('.monthGrid'), /^Wednesday, December 16/)
  await day.tap()
  await expect(day).toHaveAttribute('aria-pressed', 'true')
  await day.tap()
  await expect(v.locator('.dayTools h1')).toHaveAccessibleName('Wednesday, December 16')
  await swipe(p, surface, 10, 110)
  await expect(day).toHaveAttribute('aria-pressed', 'true')
  await expect(v.locator('.calTitle')).toContainText('December 2026')
  await clean(p)
})
