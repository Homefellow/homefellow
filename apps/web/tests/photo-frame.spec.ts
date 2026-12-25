import { type Locator } from '@playwright/test'
import { createHash } from 'node:crypto'
import { readFile } from 'node:fs/promises'
import {
  explore,
  openScenario,
  test,
  expect,
  start,
  btn,
  view,
  clean,
  device,
  scene,
  dialog,
} from './helpers'

async function unlock(v: Locator, pin = '2468') {
  const m = dialog(v)
  await m.getByLabel('Grown-up code').fill(pin)
  await btn(m, 'Open photo frame').click()
}

async function openedSunset(target: Locator, attribute = 'src') {
  // Both Today and Rest must display the actual signed JPEG from the
  // Evenings feed. A direct static thumbnail would skip the hub entirely.
  await expect(target).toHaveAttribute(attribute, /blob:/)
  const expected = createHash('sha256')
    .update(await readFile('ui/album/sunset.jpg'))
    .digest('hex')
  const shown = await target.evaluate(async (node, attribute) => {
    const url = node.getAttribute(attribute)!.match(/blob:[^"') ]+/)![0]
    const bytes = await (await fetch(url)).arrayBuffer()
    const hash = await crypto.subtle.digest('SHA-256', bytes)
    return Array.from(new Uint8Array(hash), (b) => b.toString(16).padStart(2, '0')).join('')
  }, attribute)
  expect(shown).toBe(expected)
}

test('Thirty-second shuffle visits each tablet photo once per pass without a repeat across passes', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 1366, height: 960 })
  await p.clock.install({ time: new Date('2026-12-14T18:58:00Z') })
  await p.goto('/')
  await p.getByLabel('Layout', { exact: true }).selectOption('frame')
  await explore(p)
  await scene(p, 'framePhotos')
  const v = view(p),
    m = dialog(v)
  await unlock(v)
  await btn(m, 'Add photos').click()
  for (const name of ['Sam', 'Golden hour', 'Biscuit']) await btn(m, name).click()
  await btn(m, 'Add 3 photos').click()
  await btn(m, '30 sec').click()
  await btn(m, 'Done').click()
  await btn(v.locator('nav'), 'Apps').click()
  await btn(m, 'Family Screen help').click()
  await expect(m).toContainText('3 photos · Every 30 sec')
  await btn(m, 'Rest now').click()
  const image = v.locator('.restImage')
  await expect(image).toHaveAttribute('style', /art\/album/)
  // The fallback painting changes with the time of day, even under the same slide.
  const active = async () => (await image.getAttribute('style'))?.match(/\/art\/album\/[\w-]+\.jpg/)?.[0]
  const order: string[] = []
  for (let i = 0; i < 12; i++) {
    if (i) {
      await p.clock.fastForward('00:30')
      await expect.poll(active).not.toBe(order.at(-1))
    }
    const file = await active()
    expect(file).toBeTruthy()
    order.push(file!)
    if (i % 3 === 2) expect(new Set(order.slice(-3)).size).toBe(3)
  }
  expect(new Set(order).size).toBe(3)
  await clean(p)
})

test('Check the PIN before revealing the frame album. Local selections survive reload, are removable and stay off another frame', async ({
  page: p,
}) => {
  await start(p, 'frame', 1440, 960)
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Apps').click()
  await btn(v, 'Family Screen help').click()
  await btn(m, 'Photo frame').click()
  await expect(m).not.toContainText('Kitchen frame')
  await unlock(v, '1111')
  await expect(m).toContainText('That’s not it')
  await expect(m).not.toContainText('Photos from')
  await unlock(v)
  await expect(m).not.toContainText('Holiday cards')
  await expect(btn(m, 'Kitchen frame')).toBeVisible()
  await btn(m, 'Add photos').click()
  await btn(m, 'Biscuit').click()
  await p.keyboard.press('Escape')
  await expect(m).toContainText('0 photos')
  await btn(m, 'Add photos').click()
  await btn(m, 'Biscuit').click()
  await btn(m, 'Golden hour').click()
  await btn(m, 'Add 2 photos').click()
  await expect(m.getByRole('switch', { name: 'Show photos while resting' })).toBeChecked()
  await m.getByRole('switch', { name: 'Shuffle order' }).uncheck()
  await btn(m, '3 min').click()
  await btn(m, 'Done').click()
  await btn(v.locator('nav'), 'Today').click()
  const img = v.locator('.photoButton img')
  await expect(img).toHaveAttribute('src', '/art/album/biscuit.jpg')
  await p.reload()
  await device(p, 2)
  await expect(img).toHaveAttribute('src', '/art/album/biscuit.jpg')
  await scene(p, 'framePhotos')
  await expect(m).not.toContainText('Remove Biscuit')
  await unlock(v)
  await expect(btn(m, '3 min')).toHaveAttribute('aria-pressed', 'true')
  await expect(btn(m, 'Remove Biscuit from this tablet')).toHaveCount(1)
  await btn(m, 'Remove Biscuit from this tablet').click()
  await btn(m, 'Done').click()
  await expect(img).toHaveAttribute('src', '/art/album/sunset.jpg')
  await device(p, 0)
  await scene(p, 'pair')
  await btn(v, /^A Family Screen/).click()
  await v.getByLabel('Device name').fill('Porch')
  await btn(v, 'Join local device').click()
  await btn(v, 'Open this device').click()
  await scene(p, 'framePhotos')
  await expect(m).toContainText('0 photos')
  await expect(m.getByLabel('Grown-up code')).toHaveCount(0)
  await btn(m, 'Done').click()
  await device(p, 2)
  await scene(p, 'framePhotos')
  await unlock(v)
  await btn(m, 'Remove all photos').click()
  await btn(m, 'Cancel').click()
  await expect(m).toContainText('1 photo')
  await btn(m, 'Remove all photos').click()
  await btn(m, 'Remove all').click()
  await expect(m).toContainText('0 photos')
  await btn(m, 'Done').click()
  await expect(img).toHaveAttribute('src', '/art/paintings/plate-day.jpg')
  await clean(p)
})

test('Try an example album on Kitchen. Its own photo returns when the hub is offline and after removal. Night stays dark', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 1540, height: 1024 })
  await openScenario(p, '/?scene=hub&layout=phone')
  const v = view(p),
    m = dialog(v)
  await expect(btn(m, /^Home hub/)).toBeVisible({ timeout: 16000 })
  await btn(p, 'Preview controls').click()
  await device(p, 2)
  await scene(p, 'framePhotos')
  await unlock(v)
  const address = m.getByLabel('Home hub address')
  await expect(address).toHaveValue('')
  await btn(m, 'Add photos').click()
  await btn(m, 'Sam').click()
  await btn(m, 'Add 1 photo').click()
  await m.getByRole('switch', { name: 'Shuffle order' }).uncheck()
  await address.selectOption('example')
  await btn(m, 'Evenings · Home library').click()
  await btn(m, 'Done').click()
  const img = v.locator('.photoButton img')
  await openedSunset(img)
  await btn(v, /^Rest screen/).click()
  await openedSunset(v.locator('.restImage'), 'style')
  await btn(v, /^Wake/).click()
  await scene(p, 'framePhotos')
  await unlock(v)
  await address.selectOption('unavailable')
  await expect(m).toContainText('Evenings · Home library · Unavailable')
  await expect(m).toContainText('photos stored on this tablet')
  await btn(m, 'Done').click()
  await expect(img).toHaveAttribute('src', '/art/album/sam.jpg')
  await scene(p, 'framePhotos')
  await unlock(v)
  await address.selectOption('albums')
  await btn(m, 'Done').click()
  await openedSunset(img)
  await device(p, 0)
  await btn(m, /^Home hub/).click()
  await expect(m.getByLabel('Address', { exact: true })).toHaveValue('')
  await btn(m, 'Remove Home hub').click()
  await btn(m, 'Remove').click()
  await device(p, 2)
  await expect(img).toHaveAttribute('src', '/art/album/sam.jpg')
  await scene(p, 'framePhotos')
  await unlock(v)
  await expect(m).not.toContainText('Home hub')
  await expect(m).not.toContainText('Home library')
  await expect(btn(m, 'Photos on this tablet')).toHaveAttribute('aria-pressed', 'true')
  await btn(m, 'Done').click()
  await scene(p, 'night')
  await expect(v.locator('.resting.night')).toBeVisible()
  await expect(v.locator('.restImage')).toHaveCount(0)
  await clean(p)
})

test('A late display photo cannot overwrite another choice. An offline frame retains its album but shows the local painting', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 1460, height: 984 })
  await openScenario(p, '/?scene=hubFrame&layout=frame')
  const v = view(p),
    m = dialog(v),
    img = v.locator('.photoButton img')
  const address = m.getByLabel('Home hub address')
  await address.selectOption('example')
  await expect(m).not.toContainText('Search people')
  await m.getByRole('switch', { name: 'Shuffle order' }).uncheck()
  let release!: () => void
  const hold = new Promise<void>((resolve) => {
    release = resolve
  })
  await p.route('**/art/album/sunset.jpg', async (r) => {
    await hold
    await r.fulfill({ path: 'ui/album/sunset.jpg' })
  })
  const requested = p.waitForRequest('**/art/album/sunset.jpg')
  await btn(m, 'Evenings · Home library').click()
  await requested
  await expect(img).toHaveAttribute('src', /art\/paintings/)
  await address.selectOption('unavailable')
  await expect(m).toContainText('Evenings · Home library · Unavailable')
  release()
  await p.unrouteAll({ behavior: 'wait' })
  await btn(m, 'Done').click()
  await expect(img).toHaveAttribute('src', /art\/paintings/)
  await btn(v, /^Rest screen/).click()
  await expect(v.locator('.restImage')).toHaveAttribute('style', /art\/paintings/)
  await expect(v.locator('.restImage')).not.toHaveAttribute('style', /blob:/)
  await btn(v, /^Wake/).click()
  await btn(v.locator('nav'), 'Apps').click()
  await btn(m, 'Family Screen help').click()
  await btn(m, 'Photo frame').click()
  await unlock(v)
  await address.selectOption('example')
  await btn(m, 'Done').click()
  await btn(v.locator('nav'), 'Today').click()
  await openedSunset(img)
  await clean(p)
})

test('A removed source keeps the clock legible and the local album visible while the kitchen is resting', async ({
  page: p,
}) => {
  await start(p, 'phone', 1600, 1000)
  const sam = p.locator('[data-device="0"]'),
    k = p.locator('[data-device="2"]'),
    m = dialog(k)
  await btn(p, 'Side by side').click()
  await btn(k.locator('nav'), 'Apps').click()
  await btn(k, 'Family Screen help').click()
  await btn(m, 'Photo frame').click()
  await unlock(k)
  await btn(m, 'Add photos').click()
  await btn(m, 'Biscuit').click()
  await btn(m, 'Add 1 photo').click()
  await btn(m, 'Kitchen frame').click()
  await m.getByRole('switch', { name: 'Shuffle order' }).uncheck()
  await btn(m, 'Done').click()
  await btn(k.locator('nav'), 'Today').click()
  await btn(k, /^Rest screen/).click()
  const image = k.locator('.restImage')
  await expect(image).not.toHaveAttribute('style', /biscuit/)
  await btn(sam, 'Settings').click()
  await btn(sam, /^Household apps/).click()
  const toggle = dialog(sam).getByRole('switch', { name: 'Photos', exact: true })
  await toggle.uncheck()
  await expect(image).toHaveAttribute('style', /biscuit/)
  await expect(k.locator('.restBlock time')).toBeVisible()
  await toggle.check()
  await expect(image).not.toHaveAttribute('style', /biscuit/)
  await btn(dialog(sam), 'Close').click()
  await scene(p, 'photos')
  await btn(sam, /^Kitchen frame/).click()
  await btn(sam, 'More').click()
  await btn(dialog(sam), 'Remove').click()
  await btn(dialog(sam), 'Remove').click()
  await expect(image).toHaveAttribute('style', /biscuit/)
  await btn(k, /^Wake/).click()
  await btn(k.locator('nav'), 'Apps').click()
  await btn(k, 'Family Screen help').click()
  await btn(m, 'Photo frame').click()
  await unlock(k)
  await expect(m).toContainText('Kitchen frame · Unavailable')
  await expect(m).not.toContainText('Summer at the lake')
  await clean(p)
})

test('Only the initial temporary photo frame link unlocks the example, and resting closes a private picker', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 1330, height: 940 })
  await p.clock.install({ time: new Date('2026-12-14T18:58:00Z') })
  await openScenario(p, '/?scene=framePhotos&layout=frame')
  const v = view(p),
    m = dialog(v)
  await expect(btn(m, 'Add photos')).toBeVisible({ timeout: 15000 })
  await btn(m, 'Add photos').click()
  await btn(m, 'Biscuit').click()
  await p.clock.fastForward('05:10')
  await expect(m).toHaveCount(0)
  await btn(v, /^Wake the Family Screen/).click()
  const controls = btn(p, 'Preview controls')
  if (await controls.isVisible()) await controls.click()
  await scene(p, 'framePhotos')
  await expect(m.getByLabel('Grown-up code')).toBeVisible()
  await expect(m).not.toContainText('Kitchen frame')
  await unlock(v)
  await expect(btn(m, 'Add photos')).toBeVisible()
  await clean(p)
})

test('Kitchen uses its own photo copy and stops showing it as soon as the collection becomes personal', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  await scene(p, 'photos')
  await btn(v, 'New collection').click()
  await m.getByLabel('Title').fill('First snow')
  await btn(m, /Frame Shown/).click()
  await btn(m, 'Create').click()
  await btn(v, 'Add photos').first().click()
  await btn(m, /Biscuit Choose/).click()
  await btn(m, 'Add 1').click()
  await expect(m).toHaveCount(0)
  await device(p, 2)
  await scene(p, 'framePhotos')
  await unlock(v)
  await btn(m, 'First snow').click()
  await m.getByRole('switch', { name: 'Show photos while resting' }).check()
  await btn(m, 'Done').click()
  await btn(v.locator('nav'), 'Today').click()
  await expect(v.locator('.photoButton img')).toHaveAttribute('src', /^data:image\/jpeg/)
  await btn(v, /^Rest screen/).click()
  await expect(v.locator('.restImage')).toHaveAttribute('style', /data:image\/jpeg/)
  await device(p, 0)
  await btn(v, 'More').click()
  await btn(m, 'Edit').click()
  await btn(m, /Collection Photos to pick/).click()
  await btn(m, 'Save').click()
  await device(p, 2)
  await expect(v.locator('.restImage')).not.toHaveAttribute('style', /data:image/)
  await btn(v, /^Wake/).click()
  await expect(v.locator('.photoButton img')).toHaveAttribute('src', /\/art\/paintings\//)
  await scene(p, 'framePhotos')
  await unlock(v)
  await expect(btn(m, 'First snow')).toHaveCount(0)
  await clean(p)
})
