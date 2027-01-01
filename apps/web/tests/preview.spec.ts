import sharp from 'sharp'
import {
  explore,
  openDemo,
  openScenario,
  test,
  expect,
  start,
  btn,
  clean,
  device,
  scene,
  view,
  dialog,
  listsTab,
} from './helpers'

test('Preview collapses from the keyboard and groups personal and shared presets separately', async ({
  page: p,
}) => {
  await start(p)
  const preview = btn(p, 'Preview'),
    layout = p.getByLabel('Layout', { exact: true }),
    screens = p.getByLabel('Screen', { exact: true }),
    app = view(p)
  await expect(preview).toHaveAttribute('aria-expanded', 'true')
  // The household becomes interactive as the launch crane dissolves.
  // Measure the toolbar itself after the transition has finished.
  await expect(p.locator('.launch')).toBeHidden()
  // Native WebKit can paint a light popup behind our pale text regardless
  // of its computed background, so check what was actually drawn.
  const face = await sharp(await screens.screenshot())
    .greyscale()
    .stats()
  expect(face.channels[0].mean).toBeLessThan(110)
  expect(face.channels[0].max).toBeGreaterThan(200)
  await layout.press('Escape')
  await expect(preview).toHaveAttribute('aria-expanded', 'true')
  await preview.press('Space')
  await expect(preview).toHaveAttribute('aria-expanded', 'false')
  await expect(screens).toBeHidden()
  await expect(layout).toBeVisible()
  await preview.press('Enter')
  await expect(screens).toBeVisible()
  await p.keyboard.press('Enter')
  await expect(preview).toHaveAttribute('aria-expanded', 'false')
  await expect(screens).toBeHidden()
  await p.keyboard.press('Space')
  await expect(screens).toBeVisible()
  for (let i = 0; i < 2; i++) {
    await p.keyboard.press('Escape')
    await expect(preview).toHaveAttribute('aria-expanded', 'false')
    await expect(screens).toBeHidden()
    await expect(preview).toBeFocused()
  }
  await p.keyboard.press('Space')
  await expect(screens).toBeVisible()
  await expect(screens.locator('optgroup[label="Home"] option[value="biscuit"]')).toHaveText('Biscuit')
  await expect(screens.locator('optgroup[label="Ask"]')).toHaveCount(1)
  await expect(screens.locator('option[value="privateList"]')).toHaveCount(1)
  await scene(p, 'biscuit')
  await expect(btn(app, 'Ask about Biscuit')).toBeVisible()
  await expect(screens).toBeVisible()
  await device(p, 3)
  await expect(
    screens.locator('option[value="removePhone"],option[value="newChore"],option[value="listOptions"]'),
  ).toHaveCount(0)
  // Private lists stay off family screens. Eli still has a personal copy.
  await expect(screens.locator('option[value="privateList"]')).toHaveCount(1)
  await device(p, 2)
  await expect(screens.locator('optgroup[label="Family Screen"]')).toHaveCount(1)
  await expect(
    screens.locator('option[value="ask"],option[value="biscuit"],option[value="privateList"]'),
  ).toHaveCount(0)
  await device(p, 0)
  await expect(btn(app, 'Ask about Biscuit')).toBeVisible()
  await btn(p, 'Side by side').click()
  await expect(btn(p, 'Side by side')).toHaveAttribute('aria-pressed', 'true')
  await expect(p.locator('.pane:visible')).toHaveCount(2)
  await p.keyboard.press('Control+Shift+l')
  await expect(screens).toHaveCount(0)
  await expect(p.locator('.pane:visible')).toHaveCount(2)
  await btn(p, 'Preview controls').click()
  await expect(screens).toBeVisible()
  await clean(p)
})

test('Narrow preview switches devices with no unavailable split and preserves a draft', async ({
  page: p,
}) => {
  await start(p, 'auto', 390, 844)
  await btn(p, 'Preview controls').click()
  await expect(btn(p, 'Side by side')).toHaveCount(0)
  await scene(p, 'newTodo')
  await expect(btn(p, 'Preview')).toHaveAttribute('aria-expanded', 'false')
  const title = dialog(view(p)).getByLabel('Title', { exact: true })
  await title.fill('Call the vet')
  await device(p, 1)
  await expect(title).toHaveCount(0)
  await device(p, 0)
  await expect(title).toHaveValue('Call the vet')
  await btn(p, 'Rotate').click()
  await expect(btn(p, 'Rotate')).toHaveAttribute('aria-pressed', 'true')
  await expect(title).toHaveValue('Call the vet')
  await btn(p, 'Preview').click()
  await p.setViewportSize({ width: 320, height: 568 })
  await expect(p.getByLabel('Screen', { exact: true })).toBeVisible()
  expect(await p.locator('aside.dev').evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThan(2)
  await p.setViewportSize({ width: 900, height: 680 })
  await expect(btn(p, 'Side by side')).toBeVisible()
  await expect(title).toHaveValue('Call the vet')
  await clean(p)
})

test('Two devices fit the window after choosing a Mac or iPad beside Kitchen and swapping sides', async ({
  page: p,
}) => {
  await start(p, 'auto', 1440, 900)
  const layout = p.getByLabel('Layout', { exact: true })
  await btn(p, 'Side by side').click()
  const panels = p.locator('.pane:visible')
  const fits = async () => {
    await expect(panels).toHaveCount(2)
    await expect
      .poll(() =>
        panels.evaluateAll((panes) =>
          panes.every((el) => {
            const r = el.querySelector('.viewport')!.getBoundingClientRect()
            return (
              r.left >= -1 && r.right <= innerWidth + 1 && r.top >= -1 && r.bottom <= innerHeight + 1
            )
          }),
        ),
      )
      .toBe(true)
  }
  for (const kind of ['mac', 'tablet', 'phone', 'frame', 'auto']) {
    await layout.selectOption(kind)
    await fits()
    const frame = p.locator('[data-device="2"]:visible')
    await expect(frame.getByText('Dentist').first()).toBeVisible()
    if (kind === 'mac') {
      const apples = frame.getByRole('checkbox', { name: 'Apples', exact: true })
      await apples.click()
      await expect(apples).toHaveCount(0)
    }
  }
  for (const width of [1120, 1000, 999, 834, 800]) {
    await p.setViewportSize({ width, height: 1024 })
    await fits()
  }
  await clean(p)
})

test.describe('Kitchen on a phone', () => {
  test.use({ hasTouch: true, isMobile: true, reducedMotion: 'reduce' })
  test('Contact and partial date fields keep their touch size at standard text', async ({ page: p }) => {
    await start(p, 'auto', 390, 844)
    const fieldSizes = async (selector: string) => {
      const fields = view(p).locator(selector)
      await expect(fields.first()).toBeVisible()
      const minimum = await fields.evaluateAll((nodes) =>
        Math.min(...nodes.map((el) => parseFloat(getComputedStyle(el).fontSize))),
      )
      expect(minimum).toBeGreaterThanOrEqual(16)
    }
    for (const [width, height] of [
      [390, 844],
      [834, 1210],
    ]) {
      await p.setViewportSize({ width, height })
      for (const name of ['addContact', 'biscuitBorn']) {
        if (await btn(p, 'Preview controls').isVisible()) await btn(p, 'Preview controls').tap()
        else if (!(await p.getByLabel('Screen', { exact: true }).isVisible()))
          await btn(p, 'Preview').tap()
        await scene(p, name)
        await btn(p, 'Hide controls').tap()
        await fieldSizes(
          name === 'addContact'
            ? '.contactEditor .field input:not([type=checkbox])'
            : '.dateParts select',
        )
        await clean(p)
      }
    }
  })
  test('Selected preview controls fit on a small phone and after rotation with sync paused', async ({
    page: p,
  }) => {
    await start(p, 'auto', 320, 568)
    await btn(p, 'Preview controls').tap()
    const bar = p.locator('aside.dev')
    await btn(bar, 'Pause sync').tap()
    // A select can silently replace its last few characters with an
    // ellipsis even when neither it nor its container scrolls.
    const inspect = async (width: number, height: number) => {
      await p.setViewportSize({ width, height })
      await expect
        .poll(() =>
          bar.evaluate(async (el) => {
            await document.fonts.ready
            const ctx = document.createElement('canvas').getContext('2d')!
            return Array.from(el.querySelectorAll('select'))
              .filter((select) => {
                const style = getComputedStyle(select)
                ctx.font = style.fontWeight + ' ' + style.fontSize + ' ' + style.fontFamily
                const available =
                  select.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight)
                return ctx.measureText(select.selectedOptions[0].text).width > available + 1
              })
              .map((select) => select.getAttribute('aria-label'))
          }),
        )
        .toEqual([])
      await expect(btn(bar, 'Hide controls')).toBeInViewport()
      expect(await bar.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThan(2)
      expect((await bar.boundingBox())!.height).toBeLessThanOrEqual(width > height ? 100 : 180)
    }
    for (const i of [0, 2]) {
      await device(p, i)
      for (const [w, h] of [
        [320, 568],
        [390, 844],
        [667, 375],
        [844, 390],
      ])
        await inspect(w, h)
    }
    await btn(bar, 'Resume sync').tap()
    await btn(bar, 'Hide controls').tap()
    await expect(view(p).locator('.viewport.frame')).toBeVisible()
    await clean(p)
  })
  test('Uses the long edge, rotates separately and restores a draft on Sam’s phone', async ({
    page: p,
  }) => {
    await start(p, 'auto', 390, 844)
    await btn(p, 'Preview controls').tap()
    await scene(p, 'newTodo')
    const title = dialog(view(p)).getByLabel('Title', { exact: true })
    await title.fill('Replace leash')
    await device(p, 2)
    const kitchen = view(p).locator('.viewport.frame')
    const tall = () => expect(kitchen).toHaveCSS('height', '1280px')
    const wide = () => expect(kitchen).toHaveCSS('height', '800px')
    await tall()
    await btn(p, 'Hide controls').tap()
    await expect.poll(async () => (await kitchen.boundingBox())?.height).toBeCloseTo(624, 0)
    await btn(kitchen.locator('nav'), listsTab).tap()
    await expect(kitchen.locator('.shopping')).toBeVisible()
    await btn(p, 'Preview controls').tap()
    await btn(p, 'Rotate').tap()
    await wide()
    await btn(p, 'Rotate').tap()
    await tall()
    await p.setViewportSize({ width: 844, height: 390 })
    await wide()
    await expect(btn(p, 'Side by side')).toHaveCount(0)
    await expect(p.getByLabel('Device', { exact: true })).toBeVisible()
    await expect(kitchen.locator('.shopping')).toBeVisible()
    await p.setViewportSize({ width: 390, height: 844 })
    await tall()
    await device(p, 0)
    await expect(title).toHaveValue('Replace leash')
    await clean(p)
  })
})

test('A household with just Sam offers no absent named pages, private list or other device', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 1440, height: 960 })
  await openScenario(p, '/?layout=phone&scene=emptyToday')
  await expect(view(p)).toContainText('What’s coming up first?', { timeout: 15000 })
  await btn(p, 'Preview controls').click()
  const screens = p.getByLabel('Screen', { exact: true })
  await expect(screens.locator('option[value=sam]')).toHaveCount(1)
  await expect(
    screens.locator(
      'option[value=biscuit],option[value=filter],option[value=eli],option[value=privateList],option[value=otherPhone],option[value=screenSettings]',
    ),
  ).toHaveCount(0)
  await scene(p, 'sam')
  await expect(btn(view(p), 'Ask about Sam')).toBeVisible()
  expect(p.url()).not.toContain('Sam')
  await clean(p)
})

test('A gallery scenario remembers its original comparison through edits and layout changes', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 1440, height: 900 })
  await openScenario(p, '/?scene=today&layout=phone&theme=dark#phone-dark')
  await expect(view(p).getByText('Dentist').first()).toBeVisible({ timeout: 18000 })
  await btn(p, 'Preview controls').click()
  const gallery = p.getByRole('link', { name: 'Gallery' })
  await expect(gallery).toHaveAttribute('href', '/gallery/#phone-dark')
  await view(p).getByPlaceholder('Add to Groceries').fill('Two apples')
  await p.getByLabel('Layout', { exact: true }).selectOption('tablet')
  await btn(p, 'Rotate').click()
  await expect(gallery).toHaveAttribute('href', '/gallery/#phone-dark')
  await openScenario(p, '/?scene=welcome&layout=phone#phone-dark?comments')
  await btn(p, 'Preview controls').click()
  await expect(gallery).toHaveAttribute('href', '/gallery/')
  await clean(p)
})

test.describe('Preview destinations', () => {
  const unavailable = 'This destination is unavailable.'

  for (const path of ['/', '/?scene=welcome', '/?preview=1&scene=welcome&layout=tablet#tablet-today']) {
    test(`Exploring from ${path} leaves setup behind`, async ({ page: p }) => {
      await p.setViewportSize({ width: 1440, height: 960 })
      await openDemo(p, path)
      await explore(p)
      expect(await p.getByText(unavailable, { exact: true }).count()).toBe(0)
      await clean(p)
    })
  }

  test('A setup link opens Today after creating a household', async ({ page: p }) => {
    await openScenario(p, '/?layout=phone&scene=firstWeek')
    await btn(p, 'Not now').click()
    await btn(p, 'Go to Today').click()
    await expect(view(p)).toContainText('What’s coming up first?')
    expect(await p.getByText(unavailable, { exact: true }).count()).toBe(0)
    await clean(p)
  })

  test('The shared photo example starts on the board', async ({ page: p }) => {
    await openScenario(p, '/?layout=frame&scene=hubFrameStart')
    await expect(view(p).locator('.clock')).toBeVisible()
    expect(await p.getByText(unavailable, { exact: true }).count()).toBe(0)
    await clean(p)
  })

  test('An unknown preview destination still reports a problem', async ({ page: p }) => {
    await openScenario(p, '/?layout=phone&scene=todai')
    await expect(p.getByText(unavailable, { exact: true })).toBeVisible()
  })
})
