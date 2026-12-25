import { test, opfsTest, expect, btn, dialog, view, clean, start, openScenario } from './helpers'

test('A VIN added from Review records just the number. The chosen Pilot year and plate win over the decoded year', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 390, height: 844 })
  await openScenario(p, '/?scene=carAdded&fit=1')
  const v = view(p),
    m = dialog(v)
  await m.getByLabel('Plate', { exact: true }).fill('DEMO')
  await btn(m, 'Enter a VIN').click()
  await btn(m, 'Try an example').click()
  await expect(m).toContainText('2003 Honda')
  await btn(m, 'Use this').click()
  await expect(m.getByLabel('Plate', { exact: true })).toHaveValue('DEMO')
  await expect(m).toContainText('2019')
  await expect(m).not.toContainText('2003')
  await btn(m, 'Save').click()
  const item = v.locator('.entityPage')
  for (const value of ['The Pilot', '2019', 'DEMO', '1HGCM82633A004352'])
    await expect(item).toContainText(value)
  await clean(p)
})

test('The smallest phone keeps the label action visible and installation age still leads to filter questions', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 320, height: 568 })
  await openScenario(p, '/?scene=furnaceAge&text=largest&fit=1')
  const m = dialog(view(p))
  const chooser = p.waitForEvent('filechooser')
  await btn(m, 'Choose a photo of the label').click()
  const empty = await p.evaluate(() => document.createElement('canvas').toDataURL().split(',')[1])
  await (
    await chooser
  ).setFiles({ name: 'Empty.png', mimeType: 'image/png', buffer: Buffer.from(empty, 'base64') })
  await expect(m).toContainText('No words could be read', { timeout: 15000 })
  async function fits(name: string) {
    const action = btn(m, name)
    await expect(action).toBeInViewport({ ratio: 0.99 })
    const inset = await action.evaluate((el) => {
      const text = document.createRange()
      text.selectNodeContents(el)
      const label = text.getBoundingClientRect()
      const box = el.getBoundingClientRect()
      return Math.min(
        label.top - box.top,
        box.bottom - label.bottom,
        label.left - box.left,
        box.right - label.right,
      )
    })
    expect(inset).toBeGreaterThanOrEqual(2)
  }
  await fits('Not on the label')
  await btn(m, 'Not on the label').click()
  await fits('Use these')
  await btn(m, 'Use these').click()
  await expect(btn(m, '16 × 25 × 1')).toBeVisible()
  await btn(m, 'Next').click()
  await expect(btn(m, /Add the label/)).toBeVisible()
  await clean(p)
})

opfsTest(
  'After offline installation a fresh page can read a printed VIN without any network',
  async ({ page: p }) => {
    opfsTest.setTimeout(100000)
    await start(p, 'auto', 390, 844)
    await btn(view(p), 'Settings').click()
    await btn(view(p), /^About/).click()
    const section = view(p).getByRole('region', { name: 'Offline app' })
    await btn(section, 'Save app for offline use').click()
    await expect(section).toContainText('Ready to open offline', { timeout: 30000 })
    await p.context().setOffline(true)
    try {
      await openScenario(p, '/?scene=vin&fit=1')
      const m = dialog(view(p))
      const png = await p.evaluate(() => {
        const canvas = document.createElement('canvas')
        canvas.width = 1280
        canvas.height = 180
        const ctx = canvas.getContext('2d')!
        ctx.fillStyle = 'white'
        ctx.fillRect(0, 0, canvas.width, canvas.height)
        ctx.fillStyle = 'black'
        ctx.font = '80px monospace'
        ctx.fillText('1HGCM82633A004352', 40, 115)
        return canvas.toDataURL().split(',')[1]
      })
      const file = p.waitForEvent('filechooser')
      await btn(m, 'Choose a photo of the VIN').click()
      await (
        await file
      ).setFiles({ name: 'Example.png', mimeType: 'image/png', buffer: Buffer.from(png, 'base64') })
      await expect(m).toContainText('2003 Honda', { timeout: 16000 })
      await btn(m, 'Use this').click()
      await expect(btn(m, 'Accord')).toBeVisible()
      await clean(p)
    } finally {
      await p.context().setOffline(false)
    }
  },
)

test('Backing out of the VIN at Review restores the new-car scanner at the beginning', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 390, height: 844 })
  await openScenario(p, '/?scene=carAdded&fit=1')
  const m = dialog(view(p))
  await btn(m, 'Enter a VIN').click()
  await btn(m, 'Try an example').click()
  await expect(m).toContainText('Only the VIN will change')
  for (let i = 0; i < 5; i++) await btn(m, 'Back').click()
  await btn(m, 'Enter a VIN').click()
  await expect(m.getByLabel('VIN', { exact: true })).toHaveValue('')
  await btn(m, 'Try an example').click()
  await expect(m).not.toContainText('Only the VIN will change')
  await btn(m, 'Use this').click()
  await expect(btn(m, 'Accord')).toBeVisible()
  await expect(m).not.toContainText('Pilot · 2019')
  await clean(p)
})
