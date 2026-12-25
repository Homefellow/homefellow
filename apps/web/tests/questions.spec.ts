import { devices } from '@playwright/test'
import { test, expect, btn, start, view, clean, device, dialog, openScenario } from './helpers'

for (const [layout, width, height] of [
  ['phone', 320, 640],
  ['tablet', 834, 1194],
  ['tablet', 1194, 834],
  ['mac', 1440, 960],
] as const) {
  test(
    layout +
      ' ' +
      width +
      ' answers for just one child, refuses a conflicting address and undoes a provider link by itself',
    async ({ page: p }) => {
      await start(p, layout, width, height)
      const v = view(p),
        m = dialog(v),
        card = m.getByRole('region', { name: /dentist/ })
      const answer = card.getByLabel('Answer')
      const links = v.locator('.entityPage .pageLinks')
      const open = () => btn(v, 'More questions').click()
      await btn(v.locator('nav'), 'Household').click()
      await open()
      await btn(card, 'Nora').click()
      await btn(card, 'Eli').click()
      await expect(btn(card, 'Eli')).toHaveAttribute('aria-pressed', 'true')
      await expect(btn(card, 'Nora')).toHaveAttribute('aria-pressed', 'false')
      await answer.fill('Dr Rivera at Mint Street')
      await btn(card, 'Dr Rivera, at Mint Street?').click()
      await expect(m.getByRole('status')).toContainText('Dr Rivera is Eli’s dentist.')
      await expect(card).toHaveCount(0)
      await btn(m, 'Dr Rivera is Eli’s dentist. Open').click()
      await expect(v.locator('.entityPage')).toContainText('Mint Street')
      await expect(links).toContainText('Eli')
      await expect(links).not.toContainText('Nora')
      await btn(v.locator('.entityBar'), 'Back').click()
      await open()
      await expect(card).toContainText("Who's Nora's dentist?")
      await expect(btn(card, 'Eli')).toHaveCount(0)
      await answer.fill('Dr Rivera at North Street')
      await btn(card, 'Dr Rivera, at North Street?').click()
      await expect(card.getByRole('alert')).toContainText('Check the saved provider and address')
      await expect(answer).toHaveValue('Dr Rivera at North Street')
      await btn(card, 'Dr Rivera').click()
      await expect(m.getByRole('status')).toContainText('Dr Rivera is Nora’s dentist.')
      await expect(card).toHaveCount(0)
      await btn(m, 'Undo').click()
      await expect(card).toContainText("Who's Nora's dentist?")
      await btn(m, 'Done').click()
      if (layout !== 'mac') await btn(v, /^Family care /).click()
      await btn(v, /^Dr Rivera/).click()
      await expect(v.locator('.entityPage')).toContainText('Mint Street')
      await expect(v.locator('.entityPage')).not.toContainText('North Street')
      await expect(links).toContainText('Eli')
      await expect(links).not.toContainText('Nora')
      await clean(p)
    },
  )
}
test('Jo’s answer changes Sam’s open question. It keeps Sam’s draft and never adds a second link for Eli', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  const open = async () => {
    await btn(v.locator('nav'), 'Household').click()
    await btn(v, 'More questions').click()
  }
  const card = m.getByRole('region', { name: /doctor/ }),
    answer = card.getByLabel('Answer')
  await open()
  await answer.fill('South Clinic at River Road')
  await device(p, 1)
  await open()
  await btn(card, 'Nora').click()
  await answer.fill('North Clinic')
  await answer.press('Enter')
  await expect(m.getByRole('status')).toContainText('North Clinic is Eli’s doctor.')
  await device(p, 0)
  await expect(card).toContainText("Who's Nora's doctor?")
  await expect(answer).toHaveValue('South Clinic at River Road')
  await btn(card, 'South Clinic, at River Road?').click()
  await expect(m.getByRole('status')).toContainText('South Clinic is Nora’s doctor.')
  await btn(m, 'South Clinic is Nora’s doctor. Open').click()
  const links = v.locator('.entityPage .pageLinks')
  await expect(links).not.toContainText('Eli')
  await expect(links).toContainText('Nora')
  await device(p, 1)
  await btn(m, 'Done').click()
  await btn(v, /^Family care /).click()
  await btn(v, /^South Clinic/).click()
  await expect(links).not.toContainText('Eli')
  await expect(links).toContainText('Nora')
  await expect(v.locator('.entityPage')).toContainText('River Road')
  await clean(p)
})
test('Eli can answer on a personal tablet. Undo takes back the provider and address in one step. Kitchen cannot answer.', async ({
  page: p,
}) => {
  await start(p, 'tablet')
  const v = view(p),
    m = dialog(v)
  await device(p, 3)
  await btn(v.locator('nav'), 'Household').click()
  await btn(v, 'More questions').click()
  const internet = m.getByRole('region', { name: /internet/ })
  await internet.getByLabel('Answer').fill('River Fiber at River Street')
  await btn(internet, 'River Fiber, at River Street?').click()
  await expect(m.getByRole('status')).toContainText('River Fiber is the household’s internet.')
  await btn(m, 'Undo').click()
  await expect(internet).toBeVisible()
  await btn(m, 'Done').click()
  await btn(v, /^Utilities /).click()
  await expect(v).not.toContainText('River Fiber')
  await device(p, 2)
  await expect(btn(v, 'More questions')).toHaveCount(0)
  await expect(btn(v.locator('nav'), 'Household')).toHaveCount(0)
  await device(p, 0)
  await btn(v.locator('nav'), 'Household').click()
  await btn(v, 'More questions').click()
  await expect(internet).toBeVisible()
  await clean(p)
})

test.describe('Filing an answer', () => {
  test.use({ hasTouch: true, isMobile: true, userAgent: devices['Pixel 7'].userAgent })

  test('A quick second tap cannot file twice and the sentence opens the saved provider', async ({
    page: p,
  }, info) => {
    await p.setViewportSize({ width: 390, height: 844 })
    await openScenario(p, '/?scene=home&layout=phone&fit=1')
    const v = view(p),
      m = dialog(v)
    await btn(v, 'More questions').tap()
    const doctor = m.getByRole('region', { name: /doctor/ })
    await btn(doctor, 'Nora').tap()
    await doctor.getByLabel('Answer').fill('North Clinic at River Road')
    await btn(doctor, 'North Clinic, at River Road?').dblclick({ delay: 25 })
    const filed = m.locator('.question:has(.filed)')
    await expect(filed).toHaveAttribute('inert', '')
    await expect(filed.locator('.filed')).toHaveText('North Clinic, Eli’s doctor')
    await expect(filed).toHaveCSS('animation-duration', '0.6s')
    await expect(filed).toHaveCSS('animation-delay', '0.8s')
    await expect(filed.locator('.filed')).toBeInViewport()
    await expect(filed.locator('button').filter({ hasText: /^North Clinic$/ })).toHaveCount(0)
    await expect(m.getByRole('status')).toHaveCount(0)
    await v.screenshot({ path: info.outputPath('filed.png') })
    await expect(filed).toHaveCount(0)
    expect(await p.evaluate(() => getSelection()?.toString())).toBe('')
    const status = m.getByRole('status')
    await expect(btn(status, 'Undo')).toBeVisible()
    await v.screenshot({ path: info.outputPath('note.png') })
    await status.getByText('North Clinic is Eli’s doctor.', { exact: true }).tap()
    const page = v.locator('.entityPage')
    await expect(page).toContainText('River Road')
    await expect(page.locator('.pageLinks')).toContainText('Eli')
    await expect(page.locator('.pageLinks')).not.toContainText('Nora')
    await btn(v.locator('.entityBar'), 'Back').tap()
    await btn(v, /^Family care/).tap()
    await expect(btn(v, /^North Clinic/)).toHaveCount(1)
    await clean(p)
  })

  test('Closing More questions mid-confirmation keeps Undo and cancels the outgoing card', async ({
    page: p,
  }) => {
    await p.setViewportSize({ width: 412, height: 827 })
    await openScenario(p, '/?scene=home&layout=phone&fit=1')
    const v = view(p),
      m = dialog(v)
    await btn(v, 'More questions').tap()
    const dentist = m.getByRole('region', { name: /dentist/ })
    await dentist.getByLabel('Answer').fill('Mint Street')
    await btn(dentist, 'Add Mint Street').tap()
    await expect(m.locator('.filed')).toContainText('Mint Street, Eli and Nora’s dentist')
    await btn(m, 'Done').tap()
    await expect(m).toHaveCount(0)
    await btn(v, 'Undo').tap()
    await btn(v, 'More questions').tap()
    await expect(dentist).toBeVisible()
    await expect(dentist).not.toContainText('Mint Street')
    await expect(m.locator('.filed')).toHaveCount(0)
    await expect(m.getByRole('status')).toHaveCount(0)
    await clean(p)
  })

  test('Reduced motion skips the lift and Undo leaves no extra provider or link at largest text', async ({
    page: p,
  }, info) => {
    await p.emulateMedia({ reducedMotion: 'reduce' })
    await p.setViewportSize({ width: 360, height: 720 })
    await openScenario(p, '/?scene=home&layout=phone&fit=1&text=largest&theme=dark')
    const v = view(p),
      m = dialog(v),
      internet = m.getByRole('region', { name: /internet/ })
    await btn(v, 'More questions').tap()
    await internet.getByLabel('Answer').fill('River Fiber')
    await btn(internet, 'Add River Fiber').dblclick({ delay: 35 })
    await expect(m.getByRole('status')).toContainText('River Fiber is the household’s internet.')
    await expect(m.locator('.question[data-answered]')).toHaveCount(0)
    await expect(internet).toHaveCount(0)
    const undo = btn(m, 'Undo')
    await undo.scrollIntoViewIfNeeded()
    await expect(undo).toBeInViewport()
    await v.screenshot({ path: info.outputPath('large.png') })
    await clean(p)
    await undo.tap()
    await expect(internet).toBeVisible()
    await expect(btn(internet, 'River Fiber')).toHaveCount(0)
    await btn(m, 'Done').tap()
    await btn(v, /^Utilities /).tap()
    await expect(v).not.toContainText('River Fiber')
    await clean(p)
  })
})
