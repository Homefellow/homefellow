import { devices } from '@playwright/test'
import { test, expect, btn, view, start, openScenario, clean } from './helpers'

for (const preference of ['reduce', 'no-preference'] as const) {
  test('Setup hands keyboard focus to the week with motion ' + preference, async ({ page }) => {
    await page.emulateMedia({ reducedMotion: preference })
    await start(page, 'mac', 1350, 905, true)
    const v = view(page)
    await btn(v, 'Start a household').click()
    const family = v.getByLabel('Household name')
    await family.fill('The Riveras')
    await family.press('Enter')
    const name = v.getByLabel('Your name')
    await name.fill('Sam')
    await name.press('Enter')
    await page.keyboard.press('Enter')
    await btn(v, "It's just me").press('Enter')
    const heading = v.getByRole('heading', { name: 'See everyone’s week together' })
    await expect(heading).toBeVisible()
    const motion = await v
      .locator('.week .setupPage')
      .evaluate((node) => getComputedStyle(node).animationName)
    expect(motion === 'none').toBe(preference === 'reduce')
    await expect(heading).toBeFocused()
    await page.keyboard.press('Tab')
    await expect(v.locator('.setup button:focus')).toBeVisible()
    await clean(page)
  })
}

for (const layout of ['tablet', 'mac']) {
  test(
    'Changing ' + layout + ' board columns keeps the grocery caret and a single schedule',
    async ({ page }) => {
      await page.setViewportSize({ width: 1290, height: 800 })
      await openScenario(page, '/?scene=today&layout=' + layout + '&fit=1')
      const v = view(page)
      const board = v.locator('.board')
      const entry = v.getByRole('textbox', { name: 'Add to Groceries' })
      await expect(board).toHaveClass(/fitted/)
      const original = await board.evaluate((node) => node.clientWidth)
      await entry.fill('Pears and tea')
      await entry.evaluate((field: HTMLInputElement) => field.setSelectionRange(6, 9))
      for (const [width, style] of [
        [540, 'stacked'],
        [original, 'fitted'],
      ] as const) {
        const frames = await board.evaluate(async (node, width) => {
          // Resize just the content column as an inspector does. Sample frames
          // during reflow, before waiting for the final accessibility state.
          const counts: number[] = []
          node.style.width = width + 'px'
          node.style.minWidth = node.style.maxWidth = width + 'px'
          for (let i = 0; i < 16; i++) {
            await new Promise(requestAnimationFrame)
            counts.push(node.querySelectorAll('.widget.schedule').length)
          }
          return counts
        }, width)
        expect([...new Set(frames)]).toEqual([1])
        await expect(board).toHaveClass(new RegExp(style))
        await expect(entry).toHaveValue('Pears and tea')
        await expect(entry).toBeFocused({ timeout: 1500 })
        expect(
          await entry.evaluate((field: HTMLInputElement) => [field.selectionStart, field.selectionEnd]),
        ).toEqual([6, 9])
      }
      await btn(v.locator('nav'), 'Today').focus()
      await board.evaluate((node) => {
        node.style.width = node.style.minWidth = node.style.maxWidth = '520px'
      })
      await expect(board).toHaveClass(/stacked/)
      await expect(btn(v.locator('nav'), 'Today')).toBeFocused()
      await board.evaluate((node) => {
        node.style.width = node.style.minWidth = node.style.maxWidth = ''
      })
      await expect(board).toHaveClass(/fitted/)
      await expect(entry).toHaveValue('Pears and tea')
      await expect(btn(v.locator('nav'), 'Today')).toBeFocused()
      await clean(page)
    },
  )
}

for (const android of [true, false]) {
  test.describe(android ? 'Android' : 'iOS', () => {
    test.use({
      hasTouch: true,
      isMobile: true,
      reducedMotion: 'reduce',
      ...(android && { userAgent: devices['Pixel 7'].userAgent }),
    })
    for (const layout of ['phone', 'tablet']) {
      test(layout + ' brings the week heading into focus without motion', async ({ page }) => {
        await start(page, layout, 1160, 912, true)
        const v = view(page)
        await v.getByLabel('Household name').fill('The Riveras')
        await btn(v, 'Start a household').tap()
        await btn(v, 'You').tap()
        await v.getByLabel('Your name').fill('Sam')
        await btn(v, 'Add').tap()
        await btn(v, "It's just me").tap()
        await expect(v.getByRole('heading', { name: 'Your week', exact: true })).toBeFocused()
        expect(await v.locator('.week .setupPage').evaluate((e) => e.getAnimations().length)).toBe(0)
        await clean(page)
      })
    }
  })
}
