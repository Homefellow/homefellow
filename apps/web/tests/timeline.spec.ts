import { test, btn, view, dialog, expect, explore, start, clean, openScenario } from './helpers'
import { boardEventsOn, timelineTiming } from '../ui/schedule'

test('An all-day span occupies each board day before its exclusive end. Cancelled events stay off Today', () => {
  const start = '2026-12-14',
    second = '2026-12-15',
    end = '2026-12-16'
  const days = { starts: start, ends: end, all_day: true }
  const overnight = { starts: start + 'T23:30', ends: second + 'T00:15' }
  const one = { starts: start + 'T12:00' }
  const events = [days, overnight, one, { ...days, status: 'cancelled' }, { ...one, gone: true }]
  expect(boardEventsOn(events, start, false)).toEqual([days, overnight, one])
  expect(boardEventsOn(events, second, false)).toEqual([days])
  expect(boardEventsOn(events, second, true)).toEqual([days, overnight])
  expect(boardEventsOn(events, end, true)).toEqual([])
  expect(boardEventsOn(events, end, false)).toEqual([])
})

test('Only the first upcoming event gets a countdown. Mac marks overlaps and leaves all-day events alone', () => {
  const events = [
    { starts: '2026-12-14', all_day: true },
    { starts: '2026-12-14T09:00', ends: '2026-12-14T10:00' },
    { starts: '2026-12-14T09:07', ends: '2026-12-14T10:30' },
    { starts: '2026-12-14T09:40', ends: '2026-12-14T10:45' },
  ]
  const at = (time: string, mac = false) => timelineTiming(events, '2026-12-14T' + time, mac)
  expect(at('07:59').soon).toBeUndefined()
  expect(at('08:00')).toMatchObject({ line: 1, soon: 60 })
  expect(at('08:59', true)).toMatchObject({ line: 1, soon: 1 })
  expect(at('09:00')).toMatchObject({ line: 1 })
  expect(at('09:00').soon).toBeUndefined()
  expect(at('09:15')).toMatchObject({ line: 3, soon: 25 })
  expect(at('09:15', true)).toEqual({ live: [false, true, true, false], line: -1 })
  expect(at('10:00', true).live).toEqual([false, false, true, true])
  expect(at('10:45', true).line).toBe(4)
  expect(timelineTiming(events.slice(0, 1), '2026-12-14T12:00', true).line).toBe(-1)
})

test('Portrait tablet fits the first quiet event tomorrow and opens its details', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 834, height: 1210 })
  await openScenario(p, '/?scene=today&layout=tablet&fit=1')
  const v = view(p),
    schedule = v.locator('.schedule .timeline'),
    tomorrow = btn(schedule, /Biscuit’s grooming/)
  await expect(tomorrow).toBeInViewport({ ratio: 0.99 })
  await expect(tomorrow).not.toContainText('Paws')
  await tomorrow.click()
  await expect(dialog(v)).toContainText('Paws')
  await clean(p)
})

for (const portrait of [false, true]) {
  const [width, height] = portrait ? [800, 1280] : [1280, 800]
  test(`Tomorrow fits its time, title and portrait on the ${width} × ${height} Family Screen`, async ({
    page: p,
  }) => {
    await p.setViewportSize({ width, height })
    await openScenario(p, '/?scene=today&layout=frame&theme=light' + (portrait ? '&rotate=1' : ''))
    const v = view(p),
      tomorrow = btn(v.locator('.schedule .timeline'), /Biscuit’s grooming/)
    await expect(tomorrow).toBeInViewport({ ratio: 0.99 })
    await expect(tomorrow.locator('.face img')).toBeVisible()
    await expect
      .poll(() =>
        tomorrow
          .locator('.eventTime')
          .evaluate(
            (el) => el.getBoundingClientRect().height / parseFloat(getComputedStyle(el).lineHeight),
          ),
      )
      .toBeLessThan(1.1)
    await tomorrow.click()
    await expect(btn(v.locator('.frameDay'), /Biscuit’s grooming/).first()).toBeVisible()
    await clean(p)
  })
}

test('Household minutes advance on the phone, frame and Mac without another launch', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 1440, height: 960 })
  await p.clock.install({ time: new Date('2026-12-14T18:58:00Z') })
  await p.goto('/')
  const layout = p.getByLabel('Layout', { exact: true }),
    v = view(p)
  await layout.selectOption('phone')
  await explore(p)
  const schedule = v.locator('.schedule .timeline'),
    stamp = schedule.locator('.timeLabel')
  // A fresh Rivera copy starts in the recorded week, independently of
  // the visitor's clock. Move that clock only after the initial seed.
  await expect(schedule.locator('.now')).toContainText('Now 12:58 pm')
  await p.clock.setSystemTime(new Date('2026-12-14T14:00:05Z'))
  await p.clock.fastForward('00:20')
  await expect(stamp).toHaveText('In 60 min')
  await p.clock.fastForward('01:00')
  await expect(stamp).toHaveText('In 59 min')
  await layout.selectOption('frame')
  await expect(stamp).toHaveText('In 59 min')
  await layout.selectOption('mac')
  await expect(stamp).toHaveText('In 59 min')
  await p.clock.setSystemTime(new Date('2026-12-14T15:00:00Z'))
  await p.clock.fastForward('00:20')
  await expect(stamp).toHaveText('Now')
  await expect(schedule.locator('.now')).toHaveCount(0)
  await expect(btn(schedule, /Dentist/)).toContainText('Now')
  await p.clock.setSystemTime(new Date('2026-12-14T16:00:00Z'))
  await p.clock.fastForward('00:20')
  await expect(schedule.locator('.now')).toContainText('Now 10 am')
  await expect(stamp).toHaveCount(0)
  await clean(p)
})

test('Mac opens the whole day when the Tomorrow preview has room for only four appointments', async ({
  page: p,
}) => {
  await start(p)
  const v = view(p),
    m = dialog(v),
    schedule = v.locator('.schedule .timeline')
  for (const title of ['Dentist follow-up', 'Art lesson', 'Family walk', 'Baking class']) {
    await p.keyboard.press('Meta+Shift+e')
    await m.getByLabel('Title').fill(title)
    await btn(m, 'Tomorrow').click()
    await btn(m, 'Add to tomorrow').click()
    await expect(m).toHaveCount(0)
  }
  await expect(schedule.locator('.quiet')).toHaveCount(4)
  await btn(schedule, '1 more tomorrow').click()
  await expect(v).toContainText('Baking class')
  await expect(v).toContainText('Biscuit’s grooming')
  await clean(p)
})
