import type { Locator, Page } from '@playwright/test'
import { test, expect, start, btn, view, dialog, clean } from './helpers'

async function begin(p: Page, layout = 'phone') {
  const width = layout === 'phone' ? 320 : layout === 'tablet' ? 834 : 1440
  await start(p, layout, width, width === 320 ? 640 : 960)
  const v = view(p),
    m = dialog(v),
    page = v.locator('.entityPage')
  await btn(v.locator('nav'), 'Household').click()
  const add = () => btn(v.locator('.home .pageHeader'), 'Add').click()
  const back = () => btn(v.locator('.entityBar'), 'Back').click()
  const kitchen = async () => {
    if (layout !== 'mac') await btn(v, /^Kitchen /).click()
    return v.locator('.areaPanel[aria-label="Kitchen"]')
  }
  return { v, m, page, add, back, kitchen }
}
async function fridge(m: Locator) {
  await m.getByRole('searchbox').fill('fridge')
  await btn(m, 'Fridge').click()
  await btn(m, 'LG').click()
  await btn(m, 'Save now').click()
}
for (const layout of ['phone', 'tablet', 'mac']) {
  test(
    layout +
      ' general Add opens one page, Undo removes it and Back returns to Household with the saved row',
    async ({ page: p }) => {
      const { v, m, page, add, back, kitchen } = await begin(p, layout)
      await add()
      await fridge(m)
      await expect(btn(page, 'Edit')).toBeVisible()
      await expect(page).toContainText('LG')
      await btn(v, 'Undo').click()
      await expect(page).toHaveCount(0)
      await expect(v.locator('.home')).toContainText('Add a fridge or oven')
      await expect(v.locator('.home')).not.toContainText('LG fridge')
      await add()
      await fridge(m)
      await back()
      if (layout !== 'mac') {
        await expect(btn(v, /^Kitchen /)).toContainText('LG fridge')
        await btn(v.locator('.recentItem'), /^The fridge/).click()
        await expect(page).toContainText('LG')
        await back()
      }
      const panel = await kitchen()
      await expect(btn(panel, /^The fridge/)).toHaveCount(1)
      await clean(p)
    },
  )
  test(
    layout + ' a custom item saved in a different area offers Open, then a room can be saved and undone',
    async ({ page: p }) => {
      const { v, m, page, back, kitchen } = await begin(p, layout)
      const panel = await kitchen()
      await btn(panel, 'Add a kitchen appliance').click()
      await btn(panel, 'Something else').click()
      await m.getByLabel('Name', { exact: true }).fill('Sump pump')
      await btn(m, 'Add Sump pump').click()
      const feedback = v.getByRole('status')
      await expect(feedback).toContainText('Added Sump pump in Home systems')
      await expect(panel).not.toContainText('Sump pump')
      await btn(feedback, 'Open').click()
      await expect(page).not.toContainText('Something else.')
      await btn(page, 'Add location').click()
      await btn(m, 'Kitchen').click()
      await expect(m).toContainText('Find it in Kitchen and Home systems.')
      await btn(m, 'Basement').click()
      await btn(m, 'Save').click()
      await expect(page).toContainText('In the basement.')
      await btn(v, 'Undo').click()
      await expect(btn(page, 'Add location')).toBeVisible()
      await back()
      await expect(panel).toBeVisible()
      await clean(p)
    },
  )
}
for (const layout of ['phone', 'tablet', 'mac']) {
  test(
    layout + ' identifies the saved fridge before allowing another with the same name',
    async ({ page: p }) => {
      const { v, m, page, add, back, kitchen } = await begin(p, layout)
      await add()
      await fridge(m)
      await btn(page, 'Add model number').click()
      await m.getByRole('textbox').first().fill('Rivera 202')
      await btn(m, 'Save').click()
      await btn(page, 'Add location').click()
      await btn(m, 'Garage').click()
      await btn(m, 'Save').click()
      await back()
      await add()
      await btn(m, /^Something at home/).click()
      await btn(m, 'Fridge').click()
      const warning = m.locator('.duplicate')
      await expect(warning).toContainText('LG, in the garage')
      await expect(btn(warning, 'Open The fridge')).toBeVisible()
      await expect(btn(m, 'Save now')).toHaveCount(0)
      await btn(m, 'Whirlpool').click()
      await expect(warning).toContainText('LG, in the garage')
      await expect(warning).not.toContainText(/Whirlpool|Rivera 202/)
      await btn(warning, 'Add another').click()
      await expect(warning).toHaveCount(0)
      await btn(m, 'Save now').click()
      await expect(page).toContainText('Whirlpool')
      await expect(page).not.toContainText(/garage|Rivera 202/i)
      await back()
      const panel = await kitchen()
      await expect(btn(panel, /^The fridge/)).toHaveCount(2)
      await btn(panel, /^The fridge LG/).click()
      await expect(page).toContainText(/garage/i)
      await expect(page).toContainText('Rivera 202')
      await expect(page).not.toContainText('Whirlpool')
      await clean(v)
    },
  )
}

test('Custom equipment in two areas shares a single local bookmark', async ({ page: p }) => {
  const { v, m, kitchen } = await begin(p)
  const panel = await kitchen()
  await btn(panel, 'Add a kitchen appliance').click()
  await btn(panel, 'Something else').click()
  await btn(m, 'Kitchen').click()
  await expect(m).toContainText('Find it in Kitchen and Home systems.')
  await m.getByLabel('Name', { exact: true }).fill('Coffee maker')
  await btn(m, 'Add Coffee maker').click()
  await btn(panel, /^Revisit Coffee maker/).click()
  await btn(v.locator('.areaPage'), 'Back').click()
  await btn(v, 'Later (1)').click()
  await expect(btn(v.locator('.later'), /^Open Coffee maker/)).toHaveCount(1)
  await btn(v, /^Home systems /).click()
  await btn(v, /^Remove Coffee maker/).click()
  await btn(v.locator('.areaPage'), 'Back').click()
  await expect(v.locator('.later')).toHaveCount(0)
  await clean(p)
})

test('Untouched choices close immediately. Interrupted answers survive Keep editing and clear on Discard', async ({
  page: p,
}) => {
  const { v, m, kitchen } = await begin(p)
  const panel = await kitchen()
  const open = () => btn(panel, 'Fridge').click()
  await open()
  await btn(m, 'Close').click()
  await expect(m).toHaveCount(0)
  await open()
  await btn(m, 'LG').click()
  await btn(m, 'Back').click()
  await btn(m, 'Close').click()
  await btn(m, 'Keep editing').click()
  await expect(btn(m, 'LG')).toHaveAttribute('aria-pressed', 'true')
  await btn(m, 'Close').click()
  await btn(m, 'Discard').click()
  await open()
  await expect(btn(m, 'LG')).toHaveAttribute('aria-pressed', 'false')
  await btn(m, 'Other').click()
  await m.getByLabel('Brand', { exact: true }).fill('Rivera')
  await expect(btn(m, 'Save now')).toHaveCount(0)
  await p.keyboard.press('Escape')
  await btn(m, 'Keep editing').click()
  await expect(m.getByLabel('Brand', { exact: true })).toHaveValue('Rivera')
  await btn(m, 'Next').click()
  await p.keyboard.press('Escape')
  await btn(m, 'Discard').click()
  await expect(m).toHaveCount(0)
  await expect(v).not.toContainText('The fridge')
  await clean(p)
})
test('Room alone survives the water filter question, and area Open returns to the new item', async ({
  page: p,
}) => {
  const { v, m, kitchen, back, page } = await begin(p)
  const panel = await kitchen()
  await btn(panel, 'Fridge').click()
  await btn(m, 'Room').click()
  await btn(m, 'Garage').click()
  await expect(btn(m, 'Save now')).toHaveCount(0)
  await btn(m, 'Water filter').click()
  await expect(btn(m, 'Yes')).toBeVisible()
  await btn(m, 'Next').click()
  await expect(btn(m, 'Garage')).toHaveAttribute('aria-pressed', 'true')
  await btn(m, 'Add the fridge').click()
  await expect(btn(panel, /^The fridge/)).toContainText('in the garage')
  await btn(v.getByRole('status'), 'Open').click()
  await expect(page).toContainText('In the garage.')
  await expect(page.locator('.upcoming')).toHaveCount(0)
  await back()
  await expect(btn(panel, /^The fridge/)).toHaveCount(1)
  await clean(p)
})
