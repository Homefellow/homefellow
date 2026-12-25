import { test, expect, start, btn, view, dialog, clean } from './helpers'
import { dayPlacements, timeSlots, editorRule, encodeRule, monthLabels } from '../ui/planner'

test('Date paging, filters and personal month selection survive returning from Day', async ({
  page: p,
}) => {
  await start(p, 'phone', 402, 874)
  const v = view(p),
    m = dialog(v)
  await btn(v, 'Calendar').click()
  const cal = v.locator('.calendar')
  const shifts = cal.locator('.shifts')
  await btn(cal, 'Filter calendar').click()
  await btn(cal, 'Eli').click()
  await expect(cal).toContainText('Eli’s field trip')
  await expect(cal).not.toContainText('Biscuit’s grooming')
  await btn(cal, 'Filter calendar').click()
  await expect(cal).toContainText('Biscuit’s grooming')
  await btn(cal, 'Thursday, December 17').evaluate((el) => el.scrollIntoView({ block: 'start' }))
  const scroll = cal.locator('.personalAgenda')
  await expect.poll(() => scroll.evaluate((el) => el.scrollTop)).toBeGreaterThan(0)
  await expect(scroll).toContainText('Later')
  await expect(scroll).toContainText('January 2027')
  await btn(cal, 'Week').click()
  await btn(shifts, 'Previous week').click()
  await expect(cal.locator('.compactDay').first()).toContainText('6')
  await btn(shifts, 'This week').click()
  await btn(shifts, 'Next week').click()
  await expect(cal.locator('.compactDay').first()).toContainText('20')
  await btn(shifts, 'This week').click()
  await cal.locator('.compactDay.current>button').click()
  await expect(cal.locator('.calTitle h1')).toHaveText('Mon, Dec 14')
  await expect(cal.locator('.calTitle h1')).toHaveAccessibleName('Monday, December 14')
  await expect(cal).toContainText('Dentist')
  await btn(cal, 'Back').click()
  await expect(btn(cal, 'Week')).toHaveAttribute('aria-pressed', 'true')
  await btn(cal, 'Month').click()
  await btn(shifts, 'Next month').click()
  await expect(cal.locator('.calTitle h1')).toContainText('January 2027')
  await btn(shifts, 'Previous month').click()
  const saturday = btn(cal.locator('.monthGrid'), /^Saturday, December 19/)
  await saturday.click()
  await expect(saturday).toHaveAttribute('aria-pressed', 'true')
  await saturday.click()
  await btn(cal, 'Day options').click()
  await btn(m, 'Next day').click()
  await expect(cal.locator('.calTitle h1')).toHaveAccessibleName(/December 20/)
  await p.keyboard.press('Meta+ArrowLeft')
  await btn(cal, 'Day options').click()
  await btn(m, 'Show as list').click()
  await expect(cal.locator('.agendaList')).toContainText('Nora')
  await btn(cal, 'Day options').click()
  await btn(m, 'Show hours').click()
  await btn(cal, 'Add to Saturday').click()
  await btn(m, 'New event').click()
  await expect(m.getByLabel('Date', { exact: true })).toHaveValue('2026-12-19')
  await m.getByLabel('Title').fill('Rivera movie night')
  await m.getByLabel('Starts').fill('22:30')
  await btn(m, 'Add to Saturday').click()
  await expect(v.getByRole('status')).toContainText('Added to Saturday')
  await expect(btn(cal, /Rivera movie night/)).toBeInViewport()
  await btn(cal, 'Back').click()
  await expect(saturday).toHaveAttribute('aria-pressed', 'true')
  await expect(cal.locator('.agendaList')).toContainText('Rivera movie night')
  await clean(p)
})

test('Repeat through the last local evening, edit from a later occurrence, remove series and undo', async ({
  page: p,
}) => {
  await start(p, 'phone', 390, 844)
  const v = view(p),
    m = dialog(v)
  await btn(v, 'Calendar').click()
  await btn(v.locator('.calendar'), 'Add').click()
  await btn(m, 'New event').click()
  await expect(m.getByLabel('Starts')).toHaveValue('13:00')
  await m.getByLabel('Title').fill('Watch the stars')
  await m.getByLabel('Starts').fill('23:00')
  await m.getByLabel('Ends').fill('00:30')
  await expect(m).toContainText('Ends the next day')
  await m.getByLabel('Repeat', { exact: true }).selectOption('FREQ=DAILY')
  await m.getByLabel('Repeat until').fill('2026-12-16')
  await btn(m, 'Add to today').click()
  const starts = v.locator('.agendaEvent').filter({ hasText: 'Watch the stars' })
  // Each overnight occurrence appears once in Agenda and on both Days.
  await expect(starts).toHaveCount(3)
  await expect(starts.first()).toContainText('11 pm to 12:30 am')
  await btn(v, 'Tomorrow').click()
  await btn(v, 'Day options').click()
  await btn(m, 'Show as list').click()
  await expect(starts).toHaveCount(2)
  await expect(starts.first()).toContainText('Until 12:30 am')
  await btn(v.locator('.calendar'), 'Back').click()
  await starts.nth(2).click()
  await expect(m).toContainText('Every day through Dec 16, 2026')
  await btn(m, 'Edit').click()
  await expect(btn(m, 'Today')).toHaveAttribute('aria-pressed', 'true')
  await btn(m, 'Another day').click()
  await expect(m.getByLabel('Date', { exact: true })).toHaveValue('2026-12-14')
  await expect(m.getByLabel('Repeat until')).toHaveValue('2026-12-16')
  await expect(m.getByLabel('End date')).toHaveValue('2026-12-15')
  await m.getByLabel('Starts').fill('19:05')
  await expect(m.getByLabel('Ends')).toHaveValue('20:35')
  await expect(m.getByLabel('End date')).toHaveValue('2026-12-14')
  await m.getByLabel('Starts').fill('23:00')
  await expect(m.getByLabel('Ends')).toHaveValue('00:30')
  await m.getByLabel('Repeat interval').fill('2')
  await m.getByLabel('Place').fill('The hill')
  await btn(m, 'Save').click()
  await expect(starts).toHaveCount(2)
  await starts.last().click()
  await expect(m).toContainText('Every 2 days')
  await expect(m).toContainText('Wednesday, December 16, 11 pm to Thursday, December 17, 12:30 am')
  await expect(m).toContainText('The hill')
  await btn(m, 'Directions').click()
  await expect(m).toHaveAccessibleName('Directions')
  await btn(m, 'Close').click()
  await btn(m, 'Remove event').click()
  await expect(m).toContainText('all its occurrences')
  await btn(m, 'Remove').click()
  await expect(starts).toHaveCount(0)
  await btn(v, 'Undo').click()
  await expect(starts).toHaveCount(2)
  await clean(p)
})

test('On Nora’s birthday keep the timed party and just the calendar’s matching all-day row', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  await btn(v, 'Settings').click()
  await v.getByLabel('New events go to').selectOption({ label: 'Family' })
  await btn(v, 'Done').click()
  await btn(v, 'Calendar').click()
  const birthdays = v.locator('.agendaDay').filter({ hasText: 'Saturday, December 19' })
  const personal = birthdays.locator('.agendaEvent').filter({ hasText: /Nora.s birthday/i })
  await expect(personal).toHaveCount(1)
  for (const title of ['Nora’s party', 'NORA birthday brunch']) {
    await btn(v.locator('.calendar'), 'Add').click()
    await btn(m, 'New event').click()
    const more = btn(m, 'Another day')
    await more.click()
    await expect(more).toHaveAttribute('aria-expanded', 'true')
    await btn(m, 'Saturday, December 19, 2026').click()
    await m.getByLabel('Title').fill(title)
    if (title.includes('brunch')) await m.getByLabel('All day').check()
    await btn(m, 'Add to Saturday').click()
    await expect(btn(birthdays, new RegExp(title))).toBeInViewport()
    await expect(personal).toHaveCount(title.includes('brunch') ? 0 : 1)
  }
  await expect(birthdays).toContainText('Nora’s party')
  await btn(v, 'View day').click()
  await expect(v.locator('.gridHead')).toContainText('NORA birthday brunch')
  await expect(v.locator('.gridBody')).toContainText('Nora’s party')
  await clean(p)
})

test('Time columns keep separate lanes for chained overlaps and short events', () => {
  const meeting = (a: string, b: string) => ({ starts: '2026-12-16T' + a, ends: '2026-12-16T' + b })
  const slots = timeSlots(
    [
      meeting('11:15', '11:30'),
      meeting('09:00', '10:00'),
      meeting('09:30', '10:30'),
      meeting('10:00', '11:00'),
      meeting('11:30', '11:45'),
      meeting('13:00', '14:00'),
    ],
    '2026-12-16',
    60,
  )
  expect(slots.map((s) => [s.lane, s.lanes])).toEqual([
    [0, 2],
    [1, 2],
    [0, 2],
    [0, 2],
    [1, 2],
    [0, 1],
  ])
  const opaque = 'FREQ=MONTHLY;BYDAY=2TU;COUNT=2'
  expect(editorRule(opaque).unknown).toBe(true)
  expect(encodeRule(opaque, opaque, '1', '')).toBe(opaque)
  const legacy = 'FREQ=WEEKLY;INTERVAL=2;UNTIL=20270129T235959Z'
  const rule = editorRule(legacy)
  expect(encodeRule(legacy, rule.pattern, rule.every, rule.until)).toBe(legacy)
})

test('Add a to-do from a specific day and open the day as a list', async ({ page: p }) => {
  await start(p, 'phone', 375, 667)
  const v = view(p),
    m = dialog(v)
  await btn(v, 'Calendar').click()
  await btn(v, 'Thursday, December 17').click()
  const cal = v.locator('.calendar')
  await expect(btn(cal, /Piano/)).toBeInViewport()
  await btn(cal, 'Add to Thursday').click()
  await btn(m, 'New to-do').click()
  await expect(btn(m, 'By December 17')).toHaveAttribute('aria-pressed', 'true')
  await expect(m.getByLabel('Due', { exact: true })).toHaveValue('2026-12-17')
  await m.getByLabel('Title').fill('Bring the sheet music')
  await btn(m, 'Add to-do').click()
  await btn(m, 'Not now').click()
  await expect(cal.locator('.gridHead')).toContainText('Bring the sheet music')
  await btn(cal, 'Day options').click()
  await btn(m, 'Show as list').click()
  await expect(cal.locator('.agendaList')).toContainText('Bring the sheet music')
  await expect(cal.locator('.agendaList')).toContainText('Piano')
  await clean(p)
})

test('Shared Day spans adjacent relatives only and splits simultaneous commitments into lanes', () => {
  const family = ['sam', 'jo', 'eli', 'nora'].map((name) => ({ name }))
  const event = (names: string[], start = 9, end = 10) => ({
    names,
    starts: '2026-12-14T' + String(start).padStart(2, '0') + ':00',
    ends: '2026-12-14T' + end + ':00',
  })
  const siblings = event(['eli', 'nora'])
  const together = event(['sam', 'jo', 'eli'])
  const one = event(['jo'])
  const layout = (items: ReturnType<typeof event>[]) =>
    dayPlacements(items, '2026-12-14', family, (e, p) => e.names.includes(p.name))
  expect(layout([siblings])).toMatchObject([{ column: 2, span: 2, lanes: 1 }])
  expect(layout([event(['sam', 'eli'])])).toMatchObject([
    { column: 0, span: 1 },
    { column: 2, span: 1 },
  ])
  const overlap = layout([together, one])
  expect(overlap.filter((b) => b.column === 1)).toMatchObject([
    { span: 1, lane: 0, lanes: 2 },
    { span: 1, lane: 1, lanes: 2 },
  ])
  expect(overlap.map((b) => b.column)).toEqual([0, 1, 1, 2])
  expect(layout([together, event(['jo'], 10, 11)])).toMatchObject([
    { column: 0, span: 3 },
    { column: 1, span: 1 },
  ])
})

test('Month fits event counts before extra lines, with fewer labels in six weeks', () => {
  const titles = ['9 Dentist', '10 Biscuit’s grooming', 'Soccer']
  expect(monthLabels(titles, 3, 72, 18)).toEqual({ count: 3, wrap: [] })
  expect(monthLabels(titles, 3, 90, 18)).toEqual({ count: 3, wrap: [1] })
  expect(monthLabels(titles, 2, 72, 18)).toEqual({ count: 2, wrap: [] })
  expect(monthLabels(titles, 3, 43, 18)).toEqual({ count: 1, wrap: [] })
  expect(monthLabels(titles, 3, 42, 18)).toEqual({ count: 0, wrap: [] })
})

test.describe('Calendar in the event form', () => {
  test.use({ hasTouch: true })
  test('Another day pages across the year, keeps the draft and collapses on a shortcut', async ({
    page: p,
  }) => {
    await start(p, 'auto', 320, 568)
    const v = view(p),
      m = dialog(v)
    await btn(v, 'Add').tap()
    await btn(m, 'Add an event').tap()
    await m.getByLabel('Title').fill('See Gran')
    await btn(m, 'Tomorrow').tap()
    const other = btn(m, 'Another day')
    await expect(other).toHaveAttribute('aria-expanded', 'false')
    await other.tap()
    await expect(btn(m, 'Tuesday, December 15, 2026')).toHaveAttribute('aria-pressed', 'true')
    await btn(m, 'Next month').tap()
    await btn(m, 'Friday, January 1, 2027').tap()
    await expect(m.getByLabel('Date', { exact: true })).toHaveValue('2027-01-01')
    await expect(m.getByLabel('End date')).toHaveValue('2027-01-01')
    await expect(m.getByLabel('Title')).toHaveValue('See Gran')
    await expect(other).toContainText('Fri 1')
    await clean(p)
    await btn(m, 'Previous month').tap()
    await btn(m, 'Tuesday, December 15, 2026').tap()
    await expect(other).toHaveAttribute('aria-expanded', 'false')
    await expect(btn(m, 'Tomorrow')).toHaveAttribute('aria-pressed', 'true')
    await btn(m, 'Add to tomorrow').tap()
    await expect(btn(v, /See Gran/).first()).toBeVisible()
    await clean(p)
  })
})
test('Grid keys cross months without selecting until Enter, then survive rotation on iPad', async ({
  page: p,
}) => {
  await start(p, 'tablet', 1474, 1204)
  const v = view(p),
    m = dialog(v)
  await btn(v, 'Add').click()
  await btn(m, 'Add an event').click()
  await btn(m, 'Another day').click()
  await btn(m, 'Monday, December 14, 2026').focus()
  await p.keyboard.press('ArrowDown')
  await p.keyboard.press('PageDown')
  await p.keyboard.press('ArrowRight')
  const jan = btn(m, 'Friday, January 22, 2027')
  await expect(jan).toBeFocused()
  await expect(jan).toHaveAttribute('aria-pressed', 'false')
  await p.keyboard.press('Enter')
  await expect(jan).toHaveAttribute('aria-pressed', 'true')
  await btn(p, 'Rotate').click()
  await expect(m.getByLabel('Date', { exact: true })).toHaveValue('2027-01-22')
  await expect(jan).toHaveAttribute('aria-pressed', 'true')
  await clean(p)
})

test('Landscape tablet keeps the agenda position behind an inspector, a linked task and a pushed day', async ({
  page: p,
}) => {
  await start(p, 'tablet', 1390, 985)
  await btn(p, 'Rotate').click()
  const v = view(p)
  await btn(v.locator('nav'), 'Planner').click()
  const list = v.locator('.agendaList')
  const trip = btn(list, /Eli’s field trip/).first()
  await trip.evaluate((el) => el.scrollIntoView({ block: 'center' }))
  await trip.click()
  await btn(dialog(v), 'Add a to-do before this').click()
  await btn(dialog(v), 'Cancel').click()
  await expect(trip).toBeInViewport()
  if (await dialog(v).count()) await btn(dialog(v), 'Close').click()
  await expect(trip).toBeInViewport()
  await btn(list, 'Thursday, December 17').click()
  await btn(v.locator('.calendar'), 'Back').click()
  await expect(trip).toBeInViewport()
  await clean(p)
})
