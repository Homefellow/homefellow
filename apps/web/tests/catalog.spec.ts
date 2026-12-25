import { test, expect, start, btn, view, dialog, clean, device } from './helpers'

test('Air filter for an empty home asks for a unit first and never assumes a schedule', async ({
  page: p,
}) => {
  await start(p, 'phone', 350, 690, true)
  await p.getByLabel('Household name').fill('Rivera Studio')
  await btn(p, 'Start a household').click()
  await btn(p, 'You').click()
  await p.getByLabel('Your name').fill('Sam')
  await btn(p, 'Add').click()
  await btn(p, "It's just me").click()
  await btn(p, 'Not now').click()
  await btn(p, 'Go to Today').click()
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Household').click()
  await btn(v, /^Home systems /).click()
  await btn(v, 'Add equipment or a filter').click()
  await btn(v, 'Air filter').click()
  await expect(m).toContainText('Add the unit first')
  await btn(m, 'Add a furnace').click()
  await btn(m, 'Carrier').click()
  await btn(m, 'Under 5 years').click()
  await btn(m, '16 × 25 × 1').click()
  await expect(m.getByRole('switch')).not.toBeChecked()
  await btn(m, 'Save now').click()
  await expect(m).toHaveCount(0)
  await btn(v, /^The furnace/).click()
  await expect(v.locator('.pageSupply')).toContainText('16 × 25 × 1')
  const summary = v.locator('.profile p')
  await expect(summary).toContainText('Estimated installation')
  expect(await summary.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1)
  await expect(v.locator('.upcoming')).toHaveCount(0)
  await clean(p)
})
for (const layout of ['phone', 'tablet', 'mac']) {
  test(
    layout +
      ' filter lookup puts the saved size first, selects between two units and preserves the original search',
    async ({ page: p }) => {
      await start(p, layout)
      const v = view(p),
        m = dialog(v),
        search = m.getByRole('searchbox')
      const home = () => btn(v.locator('nav'), 'Household').click()
      const add = () => btn(v.locator('.home .pageHeader'), 'Add').click()
      await home()
      await add()
      await search.fill('filters')
      const rows = m.locator('.card .row')
      await expect(rows.first()).toContainText('The furnace')
      await expect(rows.first()).toContainText(/basement/i)
      await expect(rows.first()).toContainText('16 × 25 × 1')
      await btn(m, /^Air filter/).click()
      await expect(m.getByRole('textbox').first()).toHaveValue('16 × 25 × 1')
      await btn(m, 'Cancel').click()
      await expect(m).toHaveCount(0)
      await add()
      await search.fill('Air conditioners')
      await btn(m, /^Air conditioner/).click()
      await btn(m, 'Room').click()
      await btn(m, 'Attic').click()
      await btn(m, 'Add the air conditioner').click()
      await btn(v.locator('.entityBar'), 'Back').click()
      if (layout !== 'tablet') await btn(v.locator('.home .pageHeader'), 'Search').click()
      const q = v.getByRole('searchbox')
      await q.fill('HVAC filters')
      await btn(v, /^Air filter/).click()
      await expect(m).toContainText('Which unit takes this filter?')
      await expect(btn(m, /furnace.*basement/i)).toBeVisible()
      await btn(m, /air conditioner.*Attic/i).click()
      const size = m.getByRole('textbox').first()
      await expect(size).toHaveValue('')
      await size.fill('001-AC')
      await btn(m, 'Save').click()
      await expect(q).toHaveValue('HVAC filters')
      await q.fill('basement filter')
      await btn(v, /^The furnace/).click()
      await expect(v.locator('.pageSupply')).toContainText('16 × 25 × 1')
      await btn(v.locator('.entityBar'), 'Back').click()
      await expect(q).toHaveValue('basement filter')
      await device(p, 1)
      await home()
      if (layout !== 'mac') await btn(v, /^Home systems /).click()
      await btn(v, 'Air filter').click()
      await btn(m, /air conditioner.*Attic/i).click()
      await expect(size).toHaveValue('001-AC')
      await btn(m, 'Cancel').click()
      await clean(p)
    },
  )
}
test('Custom catalog results start with a name only. Exact aliases leave saved names and ordinary catalog choices intact', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v),
    q = m.getByRole('searchbox')
  await btn(v.locator('nav'), 'Household').click()
  const add = () => btn(v.locator('.home .pageHeader'), 'Add').click()
  await add()
  for (const [query, label] of [
    ['washing machines', 'Washer'],
    ['furnaces', 'Furnace'],
    ['water filters', 'Fridge'],
    ['Freezer', 'Freezer'],
    ['Microwave', 'Microwave'],
    ['veterinarians', 'Vet'],
  ]) {
    await q.fill(query)
    await expect(btn(m, new RegExp('^' + label))).toBeVisible()
  }
  await q.fill('Boiler')
  await expect(btn(m, /^Furnace/)).toHaveCount(0)
  await btn(m, /^Boiler/).click()
  await expect(m.getByLabel('Name', { exact: true })).toHaveValue('Boiler')
  await btn(m, 'Add Boiler').click()
  await expect(v.locator('.entityPage')).toContainText('Boiler')
  await expect(v.locator('.pageSupply')).toHaveCount(0)
  await expect(v.locator('.upcoming')).toHaveCount(0)
  await btn(v.locator('.entityBar'), 'Back').click()
  await add()
  await q.fill('Boiler')
  await expect(m.locator('.card .row').first()).toContainText('Boiler')
  await q.press('Enter')
  await expect(btn(v.locator('.entityPage'), 'Add location')).toBeVisible()
  await clean(p)
})

test('Search keeps its query through a matching catalog shortcut, a save and Back. Weak matches have no Call action', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Household').click()
  await btn(v.locator('.home .pageHeader'), 'Search').click()
  const q = v.getByRole('searchbox')
  await q.fill('the vet')
  const call = btn(v, /^Call Paws/)
  await expect(call).toBeVisible()
  await q.fill('paws claws office')
  await expect(btn(v, /^Paws & Claws/)).toBeVisible()
  await expect(call).toHaveCount(0)
  await q.fill('Fridge')
  await btn(v, 'Fridge').click()
  await expect(btn(m, 'LG')).toBeVisible()
  await btn(m, 'Close').click()
  await expect(q).toHaveValue('Fridge')
  await q.fill('car')
  await btn(v, 'Car').click()
  await expect(btn(m, 'Honda')).toBeVisible()
  await btn(m, 'Close').click()
  await q.fill('Pilot')
  await btn(v, /^Honda Pilot Car/).click()
  await expect(m).toContainText('What year?')
  await btn(m, 'Save now').click()
  await expect(v.locator('.entityPage h1')).toHaveText('The Pilot')
  await btn(v.locator('.entityBar'), 'Back').click()
  await expect(q).toHaveValue('Pilot')
  await expect(v.locator('.placeResults .row').first()).toContainText('The Pilot')
  await clean(p)
})
test('An unknown item can be saved by name without choosing a type or provider', async ({ page: p }) => {
  await start(p, 'phone', 320, 630)
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Household').click()
  await btn(v.locator('.home .pageHeader'), 'Add').click()
  await m.getByRole('searchbox').fill('Rain gauge')
  await expect(m).toContainText('Nothing called “Rain gauge”')
  await btn(m, 'Add “Rain gauge” at home').click()
  await btn(m, 'Add Rain gauge').click()
  await expect(v.locator('.entityPage h1')).toHaveText('Rain gauge')
  await expect(v.locator('.pageSupply')).toHaveCount(0)
  await clean(p)
})

test('Saved practice first through vet aliases, cleared on edit. A pet shortcut selects only the matching kind', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Household').click()
  await btn(v.locator('.home .pageHeader'), 'Add').click()
  const q = m.getByRole('searchbox')
  for (const text of ['vet', 'veterinarian']) {
    await q.fill(text)
    await expect(m.locator('.card .row').first()).toContainText('Paws & Claws')
    await expect(btn(m, /Paws & Claws.*Already here/)).toBeVisible()
    await expect(btn(m, 'Vet')).toBeVisible()
  }
  await q.fill('veterinarianxyz')
  await expect(m).not.toContainText('Paws & Claws')
  await expect(btn(m, /at home/)).toBeVisible()
  await q.fill('rabb')
  await btn(m, /^A pet Rabbit/).click()
  await expect(btn(m, 'Rabbit')).toHaveAttribute('aria-pressed', 'true')
  await expect(btn(m, 'Dog')).toHaveAttribute('aria-pressed', 'false')
  await clean(p)
})
