import { devices } from '@playwright/test'
import { test, expect, btn, view, dialog, start, clean, device, openScenario } from './helpers'

test('A Mac forecast shows the native Chicago example with its painting, eight temperatures and every chance of precipitation', async ({
  page: p,
}, info) => {
  await p.setViewportSize({ width: 1376, height: 888 })
  await openScenario(p, '/?scene=weatherToday&layout=mac&fit=1')
  const v = view(p),
    m = dialog(v)
  await btn(v, /Sample weather for Chicago/).click()
  const summary = m.getByRole('region', { name: 'Current conditions' })
  await expect(summary).toContainText('Chicago, IL')
  await expect(summary).toContainText('68°F')
  await expect(summary).toHaveCSS('background-image', /plate-.+|hero-plate|golden-plate/)
  await expect(summary.getByLabel('High 72°, low 54°')).toBeVisible()
  const bounds = await m.boundingBox()
  expect(Math.abs(bounds!.width - 390)).toBeLessThan(3)
  await expect(m.getByRole('heading', { name: 'Next few hours' })).toBeVisible()
  const hourly = m.getByRole('region', { name: 'Hourly weather' }),
    days = m.locator('.forecastDays')
  await expect(hourly.locator('.stack').first()).toContainText('Now')
  await expect(hourly.locator('b')).toHaveText(['68°', '67°', '66°', '65°', '64°', '63°', '62°', '61°'])
  for (const region of [hourly, days]) {
    for (const text of ['15%', '70%', '55%', '10%']) await expect(region).toContainText(text)
    for (const name of ['Rain', 'Showers'])
      await expect(region.getByRole('img', { name, exact: true })).toHaveCount(1)
  }
  await expect(days.getByRole('heading', { name: 'Daily forecast' })).toBeVisible()
  await expect(m).toContainText('Sample forecast')
  await m.screenshot({ path: info.outputPath('mac.png'), animations: 'disabled' })
  await p.keyboard.press('Escape')
  await expect(m).toHaveCount(0)
  await clean(p)
})
test.describe('Regional temperature', () => {
  test.use({ locale: 'en-GB' })
  test('A saved town sets its first unit from the device. Changing or removing it respects the household’s choice and the Family Screen', async ({
    page: p,
  }, info) => {
    await start(p, 'phone', 1430, 960)
    const v = view(p),
      m = dialog(v),
      row = btn(v, /^Weather/),
      unit = m.getByLabel('Temperature', { exact: true })
    await btn(v, 'Settings').click()
    await row.click()
    await m.getByRole('searchbox').fill('97205')
    await btn(m, /^Portland/).click()
    await expect(m).toHaveCount(0)
    await expect(row).toContainText('Portland')
    await row.click()
    await expect(unit).toHaveValue('c')
    await btn(m, /^Portland.*Sample forecast/).click()
    const summary = m.getByRole('region', { name: 'Current conditions' })
    await expect(summary).toContainText('9°C')
    await expect(summary).toContainText('Fog')
    await expect(
      m.getByRole('region', { name: 'Hourly weather' }).getByRole('img', { name: 'Drizzle' }),
    ).toHaveCount(1)
    await btn(m, 'Done').click()
    await unit.selectOption('f')
    await expect(unit).toHaveValue('f')
    await btn(m, 'Turn off weather').click()
    await expect(row).toContainText('Off')
    await row.click()
    await btn(m, /^Springfield/).click()
    await expect(row).toContainText('Springfield')
    await row.click()
    await expect(unit).toHaveValue('f')
    await btn(m, /^Denver/).click()
    await expect(row).toContainText('Denver')
    await btn(v, 'Done').click()
    await btn(v, /Sample weather for Denver/).click()
    await expect(summary).toContainText('28°F')
    await expect(summary).toContainText('Snow')
    await expect(
      m.getByRole('region', { name: 'Hourly weather' }).getByRole('img', { name: 'Snow showers' }),
    ).toHaveCount(1)
    await btn(m, 'Done').click()
    await device(p, 2)
    const shared = btn(v.locator('.boardTools'), /Sample weather for Denver/)
    await expect(shared).toContainText('H 34° L 18°')
    await shared.click()
    await expect(summary).toContainText('28°F')
    await expect(m.locator('.dayHeat').first()).toContainText('18°')
    await expect(btn(m, /Weather settings|Change town/)).toHaveCount(0)
    await m.screenshot({ path: info.outputPath('shared.png'), animations: 'disabled' })
    await btn(m, 'Close').click()
    await device(p, 1)
    await btn(v, 'Settings').click()
    await row.click()
    await btn(m, /^Springfield/).click()
    await device(p, 0)
    await btn(v, /Sample weather for Springfield/).click()
    await expect(summary).toContainText('75°F')
    await expect(m.locator('.dayHeat').getByRole('img', { name: 'Storm' })).toHaveCount(1)
    await btn(m, 'Done').click()

    await clean(p)
  })
})
test('An iPad shows a high and a low only when there is room. A narrow window can always open the forecast', async ({
  page: p,
}, info) => {
  await p.setViewportSize({ width: 744, height: 1074 })
  await openScenario(p, '/?scene=weatherToday&layout=tablet&fit=1')
  const v = view(p),
    chip = btn(v, /Sample weather for Chicago/),
    m = dialog(v)
  for (const width of [744, 620, 619, 540, 810]) {
    await p.setViewportSize({ width, height: 1074 })
    await expect(chip).toBeInViewport({ ratio: 0.99 })
    if (width >= 620) await expect(chip).toContainText('H 72° L 54°')
    else await expect(chip).not.toContainText('H 72°')
    if (width === 620) await p.screenshot({ path: info.outputPath('ipad.png'), animations: 'disabled' })
    if (width === 540) {
      await chip.click()
      await expect(m).toContainText('68°F')
      await btn(m, 'Done').click()
    }
    await clean(p)
  }
})
test.describe('Android tablet', () => {
  test.use({ userAgent: devices['Pixel 7'].userAgent, hasTouch: true, isMobile: true })
  test('Wide Today names today’s range. Forecast starts with Now and keeps the place after rotation', async ({
    page: p,
  }, info) => {
    await p.setViewportSize({ width: 1194, height: 834 })
    await openScenario(p, '/?scene=weatherToday&layout=tablet&fit=1')
    const v = view(p),
      m = dialog(v),
      chip = btn(v, /Sample weather for Chicago/)
    await expect(chip).toContainText('H 72°')
    await expect(chip).toContainText('L 54°')
    await chip.tap()
    const current = m.getByRole('region', { name: 'Current conditions' })
    await expect(current).toContainText('Chicago, IL')
    await expect(current).toContainText('High 72°')
    const now = m.getByRole('region', { name: 'Hourly weather' }).locator('.stack').first()
    await expect(now).toContainText('Now')
    await p.setViewportSize({ width: 834, height: 1194 })
    await expect(now).toContainText('68°')
    const strip = m.getByRole('region', { name: 'Hourly weather' })
    expect(await strip.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1)
    await expect(m.locator('.forecastDays .dayHeat').nth(2)).toContainText('Wed')
    await expect(m.locator('.forecastDays .dayHeat').nth(2)).not.toContainText('Wednesday')
    await expect(current).toContainText('Low 54°')
    await m.screenshot({ path: info.outputPath('android.png'), animations: 'disabled' })
    await btn(m, 'Done').tap()
    await expect(chip).toBeVisible()
    await clean(p)
  })
})
test('A saved town reopens at night, steps past midnight in the household zone and keeps the sample label', async ({
  page: p,
}, info) => {
  await start(p, 'phone', 1430, 960)
  const v = view(p),
    m = dialog(v)
  await btn(v, 'Settings').click()
  await btn(v, /^Weather/).click()
  await btn(m, /^Madison/).click()
  await expect(btn(v, /^Weather/)).toContainText('Madison')
  await btn(v, 'Done').click()
  const chip = btn(v, /Sample weather for Madison/)
  await expect(chip).toBeVisible()
  await p.clock.setFixedTime(new Date('2026-12-15T05:36:00Z'))
  await p.reload()
  await expect(chip).toBeVisible()
  await btn(p, 'Hide controls').click()
  await p.setViewportSize({ width: 320, height: 568 })
  await expect(chip).toBeInViewport({ ratio: 0.99 })
  expect((await chip.boundingBox())!.height).toBeGreaterThanOrEqual(44)
  await chip.click()
  const conditions = m.getByRole('region', { name: 'Current conditions' })
  await expect(conditions).toHaveCSS('background-image', /plate-night/)
  await expect(conditions).toContainText('36°F')
  await expect(conditions).toContainText('Sample forecast')
  const strip = m.getByRole('region', { name: 'Hourly weather' }).locator('.stack')
  await expect(strip.first()).toContainText('11 pm')
  await expect(strip.nth(1)).toContainText('12 am')
  await expect(strip.nth(2).getByRole('img', { name: 'Snow showers' })).toHaveCount(1)
  await p.screenshot({ path: info.outputPath('night.png'), animations: 'disabled' })
  await btn(m, 'Done').click()
  await clean(p)
})
