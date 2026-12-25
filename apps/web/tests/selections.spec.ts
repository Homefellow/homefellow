import { test, expect, view, start, clean } from './helpers'

for (const name of ['Household', 'Layout']) {
  test(`Clearing the ${name} selection keeps the current household and layout`, async ({ page: p }) => {
    await start(p, 'phone', 1512, 1200)
    const household = p.getByLabel('Household', { exact: true })
    const layout = p.getByLabel('Layout', { exact: true })
    await expect(household).toHaveValue('riveras')
    await expect(layout).toHaveValue('phone')
    await p.getByLabel(name, { exact: true }).selectOption([])
    await expect(household).toHaveValue('riveras')
    await expect(layout).toHaveValue('phone')
    await expect(view(p).getByText('Dentist').first()).toBeVisible()
    await clean(p)
  })
}

test('A missing preview selection cannot switch Jo to another device', async ({ page: p }) => {
  await start(p, 'phone', 1512, 1200)
  const device = p.getByLabel('Device', { exact: true })
  await device.selectOption('1')
  await expect(device).toHaveValue('1')
  await device.selectOption([])
  await expect(device).toHaveValue('1')
  await clean(p)
})

test('Preview preferences accept only the offered looks and text sizes', async ({ page: p }) => {
  await p.setViewportSize({ width: 1512, height: 1200 })
  await p.goto('/?layout=unknown&theme=unknown&text=unknown')
  const layout = p.getByLabel('Layout', { exact: true })
  const theme = p.getByLabel('Appearance', { exact: true })
  const text = p.getByLabel('Text size', { exact: true })
  await expect(layout).toHaveValue('auto')
  await expect(theme).toHaveValue('system')
  await expect(p.locator('main.lab')).toHaveClass(/\bsystem\b/)
  await layout.selectOption('phone')
  await expect(text).toHaveValue('standard')
  await theme.selectOption('dark')
  await text.selectOption('large')
  await theme.selectOption([])
  await text.selectOption([])
  await expect(theme).toHaveValue('dark')
  await expect(text).toHaveValue('large')
  await expect(p.locator('main.lab')).toHaveClass(/\bdark\b/)
  await clean(p)
})
