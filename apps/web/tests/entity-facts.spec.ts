import { devices } from '@playwright/test'
import { test, expect, btn, view, clean, dialog, openScenario, start, scene, device } from './helpers'

test('Mac details show the person, date and current source for a typed field and a custom one', async ({
  page: p,
}) => {
  await start(p, 'mac')
  await scene(p, 'biscuit')
  const v = view(p),
    m = dialog(v),
    facts = v.locator('.pageDetails'),
    chip = btn(facts, /^Microchip/)
  await chip.click({ button: 'right' })
  await btn(m, 'Who set this?').click()
  await expect(m).toHaveCount(0)
  await expect(chip).toContainText('Set by Sam on December 14')
  await device(p, 1)
  await scene(p, 'biscuit')
  await chip.press('Shift+F10')
  await btn(m, 'Change').click()
  await m.getByLabel('Microchip', { exact: true }).fill('985001234567900')
  await btn(m, 'Save').click()
  await device(p, 0)
  await expect(chip).toContainText('985001234567900')
  await expect(chip).toContainText('Set by Jo on December 14')
  await btn(v, 'Add a detail').click()
  await btn(m, 'Something else').click()
  await m.getByLabel('Detail name').fill('Leash')
  await m.getByLabel('Value').fill('Red')
  await btn(m, 'Save').click()
  const added = btn(facts, /^Leash/)
  await added.press('Shift+F10')
  await btn(m, 'Who set this?').click()
  await expect(added).toContainText('Set by Sam on December 14')
  await expect(chip).not.toContainText('Set by')
  await clean(p)
})

test('An open Mac menu retires its actions when someone else updates the field', async ({ page: p }) => {
  await start(p, 'mac', 1980, 1000)
  await btn(p, 'Side by side').click()
  await p.getByLabel('Second device').selectOption('1')
  const sam = view(p),
    jo = p.locator('.pane[data-device="1"]'),
    old = dialog(sam),
    chip = btn(sam.locator('.pageDetails'), /^Microchip/)
  for (const v of [sam, jo]) {
    await btn(v.locator('nav'), 'Household').click()
    await btn(v.locator('.cast'), 'Biscuit').click()
  }
  await chip.press('Shift+F10')
  await expect(btn(old, 'Copy')).toBeVisible()
  await btn(jo.locator('.pageDetails'), /^Microchip/).click()
  await dialog(jo).getByLabel('Microchip', { exact: true }).fill('985001234567901')
  await btn(dialog(jo), 'Save').click()
  await expect(old).toContainText('This record changed')
  await expect(btn(old, 'Copy')).toHaveCount(0)
  await expect(btn(old, 'Change')).toHaveCount(0)
  await btn(old, 'Done').click()
  await expect(chip).toContainText('985001234567901')
  await chip.press('Shift+F10')
  await btn(old, 'Who set this?').click()
  await expect(chip).toContainText('Set by Jo')
  await clean(p)
})

test('Mac Copy uses only the displayed value, with a selectable fallback when clipboard access is denied', async ({
  page: p,
}) => {
  await p.addInitScript(() => {
    Object.defineProperty(navigator, 'clipboard', {
      value: {
        writeText: async (value: string) => {
          if (document.body.dataset.copied) throw new DOMException('Refused', 'NotAllowedError')
          document.body.dataset.copied = value
        },
      },
    })
  })
  await openScenario(p, '/?scene=biscuit&layout=mac&fit=1')
  const v = view(p),
    m = dialog(v),
    facts = v.locator('.pageDetails')
  await btn(facts, /^Breed/).press('Shift+F10')
  await btn(m, 'Copy').click()
  await expect(p.locator('body')).toHaveAttribute('data-copied', 'Cocker spaniel')
  await expect(m).toHaveCount(0)
  await btn(facts, /^Born/).click({ button: 'right' })
  await btn(m, 'Copy').click()
  const selection = m.getByRole('textbox')
  await expect(selection).toHaveValue('June 2022')
  await expect(selection).toHaveAttribute('readonly', '')
  expect(
    await selection.evaluate((text: HTMLTextAreaElement) =>
      text.value.substring(text.selectionStart, text.selectionEnd),
    ),
  ).toBe('June 2022')
  await btn(m, 'Done').click()
  await expect(m).toHaveCount(0)
  await clean(p)
})

test('Mac contact and protected policy actions keep the number out of the menu, attribution and clipboard', async ({
  page: p,
}) => {
  await openScenario(p, '/?scene=policy&layout=mac&fit=1')
  const v = view(p),
    m = dialog(v),
    account = btn(v.locator('.factGrid'), /^Policy or member number/)
  await account.click({ button: 'right' })
  await expect(btn(m, 'Copy')).toHaveCount(0)
  await expect(m).not.toContainText('RIV-')
  await btn(m, 'Who set this?').click()
  await expect(account).toContainText('Set by')
  await expect(v).not.toContainText('RIV-')
  await account.press('Shift+F10')
  await btn(m, 'Change').click()
  await expect(m).not.toContainText('RIV-')
  await expect(m.getByLabel('Policy or member number', { exact: true })).toHaveCount(0)
  await expect(m).toContainText('••••4471')
  await expect(btn(m, 'Save')).toBeDisabled()
  await btn(m, 'Cancel').click()
  const claims = btn(v, /^Claims number/)
  await claims.press('Shift+F10')
  await expect(btn(m, 'Copy')).toBeVisible()
  await btn(m, 'Who set this?').click()
  await expect(claims).toContainText('Set by')
  await expect(account).not.toContainText('Set by')
  await expect(v).not.toContainText('RIV-')
  await clean(p)
})

for (const layout of ['phone', 'tablet']) {
  test(
    layout + ' offers one car detail at a time after the year, and respects Cancel and Undo',
    async ({ page: p }) => {
      await openScenario(p, '/?scene=honda&layout=' + layout)
      const v = view(p),
        m = dialog(v),
        details = v.locator('.pageDetails'),
        grid = details.locator('.factGrid'),
        prompt = details.locator('.nextDetail')
      const reg = btn(grid, /^Registration renews/)
      await expect(prompt).toHaveText('Powertrain')
      await reg.click()
      await btn(m, 'Remove').click()
      await expect(prompt).toHaveText('Registration month')
      await prompt.click()
      await m.getByLabel('Registration renews month').selectOption('02')
      await m.getByLabel('Registration renews year').selectOption('2028')
      await btn(m, 'Cancel').click()
      await expect(reg).toHaveCount(0)
      await prompt.click()
      await m.getByLabel('Registration renews month').selectOption('02')
      await m.getByLabel('Registration renews year').selectOption('2028')
      await btn(m, 'Save').click()
      await expect(reg).toContainText('February 2028')
      await expect(prompt).toHaveText('Powertrain')
      await prompt.click()
      await m.getByLabel('Powertrain', { exact: true }).selectOption('electric')
      await btn(m, 'Save').click()
      await expect(prompt).toHaveCount(0)
      await expect(grid).toContainText('Electric')
      await btn(v, 'Undo').click()
      await expect(prompt).toHaveText('Powertrain')
      await expect(reg).toContainText('February 2028')
      await expect(btn(grid, /^Model/)).toContainText('CR-V')
      await expect(btn(grid, /^Year/)).toContainText('2019')
      await clean(p)
    },
  )
}

test.describe('Android page cards', () => {
  test.use({ userAgent: devices['Pixel 7'].userAgent, hasTouch: true, isMobile: true })
  test('Protected account shortcuts lead to a reveal decision without exposing the number', async ({
    page: p,
  }) => {
    await p.setViewportSize({ width: 390, height: 844 })
    await openScenario(p, '/?scene=policy&fit=1')
    const v = view(p),
      m = dialog(v)
    const account = btn(v.locator('.factGrid'), /^Policy or member number/)
    await account.press('Shift+F10')
    await expect(btn(m, 'Copy')).toHaveCount(0)
    await expect(btn(m, 'Who set this?')).toHaveCount(0)
    await btn(m, 'Change').tap()
    await expect(v).not.toContainText('RIV-')
    await expect(m.getByLabel('Policy or member number', { exact: true })).toHaveCount(0)
    await expect(m).toContainText('••••4471')
    await expect(btn(m, 'Save')).toBeDisabled()
    await btn(m, 'Cancel').tap()
    await expect(account).toBeFocused()
    await clean(p)
  })
  test('The group headings and Add a detail stay together when moving from the phone grid to the side pane', async ({
    page: p,
  }) => {
    await p.setViewportSize({ width: 390, height: 844 })
    await openScenario(p, '/?scene=biscuit&fit=1')
    const v = view(p),
      card = v.locator('.pageDetails .card'),
      m = dialog(v)
    await expect(card).toHaveCount(1)
    await expect(card).toContainText('Breed')
    await expect(card).toContainText('Care & records')
    await expect(card).toContainText('Microchip')
    expect(
      await btn(card, /^Microchip/).evaluate((el) => el.clientWidth / el.parentElement!.clientWidth),
    ).toBeGreaterThan(0.98)
    await btn(card, 'Add a detail').tap()
    await btn(m, 'Something else').tap()
    await m.getByLabel('Detail name').fill('Grooming instructions')
    await m.getByLabel('Value').fill('Please ask Sam about the trim')
    await btn(m, 'Save').tap()
    const detail = btn(card, /^Grooming instructions/)
    await expect(detail).toContainText('Please ask Sam about the trim')
    expect(
      await detail.evaluate((el) => el.clientWidth / el.parentElement!.clientWidth),
    ).toBeGreaterThan(0.98)
    await p.setViewportSize({ width: 1194, height: 834 })
    await expect(detail).toHaveCSS('display', 'grid')
    await detail.tap()
    await expect(m.getByLabel('Grooming instructions', { exact: true })).toHaveValue(
      'Please ask Sam about the trim',
    )
    await btn(m, 'Cancel').tap()
    await clean(p)
  })
})
