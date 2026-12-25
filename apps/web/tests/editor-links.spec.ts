import { test, btn, view, dialog, openScenario, clean, expect } from './helpers'

for (const [layout, width, height] of [
  ['phone', 402, 874],
  ['tablet', 1194, 834],
  ['mac', 1440, 960],
] as const) {
  for (const [scene, opener, title] of [
    ['note', 'Add to page', 'New note'],
    ['hondaOil', 'Add a detail', 'Oil change every'],
    ['hondaModel', 'Model CR-V', 'Model'],
  ] as const) {
    test(
      layout + ' opens ' + scene + ' in context and returns focus to ' + opener + ' without scrolling',
      async ({ page: p }) => {
        await p.setViewportSize({ width, height })
        await openScenario(p, '/?scene=' + scene + '&layout=' + layout + '&fit=1')
        const v = view(p),
          m = dialog(v)
        await expect(m).toContainText(title)
        const page = v.locator('.entityPage')
        const scroll = page.locator('..')
        const where = () => scroll.evaluate((el) => el.scrollTop)
        const before = await where()
        if (layout === 'tablet' && scene === 'hondaOil') expect(before).toBe(0)
        if (layout === 'phone' && scene === 'hondaOil') expect(before).toBeGreaterThan(100)
        await btn(m, 'Cancel').click()
        const trigger = btn(page, new RegExp('^' + opener))
        await expect(trigger).toBeFocused()
        await expect(trigger).toBeInViewport({ ratio: 0.99 })
        expect(await where()).toBe(before)
        await trigger.press('Enter')
        const next = scene === 'note' ? 'Note' : scene === 'hondaOil' ? 'Oil change every' : 'Model'
        await expect(v).toContainText(next)
        await clean(p)
      },
    )
  }
}

for (const [scene, query, opener] of [
  ['airFilter', 'air filter', /^Air filter Choose/],
  ['catalogHealth', 'medical insurance', 'Health insurance Insurer'],
  ['catalogCompany', 'Aetna', 'Aetna Insurance company'],
  ['catalogDoctor', 'pediatrics', 'Pediatrician Doctor'],
  ['catalogVet', 'vet', 'Vet'],
  ['catalogFridge', 'fridge', 'Fridge'],
  ['catalogCar', 'car', 'Car'],
  ['catalogPilot', 'pilot', /^Honda Pilot/],
] as const) {
  test(scene + ' closes back to the matching Household search results', async ({ page: p }) => {
    const layout =
      scene === 'catalogDoctor' || scene === 'catalogFridge'
        ? 'mac'
        : scene === 'catalogCar' || scene === 'catalogCompany'
          ? 'phone'
          : 'tablet'
    const [width, height] =
      layout === 'phone' ? [375, 812] : layout === 'tablet' ? [1194, 834] : [1440, 960]
    await p.setViewportSize({ width, height })
    await openScenario(p, '/?scene=' + scene + '&layout=' + layout + '&fit=1')
    const v = view(p),
      m = dialog(v)
    const heading = m.getByRole('heading').first()
    await expect(heading).toBeVisible()
    const title = await heading.innerText()
    await btn(m, /^(Cancel|Close)$/)
      .first()
      .click()
    await expect(v.locator('.home').getByRole('searchbox')).toHaveValue(query)
    await btn(v.locator('.placeResults'), opener).click()
    await expect(heading).toHaveText(title)
    await clean(p)
  })
}
