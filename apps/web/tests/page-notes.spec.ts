import { devices, type Locator } from '@playwright/test'
import { test, expect, btn, view, clean, start, dialog, scene, device, openScenario } from './helpers'

const note = (v: Locator) => btn(v.locator('.pageNotes'), /^Groomed/)
const hidden = 'Keep off family screens'
const show = 'Show on family screens'

test('The note menu changes just privacy. An edit on another device makes the old menu stale', async ({
  page: p,
}) => {
  await start(p, 'phone', 1480, 966)
  await btn(p, 'Side by side').click()
  await p.getByLabel('Second device').selectOption('1')
  const sam = view(p),
    jo = p.locator('.pane[data-device="1"]')
  for (const v of [sam, jo]) {
    await btn(v.locator('nav'), 'Household').click()
    await btn(v.locator('.cast'), 'Biscuit').click()
    await expect(note(v)).toContainText('October 24, Sam')
    await expect(note(v)).toHaveAccessibleDescription('October 24, Sam')
  }
  await note(sam).click({ button: 'right' })
  await btn(dialog(sam), hidden).click()
  for (const v of [sam, jo]) {
    await expect(note(v)).toContainText('Private')
    await expect(note(v)).toContainText('October 24, Sam')
    await expect(note(v)).toContainText('shorter cut next time')
  }
  await note(sam).press('Shift+F10')
  await expect(btn(dialog(sam), show)).toBeVisible()
  await note(jo).click()
  const other = dialog(jo)
  await other.getByLabel('Date', { exact: true }).fill('2025-12-15')
  await other.getByLabel('Note', { exact: true }).fill('Groomed and washed')
  await btn(other, 'Save').click()
  await btn(dialog(sam), show).click()
  await expect(dialog(sam)).toContainText('This record changed')
  await btn(dialog(sam), 'Remove').click()
  await expect(dialog(sam)).toContainText('This record changed')
  await p.keyboard.press('Escape')
  await expect(note(sam)).toContainText('Groomed and washed')
  await expect(note(sam)).toContainText('December 15, 2025')
  await expect(note(sam)).toContainText('Private')
  await note(sam).press('Shift+F10')
  await btn(dialog(sam), show).click()
  await expect(note(jo)).not.toContainText('Private')
  await expect(note(jo)).toContainText('December 15, 2025')
  await btn(sam, 'Undo').click()
  await expect(note(jo)).toContainText('Private')
  await p.reload()
  await scene(p, 'biscuit')
  await expect(note(view(p))).toContainText('Groomed and washed')
  await expect(note(view(p))).toContainText('Private')
  await clean(p)
})

for (const layout of ['tablet', 'mac']) {
  test(layout + ' note shortcuts cancel, remove and undo on the original row', async ({ page: p }) => {
    await start(p, layout)
    await scene(p, 'biscuit')
    const v = view(p),
      m = dialog(v)
    await note(v).press('Shift+F10')
    await p.keyboard.press('Home')
    await expect(btn(m, hidden)).toBeFocused()
    await p.keyboard.press('Escape')
    await expect(note(v)).toBeFocused()
    await note(v).press('Shift+F10')
    await p.keyboard.press('End')
    await expect(btn(m, 'Remove')).toBeFocused()
    await p.keyboard.press('Enter')
    await expect(note(v)).toHaveCount(0)
    await btn(v, 'Undo').click()
    await expect(note(v)).toContainText('shorter cut next time')
    await btn(v, 'Add a note').click()
    await expect(m).toHaveAccessibleName('New note')
    await expect(m.getByLabel('Note', { exact: true })).toBeFocused()
    await expect(btn(m, 'Save')).toBeDisabled()
    await m.getByLabel('Note', { exact: true }).fill('  ')
    await expect(btn(m, 'Save')).toBeDisabled()
    await btn(m, 'Cancel').click()
    await expect(v.locator('.pageNote')).toHaveCount(1)
    await clean(p)
  })
}

test.describe('Android touch', () => {
  test.use({ hasTouch: true, isMobile: true, userAgent: devices['Pixel 7'].userAgent })
  test('A hold on Eli’s phone opens note actions without opening the editor. Private notes stay on personal devices', async ({
    page: p,
  }) => {
    await p.setViewportSize({ width: 320, height: 568 })
    await openScenario(p, '/?scene=home&layout=phone&text=largest&fit=1')
    await btn(p, 'Preview controls').tap()
    await device(p, 3)
    await scene(p, 'biscuit')
    await btn(p, 'Hide controls').tap()
    const v = view(p),
      row = note(v),
      m = dialog(v)
    await row.scrollIntoViewIfNeeded()
    const touch = {
      pointerType: 'touch',
      pointerId: 2,
      isPrimary: true,
      button: 0,
      clientX: 145,
      clientY: 240,
    }
    await row.dispatchEvent('pointerdown', touch)
    await expect(btn(m, hidden)).toBeVisible()
    await row.dispatchEvent('pointerup', touch)
    await row.dispatchEvent('click', { detail: 1 })
    await expect(m.getByRole('textbox')).toHaveCount(0)
    await expect(btn(m, hidden)).toBeInViewport()
    await btn(m, hidden).tap()
    await expect(row).toContainText('Private')
    await btn(p, 'Preview controls').tap()
    await device(p, 0)
    await scene(p, 'biscuit')
    await btn(p, 'Hide controls').tap()
    await expect(row).toContainText('Private')
    await btn(p, 'Preview controls').tap()
    await device(p, 2)
    await btn(p, 'Hide controls').tap()
    await expect(v.locator('.entityPage')).toHaveCount(0)
    await expect(v).not.toContainText('shorter cut next time')
    await expect(btn(v, 'Household')).toHaveCount(0)
    await clean(p)
  })
})
