import { test, expect, btn, view, clean, dialog, start } from './helpers'
import type { Locator } from '@playwright/test'

const grip = (m: Locator, name: string) => btn(m, 'Move ' + name)
const at = (m: Locator, index: number) => m.locator('.cardPosition').nth(index)
async function center(button: Locator) {
  const bounds = (await button.boundingBox())!
  return { x: bounds.x + bounds.width / 2, y: bounds.y + bounds.height / 2 }
}
test.use({ reducedMotion: 'reduce', hasTouch: true })

test('Order handles support a touch drag, tap alternatives and keyboard reordering through Save', async ({
  page: p,
  browserName,
}) => {
  await start(p, 'phone', 375, 812)
  const v = view(p),
    m = dialog(v),
    tasks = grip(m, 'To-dos')
  await btn(v, 'Customize Today').tap()
  await m.locator('.cardOrder').evaluate((el) => el.scrollIntoView({ block: 'start' }))
  await expect(tasks).toBeInViewport()
  const from = await center(tasks)
  const to = await center(grip(m, 'Calendar'))
  if (browserName === 'chromium') {
    const session = await p.context().newCDPSession(p)
    await session.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [from] })
    for (let i = 1; i <= 6; i++)
      await session.send('Input.dispatchTouchEvent', {
        type: 'touchMove',
        touchPoints: [{ x: to.x, y: from.y + ((to.y - from.y) * i) / 6 }],
      })
    await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
    await session.detach()
  } else {
    // Playwright WebKit exposes a touch tap but no trusted drag sequence.
    await p.mouse.move(from.x, from.y)
    await p.mouse.down()
    await p.mouse.move(to.x, to.y, { steps: 8 })
    await p.mouse.up()
  }
  await expect(at(m, 0)).toHaveAccessibleName('To-dos')
  await expect(tasks).toHaveAttribute('aria-expanded', 'false')
  await expect(m.locator('[aria-live="polite"]')).toHaveText('To-dos moved to position 1 of 6.')
  await tasks.tap()
  await expect(btn(m, 'Move To-dos up')).toBeDisabled()
  await expect(tasks).toBeInViewport({ ratio: 0.9 })
  await expect(at(m, 0)).toHaveAccessibleName('To-dos')
  await btn(m, 'Move To-dos down').tap()
  await expect(tasks).toBeFocused()
  await expect(at(m, 1)).toHaveAccessibleName('To-dos')
  await p.keyboard.press('End')
  await expect(at(m, 5)).toHaveAccessibleName('To-dos')
  await expect(tasks).toBeFocused()
  await expect(tasks).toBeInViewport()
  await p.keyboard.press('ArrowUp')
  await expect(at(m, 4)).toHaveAccessibleName('To-dos')
  await p.keyboard.press('ArrowDown')
  await expect(at(m, 5)).toHaveAccessibleName('To-dos')
  await p.keyboard.press('Home')
  await expect(at(m, 0)).toHaveAccessibleName('To-dos')
  await expect(tasks).toBeInViewport()
  await btn(m, 'Save').tap()
  await expect(v.locator('.board .widget').first()).toHaveAttribute('data-origin', 'today:todos')
  await expect(v.locator('.board .widget').first()).toHaveAccessibleName('To-dos')
  await clean(p)
})

test('Moving a card scrolls the sheet, Escape drops it back and Cancel leaves the board unchanged', async ({
  page: p,
}) => {
  await start(p, 'auto', 834, 625)
  const v = view(p),
    m = dialog(v),
    calendar = grip(m, 'Calendar'),
    pane = m.locator('.sheetBody')
  await btn(v, 'Customize Today').click()
  await m.locator('.cardOrder').evaluate((el) => el.scrollIntoView({ block: 'start' }))
  async function drag() {
    const box = (await pane.boundingBox())!
    const from = await center(calendar)
    const initial = await pane.evaluate((el) => el.scrollTop)
    await p.mouse.move(from.x, from.y)
    await p.mouse.down()
    await p.mouse.move(from.x, box.y + box.height - 5, { steps: 12 })
    await expect(m.locator('[data-lifted]')).toHaveAccessibleName('Calendar')
    await expect.poll(() => pane.evaluate((el) => el.scrollTop)).toBeGreaterThan(initial + 115)
    await expect
      .poll(() =>
        pane.evaluate(
          (el) =>
            el.querySelector('.cardOrder')!.getBoundingClientRect().bottom -
            el.getBoundingClientRect().bottom,
        ),
      )
      .toBeLessThanOrEqual(1)
  }
  await drag()
  await p.keyboard.press('Escape')
  await p.mouse.up()
  await expect(at(m, 0)).toHaveAccessibleName('Calendar')
  await expect(m.locator('[data-lifted]')).toHaveCount(0)
  await expect(calendar).toBeInViewport()
  await drag()
  await p.mouse.up()
  await expect(at(m, 5)).toHaveAccessibleName('Calendar')
  await expect(calendar).toBeInViewport()
  await btn(m, 'Cancel').click()
  await btn(v, 'Customize Today').click()
  await expect(at(m, 0)).toHaveAccessibleName('Calendar')
  await clean(p)
})

test('On Kitchen the arrows follow a card to the top and the code error has its own message', async ({
  page: p,
}) => {
  await start(p, 'frame')
  const v = view(p),
    m = dialog(v)
  await btn(v, 'Customize Today').tap()
  const up = btn(m, 'Move To-dos up')
  const down = btn(m, 'Move To-dos down')
  await up.press('Enter')
  await expect(up).toBeDisabled()
  await expect(down).toBeFocused()
  await expect(m.locator('[aria-live="polite"]')).toContainText('To-dos moved to position 1')
  await m.getByLabel('Grown-up code').fill('1111')
  await btn(m, 'Save').tap()
  await expect(v.getByRole('status')).toContainText('That’s not it')
  await m.getByLabel('Grown-up code').fill('2468')
  await btn(m, 'Save').tap()
  await expect(v.getByRole('status')).toContainText('Today updated')
  await clean(p)
})
