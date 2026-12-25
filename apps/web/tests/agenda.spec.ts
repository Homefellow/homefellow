import { openingHour } from '../ui/planner'
import { test, expect, start, btn, view, dialog, clean, device } from './helpers'
import { agendaRows, coveringDay, rangeText, untilText } from '../ui/schedule'

test('The agenda places spans once, clips at midnight and never ends on a month heading', () => {
  const day = '2026-12-14'
  const events = [
    { id: 1, starts: '2026-12-13T20:00', ends: day + 'T00:00' },
    { id: 2, starts: day + 'T20:00', ends: '2026-12-15T19:58' },
    { id: 3, starts: day + 'T21:00', ends: '2026-12-15T21:00' },
    { id: 4, starts: day, ends: '2026-12-17', all_day: true },
    { id: 5, starts: '2026-12-13T23:30', ends: day + 'T01:00' },
    { id: 6, starts: '2027-01-18', ends: '2027-01-19', all_day: true },
    { id: 7, starts: '2027-02-01', ends: '2027-02-02', all_day: true },
  ]
  const rows = agendaRows(
    events,
    [
      { title: 'Vet', due: day },
      { title: 'Feed the dog', due: day },
    ],
    day,
    '2027-01-31',
    day,
  )
  expect(rows).toHaveLength(2)
  expect(rows[0].head.map((e) => e.id)).toEqual([5, 4, 3])
  expect(rows[0].timed.map((e) => e.id)).toEqual([2])
  expect(rows[0].todos.map((t) => t.title)).toEqual(['Feed the dog', 'Vet'])
  expect(rows[1].later).toBe(true)
  expect(rows[1].month).toEqual('January 2027')
  expect(coveringDay(events[0], day)).toBe(false)
  expect(coveringDay(events[3], '2026-12-16')).toBe(true)
  expect(coveringDay(events[3], '2026-12-17')).toBe(false)
  expect(untilText(events[3], day)).toBe('Until Wednesday, December 16')
  expect(untilText(events[4], day)).toBe('Until 1 am')
  expect(untilText(events[2], day)).toBe('Until Tuesday, December 15, 9 pm')
  expect(rangeText(events[2])).toBe('From 9 pm')
  expect(rangeText(events[1])).toBe('8 pm to 7:58 pm')
})

test('Agenda loads Later through next autumn and a local tick can be reversed on the other phone', async ({
  page: p,
}) => {
  await start(p, 'phone', 1310, 986)
  const v = view(p)
  await btn(v, 'Calendar').click()
  const list = v.locator('.personalAgenda')
  await expect(list).not.toContainText('Take Biscuit to the groomer')
  const tick = list.getByRole('checkbox', { name: /Complete Pack Eli/ })
  await tick.click()
  const undo = list.getByRole('checkbox', { name: /Not done after all · Pack Eli/ })
  await expect(undo).toBeVisible()
  await device(p, 1)
  await btn(v, 'All to-dos').click()
  await btn(v, /Done lately/).click()
  await v.getByRole('checkbox', { name: /Not done after all .*Pack Eli/ }).click()
  await device(p, 0)
  await expect(tick).toBeVisible()
  await expect(undo).toHaveCount(0)
  // The observer can replace the button between a count and a click.
  // Scroll the stable container to the end of each newly loaded range.
  await expect
    .poll(
      async () => {
        await list.evaluate((el) => el.scrollTo(0, el.scrollHeight))
        return list.getByText('September 2027').count()
      },
      { timeout: 12000 },
    )
    .toBe(1)
  await expect(list.locator('.agendaMonth').first()).toBeVisible()
  await expect(list).toContainText('September 2027', { timeout: 9000 })
  await expect(list.getByRole('heading', { name: 'Later' })).toHaveCount(1)
  await expect(list.getByText('September 2027')).toHaveCount(1)
  await clean(p)
})

test('Add from Agenda, another week and a chosen month uses the matching day, preserving each segment', async ({
  page: p,
}) => {
  await start(p, 'tablet', 1350, 1350)
  const v = view(p),
    m = dialog(v),
    cal = v.locator('.calendar')
  await btn(v.locator('nav'), 'Planner').click()
  const add = async (name: string) => {
    await btn(cal, 'Add').click()
    await btn(m, name).click()
  }
  await add('New to-do')
  await expect(btn(m, 'No particular day')).toHaveAttribute('aria-pressed', 'true')
  await btn(m, 'Cancel').click()
  await btn(cal, 'Week').click()
  await btn(cal, 'Next week').click()
  await add('New to-do')
  await expect(m.getByLabel('Due', { exact: true })).toHaveValue('2026-12-20')
  await btn(m, 'Cancel').click()
  await btn(cal, 'Month').click()
  await btn(cal.locator('.monthGrid'), /^Saturday, December 19/).click()
  await add('New event')
  await expect(m.getByLabel('Date', { exact: true })).toHaveValue('2026-12-19')
  await btn(m, 'Cancel').click()
  await btn(cal, 'Week').click()
  await expect(cal.locator('.compactDay').first()).toContainText('20')
  await btn(cal, 'Agenda').click()
  await expect(cal.locator('.agendaDay').first()).toContainText('Today')
  await btn(cal, 'Month').click()
  await expect(btn(cal.locator('.monthGrid'), /^Saturday, December 19/)).toHaveAttribute(
    'aria-pressed',
    'true',
  )
  await clean(p)
})

test('Sideways swipes move one period, spare taps and use an empty day’s invitation to create', async ({
  page: p,
}) => {
  await start(p, 'phone', 390, 850)
  const v = view(p),
    m = dialog(v)
  await btn(v, 'Calendar').click()
  const cal = v.locator('.calendar')
  async function swipe(dx: number, dy = 0) {
    await p.mouse.move(186, 325)
    await p.mouse.down()
    await p.mouse.move(186 + dx, 325 + dy, { steps: 5 })
    await p.mouse.up()
  }
  await btn(cal, 'Week').click()
  await swipe(-106)
  await expect(cal.locator('.compactDay').first()).toContainText('20')
  await swipe(-106)
  await expect(cal.locator('.calTitle')).toContainText('December 27, 2026 – January 2, 2027')
  await swipe(116)
  await btn(cal, 'This week').click()
  await btn(cal, 'Month').click()
  await swipe(-118)
  await expect(cal.locator('.calTitle')).toContainText('January 2027')
  await swipe(114)
  await expect(btn(cal.locator('.monthGrid'), /^Monday, December 14/)).toHaveAttribute(
    'aria-pressed',
    'true',
  )
  const sunday = btn(cal.locator('.monthGrid'), /^Sunday, December 20/)
  await sunday.click()
  await sunday.click()
  await expect(cal).toContainText('Nothing on Sunday.')
  await swipe(130)
  await expect(cal).toContainText("Nora's birthday")
  await swipe(-120)
  await btn(cal.locator('.emptyDay'), 'Add to Sunday').click()
  await expect(m.getByLabel('Date', { exact: true })).toHaveValue('2026-12-20')
  await m.getByLabel('Title').fill('Baking together')
  await btn(m, 'Add to Sunday').click()
  await expect(btn(cal, /Baking together/)).toBeInViewport()
  await clean(p)
})

test('Week weather is a labeled example. A tablet rotates between rows and hours without losing the week', async ({
  page: p,
}) => {
  await start(p, 'tablet', 1410, 1370)
  const v = view(p),
    cal = v.locator('.calendar')
  await p.getByLabel('Screen', { exact: true }).selectOption('weather')
  await btn(v, 'Chicago, IL 60601').click()
  await btn(v, 'Done').click()
  await btn(v.locator('nav'), 'Planner').click()
  await btn(cal, 'Week').click()
  await expect(cal.locator('.weekRows .weekWeather')).toHaveCount(6)
  await expect(cal.locator('.weekWeather').first()).toContainText('Sample')
  await btn(p, 'Rotate').click()
  await expect(cal.locator('.gridPanel .weekWeather')).toHaveCount(6)
  await btn(cal, 'Next week').click()
  await expect(cal.locator('.gridPanel .weekWeather')).toHaveCount(1)
  await btn(p, 'Rotate').click()
  await expect(cal.locator('.weekRows .weekWeather')).toHaveCount(1)
  await expect(cal.locator('.compactDay').first()).toContainText('20')
  await clean(p)
})

test('Later keeps the actual scroll position when switching segments and drilling down into Day', async ({
  page: p,
}) => {
  await start(p, 'phone', 402, 874)
  const cal = view(p).locator('.calendar')
  await btn(view(p), 'Calendar').click()
  const list = cal.locator('.personalAgenda')
  await list.locator('.later').evaluate((el) => el.scrollIntoView({ block: 'start' }))
  const day = btn(list, /^(Monday|Tuesday|Wednesday|Thursday|Friday|Saturday|Sunday), January/).last()
  await day.evaluate((el) => el.scrollIntoView({ block: 'center' }))
  const top = () => list.evaluate((el) => Math.floor(el.scrollTop))
  const before = await top()
  expect(before).toBeGreaterThan(300)
  await btn(cal, 'Week').click()
  await btn(cal, 'Agenda').click()
  await expect.poll(top).toBe(before)
  await day.click()
  await btn(cal, 'Back').click()
  await expect.poll(top).toBe(before)
  await clean(p)
})

test('Day and wide Week open near now without cutting through a chain of overlapping events', () => {
  const today = '2026-12-14',
    tomorrow = '2026-12-15'
  const now = today + 'T14:25'
  const events = [
    { starts: today + 'T07:30', ends: today + 'T08:30' },
    { starts: today + 'T11:30', ends: today + 'T12:10' },
    { starts: today + 'T12:30', ends: today + 'T14:30' },
    { starts: tomorrow + 'T06:00', ends: tomorrow + 'T07:00' },
  ]
  expect(openingHour(events, [today], now, 8)).toBe(7)
  expect(openingHour(events, [today], now, 6)).toBe(11)
  expect(openingHour(events, [today, tomorrow], now, 10)).toBe(6)
  expect(openingHour(events, [tomorrow], now, 8)).toBe(6)
  expect(openingHour([], [today], now, 5)).toBe(13)
  expect(openingHour([], [tomorrow], now, 5)).toBe(6)
})

test('Wide Month and Day have actionable upcoming records and stop six days later, including in a new year', async ({
  page: p,
}) => {
  await start(p, 'tablet', 1390, 952)
  await btn(p, 'Rotate').click()
  const v = view(p),
    cal = v.locator('.calendar'),
    next = cal.getByRole('region', { name: 'Upcoming days' })
  await btn(v.locator('nav'), 'Planner').click()
  await btn(cal, 'Month').click()
  const m = dialog(v)
  await expect(next).toContainText('Coming up')
  await expect(next).toContainText("Nora's birthday")
  await expect(next).not.toContainText('Monday, December 21')
  await btn(next, /^Pack Eli/).click()
  await expect(m).toContainText('swim bag')
  await btn(m, 'Close').click()
  const pick = cal.locator('.monthGrid')
  await btn(pick, /^Thursday, December 31/).click()
  await expect(next).toContainText('Monday, January 4')
  await btn(next, /^5 pm Soccer/).click()
  await expect(m).toContainText('Soccer')
  await btn(m, 'Close').click()
  await expect(btn(pick, /^Thursday, December 31/)).toHaveAttribute('aria-pressed', 'true')
  await btn(pick, /^Thursday, December 31/).click()
  await expect(cal.locator('.emptyDay')).toContainText('Nothing on Thursday.')
  await btn(next, 'Monday, January 4').click()
  await expect(cal.locator('.dayTools h1')).toHaveAccessibleName('Monday, January 4')
  await expect(next).toContainText('Nothing on in the six days after.')
  await btn(cal, 'Day options').click()
  await btn(m, 'Show as list').click()
  await expect(cal.locator('.dayAsList')).toContainText('Soccer')
  await expect(next).toContainText('Nothing on in the six days after.')
  await btn(cal, 'Back').click()
  await expect(cal.locator('.emptyDay')).toContainText('Nothing on Thursday.')
  await btn(cal, 'Back').click()
  await expect(btn(pick, /^Thursday, December 31/)).toHaveAttribute('aria-pressed', 'true')
  await clean(p)
})
