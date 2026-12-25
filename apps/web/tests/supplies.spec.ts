import { devices, type Locator } from '@playwright/test'
import { test, expect, start, btn, view, dialog, clean, device } from './helpers'

async function openFurnace(v: Locator) {
  await btn(v.locator('nav'), 'Household').click()
  const unit = btn(v, /^The furnace Carrier/)
  if (!(await unit.isVisible())) await btn(v, /^Home systems /).click()
  await unit.click()
}

for (const android of [false, true]) {
  test.describe(android ? 'Android browser' : 'Apple layouts', () => {
    test.use({
      reducedMotion: 'reduce',
      colorScheme: 'dark',
      ...(android && { userAgent: devices['Pixel 7'].userAgent, hasTouch: true, isMobile: true }),
    })
    for (const layout of android ? ['phone', 'tablet'] : ['phone', 'tablet', 'mac']) {
      test(
        layout + ' keeps a filter location independent of size and shares Undo',
        async ({ page: p }) => {
          await start(p, layout)
          // Desktop uses the browser's zoom. Only phones and tablets have the in-app scale.
          if (layout !== 'mac') await p.getByLabel('Text size', { exact: true }).selectOption('largest')
          const v = view(p),
            m = dialog(v),
            part = v.locator('.pageSupply')
          await openFurnace(v)
          await btn(part, /Filter size/).click()
          await btn(m, 'Remove').click()
          await expect(btn(part, 'Add filter size')).toBeVisible()
          await expect(btn(part, /Add to list/)).toHaveCount(0)
          await expect(btn(part, /Log change/)).toBeEnabled()
          const add = btn(part, 'Add filter location')
          await expect(add).toBeVisible()
          await add.focus()
          await p.keyboard.press('Enter')
          await m.getByRole('textbox').first().fill('Hall closet')
          await btn(m, 'Save').click()
          await expect(part).toContainText('Hall closet')
          await expect(btn(part, 'Add filter size')).toBeVisible()
          await btn(part, 'Add filter size').click()
          await m.getByRole('textbox').first().fill('20x20x1')
          await btn(m, 'Save').click()
          await expect(btn(part, /Add to list/)).toBeEnabled()
          await btn(v, 'Undo').click()
          await expect(btn(part, /Add to list/)).toHaveCount(0)
          await device(p, 1)
          await openFurnace(v)
          await expect(part).toContainText('Hall closet')
          await expect(btn(part, 'Add filter size')).toBeVisible()
          await expect(btn(part, /Add to list/)).toHaveCount(0)
          await clean(p)
        },
      )
    }
  })
}

test('Turning off Lists removes shopping and keeps filter editing and logging', async ({ page: p }) => {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  await btn(v, 'Settings').click()
  await btn(v, /^Household apps/).click()
  await m.getByRole('switch', { name: 'Lists', exact: true }).click()
  await btn(m, 'Close').click()
  await btn(v, 'Done').click()
  await device(p, 1)
  await openFurnace(v)
  const part = v.locator('.pageSupply')
  await expect(btn(part, /Add to list/)).toHaveCount(0)
  await expect(btn(part, 'Add filter location')).toBeEnabled()
  await expect(btn(part, /Log change/)).toBeEnabled()
  await clean(p)
})
