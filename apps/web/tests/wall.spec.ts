import {
  openScenario,
  explore,
  scene,
  test,
  expect,
  start,
  btn,
  view,
  dialog,
  device,
  clean,
  listsTab,
} from './helpers'

test.describe('Family Screen at the kitchen counter', () => {
  test.use({ hasTouch: true })
  test('Apps stays next to its button and keeps full-sized controls on rotation', async ({
    page: p,
  }) => {
    await p.setViewportSize({ width: 800, height: 1280 })
    await openScenario(p, '/?scene=today&layout=frame&fit=1')
    const v = view(p),
      nav = v.locator('nav'),
      menu = dialog(v)
    await btn(nav, 'Apps').tap()
    for (const tall of [true, false, true]) {
      await p.setViewportSize(tall ? { width: 800, height: 1280 } : { width: 1280, height: 800 })
      await expect(nav).toHaveClass(tall ? 'dock' : 'rail')
      await expect
        .poll(async () => {
          const panel = await menu.boundingBox()
          const tab = await nav.locator('[data-place="apps"]').boundingBox()
          if (!tab || !panel) return false
          const gap = tall ? tab.y - panel.y - panel.height : panel.x - tab.x - tab.width
          const center = tall ? tab.x + tab.width / 2 : tab.y + tab.height / 2
          return (
            gap > 0 &&
            gap < 24 &&
            (tall
              ? center >= panel.x && center <= panel.x + panel.width
              : center >= panel.y && center <= panel.y + panel.height)
          )
        })
        .toBe(true)
      const buttons = menu.getByRole('button')
      await expect(buttons).toHaveCount(5)
      expect(
        await buttons.evaluateAll((nodes) =>
          nodes.every(
            (b) => b.getBoundingClientRect().width >= 48 && b.getBoundingClientRect().height >= 48,
          ),
        ),
      ).toBe(true)
    }
    await btn(menu, 'Chores').tap()
    await expect(menu).toHaveCount(0)
    await expect(v).toContainText('Feed Biscuit')
    await btn(nav, 'Apps').tap()
    await btn(menu, 'Close').tap()
    await expect(menu).toHaveCount(0)
    await expect(v).toContainText('Feed Biscuit')
    await clean(p)
  })

  test('Hold an item for details, tap its picture to tick it, then turn the screen to restore it', async ({
    page: p,
  }) => {
    await p.setViewportSize({ width: 1280, height: 800 })
    await openScenario(p, '/?scene=lists&layout=frame&fit=1')
    const v = view(p),
      open = v.locator('.shopping .ruled'),
      m = dialog(v)
    const apples = open.getByRole('checkbox', { name: 'Apples', exact: true })
    await expect(apples).toHaveAccessibleDescription('Added by Jo', { timeout: 15000 })
    await expect(open).toBeVisible()
    const top = () =>
      open
        .getByRole('checkbox')
        .evaluateAll((rows) => rows.slice(0, 2).map((el) => Math.round(el.getBoundingClientRect().top)))
    const [left, right] = await top()
    expect(right).toBe(left)
    const touch = {
      pointerType: 'touch',
      pointerId: 2,
      isPrimary: true,
      button: 0,
      clientX: 920,
      clientY: 264,
    }
    await open.locator('.frameTick[aria-label="Apples"]').dispatchEvent('pointerdown', touch)
    await expect(m).toContainText('Added by Jo')
    await open.locator('.frameTick[aria-label="Apples"]').dispatchEvent('pointerup', touch)
    await open.locator('.frameTick[aria-label="Apples"]').dispatchEvent('click', { detail: 1 })
    await expect(btn(m, 'Remove')).toHaveCount(0)
    await btn(m, 'Close').tap()
    await expect(apples).not.toBeChecked()
    await apples.locator('.face').tap()
    await expect(apples).toHaveCount(0)
    await p.setViewportSize({ width: 1024, height: 1366 })
    await expect
      .poll(async () => {
        const [a, b] = await top()
        return b - a
      })
      .toBeGreaterThan(44)
    await btn(v, /5 ticked off/).tap()
    const done = v.locator('.frameTicked').getByRole('checkbox', { name: 'Apples', exact: true })
    await expect(done).toBeChecked()
    await done.press('Space')
    await expect(apples).not.toBeChecked()
    await clean(p)
  })
})

test('Month to Day on a shared frame, grown-up add, calendar readback and live permission changes', async ({
  page: p,
}) => {
  await start(p, 'phone', 1600, 996)
  const sam = view(p),
    k = p.locator('[data-device="2"]')
  await btn(p, 'Side by side').click()
  const edit = dialog(k)
  await btn(k.locator('nav'), 'Month').click()
  const saturday = btn(k.locator('.monthGrid'), /^Saturday, December 19/)
  await saturday.click()
  await expect(k.locator('.frameDay')).toContainText('Nora')
  await expect(k.getByRole('region', { name: 'Day', exact: true })).toBeFocused()
  await expect(k.getByRole('navigation')).toHaveCount(0)
  await btn(k, 'Add event').click()
  await expect(edit.getByLabel('Date', { exact: true })).toHaveValue('2026-12-19')
  await edit.getByLabel('Title').fill('Pancakes with Gran')
  await edit.getByLabel('Starts').fill('10:00')
  await btn(edit, 'Add to Saturday').click()
  await expect(edit).toContainText('Pancakes with Gran')
  await expect(btn(sam, /Pancakes with Gran/)).toHaveCount(0)
  await edit.getByLabel('Grown-up code').fill('2468')
  await btn(edit, 'Add event').click()
  await expect(btn(k, /Pancakes with Gran/)).toBeInViewport()
  await btn(sam, 'Calendar').click()
  await expect(btn(sam, /Pancakes with Gran/)).toHaveCount(1)
  await btn(sam.locator('nav'), 'Today').click()
  await btn(sam, 'Settings').click()
  await btn(sam, 'Devices').click()
  const settings = dialog(sam)
  await btn(settings, /^Kitchen/).click()
  const add = settings.getByLabel('Add events')
  await add.selectOption('off')
  await expect(btn(k, 'Add event')).toHaveCount(0)
  await btn(k, /Pancakes with Gran/).click()
  await expect(btn(edit, 'Edit')).toHaveCount(0)
  await btn(edit, 'Close').click()
  await btn(k, 'Back').click()
  await expect(saturday).toHaveAttribute('aria-pressed', 'true')
  await expect(saturday).toBeFocused()
  await expect(btn(k, 'Add event')).toHaveCount(0)
  await add.selectOption('anyone')
  await btn(k, 'Add event').click()
  await expect(edit.getByLabel('Grown-up code')).toHaveCount(0)
  await edit.getByLabel('Title').fill('Choose a tree')
  await btn(edit, 'Add to Saturday').click()
  await expect(k.locator('.monthGrid')).toContainText('Choose a tree')
  await btn(k, 'Undo').click()
  await expect(k.locator('.monthGrid')).not.toContainText('Choose a tree')
  await btn(k, 'Add event').click()
  await add.selectOption('off')
  await expect(edit).toHaveCount(0)
  await expect(btn(k, /Add.*schedule/)).toHaveCount(0)
  await clean(p)
})

test('Review and edit a local speech example before it reaches groceries on both phones', async ({
  page: p,
}) => {
  await start(p, 'frame', 1280, 800)
  const k = view(p),
    m = dialog(k)
  await btn(k.locator('nav'), listsTab).click()
  await btn(k, 'Say it with voice entry').click()
  await expect(m).toContainText('one item per line')
  await expect(btn(m, 'Add')).toBeDisabled()
  await btn(m, 'Use sample transcript').click()
  const items = m.getByLabel('Items')
  await expect(items).toHaveValue('Bananas\nApples\nPeanut butter')
  await items.fill('Yellow bananas\n\nPeanut butter\n  Oat flakes ')
  await btn(m, 'Add').click()
  for (const index of [2, 0, 1]) {
    if (index !== 2) {
      await device(p, index)
      await btn(k.locator('nav'), listsTab).click()
    }
    await expect(k).toContainText('Yellow bananas')
    await expect(k).toContainText('Peanut butter')
    await expect(k).toContainText('Oat flakes')
    await clean(p)
  }
})

test('Rest after five untouched minutes, night boundary, dimmed wake and morning', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 1280, height: 880 })
  await p.clock.install({ time: new Date('2026-12-14T18:58:00Z') })
  await p.goto('/')
  await p.getByLabel('Layout', { exact: true }).selectOption('frame')
  await explore(p)
  const v = view(p)
  await btn(v, 'Eli').click()
  await p.clock.fastForward('04:45')
  await expect(v.locator('.resting')).toHaveCount(0)
  await btn(v, 'Sam').click()
  await p.clock.fastForward('04:30')
  await expect(v.locator('.resting')).toHaveCount(0)
  await p.clock.fastForward('00:45')
  await expect(v.locator('.resting.daytime')).toBeVisible()
  await expect(v.locator('nav')).toHaveCount(0)
  await btn(v, /^Wake the Family Screen/).click()
  await expect(btn(v, 'All')).toHaveAttribute('aria-pressed', 'true')
  await p.clock.setSystemTime(new Date('2026-12-15T02:59:30Z'))
  await p.clock.fastForward('00:20')
  await expect(v.locator('.device')).not.toHaveClass(/dimmed/)
  await p.clock.fastForward('00:25')
  await expect(v.locator('.device')).toHaveClass(/dimmed/)
  await p.clock.fastForward('00:12')
  await expect(v.locator('.resting.night')).toContainText('Tomorrow')
  await btn(v, /^Wake the Family Screen/).click()
  await expect(v.locator('.device')).toHaveClass(/dimmed/)
  await p.clock.fastForward('05:10')
  await expect(v.locator('.resting.night')).toBeVisible()
  await p.clock.setSystemTime(new Date('2026-12-15T12:31:00Z'))
  await p.clock.fastForward('00:25')
  await p.clock.fastForward('00:10')
  await expect(v.locator('.resting.daytime')).toBeVisible()
  await btn(v, /^Wake the Family Screen/).click()
  await expect(v.locator('.device')).not.toHaveClass(/dimmed/)
  await clean(p)
})

test('Resting manually follows night hours from every shortcut and across both boundaries', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 1280, height: 880 })
  // The Rivera clock starts at 12:58 Chicago time when Explore first creates the household.
  await p.clock.install({ time: new Date('2026-12-14T18:58:00Z') })
  await p.goto('/')
  await p.getByLabel('Layout', { exact: true }).selectOption('frame')
  await explore(p)
  const v = view(p)
  const wake = btn(v, /^Wake the Family Screen/)
  const checkNight = async () => {
    await expect(v.locator('.resting.night.spot4')).toBeVisible()
    await expect(v.locator('.restImage')).toHaveCount(0)
  }
  // A manual rest must change before the five-minute idle timeout.
  await p.clock.setSystemTime(new Date('2026-12-15T02:59:00Z'))
  await btn(v, /^Rest screen/).click()
  await expect(v.locator('.resting.daytime')).toBeVisible()
  await p.clock.fastForward('01:20')
  await checkNight()
  await expect(wake).toContainText('Tomorrow')
  await wake.click()
  await btn(v.locator('nav'), 'Apps').click()
  await btn(dialog(v), 'Rest now').click()
  await checkNight()
  await wake.click()
  await btn(v, 'Photos · Rest').click()
  await checkNight()
  await p.clock.fastForward('06:00')
  await expect(v.locator('.resting.night.spot0')).toBeVisible()
  await p.clock.setSystemTime(new Date('2026-12-15T12:29:00Z'))
  await p.clock.fastForward('00:20')
  await expect(wake).toContainText('Today')
  await wake.click()
  await btn(v, /^Rest screen/).click()
  await checkNight()
  await p.clock.fastForward('01:00')
  await expect(v.locator('.resting.daytime.spot2 .restImage')).toBeVisible()
  await wake.click()
  await expect(v.locator('.device')).not.toHaveClass(/dimmed/)
  await clean(p)
})

test('A phone can change or turn off night hours while Kitchen is resting', async ({ page: p }) => {
  await start(p, 'phone', 1536)
  await btn(p, 'Side by side').click()
  const v = view(p),
    settings = dialog(v),
    kitchen = p.locator('[data-device="2"]')
  await btn(kitchen, 'Photos · Rest').click()
  await expect(kitchen.locator('.resting.daytime .restImage')).toBeVisible()
  await btn(v, 'Settings').click()
  await btn(v, 'Devices').click()
  await btn(settings, /^Kitchen/).click()
  const until = settings.getByLabel('Until', { exact: true })
  await settings.getByLabel('Night from').fill('12:30')
  await until.fill('13:30')
  await btn(settings, 'Save times').click()
  await expect(kitchen.locator('.resting.night.spot4')).toBeVisible()
  await expect(kitchen.locator('.restImage')).toHaveCount(0)
  await until.fill('12:30')
  await btn(settings, 'Save times').click()
  await expect(kitchen.locator('.resting.daytime.spot2 .restImage')).toBeVisible()
  await btn(kitchen, /^Wake the Family Screen/).click()
  await expect(kitchen.locator('.device')).not.toHaveClass(/dimmed/)
  await clean(p)
})

test('Frame rotates sample paintings, moves the clock and keeps personal albums off the wall', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 1280, height: 880 })
  await p.clock.install({ time: new Date('2026-12-14T18:58:00Z') })
  await p.goto('/')
  await p.getByLabel('Layout', { exact: true }).selectOption('frame')
  await explore(p)
  const v = view(p),
    m = dialog(v)
  await expect(v.locator('.photoButton img')).toHaveAttribute('src', '/art/paintings/plate-day.jpg')
  await btn(v.locator('nav'), 'Apps').click()
  await btn(v, 'Family Screen help').click()
  await btn(m, 'Photo frame').click()
  await m.getByLabel('Grown-up code').fill('2468')
  await btn(m, 'Open photo frame').click()
  await m.getByRole('switch', { name: 'Show photos while resting' }).click()
  await expect(m.getByRole('group', { name: 'Photos from' })).not.toContainText('Holiday cards')
  await btn(m, 'House paintings').click()
  await btn(m, '30 sec').click()
  await expect(m.getByRole('switch', { name: 'Shuffle order' })).toBeChecked()
  await btn(m, 'Done').click()
  await btn(v.locator('nav'), 'Today').click()
  const file = await v.locator('.photoButton img').getAttribute('src')
  await btn(v, /^Rest screen/).click()
  await expect(v.locator('.resting')).toHaveClass(/spot2/)
  const slide = () =>
    v.locator('.restImage').evaluate((node) => (node as HTMLElement).style.backgroundImage)
  const first = await slide()
  expect(first).toContain(file!)
  const files = [first]
  for (let i = 0; i < 5; i++) {
    await p.clock.fastForward('00:30')
    files.push(await slide())
  }
  expect(new Set(files).size).toBe(6)
  await p.clock.fastForward('00:30')
  await expect(v.locator('.resting')).toHaveClass(/spot3/)
  expect(await slide()).toBe(first)
  await btn(v, /^Wake the Family Screen/).click()
  await clean(p)
})

test('Shared Day extends to early and late appointments, with one column per attendee', async ({
  page: p,
}) => {
  await start(p, 'frame', 1280, 850)
  const k = view(p),
    m = dialog(k)
  await btn(k, /Dentist/).click()
  const day = k.locator('.frameDay')
  await expect(btn(day, /Dentist/)).toHaveCount(1)
  await expect(btn(day, /Soccer/)).toHaveCount(1)
  for (const [title, startTime, endTime] of [
    ['Train to the lake', '05:30', '06:30'],
    ['Outdoor movie', '21:30', '23:00'],
  ]) {
    await btn(k, 'Add event').click()
    await m.getByLabel('Title').fill(title)
    await m.getByLabel('Starts').fill(startTime)
    await m.getByLabel('Ends', { exact: true }).fill(endTime)
    await btn(m, 'Eli').click()
    await btn(m, 'Nora').click()
    await btn(m, 'Add to today').click()
    await m.getByLabel('Grown-up code').fill('2468')
    await btn(m, 'Add event').click()
    const appointment = btn(day, new RegExp(title))
    await expect(appointment).toHaveCount(1)
    await appointment.scrollIntoViewIfNeeded()
    await expect(appointment).toBeInViewport()
    const w = await appointment.evaluate((el) => el.clientWidth / el.parentElement!.clientWidth)
    expect(w).toBeGreaterThan(1.9)
  }
  await expect(day.locator('.familyTime')).toContainText('5 am')
  await expect(day.locator('.familyTime')).toContainText('11 pm')
  await btn(day, 'Next day').click()
  await expect(day.locator('.dayPerson').getByText('Biscuit', { exact: true })).toBeVisible()
  await expect(btn(day, /Biscuit’s grooming/)).toHaveCount(1)
  await btn(day, 'Previous day').click()
  await expect(day.locator('.dayPerson')).toHaveCount(4)
  await clean(p)
})

test('Portrait event steppers keep the day, time and repeat details under family control', async ({
  page: p,
}) => {
  await start(p, 'frame', 1280, 920)
  await btn(p, 'Rotate').click()
  const k = view(p),
    m = dialog(k)
  await btn(k.locator('nav'), 'Week').click()
  await btn(k, 'Add event').click()
  const from = m.getByLabel('Starts', { exact: true }),
    to = m.getByLabel('Ends', { exact: true })
  await expect(from).toHaveValue('09:00')
  await expect(to).toHaveValue('10:00')
  await btn(m, 'Start 15 minutes earlier').click()
  await btn(m, 'End 15 minutes later').click()
  await expect(from).toHaveValue('08:45')
  await expect(to).toHaveValue('10:15')
  await btn(m, 'Next day').click()
  await expect(m.getByLabel('Date', { exact: true })).toHaveValue('2026-12-15')
  await btn(m, 'Previous day').click()
  await m.getByRole('switch', { name: /^Timed/ }).click()
  await expect(from).toHaveCount(0)
  await m.getByRole('switch', { name: 'All day' }).click()
  await expect(from).toHaveValue('08:45')
  await m.getByLabel('Title').fill('Before school rehearsal')
  await m.locator('summary').click()
  await m.getByLabel('Repeat', { exact: true }).selectOption('FREQ=WEEKLY')
  await m.getByLabel('Repeat until (optional)').fill('2026-12-28')
  await btn(m, 'Nora').click()
  await btn(m, 'Add to today').click()
  await m.getByLabel('Grown-up code').fill('2468')
  await btn(m, 'Add event').click()
  await expect(m).toHaveCount(0)
  await expect(k.locator('.sevenDays')).toContainText('Before school rehearsal')
  await btn(k, 'Next week').click()
  await expect(btn(k, /Before school rehearsal/)).toBeVisible()
  await device(p, 0)
  await expect(view(p)).toContainText('Before school rehearsal')
  await clean(p)
})

test('Family Month retains event times, all-day labels, person colors and an overflow count on rotation', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 1280, height: 800 })
  await openScenario(p, '/?scene=calendarMonth&layout=frame&fit=1')
  const month = p.locator('.frameMonth')
  const thursday = btn(month, /^Thursday, December 17/)
  await expect(thursday.locator('.mark')).toHaveText(
    ['School holiday', '9 Eli’s field trip', '4:30 Piano'],
    { timeout: 15000 },
  )
  const evening = btn(month, /^Wednesday, December 16/).locator('.mark')
  await expect(evening).toHaveText('6 Parent-teacher evening')
  const tone = await evening.evaluate((node) => getComputedStyle(node).borderLeftColor)
  await expect(month.getByText('6:30 Dinner with Gran')).toHaveCSS('border-left-color', tone)
  await p.setViewportSize({ width: 800, height: 1280 })
  await expect(thursday.locator('.mark.wrapLabel')).toHaveCount(3)
  await expect(month.getByText('10 Biscuit’s grooming')).toHaveClass(/wrapLabel/)
  await p.setViewportSize({ width: 990, height: 630 })
  await expect(thursday.locator('small')).toHaveText(/(\+\d more|3 events)/)
  expect(
    await month
      .locator('.marks')
      .evaluateAll((cells) => cells.filter((el) => el.scrollHeight > el.clientHeight + 1).length),
  ).toBe(0)
  await thursday.click()
  await expect(view(p).locator('.frameDay')).toContainText('Piano')
  await clean(p)
})

test('Opening the last person’s appointment keeps it in view beside the inspector after rotation', async ({
  page: p,
}) => {
  await start(p, 'frame', 1510, 1100)
  const v = view(p)
  await btn(p, 'Rotate').click()
  await btn(v, /Biscuit’s grooming/)
    .first()
    .click()
  const day = v.locator('.frameDay'),
    event = btn(day, /Biscuit’s grooming/).first()
  await event.click()
  await expect(dialog(v)).toContainText('Biscuit')
  const check = async () =>
    expect
      .poll(() =>
        event.evaluate((e) => {
          const grid = e.closest('.byPerson')!
          const panel = grid.getBoundingClientRect()
          const rect = e.getBoundingClientRect()
          const ruler = grid.querySelector('.familyTime')!.getBoundingClientRect()
          return rect.left >= ruler.right - 2 && rect.right <= panel.right + 2
        }),
      )
      .toBe(true)
  await check()
  await btn(p, 'Rotate').click()
  await check()
  await clean(p)
})

test('Shared Day shows an all-day event once. Editing it requires the grown-up code and the phones see the new title', async ({
  page: p,
}) => {
  await start(p, 'frame', 1400, 996)
  const v = view(p),
    day = v.locator('.frameDay'),
    m = dialog(v)
  await btn(v, /Dentist/)
    .first()
    .click()
  await btn(day, 'Add event').click()
  await m.getByLabel('Title').fill('School fundraiser')
  await m.getByRole('switch', { name: /^Timed/ }).click()
  for (const person of ['Sam', 'Jo', 'Nora', 'Eli']) {
    const chip = btn(m, person)
    if ((await chip.getAttribute('aria-pressed')) !== 'true') await chip.click()
  }
  await btn(m, 'Add to today').click()
  await m.getByLabel('Grown-up code').fill('2468')
  await btn(m, 'Add event').click()
  await expect(btn(day, /School fundraiser/)).toHaveCount(1)
  await expect(day.locator('.frameAllDay')).toContainText('School fundraiser')
  await btn(day, 'School fundraiser').click()
  await expect(m).toHaveAccessibleName('Edit event')
  await m.getByLabel('Title').fill('School book drive')
  await btn(m, 'Save').click()
  await expect(m).toHaveAccessibleName('A grown-up’s code')
  await expect(day).toContainText('School fundraiser')
  await expect(day).not.toContainText('School book drive')
  await expect(btn(m, 'Save')).toHaveCount(0)
  await m.getByLabel('Grown-up code').fill('2468')
  await btn(m, 'Save').click()
  await expect(btn(day, 'School book drive')).toBeVisible()
  await expect(v.getByRole('status')).toContainText('Event changed')
  await expect(btn(v, 'Undo')).toHaveCount(0)
  await btn(p, 'Rotate').click()
  await expect(btn(day, 'School book drive')).toBeInViewport()
  await expect(btn(day, 'School fundraiser')).toHaveCount(0)
  await clean(p)
  await device(p, 0)
  await btn(view(p).locator('nav'), 'Planner').click()
  await expect(view(p)).toContainText('School book drive')
  await clean(p)
})

test('Kitchen can undo only its own recent tick. Later corrections need the code', async ({
  page: p,
}) => {
  await p.clock.install()
  await start(p, 'mac', 1660, 1010)
  const adult = view(p),
    screen = p.locator('[data-device="2"]')
  const feed = (side: typeof adult) =>
    btn(side.getByRole('region', { name: 'Eli’s chores' }), /^Feed Biscuit/)
  const total = (side: typeof adult) =>
    side.getByRole('region', { name: 'Eli’s chores' }).locator('.stars')
  await btn(p, 'Side by side').click()
  for (const side of [adult, screen]) await btn(side.locator('nav'), 'Chores').click()
  await expect(total(screen)).toHaveText('12')
  await feed(screen).click()
  await expect(screen.getByRole('status')).toContainText('Eli got 2 stars')
  await expect(total(adult)).toHaveText('14')
  await feed(screen).click()
  await expect(dialog(screen)).toHaveCount(0)
  await expect(total(screen)).toHaveText('12')
  await expect(total(adult)).toHaveText('12')
  await feed(screen).click()
  await btn(screen, 'Undo').click()
  await expect(total(adult)).toHaveText('12')
  await feed(screen).click()
  await p.clock.fastForward(5100)
  await expect(btn(screen, 'Undo')).toHaveCount(0)
  await feed(screen).click()
  await expect(dialog(screen)).toContainText('Take back stars?')
  await dialog(screen).getByLabel('Grown-up code').fill('2468')
  await btn(dialog(screen), 'Take back').click()
  await expect(total(adult)).toHaveText('12')
  await expect(btn(screen, 'Undo')).toHaveCount(0)
  await feed(adult).click()
  await expect(adult.getByRole('status')).toContainText('Ticked for Eli')
  await expect(total(screen)).toHaveText('14')
  await feed(screen).click()
  await expect(dialog(screen)).toContainText('Take back stars?')
  await expect(total(screen)).toHaveText('14')
  await clean(p)
})
test('A child can earn a star but cannot use the toast to take back a tick', async ({ page: p }) => {
  await start(p, 'phone')
  await device(p, 3)
  await scene(p, 'chores')
  const eli = view(p),
    feed = btn(eli.locator('.children'), /^Feed Biscuit/)
  await feed.click()
  await expect(eli.getByRole('status')).toContainText('You got 2 stars')
  await expect(btn(eli, 'Undo')).toHaveCount(0)
  await feed.click()
  await expect(eli.getByRole('status')).toContainText('A grown-up')
  await expect(feed).toHaveAttribute('aria-pressed', 'true')
  await expect(dialog(eli)).toHaveCount(0)
  await clean(p)
})

test('Family Day keeps the original Week in place and fits a regular day to the display', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 1280, height: 800 })
  await openScenario(p, '/?scene=calendarWeek&layout=frame&fit=1')
  const v = view(p)
  const day = v.getByRole('region', { name: 'Day', exact: true })
  const monday = btn(v, 'Mon 14')
  await monday.click()
  await expect(day).toBeFocused()
  const lastHour = day.locator('.familyTime small').last()
  await expect(lastHour).toHaveText('9 pm')
  await expect(lastHour).toBeInViewport({ ratio: 0.9 })
  await expect(v.getByRole('navigation')).toHaveCount(0)
  await expect(v.locator('.content[inert] .sevenDays')).toHaveCount(1)
  await p.setViewportSize({ width: 800, height: 1280 })
  await expect(day.locator('h1')).toHaveCSS('font-size', /^(4|5)\d/)
  await expect(lastHour).toBeInViewport({ ratio: 0.9 })
  await btn(day, 'Next day').click()
  await expect(day.locator('h1')).toContainText('Tuesday')
  await p.keyboard.press('Escape')
  await expect(day).toHaveCount(0)
  await expect(monday).toBeFocused()
  await btn(v, 'Next week').click()
  await btn(v, 'Mon 21').click()
  await expect(day.locator('h1')).toContainText('December 21')
  await btn(day, 'Back').click()
  await expect(btn(v, 'Mon 21')).toBeFocused()
  await clean(p)
})
