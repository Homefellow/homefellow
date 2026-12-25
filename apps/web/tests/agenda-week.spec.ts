import { test, expect, start, btn, view, dialog, clean, openScenario } from './helpers'

test('Agenda jumps to the next appointment but adds to the selected empty day', async ({ page: p }) => {
  await start(p, 'phone', 390, 844)
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Planner').click()
  const strip = v.getByRole('group', { name: 'Agenda week' })
  const list = v.locator('.personalAgenda')
  const dentist = btn(list, /Dentist/)
  const active = strip.locator('button[aria-pressed=true]')
  await expect(dentist).toBeInViewport()
  await expect(active).toHaveAttribute('aria-current', 'date')
  await expect(active.locator('.monthDots i')).toHaveCount(2)
  await btn(strip, /Go to Tuesday, December 15/).click()
  await expect(btn(list, /Biscuit’s grooming/)).toBeInViewport()
  await expect(dentist).not.toBeInViewport()
  const swipe = async (dx: number) => {
    const bounds = (await strip.boundingBox())!
    const x = bounds.x + bounds.width / 2,
      y = bounds.y + bounds.height / 2
    await p.mouse.move(x, y)
    await p.mouse.down()
    await p.mouse.move(x + dx, y, { steps: 5 })
    await p.mouse.up()
  }
  await swipe(110)
  await expect(active).toHaveAccessibleName(/Tuesday, December 15/)
  await swipe(-110)
  await expect(active).toHaveAccessibleName('Go to Sunday, December 20')
  await expect(btn(list, 'Monday, December 21')).toBeInViewport()
  await btn(v.locator('.calTools'), 'Add').click()
  await btn(m, 'New event').click()
  await expect(btn(m, 'Another day')).toHaveAttribute('aria-description', 'Sunday, December 20, 2026')
  await m.getByLabel('Title', { exact: true }).fill('Cookie exchange')
  await btn(m, 'Add to Sunday').click()
  const cookie = btn(list, /Cookie exchange/)
  await expect(cookie).toBeInViewport()
  await expect(btn(strip, /Sunday, December 20/).locator('.monthDots i')).toHaveCount(1)
  await p.reload()
  await btn(view(p).locator('nav'), 'Planner').click()
  await expect(cookie).toHaveCount(1)
  await clean(p)
})

test('At large type keyboard paging crosses New Year and opening a day preserves the strip and agenda scroll', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 320, height: 568 })
  await openScenario(p, '/?layout=phone&scene=calendar&fit=1&text=largest')
  const v = view(p),
    strip = v.locator('.agendaWeek')
  await btn(strip, /December 14/).press('PageDown')
  await btn(strip, /December 21/).press('PageDown')
  await expect(strip.getByRole('heading')).toHaveText('December 27, 2026 – January 2, 2027')
  const monday = btn(strip, /December 28/)
  await expect(monday).toBeFocused()
  await monday.press('ArrowRight')
  const tuesday = btn(strip, /December 29/)
  await expect(tuesday).toBeFocused()
  const list = v.locator('.personalAgenda')
  const top = () => list.evaluate((el) => Math.round(el.scrollTop))
  const before = await top()
  expect(before).toBeGreaterThan(300)
  expect((await list.boundingBox())!.height).toBeGreaterThan(152)
  expect(
    await strip
      .locator('button strong')
      .evaluateAll((dates) =>
        dates.every(
          (date) =>
            date.scrollWidth <= date.clientWidth + 1 && date.clientHeight <= date.clientWidth + 1,
        ),
      ),
  ).toBeTruthy()
  await tuesday.press('Shift+F10')
  await expect(btn(v.locator('.dayTools'), 'Add to Tuesday')).toBeVisible()
  await btn(v.locator('.dayTools'), 'Back').click()
  await expect(tuesday).toHaveAttribute('aria-pressed', 'true')
  await expect.poll(top).toBe(before)
  await btn(list, 'Tomorrow').evaluate((el) => el.scrollIntoView({ block: 'start' }))
  await expect(btn(strip, /December 14/)).toHaveAttribute('aria-current', 'date')
  await expect(strip.locator('[aria-pressed=true]')).toHaveCount(0)
  await clean(p)
})

test('The first weekday setting follows the household on a narrow tablet', async ({ page: p }) => {
  await start(p, 'phone', 390, 844)
  const v = view(p),
    m = dialog(v)
  await btn(v, 'Settings').click()
  await btn(v, /^Name/).click()
  await m.getByLabel('First day of the week').selectOption('monday')
  await btn(m, 'Save').click()
  await btn(v, 'Done').click()
  await p.setViewportSize({ width: 834, height: 1194 })
  if (await btn(p, 'Preview controls').isVisible()) await btn(p, 'Preview controls').click()
  await p.getByLabel('Layout', { exact: true }).selectOption('tablet')
  await btn(v.locator('nav'), 'Planner').click()
  const strip = v.locator('.agendaWeek')
  await expect(strip.getByRole('button').first()).toHaveAccessibleName(/Monday, December 14/)
  const day = btn(strip, /Sunday, December 20/)
  await day.click({ button: 'right' })
  await expect(btn(v.locator('.dayTools'), 'Add to Sunday')).toBeVisible()
  await btn(v.locator('.dayTools'), 'Back').click()
  await expect(strip.getByRole('button').first()).toHaveAccessibleName(/Monday, December 14/)
  await clean(p)
})

test('The empty household can page the agenda and start a dated to-do on the next week', async ({
  page: p,
}) => {
  await start(p, 'phone', 390, 844, true)
  const v = view(p),
    m = dialog(v)
  await v.getByLabel('Household name').fill('The Riveras')
  await btn(v, 'Start a household').click()
  await btn(v, 'You').click()
  await v.getByLabel('Your name').fill('Sam')
  await btn(v, 'Add').click()
  await btn(v, "It's just me").click()
  await btn(v, 'Not now').click()
  await btn(v, 'Go to Today').click()
  await btn(v.locator('nav'), 'Planner').click()
  await expect(v.locator('.personalAgenda')).toContainText('Nothing coming up.')
  const strip = v.locator('.agendaWeek')
  await btn(strip, /December 14/).press('PageDown')
  await btn(v.locator('.calTools'), 'Add').click()
  await btn(m, 'New to-do').click()
  await m.getByLabel('Title', { exact: true }).fill('Soak beans')
  await btn(m, /^Add/).first().click()
  await expect(btn(v.locator('.personalAgenda'), /Soak beans/)).toBeVisible()
  await expect(btn(strip, /December 21/).locator('.monthDots i')).toHaveCount(1)
  await clean(p)
})
