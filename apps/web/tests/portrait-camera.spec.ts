import sharp from 'sharp'
import type { Page, Locator } from '@playwright/test'
import { test, btn, view, dialog, clean, device, scene, start, openScenario, expect } from './helpers'
import { video, tracks } from './optics'

test.use({ hasTouch: true, reducedMotion: 'reduce' })
async function example(p: Page, photo = 'biscuit', multiple = false) {
  const buffer = await sharp('dist/art/album/' + photo + '.jpg')
    .resize(850, 600)
    .png()
    .toBuffer()
  await video(p, buffer, multiple)
  const transfers: string[] = []
  p.on('request', (r) => {
    if (r.url().includes('/reader/') || (r.method() !== 'GET' && r.method() !== 'HEAD'))
      transfers.push(r.url())
  })
  return transfers
}

const take = (v: Locator) => btn(v, 'Take a photo')
async function takePortrait(v: Locator) {
  if (!(await take(v).isVisible())) await btn(v, 'Add a photo').tap()
  await take(v).tap()
}
async function snap(p: Page, v: Locator, n = 1) {
  await takePortrait(v)
  await expect(btn(v, 'Capture picture')).toBeEnabled()
  await expect(btn(v, 'Switch camera')).toHaveCount(0)
  await btn(v, 'Capture picture').tap()
  await expect.poll(() => tracks(p)).toEqual(Array(n).fill('ended'))
  await expect(btn(dialog(v), 'Use photo')).toBeEnabled()
}

test('A phone portrait stops before fitting. Cancel or crop before saving Biscuit. Jo sees only the fitted photo', async ({
  page: p,
}) => {
  const traffic = await example(p)
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  const profile = v.locator('.entityPage .profile img')
  await btn(v.locator('nav'), 'Household').click()
  await btn(v.locator('.home .cast'), 'Biscuit').click()
  await btn(v, 'Change picture').tap()
  await expect.poll(() => tracks(p)).toEqual([])
  await snap(p, v)
  await btn(m, 'Cancel').tap()
  await expect(btn(m, 'Save')).toBeDisabled()
  await snap(p, v, 2)
  await m.getByRole('slider').press('PageUp')
  await btn(m, 'Use photo').tap()
  const src = await m.getByAltText('Fitted picture').getAttribute('src')
  expect(src).toMatch(/^data:image\/jpeg;base64,/)
  const meta = await sharp(Buffer.from(src!.split(',')[1], 'base64')).metadata()
  expect(meta.width).toEqual(meta.height)
  expect(meta.width).toBeLessThan(600)
  await expect(profile).toHaveAttribute('src', /animal-01.jpg$/)
  await btn(m, 'Save').tap()
  await expect(profile).toHaveAttribute('src', src!)
  await p.reload()
  await device(p, 1)
  await scene(p, 'biscuit')
  await expect(profile).toHaveAttribute('src', src!)
  expect(traffic).toEqual([])
  await clean(p)
})

test('Take a photo in Meet the family before a device exists. Only the confirmed crop survives reload', async ({
  page: p,
}) => {
  await example(p, 'sam')
  await start(p, 'auto', 390, 844, true)
  const v = view(p),
    m = dialog(v)
  await v.getByLabel('Household name').fill('The Riveras')
  await btn(v, 'Start a household').tap()
  await btn(v, 'You').tap()
  await v.getByLabel('Your name').fill('Sam')
  await btn(v, 'Add').tap()
  const sam = btn(v, /^Sam/)
  await sam.tap()
  await snap(p, v)
  await btn(m, 'Use photo').tap()
  const src = await m.getByAltText('Fitted picture').getAttribute('src')
  await btn(m, 'Done').tap()
  await p.reload()
  await expect(sam.locator('img')).toHaveAttribute('src', src!)
  await clean(p)
})

test('On a tablet, stop a joining portrait without changing the picture, retake it and confirm it', async ({
  page: p,
}) => {
  await example(p, 'jo')
  await start(p, 'tablet', 1430, 1050, true)
  const v = view(p)
  for (const name of ['I have an invite', 'A grown-up', 'Accept local invite', 'Someone else'])
    await btn(v, name).tap()
  await v.getByRole('textbox', { name: 'Name' }).fill('Rivera')
  await btn(v, 'Add me').tap()
  await takePortrait(v)
  await btn(v, 'Capture picture').waitFor()
  await btn(v, 'Stop camera').tap()
  await expect.poll(() => tracks(p)).toEqual(['ended'])
  await expect(v.locator('.joining .line .face img')).toHaveCount(0)
  await snap(p, v, 2)
  await btn(dialog(v), 'Use photo').tap()
  await expect(v.locator('.joining .line .face img').first()).toHaveAttribute('src', /^data:image\/jpeg/)
  await clean(p)
})

test('Stopping, switching device and leaving an Add draft all release the camera. The Mac uses files', async ({
  page: p,
}) => {
  await example(p)
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Household').click()
  await btn(v.locator('.home .pageHeader'), 'Add').click()
  await btn(m, /^A pet/).click()
  await takePortrait(v)
  await btn(v, 'Capture picture').waitFor()
  await device(p, 1)
  await expect.poll(() => tracks(p)).toEqual(['ended'])
  await device(p, 0)
  await takePortrait(v)
  await btn(v, 'Capture picture').waitFor()
  await btn(m, 'Back').tap()
  await expect.poll(() => tracks(p)).toEqual(['ended', 'ended'])
  await openScenario(p, '/?scene=pictureBiscuit&layout=mac&fit=1')
  await expect(btn(m, /^Choose a photo/)).toBeVisible()
  await expect(take(m)).toHaveCount(0)
  await clean(p)
})

test('Denied portrait access leaves the file picker on a small screen, and never prompts on open', async ({
  page: p,
}) => {
  await p.addInitScript(() => {
    Object.defineProperty(MediaDevices.prototype, 'getUserMedia', {
      value: async () => {
        throw new DOMException('No camera', 'NotAllowedError')
      },
    })
  })
  await p.setViewportSize({ width: 320, height: 568 })
  await openScenario(p, '/?scene=pictureBiscuit&fit=1&text=largest')
  const m = dialog(view(p))
  await expect(m.getByRole('alert')).toHaveCount(0)
  await takePortrait(m)
  await expect(m.getByRole('alert')).toContainText('Camera unavailable')
  const picker = p.waitForEvent('filechooser')
  await btn(m, /^Choose a photo/).tap()
  await (await picker).setFiles('dist/art/album/biscuit.jpg')
  await btn(m, 'Use photo').tap()
  await btn(m, 'Save').tap()
  await clean(p)
})

for (const [width, height] of [
  [320, 568],
  [667, 375],
  [390, 844],
]) {
  test(
    'Preview and capture stay together on the ' + width + ' pixel phone, including on a retake',
    async ({ page: p }) => {
      await example(p)
      await p.setViewportSize({ width, height })
      await openScenario(
        p,
        '/?scene=pictureBiscuit&fit=1&layout=phone' + (width === 320 ? '&text=largest' : ''),
      )
      const v = view(p),
        m = dialog(v)
      for (let round = 0; round < 2; round++) {
        await takePortrait(m)
        const trigger = btn(m, 'Capture picture')
        await expect(trigger).toBeEnabled()
        await expect(trigger).toBeInViewport({ ratio: 0.99 })
        await expect(m.locator('video')).toBeInViewport({ ratio: 0.99 })
        const stop = btn(m, 'Stop camera')
        await expect(stop).toBeInViewport({ ratio: 0.99 })
        await stop.tap()
        await expect.poll(() => tracks(p)).toEqual(Array(round + 1).fill('ended'))
        await expect(take(m)).toBeFocused()
      }
      await clean(p)
    },
  )
}

test('An unassigned member stops a live portrait on switching to a different phone', async ({
  page: p,
}) => {
  await example(p, 'sam')
  await start(p, 'phone', 1440, 960, true)
  const v = view(p)
  for (const name of ['I have an invite', 'A grown-up', 'Accept local invite', 'Someone else'])
    await btn(v, name).click()
  await v.getByRole('textbox', { name: 'Name' }).fill('Cameron')
  await btn(v, 'Add me').click()
  await takePortrait(v)
  await btn(v, 'Capture picture').waitFor()
  await device(p, 1)
  await expect.poll(() => tracks(p)).toEqual(['ended'])
  await device(p, 4)
  await expect(take(v)).toBeVisible()
  await expect(v.locator('.joining .line .face img')).toHaveCount(0)
  await clean(p)
})

test('The restored phone has to start its invitation camera again after a device switch', async ({
  page: p,
}) => {
  await example(p)
  await p.setViewportSize({ width: 1440, height: 960 })
  await openScenario(p, '/?scene=restored&layout=phone')
  const v = view(p)
  await btn(p, 'Preview controls').click()
  await btn(v, 'I have an invite').click()
  await btn(v, 'Scan with camera').click()
  await btn(v, 'Stop scanning').waitFor()
  await expect.poll(() => tracks(p)).toEqual(['live'])
  await device(p, 0)
  await expect.poll(() => tracks(p)).toEqual(['ended'])
  await device(p, 1)
  await expect(btn(v, 'Scan with camera')).toBeEnabled()
  await expect(btn(v, 'Join this device')).toHaveCount(0)
  await clean(p)
})

test('Switch cameras only after permission. Keep one stream, stop on Page Hide and start fresh', async ({
  page: p,
}) => {
  await example(p, 'sam', true)
  await p.setViewportSize({ width: 320, height: 568 })
  await openScenario(p, '/?scene=pictureBiscuit&fit=1&layout=phone&text=largest')
  const m = dialog(view(p)),
    lens = btn(m, 'Switch camera')
  await expect(lens).toHaveCount(0)
  await takePortrait(m)
  await expect(lens).toBeInViewport({ ratio: 0.99 })
  await lens.tap()
  await expect.poll(() => tracks(p)).toEqual(['ended', 'live'])
  await expect(btn(m, 'Capture picture')).toBeInViewport({ ratio: 0.99 })
  await lens.tap()
  await expect.poll(() => tracks(p)).toEqual(['ended', 'ended', 'live'])
  expect(await p.evaluate(() => (window as any).cameras)).toEqual(['back', 'front', 'back'])
  await p.evaluate(() => window.dispatchEvent(new Event('pagehide')))
  await expect.poll(() => tracks(p)).toEqual(['ended', 'ended', 'ended'])
  await expect(take(m)).toBeFocused()
  await takePortrait(m)
  await lens.tap()
  await expect.poll(() => tracks(p)).toEqual(['ended', 'ended', 'ended', 'ended', 'live'])
  await btn(m, 'Capture picture').tap()
  await expect(btn(m, 'Use photo')).toBeEnabled()
  await expect.poll(() => tracks(p)).toEqual(Array(5).fill('ended'))
  await clean(p)
})

test('A label camera can switch lenses before reading and closes on Page Hide', async ({ page: p }) => {
  await example(p, 'sam', true)
  await start(p, 'tablet')
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Household').click()
  await btn(v.locator('.home .pageHeader'), 'Add').click()
  await btn(m, /^Something at home/).click()
  await btn(m, 'Water heater').click()
  await btn(m, 'Rheem').click()
  await btn(m, 'Take a photo of the label').tap()
  await btn(m, 'Switch camera').tap()
  await expect.poll(() => tracks(p)).toEqual(['ended', 'live'])
  expect(await p.evaluate(() => (window as any).cameras)).toEqual(['back', 'front'])
  await expect(btn(m, 'Use photo')).toBeVisible()
  await p.evaluate(() => window.dispatchEvent(new Event('pagehide')))
  await expect.poll(() => tracks(p)).toEqual(['ended', 'ended'])
  await expect(btn(m, 'Take a photo of the label')).toBeVisible()
  await clean(p)
})
