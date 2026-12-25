import { test, expect, openScenario, start, btn, view, dialog, scene, device, clean } from './helpers'

test.describe('Day in larger type', () => {
  test.use({ hasTouch: true })
  for (const [layout, width, height] of [
    ['phone', 320, 568],
    ['tablet', 1194, 834],
  ] as const)
    test(
      layout + ' uses one readable schedule and full event details at the largest text size',
      async ({ page: p }) => {
        await p.setViewportSize({ width, height })
        await openScenario(p, '/?scene=day&layout=' + layout + '&text=largest&fit=1')
        const v = view(p),
          m = dialog(v)
        const tools = v.locator('.dayTools'),
          list = v.locator('.dayAsList')
        await expect(list.getByRole('heading')).toHaveText('Thursday, December 17')
        await expect(list).toContainText(/School holiday.*Eli’s field trip.*Piano/s)
        await expect(v.locator('.comingUp,.timeBlock')).toHaveCount(0)
        expect((await tools.boundingBox())!.height).toBeLessThan(65)
        await btn(tools, 'Day options').tap()
        await expect(btn(m, /Show as list|Show hours/)).toHaveCount(0)
        await btn(m, 'Previous day').tap()
        await expect(list).toContainText(/Pack a lunch for Eli.*Parent-teacher evening/s)
        await btn(tools, 'Day options').tap()
        await btn(m, 'Next day').tap()
        await btn(list, /Eli’s field trip/).tap()
        if (layout === 'phone') {
          await expect(m).toHaveAttribute('data-detent', 'full')
          expect((await m.boundingBox())!.height).toBeGreaterThan(height * 0.84)
        }
        // A rising sheet moves between two Playwright round trips. Check the
        // gap in one layout at each frame, then measure the settled controls.
        const gaps = await m.getByText('Science Museum', { exact: true }).evaluate(async (label) => {
          const button = label.parentElement!.querySelector('.directions')!
          const dialog = label.closest('[role="dialog"]')!
          const gaps = []
          do {
            gaps.push(button.getBoundingClientRect().top - label.getBoundingClientRect().bottom)
            if (!dialog.getAnimations().some((animation) => animation.playState === 'running')) break
            await new Promise<void>((resolve) => requestAnimationFrame(() => resolve()))
          } while (true)
          return gaps
        })
        expect(Math.min(...gaps)).toBeGreaterThanOrEqual(-1)
        const place = await m.getByText('Science Museum', { exact: true }).boundingBox()
        const directions = btn(m, 'Directions')
        expect((await directions.boundingBox())!.y).toBeGreaterThanOrEqual(place!.y + place!.height - 1)
        await directions.tap()
        await expect(m).toContainText('Science Museum')
        await expect(m).toContainText('No call, message or map request')
        await btn(m, 'Close').tap()
        await btn(m, 'Close').tap()
        await btn(list, /Piano/).tap()
        await expect(m.getByRole('heading', { name: 'Piano' })).toBeVisible()
        await clean(p)
      },
    )
})

for (const layout of ['tablet', 'mac'])
  test(
    layout + ' event options reach the family note and event-linked to-do on two copies',
    async ({ page: p }) => {
      await start(p, layout, 1490, 1032)
      const v = view(p),
        m = dialog(v)
      await scene(p, 'eventOwn')
      await btn(m, 'More').click()
      await btn(m, 'Add a note').click()
      await m.getByLabel('Note', { exact: true }).fill('Leave the collar at home')
      await btn(m, 'Save').click()
      await expect(btn(m, /Leave the collar at home/)).toContainText('Sam, December 14')
      await btn(m, 'More').click()
      await expect(btn(m, 'Edit note')).toBeVisible()
      await btn(m, 'Add a to-do before this').click()
      await m.getByLabel('Title', { exact: true }).fill('Pack the brush')
      await btn(m, 'Add to-do').click()
      if (await btn(m, 'Not now').isVisible()) await btn(m, 'Not now').click()
      await expect(m).toContainText('Pack the brush')
      await device(p, 1)
      await scene(p, 'eventOwn')
      await expect(m).toContainText('Leave the collar at home')
      await expect(m).toContainText('Pack the brush')
      await clean(p)
    },
  )

test('A busy-only calendar reveals just the person and time, including on a wide inspector', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 1440, height: 960 })
  await openScenario(p, '/?scene=eventBusy&layout=mac&fit=1')
  const v = view(p),
    m = dialog(v)
  await expect(m).toContainText('Sam is busy')
  await expect(m).toContainText('Monday, December 14, 9 to 10 am')
  await expect(m).not.toContainText(/Dentist|retainer|Dr. Lee|Family|Eli/)
  await expect(btn(m, /Edit|More|Directions|Add a/)).toHaveCount(0)
  await clean(p)
})
