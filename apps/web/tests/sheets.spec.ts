import { openScenario, test, expect, btn, start, view, dialog, clean, scene } from './helpers'
import type { Locator, Page } from '@playwright/test'

async function drag(page: Page, handle: Locator, delta: number) {
  await handle.hover()
  const box = (await handle.boundingBox())!
  const x = box.x + box.width / 2,
    y = box.y + box.height / 2
  await page.mouse.move(x, y)
  await page.mouse.down()
  await page.mouse.move(x, y + delta, { steps: 12 })
  await page.mouse.up()
}
test('Phone sheet opens at medium height and supports drag, keyboard, collapse and safe dismissal', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  await btn(v, /Dentist/).click()
  const grip = m.locator('.sheetGrip')
  await expect(grip).toHaveAccessibleName('Expand sheet')
  const base = (await m.boundingBox())!.height
  await drag(p, grip, -134)
  await expect(grip).toHaveAccessibleName('Collapse sheet')
  await expect.poll(async () => (await m.boundingBox())!.height).toBeGreaterThan(base + 60)
  await drag(p, grip, 124)
  await expect(grip).toHaveAccessibleName('Expand sheet')
  await grip.press('Enter')
  await expect(grip).toHaveAttribute('aria-expanded', 'true')
  await grip.press('Space')
  await expect(grip).toHaveAttribute('aria-expanded', 'false')
  await drag(p, grip, 149)
  await expect(m).toHaveCount(0)
  await btn(v, 'Add').click()
  await btn(m, 'Add an event').click()
  await m.getByLabel('Title').fill('Family picnic')
  await drag(p, grip, 182)
  await btn(m, 'Keep editing').click()
  await expect(m.getByLabel('Title')).toHaveValue('Family picnic')
  await drag(p, grip, 182)
  await btn(m, 'Discard').click()
  await expect(m).toHaveCount(0)
  await clean(p)
})
test.describe('Touch sheets', () => {
  test.use({ hasTouch: true, reducedMotion: 'reduce' })
  test('Expand by touch, preserve the dialog across rotation, reveal the family note', async ({
    page: p,
  }) => {
    await start(p, 'phone')
    const v = view(p),
      m = dialog(v)
    await scene(p, 'eventOwn')
    await btn(m, 'Expand sheet').tap()
    await expect(btn(m, 'Collapse sheet')).toBeVisible()
    await btn(p, 'Rotate').tap()
    await expect(m).toContainText('Paws & Claws')
    await btn(m, 'Add a note').tap()
    await m.getByLabel('Note', { exact: true }).fill('Bring the brush.')
    await btn(m, 'Save').tap()
    await expect(btn(m, /Bring the brush/)).toBeVisible()
    await btn(m, 'Close').tap()
    await clean(p)
  })
})

test('Deciding about a discard preserves the event draft, scroll position and keyboard boundary', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 375, height: 667 })
  await openScenario(p, '/?scene=newEvent&layout=phone&size=compact')
  const m = dialog(view(p))
  const title = m.getByLabel('Title', { exact: true })
  await title.fill('Meet by the lake')
  await btn(m, 'Tomorrow').click()
  const body = m.locator('.sheetBody')
  const before = await body.evaluate((el) => {
    el.scrollTop = el.scrollHeight
    return el.scrollTop
  })
  expect(before).toBeGreaterThan(0)
  await btn(m, 'Cancel').click()
  await expect(m).toHaveAccessibleName('Discard this event?')
  await expect(m.getByRole('textbox')).toHaveCount(0)
  await btn(m, 'Keep editing').focus()
  await p.keyboard.press('Tab')
  await expect(btn(m, 'Discard')).toBeFocused()
  await p.keyboard.press('Shift+Tab')
  await expect(btn(m, 'Keep editing')).toBeFocused()
  await p.keyboard.press('Enter')
  await expect(title).toHaveValue('Meet by the lake')
  await expect(btn(m, 'Tomorrow')).toHaveAttribute('aria-pressed', 'true')
  await expect.poll(() => body.evaluate((el) => el.scrollTop)).toBeCloseTo(before, 0)
  await btn(m, 'Cancel').click()
  await btn(m, 'Discard').click()
  await expect(m).toHaveCount(0)
  await expect(view(p)).not.toContainText('Meet by the lake')
  await clean(p)
})

test('Pulling the Settings grip down returns to the underlying page', async ({ page: p }) => {
  await start(p, 'phone')
  const v = view(p)
  await btn(v, 'Settings').click()
  const grip = btn(v, 'Dismiss sheet')
  await drag(p, grip, 16)
  await expect(btn(v, 'Done')).toBeVisible()
  await drag(p, grip, 151)
  await expect(btn(v, /Dentist/)).toBeVisible()
  await expect(grip).toHaveCount(0)
  await clean(p)
})
