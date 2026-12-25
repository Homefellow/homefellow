import { barcode, video, tracks } from './optics'
import type { Page, Locator } from '@playwright/test'
import sharp from 'sharp'
import { test, start, view, device, dialog, btn, expect, clean, openScenario } from './helpers'

async function sign(...lines: string[]) {
  const text = lines
    .map(
      (word, row) =>
        '<text x="40" y="' +
        (105 + 100 * row) +
        '" font-family="Liberation Mono" font-size="80" fill="black">' +
        word +
        '</text>',
    )
    .join('')
  return sharp(
    Buffer.from(
      '<svg width="1280" height="' +
        (Math.max(lines.length, 1) * 110 + 50) +
        '"><rect width="100%" height="100%" fill="#fff"/>' +
        text +
        '</svg>',
    ),
  )
    .png()
    .toBuffer()
}

async function choose(page: Page, m: Locator, name: string, buffer: Buffer) {
  const file = page.waitForEvent('filechooser')
  await btn(m, name).click()
  await (await file).setFiles({ name: 'Rivera.png', mimeType: 'image/png', buffer })
}

const label = 'Choose a photo of the label'
const number = 'Choose a photo of the VIN'
const vin = '1HGCM82633A004352'

test('From installation age, read a label, pick both lines by hand, check the room and see the numbers on Jo after reload', async ({
  page: p,
}) => {
  const reader: string[] = []
  p.on('request', (r) => {
    if (r.url().includes('/reader/')) reader.push(new URL(r.url()).pathname)
  })
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Household').click()
  await btn(v.locator('.home .pageHeader'), 'Add').click()
  for (const name of [/^Something at home/, 'Water heater', 'Rheem']) await btn(m, name).click()
  await expect(btn(m, label)).toBeVisible()
  expect(reader).toEqual([])
  await choose(p, m, label, await sign('MODEL NUMBER AB-425', 'SERIAL NO. XR783562'))
  await expect(m.getByRole('img', { name: 'The photo of the label' })).toBeVisible({ timeout: 15000 })
  await expect(m).toContainText('Which line is the model number?')
  await expect(btn(m, /^SERIAL NO/)).not.toContainText('Serial number')
  await btn(m, /^MODEL NUMBER AB-425/).click()
  await btn(m, /^SERIAL NO. XR783562/).click()
  await expect(btn(m, /^MODEL/)).toContainText('Model number')
  await btn(m, 'Use these').click()
  await expect(m).toContainText('Water heater type')
  await btn(m, 'Next').click()
  await btn(m, 'Garage').click()
  await btn(m, /Add the label/).click()
  await expect(m.getByLabel('Model number', { exact: true })).toHaveValue('AB-425')
  await expect(m.getByLabel('Serial number', { exact: true })).toHaveValue('XR783562')
  await btn(m, 'Pick from the label again').click()
  await expect(btn(m, /^SERIAL NO/)).toContainText('Serial')
  await btn(m, 'Back').click()
  await btn(m, 'Done').click()
  await btn(m, 'Add the water heater').click()
  await expect(v.locator('.entityPage')).toContainText('AB-425')
  expect(reader.filter((file) => file.endsWith('eng.traineddata'))).toHaveLength(1)
  await p.reload()
  await device(p, 1)
  await btn(v.locator('nav'), 'Household').click()
  await btn(v.locator('.home .pageHeader'), 'Search').click()
  await v.getByRole('searchbox').fill('XR783562')
  await expect(v).toContainText('Nothing matches “XR783562”')
  await v.getByRole('searchbox').fill('AB-425')
  await btn(v, /^The water heater/).click()
  for (const value of ['AB-425', 'XR783562', /Garage/i])
    await expect(v.locator('.entityPage')).toContainText(value)
  await clean(p)
})

test('Read a printed VIN locally after an unreadable file. Continue through the model and year, save and undo', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Household').click()
  await btn(v.locator('.home .pageHeader'), 'Add').click()
  await btn(m, /^A car or bike/).click()
  await btn(m, 'Enter a VIN').click()
  await expect(btn(m, number)).toBeVisible()
  await choose(p, m, number, Buffer.from('not an image'))
  await expect(m.getByRole('alert')).toContainText('photo')
  await choose(p, m, number, await sign('VIN ' + vin))
  await expect(m.getByLabel('VIN', { exact: true })).toHaveValue(vin, { timeout: 15000 })
  await expect(m).toContainText('2003 Honda')
  await btn(m, 'Use this').click()
  await btn(m, 'Accord').click()
  await expect(btn(m, '2003')).toHaveAttribute('aria-pressed', 'true')
  await btn(m, '2003').click()
  await btn(m, 'Save').click()
  await expect(v.locator('.entityPage')).toContainText(vin)
  await btn(v, 'Undo').click()
  await expect(v).not.toContainText('The Accord')
  await clean(p)
})

test('Camera permission is deliberate. A late stream after Back closes and denial leaves typing available', async ({
  page: p,
}) => {
  await p.addInitScript(() => {
    const state = { requests: 0, stops: 0, offer: () => {} }
    Object.assign(window, { scanProbe: state })
    Object.defineProperty(navigator, 'mediaDevices', {
      configurable: true,
      value: {
        getUserMedia: (constraints: MediaStreamConstraints) => {
          if (constraints.audio || !constraints.video) throw Error('Unexpected permissions')
          if (++state.requests > 1) return Promise.reject(new DOMException('Denied', 'NotAllowedError'))
          return new Promise((resolve) => {
            state.offer = () => resolve({ getTracks: () => [{ stop: () => state.stops++ }] })
          })
        },
      },
    })
  })
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Household').click()
  await btn(v.locator('.home .pageHeader'), 'Add').click()
  await btn(m, /^A car or bike/).click()
  await btn(m, 'Enter a VIN').click()
  const camera = btn(m.locator('.localReader'), 'Scan the VIN')
  await expect(camera).toBeVisible()
  const count = () => p.evaluate(() => (window as any).scanProbe.requests)
  expect(await count()).toBe(0)
  await camera.click()
  await expect.poll(count).toBe(1)
  await btn(m, 'Back').click()
  await expect(camera).toHaveCount(0)
  await expect(btn(m, 'Scan the VIN')).toBeVisible()
  await p.evaluate(() => (window as any).scanProbe.offer())
  await expect.poll(() => p.evaluate(() => (window as any).scanProbe.stops)).toBe(1)
  await btn(m, 'Enter a VIN').click()
  await camera.click()
  await expect(m.getByRole('alert')).toContainText('Camera')
  await m.getByLabel('VIN', { exact: true }).fill(vin)
  await btn(m, 'Use this').click()
  await expect(btn(m, 'Accord')).toBeVisible()
  await clean(p)
})

test('On a small phone an invalid check digit never replaces a manual draft', async ({ page: p }) => {
  await p.setViewportSize({ width: 320, height: 568 })
  await openScenario(p, '/?scene=vin&text=largest&fit=1')
  const m = dialog(view(p))
  const field = m.getByLabel('VIN', { exact: true })
  await field.fill('1HGC')
  await expect(btn(m, number)).toBeVisible()
  await choose(p, m, number, await sign('VIN 1HGCM82633A004353'))
  await expect(m.getByRole('alert')).toContainText('valid VIN', { timeout: 15000 })
  await expect(field).toHaveValue('1HGC')
  await expect(btn(m, 'Use this')).toBeDisabled()
  await btn(m, 'Try an example').click()
  await btn(m, 'Use this').click()
  await expect(btn(m, 'Accord')).toBeVisible()
  await clean(p)
})
test('All four VIN barcodes use the local reader without starting text recognition or fetching Ask', async ({
  page: p,
}) => {
  const files: string[] = []
  p.context().on('request', (r) => {
    if (/reader\/|\.gguf/.test(r.url())) files.push(new URL(r.url()).pathname)
  })
  await p.setViewportSize({ width: 834, height: 1194 })
  await openScenario(p, '/?scene=vin&fit=1')
  expect(files).toEqual([])
  const m = dialog(view(p))
  const input = m.getByLabel('VIN', { exact: true })
  for (const format of ['Code128', 'Code39', 'QRCode', 'DataMatrix'] as const) {
    await input.fill('1HG')
    await choose(
      p,
      m,
      number,
      await barcode(format, format === 'QRCode' ? 'VIN 1HGCM 82633A 004352' : vin),
    )
    await expect(input).toHaveValue(vin)
    await expect(m).toContainText('2003 Honda')
  }
  expect(files).toContain('/reader/code.wasm')
  expect(files.some((url) => /traineddata|text\.|gguf/.test(url))).toBe(false)
  await clean(p)
})

test('A live barcode only runs after permission, stops on success and stops when changing devices', async ({
  page: p,
}) => {
  await video(p, await barcode('Code128', vin))
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Household').click()
  await btn(v.locator('.home .pageHeader'), 'Add').click()
  await btn(m, /^A car or bike/).click()
  await btn(m, 'Enter a VIN').click()
  expect(await tracks(p)).toEqual([])
  await btn(m, 'Scan the VIN').click()
  const field = m.getByLabel('VIN', { exact: true })
  await expect(field).toHaveValue(vin, { timeout: 15000 })
  await expect.poll(() => tracks(p)).toEqual(['ended'])
  await btn(m, 'Back').click()
  await btn(m, 'Back').click()
  await btn(m, /^Something at home/).click()
  await btn(m, 'Furnace').click()
  await btn(m, 'Carrier').click()
  await btn(m, 'Take a photo of the label').click()
  await expect(btn(m, 'Use photo')).toBeVisible()
  await expect(m.locator('video')).toBeInViewport({ ratio: 0.99 })
  await expect(btn(m, 'Use photo')).toBeInViewport({ ratio: 0.99 })
  await expect(btn(m, 'Stop scanning')).toBeInViewport({ ratio: 0.99 })
  expect(await tracks(p)).toEqual(['ended', 'live'])
  await device(p, 1)
  await expect.poll(() => tracks(p)).toEqual(['ended', 'ended'])
  await device(p, 0)
  await expect(btn(m, 'Take a photo of the label')).toBeVisible()
  await expect(m.locator('video:visible')).toHaveCount(0)
  await clean(p)
})

test('A live label waits for the shutter, stops the camera on capture, lets a number be skipped and stays out of another item', async ({
  page: p,
}) => {
  await video(p, await sign('MODEL NUMBER AB-425', 'SERIAL NO. XR783562'))
  await start(p, 'tablet')
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Household').click()
  await btn(v.locator('.home .pageHeader'), 'Add').click()
  await btn(m, /^Something at home/).click()
  await btn(m, 'Water heater').click()
  await btn(m, 'Rheem').click()
  await btn(m, 'Take a photo of the label').click()
  await expect(btn(m, 'Use photo')).toBeVisible()
  expect(await tracks(p)).toEqual(['live'])
  await btn(m, 'Use photo').click()
  await expect.poll(() => tracks(p)).toEqual(['ended'])
  await expect(btn(m, /^MODEL NUMBER/)).toBeVisible({ timeout: 15000 })
  await btn(m, 'Not on the label').click()
  await btn(m, /^SERIAL NO/).click()
  await btn(m, 'Use these').click()
  await expect(m).toContainText('Water heater type')
  await btn(m, 'Next').click()
  await expect(m).toContainText('XR783562')
  await expect(m).not.toContainText('AB-425')
  await btn(m, 'Back').click()
  await btn(m, 'Back').click()
  await btn(m, 'Back').click()
  await btn(m, 'Back').click()
  await btn(m, 'Furnace').click()
  await btn(m, 'Room').click()
  await btn(m, /Add the label/).click()
  // Correcting the kind of this same item carries shared fields. Only
  // discarding the item and beginning another should lose its label.
  await expect(m.getByLabel('Serial number', { exact: true })).toHaveValue('XR783562')
  await expect(btn(m, 'Pick from the label again')).toBeVisible()
  for (let i = 0; i < 4; i++) await btn(m, 'Back').click()
  await btn(m, 'Discard').click()
  await btn(m, /^Something at home/).click()
  await btn(m, 'Furnace').click()
  await btn(m, 'Room').click()
  await btn(m, /Add the label/).click()
  await expect(m.getByLabel('Serial number', { exact: true })).toHaveValue('')
  await expect(btn(m, 'Pick from the label again')).toHaveCount(0)
  await clean(p)
})
