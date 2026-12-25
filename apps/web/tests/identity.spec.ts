import type { Page } from '@playwright/test'
import { test, expect, view, btn, start, dialog, clean, scene } from './helpers'

async function firstWeek(p: Page, layout: string) {
  await start(p, layout, 1490, 1036, true)
  const v = view(p)
  await v.getByLabel('Household name').fill('The Riveras')
  await btn(v, 'Start a household').click()
  if (layout !== 'mac') await btn(v, 'You').click()
  await v.getByLabel('Your name').fill('Sam')
  await btn(v, 'Add').click()
  await btn(v, "It's just me").click()
  await btn(v, 'Not now').click()
  return v
}

test.describe('Starting in a Monday-first locale', () => {
  test.use({ locale: 'en-GB', timezoneId: 'Europe/London' })
  test('Only the personal tablet can leave its Family Screen. The preview layout does not grant access', async ({
    page: p,
  }) => {
    const v = await firstWeek(p, 'tablet')
    const layout = p.getByLabel('Layout', { exact: true })
    await expect(btn(v, 'Sam’s phone')).toBeVisible()
    await btn(v, 'Go to Today').click()
    await layout.selectOption('phone')
    await btn(v, 'Settings').click()
    await expect(v.getByLabel('First day of the week')).toHaveValue('monday')
    await btn(v, 'Devices').click()
    await btn(v, /^Sam’s tablet/).click()
    await v.getByRole('switch', { name: 'Family Screen' }).click()
    await expect(layout).toHaveValue('frame')
    await expect(btn(v, 'Back to the app')).toBeVisible()
    await expect(btn(v, 'Ask')).toHaveCount(0)
    await layout.selectOption('mac')
    await expect(p.getByRole('alert')).toContainText('Back to the app')
    await btn(p, 'Dismiss').click()
    await expect(btn(v, 'Household')).toHaveCount(0)
    await p.reload()
    await expect(btn(v, 'Back to the app')).toBeVisible()
    await btn(v, 'Back to the app').click()
    await expect(layout).toHaveValue('auto')
    await scene(p, 'devices')
    await expect(btn(v, /^Sam’s tablet/)).toBeVisible()
    await clean(p)
  })
})

test('A computer stays a computer through resize. A second invitation may select a computer', async ({
  page: p,
}) => {
  const v = await firstWeek(p, 'mac'),
    m = dialog(v)
  await expect(btn(v, 'Sam’s tablet')).toBeVisible()
  await btn(v, 'Enter your home').click()
  await p.reload()
  await p.getByLabel('Layout', { exact: true }).selectOption('phone')
  await btn(v, 'Settings').click()
  await expect(v.getByLabel('First day of the week')).toHaveValue('sunday')
  await btn(v, 'Devices').click()
  await btn(v, /^Sam’s computer/).click()
  await expect(m.getByRole('switch', { name: 'Family Screen' })).toHaveCount(0)
  await btn(m, 'Close').last().click()
  await scene(p, 'pair')
  await btn(m, 'Sam').click()
  await m.getByLabel('Device type').selectOption('computer')
  await m.getByLabel('Device name').fill('Sam’s laptop')
  await btn(m, 'Join local device').click()
  await btn(m, 'Open this device').click()
  await scene(p, 'devices')
  await expect(btn(v, /^Sam’s laptop/)).toContainText('This device')
  await expect(btn(v, /^Sam’s computer/)).toBeVisible()
  await clean(p)
})

test('The first invited device can appear beside the original Mac as soon as it joins', async ({
  page: p,
}) => {
  const v = await firstWeek(p, 'mac')
  await btn(v, 'Enter your home').click()
  await expect(btn(p, 'Side by side')).toHaveCount(0)
  await btn(v.locator('nav'), 'Settings').click()
  await btn(v, 'Invite someone').click()
  const detail = v.locator('.settingsDetail')
  await btn(detail, 'Sam').click()
  await detail.getByLabel('Device type').selectOption('phone')
  await detail.getByLabel('Device name').fill('Travel phone')
  await btn(detail, 'Join local device').click()
  await expect(btn(detail, 'Open this device')).toBeVisible()
  await btn(p, 'Side by side').click()
  await expect(p.locator('.pane:visible')).toHaveCount(2)
  await expect(p.getByLabel('Device', { exact: true })).toHaveValue('0')
  await expect(p.getByLabel('Second device')).toHaveValue('1')
  const phone = p.locator('.pane[data-device="1"]')
  await btn(phone.locator('nav'), 'Household').click()
  await expect(phone.locator('.home .cast')).toContainText('Sam')
  await expect(btn(detail, 'Open this device')).toBeVisible()
  await clean(p)
})
