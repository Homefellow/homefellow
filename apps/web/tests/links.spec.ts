import type { Page } from '@playwright/test'
import { btn, clean, device, dialog, expect, openScenario, start, test, view } from './helpers'

function controls(p: Page) {
  const v = view(p),
    m = dialog(v),
    page = v.locator('.entityPage')
  return {
    v,
    m,
    page,
    home: () => btn(v.locator('nav'), 'Household').click(),
    add: () => btn(v.locator('.home .pageHeader'), 'Add').click(),
    links: page.locator('.pageLinks'),
    q: m.getByRole('searchbox'),
    name: m.getByLabel('Name', { exact: true }),
    back: () => btn(page.locator('.entityBar'), 'Back').click(),
  }
}

test('Same-named furnaces stay distinct through filter, role, Back, save, Undo and sync', async ({
  page: p,
}) => {
  await start(p, 'tablet')
  const { v, m, home, add, q, back, name, links } = controls(p)
  await home()
  await add()
  await q.fill('furnace')
  await btn(m, 'Furnace').click()
  await btn(m, 'Add another').click()
  await btn(m, 'Trane').click()
  await btn(m, 'Room').click()
  await btn(m, 'Attic').click()
  await btn(m, 'Add the furnace').click()
  await back()
  await add()
  await q.fill('hvac')
  await btn(m, 'Heating and cooling').click()
  await btn(m, 'Type a name').click()
  await name.fill('River Heating')
  await btn(m, 'Next').click()
  await btn(m.locator('.targets'), /Carrier.*basement/i).click()
  await btn(m, 'Next').click()
  await btn(m, 'Add River Heating').click()
  await expect(links).toContainText('Carrier, in the basement')
  await expect(links).not.toContainText('attic')
  await btn(links, 'Link people or items').click()
  await q.fill('in the attiC tra')
  const attic = btn(m, /The furnace.*Trane, in the attic/)
  await expect(m.locator('.linkCandidates .row')).toHaveCount(1)
  await attic.click()
  await btn(m, 'Change role').click()
  await expect(m).toContainText(/Trane furnace \(attic\)/i)
  await btn(m, 'Back').click()
  await expect(q).toHaveValue('in the attiC tra')
  await expect(attic).toHaveAttribute('aria-pressed', 'true')
  await btn(m, 'Add as heating and cooling').click()
  await expect(links.locator('.linkedRecord')).toHaveCount(2)
  await expect(links).toContainText('Trane, in the attic')
  await btn(v, 'Undo').click()
  await expect(links.locator('.linkedRecord')).toHaveCount(1)
  await expect(links).toContainText('Carrier, in the basement')
  await device(p, 1)
  await home()
  await v.getByRole('searchbox').fill('River Heating')
  await btn(v, /^River Heating/).click()
  await expect(links).not.toContainText('attic')
  await btn(links, /^The furnace/).click()
  await expect(links).toContainText('River Heating')
  await clean(p)
})

test('Create a provider without silently linking, then add a second role without a second page', async ({
  page: p,
}) => {
  await start(p, 'phone', 350, 694)
  const { v, m, home, q, name, links } = controls(p)
  await home()
  await btn(v.locator('.cast'), 'Biscuit').click()
  await btn(links, 'Choose a provider').click()
  await expect(m).toContainText('Biscuit’s vet and groomer')
  await q.fill('555')
  await expect(m).toContainText('No matching providers')
  await q.fill('River Pet Care')
  await btn(m, 'Add a new provider').click()
  await expect(name).toHaveValue('River Pet Care')
  await btn(m, 'Vet').click()
  await btn(m, 'More about River Pet Care').click()
  await m.getByLabel('Phone', { exact: true }).fill('555-0168')
  await m.getByLabel('Account', { exact: true }).fill('TEST-1167')
  await btn(m, 'Add River Pet Care').click()
  await expect(m).toContainText('Provider role')
  await expect(links).not.toContainText('River Pet Care')
  await btn(m, 'Back').click()
  await expect(q).toHaveValue('River Pet Care')
  await expect(m).not.toContainText('TEST-1167')
  await btn(m, /^River Pet Care/).click()
  await btn(m, 'Add as vet').click()
  const row = btn(links, /^River Pet Care/)
  await expect(row).toContainText('555-0168')
  await expect(links).not.toContainText('1167')
  await btn(links, 'Choose a provider').click()
  await q.fill('River Pet Care')
  await btn(m, 'Add a new provider').click()
  await expect(btn(m, 'Add River Pet Care')).toBeDisabled()
  await btn(m, 'Open River Pet Care').click()
  await expect(btn(m, 'Add as vet')).toBeDisabled()
  await btn(m, 'Groomer').click()
  await btn(m, 'Add as groomer').click()
  await expect(row).toContainText('Vet and groomer')
  await expect(links.locator('.linkedRecord')).toHaveCount(2)
  await btn(v, 'Undo').click()
  await expect(row).toContainText('Vet')
  await expect(row).not.toContainText(/groomer/i)
  await expect(btn(links, /^Paws/)).toContainText('Vet and groomer')
  await clean(p)
})

test('Policy coverage limits can be expanded. A different role changes the heading until Undo', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 390, height: 844 })
  await openScenario(p, '/?scene=policy&layout=phone')
  const { v, m, links, page } = controls(p)
  await btn(links, 'Link to policy').click()
  await expect(btn(m, /furnace/i)).toHaveCount(0)
  await btn(m, 'Show all records').click()
  await btn(m, /furnace/i).click()
  await btn(m, 'Change role').click()
  await expect(btn(m, 'Insurer')).toHaveAttribute('aria-pressed', 'true')
  await btn(m, 'Heating and cooling').click()
  await btn(m, 'Add as heating and cooling').click()
  await expect(links).toContainText('Looks after')
  await expect(btn(links, /^The furnace/)).toContainText('Heating and cooling · Carrier')
  await expect(btn(links, 'Link people or items')).toBeVisible()
  await expect(page).not.toContainText('RIV-')
  await btn(v, 'Undo').click()
  await expect(links).toContainText('Who or what is covered')
  await expect(links).not.toContainText('furnace')
  await expect(links).toContainText('The Honda')
  await clean(p)
})

for (const [layout, width, height] of [
  ['phone', 320, 650],
  ['tablet', 1194, 834],
  ['mac', 1440, 960],
] as const) {
  test(
    layout +
      ' links several visible and filtered records in one change with exclusive household selection',
    async ({ page: p }) => {
      await start(p, layout, width, height)
      const { v, m, links, q, home } = controls(p)
      await home()
      if (layout !== 'mac') await btn(v.locator('.areaGrid'), /^Pets /).click()
      await btn(v.getByRole('region', { name: 'Pets', exact: true }), /^Paws/).click()
      await btn(links, 'Link people or items').click()
      const eli = btn(m, /^Eli\b/),
        whole = btn(m, 'The whole household')
      await eli.click()
      await whole.click()
      await expect(eli).toHaveAttribute('aria-pressed', 'false')
      await btn(m, /^Nora\b/).click()
      await expect(whole).toHaveAttribute('aria-pressed', 'false')
      await q.fill('sam')
      await expect(whole).toHaveCount(0)
      await btn(m, /^Sam\b/).click()
      await btn(m, 'Clear search (2 selected)').click()
      await expect(q).toHaveValue('')
      await expect(m.locator('.linkCandidates [aria-pressed="true"]')).toHaveCount(2)
      await clean(p)
      await btn(m, 'Add as vet').click()
      await expect(links.locator('.linkedRecord')).toHaveCount(3)
      await expect(links).toContainText('Nora')
      await expect(links).toContainText('Sam')
      await expect(links).not.toContainText('Eli')
      await btn(v, 'Undo').click()
      await expect(links.locator('.linkedRecord')).toHaveCount(1)
      await expect(links).toContainText('Biscuit')
      await clean(p)
    },
  )
}
