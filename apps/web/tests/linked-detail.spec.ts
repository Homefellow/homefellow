import { test, btn, view, dialog, openScenario, clean, expect } from './helpers'
for (const [layout, width, height] of [
  ['phone', 390, 844],
  ['tablet', 1194, 834],
  ['mac', 1440, 960],
] as const) {
  test(
    layout + ' linked questions return to More questions at the end of Household',
    async ({ page: p }) => {
      await p.setViewportSize({ width, height })
      await openScenario(p, '/?scene=homeMore&layout=' + layout + '&fit=1')
      const v = view(p),
        m = dialog(v)
      await expect(m).toContainText('More questions')
      await btn(m, 'Done').click()
      const opener = btn(v.locator('.home'), 'More questions')
      await expect(opener).toBeFocused()
      await expect(opener).toBeInViewport({ ratio: 0.99 })
      await opener.press('Enter')
      await expect(m).toContainText('More questions')
      await clean(p)
    },
  )
  test(
    layout + ' linked to-do can be cancelled back to the trip, saved and found from Planner',
    async ({ page: p }) => {
      await p.setViewportSize({ width, height })
      await openScenario(p, '/?scene=beforeEvent&layout=' + layout + '&fit=1')
      const v = view(p),
        m = dialog(v)
      if (layout === 'mac') {
        await expect(m.getByLabel('When?', { exact: true })).toHaveValue('before_event')
        await expect(btn(m, /^Eli’s field trip/)).toHaveAttribute('aria-pressed', 'true')
        await expect(btn(m, 'The day before')).toHaveAttribute('aria-pressed', 'true')
      } else await expect(m).toContainText('The day before Eli’s field trip')
      if (layout === 'tablet') {
        // Each browser rounds centered elements to its own pixel grid.
        // Centering again must move the agenda by exactly zero pixels.
        const moved = await v
          .locator('.agendaEvent')
          .filter({ hasText: 'Eli’s field trip' })
          .first()
          .evaluate(async (row) => {
            await document.fonts.ready
            await new Promise(requestAnimationFrame)
            const agenda = row.closest('.agendaList')!
            const before = agenda.scrollTop
            row.scrollIntoView({ block: 'center', inline: 'nearest' })
            return agenda.scrollTop - before
          })
        expect(moved).toBe(0)
      }
      await btn(m, 'Cancel').click()
      await expect(m).toContainText('Eli’s field trip')
      await btn(m, 'Add a to-do before this').click()
      await m.getByLabel('Title', { exact: true }).fill('Put the ticket in the bag')
      await btn(m, 'Add to-do').click()
      if (await btn(m, 'Not now').isVisible()) await btn(m, 'Not now').click()
      await expect(m).toContainText('Put the ticket in the bag')
      await btn(m, 'Close').click()
      const trip = btn(v, /Eli’s field trip/).first()
      await expect(trip).toBeInViewport()
      await trip.click()
      await expect(m).toContainText('Put the ticket in the bag')
      await clean(p)
    },
  )
}

for (const [layout, width, height] of [
  ['phone', 390, 844],
  ['tablet', 834, 1194],
  ['mac', 1440, 960],
] as const) {
  for (const [scene, title] of [
    ['newReward', 'New reward'],
    ['newChore', 'New chore'],
  ] as const) {
    test(layout + ' ' + scene + ' closes to its accessible control in Chores', async ({ page: p }) => {
      await p.setViewportSize({ width, height })
      await openScenario(p, '/?scene=' + scene + '&layout=' + layout + '&fit=1')
      const v = view(p),
        m = dialog(v)
      await expect(m).toContainText(title)
      await btn(m, 'Cancel').click()
      const add = scene === 'newChore' && layout !== 'mac'
      const trigger = btn(v.locator('.choresPage'), add ? 'Add' : title)
      await expect(trigger).toBeFocused()
      await expect(trigger).toBeInViewport({ ratio: 0.99 })
      await trigger.press('Enter')
      if (add) await btn(m, title).click()
      await expect(m).toContainText(title)
      await clean(p)
    })
  }
}
