import { devices } from '@playwright/test'
import { openScenario, test, expect, start, btn, view, dialog, clean, device, scene } from './helpers'

const fitted = /^data:image\/jpeg;base64,/
test.use({ hasTouch: true, reducedMotion: 'reduce' })
test('A cropped sample stays on its phone while offline, travels to Jo and Kitchen and survives reload', async ({
  page: p,
}) => {
  test.setTimeout(72000)
  const leaked: string[] = []
  p.on('request', (r) => {
    if (/^https?:/.test(r.url()) && /[a-f\d]{32}/.test(r.url())) leaked.push(r.url())
  })
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v),
    profile = v.locator('.entityPage .profile img')
  await btn(p, 'Pause sync').click()
  await btn(v.locator('nav'), 'Household').click()
  await btn(v.locator('.home .cast'), 'Biscuit').click()
  await btn(v, 'Change picture').click()
  await expect(btn(m, 'Save')).toBeDisabled()
  await btn(m, 'Choose a sample photo').click()
  await btn(m, 'Biscuit').click()
  const slider = m.getByRole('slider', { name: 'Size' })
  await slider.press('End')
  await expect(slider).toHaveValue('4')
  await btn(m, 'Reset crop').click()
  await expect(slider).toHaveValue('1')
  await slider.press('PageUp')
  const art = m.locator('.fitPhoto img')
  await btn(m, 'Move picture right').click()
  await expect.poll(() => art.evaluate((el) => parseFloat(el.style.left))).toBeGreaterThan(50)
  await m.locator('.fitPhoto').press('ArrowLeft')
  await expect.poll(() => art.evaluate((el) => parseFloat(el.style.left))).toBeLessThan(54)
  await btn(m, 'Use photo').tap()
  const draft = await m.getByAltText('Fitted picture').getAttribute('src')
  expect(draft).toMatch(fitted)
  await btn(m, 'Save').tap()
  await expect(profile).toHaveAttribute('src', draft!)
  await device(p, 1)
  await scene(p, 'biscuit')
  await expect(profile).toHaveAttribute('src', /animal-01.jpg$/)
  await btn(p, 'Resume sync').click()
  await expect(profile).toHaveAttribute('src', draft!)
  await device(p, 2)
  await expect(v.locator('img[src^="data:image/jpeg"]').first()).toHaveAttribute('src', draft!)
  await expect(btn(v, 'Change picture')).toHaveCount(0)
  await device(p, 0)
  await p.reload()
  await scene(p, 'biscuit')
  await expect(profile).toHaveAttribute('src', draft!)
  await btn(v, 'Change picture').click()
  await btn(m, 'Their letter').click()
  await btn(m, 'Save').click()
  await expect(profile).toHaveCount(0)
  await btn(v, 'Undo').click()
  await expect(profile).toHaveAttribute('src', draft!)
  expect(leaked).toEqual([])
  await clean(p)
})

for (const layout of ['phone', 'tablet', 'mac']) {
  test(
    layout + ' fits a landscape photo, clamps a drag, cancels an edit, saves and undoes a new photo',
    async ({ page: p }) => {
      await p.setViewportSize(
        layout === 'tablet'
          ? { width: 834, height: 1194 }
          : layout === 'phone'
            ? { width: 320, height: 568 }
            : { width: 1280, height: 800 },
      )
      await p.goto(
        '/?scene=pictureBiscuit&preview=1&layout=' +
          layout +
          '&fit=1' +
          (layout === 'phone' ? '&text=largest' : ''),
      )
      const v = view(p),
        m = dialog(v),
        profile = v.locator('.entityPage .profile img')
      await btn(m, 'Choose a sample photo').click()
      await btn(m, 'Golden hour').click()
      const crop = m.locator('.fitPhoto')
      await expect(crop).toBeVisible()
      await btn(m, 'Cancel').click()
      await expect(btn(m, 'Save')).toBeDisabled()
      await btn(m, 'Skipping stones').click()
      const slider = m.getByRole('slider')
      await slider.press('PageUp')
      await crop.scrollIntoViewIfNeeded()
      const area = (await crop.boundingBox())!
      const x = area.x + area.width / 2,
        y = area.y + area.height / 2
      await p.mouse.move(x, y)
      await p.mouse.down()
      await p.mouse.move(x - 125, y + 110, { steps: 10 })
      await p.mouse.up()
      const pic = (await crop.locator('img').boundingBox())!
      expect(pic.x + pic.width / 2).toBeLessThan(x - 8)
      expect(pic.y).toBeLessThanOrEqual(y - area.width * 0.43 + 1)
      expect(pic.x + pic.width).toBeGreaterThanOrEqual(x + area.width * 0.43 - 1)
      await clean(p)
      await btn(m, 'Use photo').click()
      await btn(m, 'Save').click()
      await expect(profile).toHaveAttribute('src', fitted)
      const size = await profile.evaluate((el: HTMLImageElement) => [el.naturalWidth, el.naturalHeight])
      expect(size[0]).toBeGreaterThan(100)
      expect(size[0]).toBeLessThanOrEqual(1024)
      expect(size[0]).toBe(size[1])
      await btn(v, 'Undo').click()
      await expect(profile).toHaveAttribute('src', /animal-01.jpg$/)
      await clean(p)
    },
  )
}

test('The crop stays put during rotation. Pinch or use the slider and return from a named preview', async ({
  page: p,
  browserName,
}) => {
  await p.setViewportSize({ width: 390, height: 844 })
  await openScenario(p, '/?scene=fitBiscuit&layout=phone&fit=1')
  const v = view(p),
    m = dialog(v),
    slider = m.getByRole('slider')
  await expect(btn(m, 'Use photo')).toBeEnabled()
  if (browserName === 'chromium') {
    const touch = await p.context().newCDPSession(p)
    const box = (await m.locator('.fitPhoto').boundingBox())!
    const x = box.x + box.width / 2,
      y = box.y + box.height / 2
    const two = (r: number) => [
      { id: 1, x: x - r, y },
      { id: 2, x: x + r, y },
    ]
    await touch.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: two(30) })
    for (const r of [35, 45, 55, 65])
      await touch.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: two(r) })
    await touch.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
    await touch.detach()
  } else await slider.press('PageUp')
  const zoom = await slider.inputValue()
  expect(+zoom).toBeGreaterThan(1.1)
  await btn(m, 'Move picture down').tap()
  await p.setViewportSize({ width: 568, height: 320 })
  await expect(slider).toHaveValue(zoom)
  await expect
    .poll(() => m.locator('.fitPhoto img').evaluate((el) => parseFloat(el.style.top)))
    .toBeGreaterThan(50)
  await expect(m.locator('.fitPhoto')).toBeInViewport({ ratio: 0.95 })
  await expect(btn(m, 'Use photo')).toBeInViewport()
  await clean(p)
  await btn(m, 'Use photo').tap()
  await expect(m.getByAltText('Fitted picture')).toBeVisible()
  await btn(m, 'Cancel').tap()
  await expect(v.locator('.entityPage .profile img')).toHaveAttribute('src', /animal-01.jpg$/)
  await clean(p)
})

for (const layout of ['phone', 'tablet', 'mac']) {
  test(
    layout + ' remembers an explicit choice of the automatic colour after Undo, sync and reload',
    async ({ page: p }) => {
      await start(p, layout)
      await scene(p, 'pictureBiscuit')
      const v = view(p),
        sheet = dialog(v),
        automatic = btn(sheet, 'Automatic'),
        rose = btn(sheet, 'rose'),
        ring = v.locator('.entityPage .profile .face')
      await expect(rose).toHaveAttribute('aria-pressed', 'true')
      const shown = await ring.evaluate((el) => el.style.getPropertyValue('--tint-light'))
      await automatic.click()
      await btn(sheet, 'Cancel').click()
      await btn(v, 'Change picture').click()
      await expect(rose).toHaveAttribute('aria-pressed', 'true')
      await automatic.click()
      await btn(sheet, 'Save').click()
      await expect(ring).toHaveCSS('--tint-light', shown)
      await btn(v, 'Change picture').click()
      await expect(automatic).toHaveAttribute('aria-pressed', 'true')
      await expect(rose).toHaveAttribute('aria-pressed', 'false')
      await rose.press('Space')
      await expect(btn(sheet, 'Save')).toBeEnabled()
      await btn(sheet, 'Save').click()
      await btn(v, 'Undo').click()
      await btn(v, 'Change picture').click()
      await expect(automatic).toHaveAttribute('aria-pressed', 'true')
      await rose.click()
      await btn(sheet, 'Save').click()
      await device(p, 1)
      await scene(p, 'pictureBiscuit')
      await expect(rose).toHaveAttribute('aria-pressed', 'true')
      await p.reload()
      await scene(p, 'pictureBiscuit')
      await expect(rose).toHaveAttribute('aria-pressed', 'true')
      await expect(automatic).toHaveAttribute('aria-pressed', 'false')
      await clean(p)
    },
  )
}

for (const style of ['drawing', 'photo', 'large drawing']) {
  test(
    'A stale portrait cannot replace a new picture or colour with a ' + style,
    async ({ page: p }) => {
      if (style === 'large drawing')
        await p.emulateMedia({ colorScheme: 'dark', reducedMotion: 'reduce' })
      await start(p, 'phone', 1500, 920)
      if (style === 'large drawing')
        await p.getByLabel('Text size', { exact: true }).selectOption('largest')
      await btn(p, 'Side by side').click()
      await p.getByLabel('Second device').selectOption('1')
      const sam = view(p),
        jo = p.locator('.pane[data-device="1"]')
      for (const phone of [sam, jo]) {
        await btn(phone.locator('nav'), 'Household').click()
        if (style === 'large drawing') await btn(phone, 'Show all (5)').click()
        await btn(phone.locator('.home .cast'), 'Biscuit').click()
        await btn(phone, 'Change picture').click()
      }
      const m = dialog(sam)
      if (style === 'photo') {
        await btn(m, 'Choose a sample photo').click()
        await btn(m, 'Biscuit').click()
        await btn(m, 'Use photo').click()
        await expect(m.getByAltText('Fitted picture')).toBeVisible()
      } else await m.locator('.portraitTile[aria-pressed=false]').first().click()
      await btn(m, 'green').click()
      await btn(dialog(jo), 'Their letter').click()
      await btn(dialog(jo), 'plum').click()
      await btn(dialog(jo), 'Save').click()
      await expect(sam.locator('.entityPage .profile img')).toHaveCount(0)
      await btn(m, 'Save').click()
      await expect(m).toContainText('This record changed')
      if (style === 'large drawing') {
        const warning = m.getByRole('status')
        await expect(warning).toContainText('This record changed')
        await btn(warning, 'Dismiss').focus()
        await expect(btn(warning, 'Dismiss')).toBeInViewport({ ratio: 0.95 })
        await p.keyboard.press('Enter')
        await expect(warning).toHaveCount(0)
      }
      await expect(btn(m, 'green')).toHaveAttribute('aria-pressed', 'true')
      await expect(jo.locator('.entityPage .profile img')).toHaveCount(0)
      await btn(m, 'Cancel').click()
      await btn(sam, 'Change picture').click()
      await expect(btn(m, 'plum')).toHaveAttribute('aria-pressed', 'true')
      await expect(btn(m, 'Their letter')).toHaveAttribute('aria-pressed', 'true')
      await btn(m, 'Cancel').click()
      await btn(jo, 'Undo').click()
      await expect(sam.locator('.entityPage .profile img')).toHaveAttribute('src', /animal-01.jpg$/)
      await clean(p)
    },
  )
}

test.describe('Android portrait editor', () => {
  test.use({ userAgent: devices['Pixel 7'].userAgent, colorScheme: 'dark' })
  for (const layout of ['phone', 'tablet']) {
    test(layout + ' clears the colour and fits a new photo with one Undo', async ({ page: p }) => {
      await start(p, layout)
      const v = view(p),
        m = dialog(v),
        profile = v.locator('.entityPage .profile img')
      await scene(p, 'biscuit')
      await btn(v, 'Change picture').tap()
      await btn(m, 'Automatic').tap()
      await expect(btn(m, 'rose')).toHaveAttribute('aria-pressed', 'false')
      await btn(m, 'Choose a sample photo').tap()
      await btn(m, 'Biscuit').tap()
      await btn(m, 'Use photo').tap()
      await expect(btn(m, 'Automatic')).toHaveAttribute('aria-pressed', 'true')
      await btn(m, 'Save').tap()
      await expect(profile).toHaveAttribute('src', fitted)
      await expect(btn(v, 'Change picture')).toBeFocused()
      await btn(v, 'Undo').tap()
      await expect(profile).toHaveAttribute('src', /animal-01.jpg$/)
      await device(p, 1)
      await scene(p, 'pictureBiscuit')
      await expect(btn(m, 'rose')).toHaveAttribute('aria-pressed', 'true')
      await expect(btn(m, 'Automatic')).toHaveAttribute('aria-pressed', 'false')
      await clean(p)
    })
  }
})
