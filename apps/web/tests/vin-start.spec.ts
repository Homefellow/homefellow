import { devices } from '@playwright/test'
import { test, expect, start, btn, clean, dialog, view, openScenario } from './helpers'
import { video, barcode, tracks } from './optics'
const vin = '1HGCM82633A004352'
test.describe('iPhone', () => {
  test.use({ hasTouch: true, isMobile: true })
  test('A single scan from A car or bike reads the local barcode. Only Use this starts the decoded car', async ({
    page: p,
  }, info) => {
    await video(p, await barcode('Code128', vin))
    await start(p, 'auto', 390, 844)
    const v = view(p),
      m = dialog(v)
    await btn(v.locator('nav'), 'Household').click()
    await btn(v.locator('.home .pageHeader'), 'Add').click()
    await btn(m, /^A car or bike/).click()
    const scan = btn(m, 'Scan the VIN')
    await expect(scan).toBeVisible()
    expect(await tracks(p)).toEqual([])
    await scan.scrollIntoViewIfNeeded()
    const enter = btn(m, 'Enter a VIN')
    expect((await enter.boundingBox())!.height).toBeGreaterThanOrEqual(44)
    expect((await scan.boundingBox())!.height).toBe((await enter.boundingBox())!.height)
    await p.screenshot({ path: info.outputPath('scan.png'), animations: 'disabled' })
    await scan.tap()
    await expect(m.getByLabel('VIN', { exact: true })).toHaveValue(vin, { timeout: 15000 })
    await expect.poll(() => tracks(p)).toEqual(['ended'])
    await expect(m).toContainText('2003 Honda')
    await expect(btn(m, 'Accord')).toHaveCount(0)
    await btn(m, 'Use this').click()
    await btn(m, 'Accord').click()
    await expect(btn(m, '2003')).toHaveAttribute('aria-pressed', 'true')
    await btn(m, '2003').click()
    await expect(m).toContainText('•••• 4352')
    await expect(m).toContainText('Scanned')
    await expect(m).not.toContainText(vin)
    await btn(m, 'Save').click()
    await expect(v.locator('.entityPage')).toContainText(vin)
    await btn(v, 'Undo').click()
    await expect(v).not.toContainText('The Accord')
    expect(await tracks(p)).toEqual(['ended'])
    await clean(p)
  })
})
for (const layout of ['phone', 'mac']) {
  test(
    layout +
      ' offers a name immediately when there are no suggestions. An unlisted vehicle accepts a plate and registration without a VIN',
    async ({ page: p }) => {
      await p.setViewportSize(
        layout === 'mac' ? { width: 1300, height: 850 } : { width: 320, height: 568 },
      )
      await openScenario(p, '/?scene=car&layout=' + layout + '&fit=1')
      const v = view(p),
        m = dialog(v)
      await btn(m, 'Something else').click()
      await expect(btn(m, 'Another name')).toHaveCount(0)
      await expect(btn(m, 'Save')).toBeDisabled()
      await m
        .getByLabel(layout === 'mac' ? 'Another name' : 'Call it', { exact: true })
        .fill('Rivera scooter')
      await m.getByLabel('Plate', { exact: true }).fill(' ride5 ')
      await expect(btn(m, /VIN/)).toHaveCount(0)
      await expect(btn(m, 'Registration renewal (optional)')).toBeVisible()
      await btn(m, 'Save').click()
      await expect(v.locator('.entityPage')).toContainText('Rivera scooter')
      await expect(v.locator('.entityPage')).toContainText('RIDE5')
      await clean(p)
    },
  )
}
test.describe('Android', () => {
  test.use({ userAgent: devices['Pixel 7'].userAgent, hasTouch: true, isMobile: true })
  test('Bicycle review omits the plate, registration and VIN on Android', async ({ page: p }) => {
    await p.setViewportSize({ width: 360, height: 740 })
    await openScenario(p, '/?scene=car&layout=phone&fit=1')
    const m = dialog(view(p))
    await btn(m, 'Bicycle').tap()
    await btn(m, 'Trek').tap()
    await expect(m).toContainText('Call it')
    await expect(m.getByLabel('Plate', { exact: true })).toHaveCount(0)
    await expect(btn(m, /Registration|VIN/)).toHaveCount(0)
    await btn(m, 'Save').tap()
    await expect(view(p).locator('.entityPage')).toContainText('The Trek')
    await clean(p)
  })
  test('Scan from Review leaves plate, make, year and hidden renewal intact. Returning to the draft never restarts the camera', async ({
    page: p,
  }, info) => {
    await p.setViewportSize({ width: 360, height: 740 })
    await video(p, await barcode('Code39', vin))
    await openScenario(p, '/?scene=carAdded&layout=phone&fit=1')
    const v = view(p),
      m = dialog(v),
      plate = m.getByLabel('Plate', { exact: true })
    await btn(m, 'Another name').tap()
    const name = m.getByLabel('Call it', { exact: true })
    await name.fill('The blue car')
    await plate.fill('rivera')
    await expect(plate).toHaveValue('RIVERA')
    await btn(m, 'Registration renewal (optional)').tap()
    const picker = m.getByRole('region', { name: 'Registration renews' })
    await btn(picker, '2027').tap()
    await btn(picker, 'Apr').tap()
    await btn(m, 'Hide registration renewal').tap()
    await expect(picker).toHaveCount(0)
    await expect(m).toContainText('April 16, 2027')
    const scan = btn(m, 'Scan the VIN')
    await expect(btn(m, 'Type the VIN')).toBeVisible()
    await scan.scrollIntoViewIfNeeded()
    await p.screenshot({ path: info.outputPath('review.png'), animations: 'disabled' })
    await scan.tap()
    await expect(m.getByLabel('VIN', { exact: true })).toHaveValue(vin, { timeout: 15000 })
    await expect.poll(() => tracks(p)).toEqual(['ended'])
    await expect(m).toContainText('Only the VIN will change')
    await btn(m, 'Use this').tap()
    await expect(plate).toHaveValue('RIVERA')
    await expect(m).toContainText('2019')
    await expect(m).not.toContainText('2003')
    await expect(m).toContainText('April 16, 2027')
    await expect(name).toHaveValue('The blue car')
    await expect(picker).toHaveCount(0)
    await expect(m).not.toContainText(vin)
    await btn(m, /•••• 4352/).tap()
    await expect(m.getByLabel('VIN', { exact: true })).toHaveValue(vin)
    await btn(m, 'Back').tap()
    expect(await tracks(p)).toEqual(['ended'])
    await expect(name).toHaveValue('The blue car')
    await expect(picker).toHaveCount(0)
    await btn(m, 'Save').tap()
    for (const piece of [vin, '2019', 'Pilot', 'RIVERA', 'April 2027', 'The blue car'])
      await expect(v.locator('.entityPage')).toContainText(piece)
    await clean(p)
  })
  test('A refused scan offers typing. A partial VIN stays editable and the full check digit is required', async ({
    page: p,
  }) => {
    await p.setViewportSize({ width: 320, height: 568 })
    await p.addInitScript(() => {
      let count = 0
      Object.defineProperty(window, 'cameraRequests', { get: () => count })
      Object.defineProperty(navigator, 'mediaDevices', {
        configurable: true,
        value: {
          getUserMedia: async () => {
            count++
            throw new DOMException('Denied', 'NotAllowedError')
          },
        },
      })
    })
    await openScenario(p, '/?scene=car&layout=phone&text=largest&fit=1')
    const m = dialog(view(p)),
      requests = () => p.evaluate(() => Reflect.get(window, 'cameraRequests'))
    await expect(btn(m, 'Type the VIN')).toBeVisible()
    expect(await requests()).toBe(0)
    await btn(m, 'Scan the VIN').tap()
    await expect(m.getByRole('alert')).toContainText('Type the VIN')
    expect(await requests()).toBe(1)
    await btn(m, 'Back').tap()
    await btn(m, 'Type the VIN').tap()
    const field = m.getByLabel('VIN', { exact: true })
    await expect(field).toHaveAttribute('autocapitalize', 'characters')
    await field.fill('1hgc')
    await expect(field).toHaveValue('1HGC')
    await expect(m).not.toContainText('Check each character')
    await expect(btn(m, 'Use this')).toBeDisabled()
    await field.fill(vin.slice(0, -1) + '3')
    await expect(m).toContainText('Check each character')
    await expect(btn(m, 'Use this')).toBeDisabled()
    await field.fill(vin)
    await btn(m, 'Use this').tap()
    await expect(btn(m, 'Accord')).toBeVisible()
    expect(await requests()).toBe(1)
    await clean(p)
  })
})
test('Mac typing and a direct VIN link work without a camera. A pasted number can be corrected and used', async ({
  page: p,
}, info) => {
  await p.addInitScript(() =>
    Object.defineProperty(navigator, 'mediaDevices', { configurable: true, value: undefined }),
  )
  await p.setViewportSize({ width: 1300, height: 850 })
  await openScenario(p, '/?scene=car&layout=mac&fit=1')
  const m = dialog(view(p))
  await expect(btn(m, 'Scan the VIN')).toHaveCount(0)
  await btn(m, 'Type the VIN').click()
  await expect(m).toContainText('windshield')
  expect((await m.boundingBox())!.width).toBe(440)
  await expect(btn(m, 'Scan the VIN')).toHaveCount(0)
  await expect(btn(m, 'Choose a photo of the VIN')).toBeVisible()
  const field = m.getByLabel('VIN', { exact: true })
  await field.fill('1HGCM82633A004353')
  await expect(m).toContainText('Check each character')
  await field.fill('1HG CM82633A004352')
  await expect(m).toContainText('2003 Honda')
  await m.screenshot({ path: info.outputPath('mac.png'), animations: 'disabled' })
  await btn(m, 'Use this').click()
  await expect(btn(m, 'Accord')).toBeVisible()
  await openScenario(p, '/?scene=vin&layout=mac&fit=1')
  await expect(field).toHaveValue('')
  await expect(btn(m, 'Use this')).toBeDisabled()
  await clean(p)
})
