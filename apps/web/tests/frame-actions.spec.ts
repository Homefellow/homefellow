import { devices, type Page } from '@playwright/test'
import { test, expect, btn, view, clean, dialog, openScenario, start, device } from './helpers'

async function kitchen(p: Page) {
  await p.setViewportSize({ width: 800, height: 1280 })
  await openScenario(p, '/?scene=today&layout=frame&fit=1')
  const v = view(p)
  return { v, m: dialog(v), nav: v.locator('nav') }
}
test('Changing places on Kitchen clears the face filter, while a visit to a day preserves it', async ({
  page: p,
}) => {
  const { v, nav } = await kitchen(p)
  await btn(v, 'Eli').click()
  await btn(v, /Dentist/).click()
  const day = v.locator('.frameDay')
  await expect(day.locator('.dayPerson h2')).toHaveText(['Jo', 'Sam', 'Eli', 'Nora'])
  await expect(btn(day, /Soccer/)).toBeVisible()
  await btn(v, 'Back').click()
  await expect(btn(v, 'Eli')).toHaveAttribute('aria-pressed', 'true')
  await expect(v.getByText('Soccer')).toHaveCount(0)
  await btn(nav, 'Week').click()
  await expect(btn(v, /Soccer/)).toBeVisible()
  await btn(nav, 'Today').click()
  await expect(btn(v, 'All')).toHaveAttribute('aria-pressed', 'true')
  await expect(v.getByText('Soccer')).toBeVisible()
  await clean(p)
})

test('Only people living here appear in the screen’s day columns and Who did it choices', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Household').click()
  await btn(v.locator('.cast'), 'Nora').click()
  await btn(v.locator('.entityPage'), 'Edit').click()
  await m.getByLabel('Lives here', { exact: true }).selectOption('false')
  await btn(m, 'Save').click()
  await expect(v.locator('.entityPage')).toContainText('Doesn’t live here.')
  await device(p, 2)
  await expect(btn(v, 'Nora')).toHaveCount(0)
  await btn(v, /Dentist/).click()
  const day = v.locator('.frameDay')
  await expect(day.locator('.dayPerson h2')).toHaveText(['Jo', 'Sam', 'Eli', 'Household'])
  await expect(btn(day, /Soccer/)).toBeVisible()
  await btn(v, 'Back').click()
  await v.locator('.todoRow').first().getByRole('checkbox').click()
  await expect(m.locator('.whoFaces button')).toHaveText(['Jo', 'Sam', 'Eli'])
  await btn(m, 'Cancel').click()
  await device(p, 0)
  await btn(v, 'Undo').click()
  await device(p, 2)
  await expect(btn(v, 'Nora')).toBeVisible()
  await btn(v, /Dentist/).click()
  await expect(day.locator('.dayPerson h2')).toHaveText(['Jo', 'Sam', 'Eli', 'Nora'])
  await clean(p)
})

test('Kitchen names the grown-ups for a reached reward and a refused code, without giving it on dismissal', async ({
  page: p,
}) => {
  const { v, m, nav } = await kitchen(p)
  await btn(nav, 'Chores').click()
  const eli = v.getByRole('region', { name: 'Eli’s chores' })
  await btn(eli, /^Feed Biscuit/).click()
  await btn(eli, /^Make the bed/).click()
  await expect(m).toContainText('15 stars. Jo or Sam will mark it given.')
  await btn(m, 'Back to chores').click()
  await btn(eli, 'Mark given').click()
  await expect(m).toContainText('Or do it on Jo’s or Sam’s phone.')
  await m.getByLabel('Grown-up code').fill('0000')
  await btn(m, 'Given').click()
  await expect(m).toContainText('That’s not it')
  await btn(m, 'Cancel').click()
  await expect(eli.locator('.stars')).toHaveText('15')
  await expect(eli).toContainText('Movie night')
  await clean(p)
})

test('Keyboard access to clock help works from Today and Week, and closing it keeps the screen awake', async ({
  page: p,
}) => {
  const { v, nav, m } = await kitchen(p)
  for (const place of ['Today', 'Week']) {
    await btn(nav, place).click()
    const clock = btn(v, /^Rest screen/)
    await clock.press('Shift+F10')
    await expect(m).toContainText('Keep it on this screen')
    await btn(m, 'Done').click()
    await expect(clock).toBeFocused()
    await expect(btn(nav, place)).toHaveAttribute('aria-current', 'page')
  }
  await clean(p)
})

test('Family Week shows a labelled day forecast, each participant’s colour and a tap target on a quiet day', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 1280, height: 800 })
  await openScenario(p, '/?scene=weatherToday&layout=frame&fit=1')
  const v = view(p),
    week = v.locator('.screenWeek')
  await btn(v.locator('nav'), 'Week').click()
  const monday = btn(week, /^Mon 14/)
  await expect(week.locator('.weekWeather')).toHaveCount(7)
  await expect(monday).toContainText('72° / 54°')
  await expect(monday).toContainText('Sample')
  const holiday = btn(week, /School holiday/)
  await expect(holiday.locator('.agendaRule > span')).toHaveCount(2)
  const colors = await holiday
    .locator('.agendaRule > span')
    .evaluateAll((nodes) => nodes.map((e) => getComputedStyle(e).backgroundColor))
  expect(new Set(colors).size).toBe(2)
  const sunday = week.locator('.weekDay').last()
  await expect(sunday).toContainText('Nothing on')
  const blank = await sunday.boundingBox()
  expect(blank!.height).toBeGreaterThan(480)
  await sunday.click({ position: { x: blank!.width / 2, y: blank!.height - 42 } })
  await expect(v.locator('.frameDay h1')).toHaveText('Sunday, December 20')
  await btn(v, 'Back').click()
  await expect(btn(week, /^Sun 20/)).toBeFocused()
  await p.setViewportSize({ width: 1099, height: 820 })
  await expect(week.locator('.sevenDays')).toHaveCSS('flex-direction', 'column')
  await expect(holiday).toBeVisible()
  await clean(p)
  await p.setViewportSize({ width: 1100, height: 820 })
  await expect(week.locator('.sevenDays')).toHaveCSS('display', 'grid')
  await clean(p)
  await p.setViewportSize({ width: 1220, height: 1340 })
  await expect(week.locator('.sevenDays')).toHaveCSS('display', 'flex')
  await clean(p)
  await p.setViewportSize({ width: 600, height: 790 })
  await expect
    .poll(async () =>
      week.evaluate((e) => {
        const heading = e.querySelector('h1')!.getBoundingClientRect(),
          clock = e.querySelector('.clock')!.getBoundingClientRect(),
          number = e.querySelector('.current .dayLabel b')!
        return (
          clock.top < heading.bottom &&
          number.clientWidth >= parseFloat(getComputedStyle(number).fontSize) * 1.35
        )
      }),
    )
    .toBe(true)
  await clean(p)
  await btn(week, 'Next week').click()
  await expect(week.locator('.weekWeather')).toHaveCount(0)
  await expect(btn(week, 'Mon 21')).toBeVisible()
  await clean(p)
})

test.describe('Android shared tablet', () => {
  test.use({ userAgent: devices['Pixel 7'].userAgent, hasTouch: true, isMobile: true })
  test('The short Apps menu keeps the active page, full touch targets and permitted choices across rotation', async ({
    page: p,
  }) => {
    const { v, m, nav } = await kitchen(p)
    await btn(nav, 'Apps').tap()
    for (const portrait of [true, false, true]) {
      await p.setViewportSize(portrait ? { width: 800, height: 1280 } : { width: 1280, height: 800 })
      await expect(nav).toHaveClass(portrait ? 'dock' : 'rail')
      await expect(nav.locator('[data-place=today]')).toHaveAttribute('aria-current', 'page')
      const rows = m.locator('.pickerGrid button')
      await expect(rows).toHaveText(['Chores', 'Lists'])
      await expect(m).not.toContainText(/Household|Ask|Photos|Edit shortcuts/)
      await expect
        .poll(async () => {
          const [first, second] = await Promise.all([
            rows.first().boundingBox(),
            rows.last().boundingBox(),
          ])
          return (
            !!first &&
            !!second &&
            first.height >= 60 &&
            first.width >= 224 &&
            second.y >= first.y + first.height - 1 &&
            Math.abs(first.x - second.x) < 1
          )
        })
        .toBe(true)
      await clean(p)
    }
    await btn(m, 'Lists').tap()
    await expect(btn(nav, 'Lists')).toHaveAttribute('aria-current', 'page')
    await btn(nav, 'Apps').tap()
    await expect(btn(m, 'Lists')).toHaveAttribute('aria-pressed', 'true')
    await btn(m, 'Lists').tap()
    await expect(m).toHaveCount(0)
    await expect(v).toContainText('Groceries')
    await clean(p)
  })
  test('The grocery sheet follows the available bottom edge and keeps the entry when the tablet turns', async ({
    page: p,
  }) => {
    const { v, m, nav } = await kitchen(p)
    await btn(nav, 'Lists').tap()
    await btn(v, 'Type it').tap()
    const field = m.getByRole('textbox')
    await expect(field).toBeFocused()
    await field.fill('Lentils')
    for (const dims of [
      { width: 800, height: 1280 },
      { width: 1280, height: 800 },
      { width: 1160, height: 454 },
    ]) {
      await p.setViewportSize(dims)
      await expect
        .poll(async () => {
          const rect = await m.boundingBox()
          return rect ? Math.abs(dims.height - (rect.y + rect.height)) : 1000
        })
        .toBeLessThan(4)
      await expect(field).toHaveValue('Lentils')
      await expect(btn(m, 'Add')).toBeInViewport()
      await clean(p)
    }
    await btn(m, 'Add').tap()
    await expect(field).toHaveValue('')
    await expect(m).toContainText('Lentils')
    await btn(m, 'Close').tap()
    await expect(v.getByRole('checkbox', { name: 'Lentils' })).toBeVisible()
    await clean(p)
  })
})
