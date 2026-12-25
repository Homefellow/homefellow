import type { Locator } from '@playwright/test'
import { test, expect, btn, view, device, dialog, clean, start, openScenario } from './helpers'

async function match(v: Locator) {
  await btn(v, 'Show this device’s code').click()
  await scan(v)
}

async function scan(v: Locator) {
  await expect(v.getByRole('img', { name: 'Local pairing code' })).toBeVisible()
  await btn(v, 'Scan with the other device').click()
  const numbers = v.locator('.numbers strong')
  await expect(numbers).toHaveCount(2)
  await expect(numbers.first()).toHaveText(/^\d{3} \d{3}$/)
  await expect(numbers.last()).toHaveText((await numbers.first().innerText()).trim())
}

test('Compare a phone with a child’s new tablet, cancel a mismatch and keep its role across reload', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v),
    devices = p.getByLabel('Device', { exact: true }).locator('option')
  await btn(v, 'Settings').click()
  await btn(v, 'Devices').click()
  await btn(m, /^Add a device side by side/).click()
  await btn(p, 'Pause sync').click()
  await expect(btn(m, 'Show this device’s code')).toBeDisabled()
  await btn(p, 'Resume sync').click()
  await m.getByLabel('New device type').selectOption('tablet')
  await match(m)
  await expect(btn(m, 'Add')).toBeDisabled()
  await btn(m, 'They don’t match').click()
  await expect(m.getByRole('alert')).toContainText('Nothing was added')
  await expect(devices).toHaveCount(4)
  await match(m)
  await btn(m, 'Nora').click()
  await m.getByLabel('Device name').fill('Homework tablet')
  await btn(m, 'Add').click()
  await btn(m, 'Open this device').click()
  await expect(v.getByText('Dentist').first()).toBeVisible()
  await btn(v, 'Settings').click()
  await expect(v).toContainText('Nora · This device')
  await expect(btn(v, 'Invite someone')).toHaveCount(0)
  await btn(v, 'Devices').click()
  await expect(btn(m, /^Homework tablet/)).toContainText('This device')
  await expect(btn(m, /^Add a device side by side/)).toHaveCount(0)
  await p.reload()
  await device(p, 4)
  await expect(v.getByText('Dentist').first()).toBeVisible()
  await expect(devices).toHaveCount(5)
  await clean(p)
})

test('Paste a computer code, check expiration at approval, then set up a phone of mine without a second identity', async ({
  page: p,
}) => {
  await start(p, 'mac')
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Settings').click()
  await btn(v, 'Devices').click()
  await btn(v, /^Add a device side by side/).click()
  await m.getByLabel('New device type').selectOption('computer')
  await btn(m, 'Show this device’s code').click()
  await btn(m, 'Paste a code').click()
  const field = m.getByLabel('Paste local pairing code')
  await field.fill('Example')
  await btn(m, 'Check code').click()
  await expect(m.getByRole('alert')).toContainText('isn’t this device’s')
  await field.fill(await m.getByLabel('Local pairing code text').inputValue())
  await btn(m, 'Check code').click()
  await btn(m, 'Jo').click()
  await p.clock.setFixedTime(new Date('2026-12-14T19:09:00Z'))
  await btn(m, 'Add').click()
  await expect(m.getByRole('alert')).toContainText('pairing has ended')
  await btn(m, 'Cancel').click()
  await btn(v, 'Set up a new phone of mine').click()
  await btn(m, 'Set up side by side').click()
  await match(m)
  await expect(btn(m, 'Jo')).toHaveCount(0)
  await expect(m).toContainText('Sam will use this as a grown-up')
  await m.getByLabel('Device name').fill('Sam’s replacement')
  await btn(m, 'Add').click()
  await btn(m, 'Open this device').click()
  await btn(v.locator('nav'), 'Settings').click()
  await btn(v, 'Devices').click()
  await expect(btn(v, /^Sam’s replacement/)).toContainText('This device')
  await expect(p.getByLabel('Device', { exact: true }).locator('option')).toHaveCount(5)
  await clean(p)
})

test('The invitation for a child restricts the picker to children living here', async ({ page: p }) => {
  await start(p, 'tablet', 1120, 904)
  const v = view(p)
  await btn(v.locator('nav'), 'Settings').click()
  await btn(v, 'Invite someone').click()
  await btn(v, /^A child’s phone/).click()
  await btn(v, 'They’re here with me').click()
  const near = v.locator('.nearby')
  await match(near)
  await expect(btn(near, 'Jo')).toHaveCount(0)
  await expect(btn(near, 'The household’s, shared')).toHaveCount(0)
  await btn(near, 'Eli').click()
  await btn(near, 'Add').click()
  await btn(v, 'Open this device').click()
  await btn(v.locator('nav'), 'Settings').click()
  await expect(v).toContainText('Eli · This device')
  await clean(p)
})

test('A nearby code copies only on request. A failed scan can switch to a child-only link and retire that code', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  await btn(v, 'Settings').click()
  await btn(v, 'Invite someone').click()
  await btn(m, /^A child’s phone/).click()
  await btn(m, 'They’re here with me').click()
  await btn(m, 'Show this device’s code').click()
  await btn(m, 'Paste a code').click()
  const writes: string[] = []
  await p.exposeFunction('testCopy', (value: string) => writes.push(value))
  await p.evaluate(() =>
    Object.defineProperty(navigator, 'clipboard', {
      value: { writeText: Reflect.get(window, 'testCopy') },
    }),
  )
  const code = await m.getByLabel('Local pairing code text').inputValue()
  expect(code).toMatch(/^HF-NEAR-DEMO-1:[a-f0-9]{32}$/)
  await btn(m, 'Copy the code').click()
  await expect(m.getByRole('status')).toHaveText('Copied')
  expect(writes).toEqual([code])
  const check = async (value: string) => {
    await m.getByLabel('Paste local pairing code').fill(value)
    await btn(m, 'Check code').click()
    await expect(m.getByRole('alert')).toContainText('isn’t this device’s')
  }
  await check('Example')
  await btn(m, 'Send a link instead').click()
  await expect(m).toContainText('A child’s invitation')
  const link = await m.getByLabel('Local invite link').inputValue()
  expect(link).not.toContain(code.slice(-32))
  await btn(m, 'Close link').click()
  await btn(m, 'They’re here with me').click()
  await btn(m, 'Show this device’s code').click()
  await btn(m, 'Paste a code').click()
  await check(code)
  await btn(m, 'Cancel').click()
  expect(writes).toEqual([code])
  await expect(p.getByLabel('Device', { exact: true }).locator('option')).toHaveCount(4)
  await p.goto(link)
  await expect(v).toContainText('A child’s invitation')
  await btn(v, 'Join this device').click()
  await expect(btn(v, 'Jo')).toHaveCount(0)
  await btn(v, 'Eli').click()
  await btn(v.locator('nav'), 'Settings').click()
  await expect(v).toContainText('Eli · This device')
  await expect(btn(v, 'Invite someone')).toHaveCount(0)
  await clean(p)
})

test('When copying is denied, the selected pairing text still works and an own-device transfer stays local', async ({
  page: p,
}) => {
  await start(p, 'mac')
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Settings').click()
  await btn(v, 'Devices').click()
  await btn(v, 'Set up a new phone of mine').click()
  await btn(m, 'Set up side by side').click()
  await btn(m, 'Show this device’s code').click()
  await btn(m, 'Paste a code').click()
  await p.evaluate(() =>
    Object.defineProperty(navigator, 'clipboard', {
      value: {
        writeText: async () => {
          throw new DOMException('Not allowed', 'NotAllowedError')
        },
      },
    }),
  )
  await btn(m, 'Copy the code').click()
  const field = m.getByLabel('Local pairing code text')
  await expect(field).toBeFocused()
  const code = await field.inputValue()
  expect(
    await field.evaluate((el: HTMLTextAreaElement) =>
      el.value.slice(el.selectionStart, el.selectionEnd),
    ),
  ).toBe(code)
  await expect(m.getByRole('status')).toContainText('Select Copy')
  await expect(btn(m, 'Send a link instead')).toHaveCount(0)
  await m.getByLabel('Paste local pairing code').fill(code)
  await btn(m, 'Check code').click()
  await expect(m).toContainText('Sam will use this as a grown-up')
  await expect(field).toHaveCount(0)
  await expect(btn(m, 'Copy the code')).toHaveCount(0)
  await btn(m, 'They don’t match').click()
  await expect(p.getByLabel('Device', { exact: true }).locator('option')).toHaveCount(4)
  await btn(m, 'Cancel').click()
  await clean(p)
})

test('Largest type shows the entire local code and link through rotation and covers the pairing sheet while away', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 320, height: 568 })
  await openScenario(p, '/?layout=phone&scene=pair&fit=1&text=largest')
  const v = view(p)
  await btn(v, 'They’re here with me').click()
  await btn(v, 'Show this device’s code').click()
  await btn(v, 'Paste a code').click()
  const code = v.getByLabel('Local pairing code text')
  const check = async (input: Locator) => {
    await input.scrollIntoViewIfNeeded()
    await expect
      .poll(() =>
        input.evaluate((el) =>
          Math.max(el.scrollWidth - el.clientWidth, el.scrollHeight - el.clientHeight),
        ),
      )
      .toBeLessThanOrEqual(2)
    await clean(p)
  }
  await check(code)
  const text = await code.inputValue()
  await p.setViewportSize({ width: 568, height: 320 })
  await check(code)
  const away = (hidden: boolean) =>
    p.evaluate((value) => {
      Object.defineProperty(document, 'hidden', { configurable: true, value })
      document.dispatchEvent(new Event('visibilitychange'))
    }, hidden)
  await away(true)
  await expect(code).toBeHidden()
  await expect(v.getByRole('img', { name: 'Local pairing code' })).toBeHidden()
  await away(false)
  await expect(code).toHaveValue(text)
  await btn(v, 'Send a link instead').click()
  await expect(v).toContainText('A grown-up’s invitation')
  await check(v.getByLabel('Local invite link'))
  await p.setViewportSize({ width: 320, height: 568 })
  await check(v.getByLabel('Local invite link'))
})

test('The receiving screen joins through Welcome, sees its guide and cannot see personal destinations', async ({
  page: p,
}) => {
  await start(p, 'tablet', 1024, 1150, true)
  const v = view(p)
  await btn(v, 'Make this a family screen').click()
  await expect(v.getByRole('img', { name: 'Local pairing code' })).toBeVisible({ timeout: 15000 })
  await expect(v).toContainText('Add a device side by side')
  await expect(v).toContainText('Settings')
  await scan(v)
  await expect(btn(v, 'Sam')).toHaveCount(0)
  await v.getByLabel('Screen name').fill('Breakfast nook')
  await btn(v, 'Add').click()
  await expect(v).toContainText('Breakfast nook joined.')
  await btn(v, 'Go to Today').click()
  await expect(dialog(v)).toHaveAccessibleName('Keep it on this screen')
  await btn(dialog(v), 'Done').click()
  await expect(btn(v, 'Ask')).toHaveCount(0)
  await expect(btn(v, 'Household')).toHaveCount(0)
  await expect(v.getByText('Dentist').first()).toBeVisible()
  await device(p, 0)
  await btn(v.locator('nav'), 'Settings').click()
  await btn(v, 'Devices').click()
  await expect(btn(v, /^Breakfast nook/)).toBeVisible()
  await clean(p)
})

test('A waiting Family Screen can return to personal setup, reject a stale code and retry without adding a person', async ({
  page: p,
}) => {
  await start(p, 'tablet', 834, 1194, true)
  const v = view(p)
  const title = v.getByLabel('Household name')
  const show = btn(v, 'Can’t scan? Show as text')
  const text = v.getByLabel('Local pairing code text')
  const enter = v.getByLabel('Paste local pairing code')
  const begin = async () => {
    await btn(v, 'Make this a family screen').click()
    await expect(show).toBeVisible({ timeout: 15000 })
    await show.press('Enter')
    await expect(text).toHaveValue(/^HF-NEAR-DEMO-1:[a-f0-9]{32}$/)
    return text.inputValue()
  }
  await title.fill('A local draft')
  const old = await begin()
  await btn(v, 'Set up for myself instead').press('Enter')
  await expect(title).toHaveValue('A local draft')
  await expect(text).toHaveCount(0)
  const next = await begin()
  expect(old).not.toBe(next)
  await p.setViewportSize({ width: 1194, height: 834 })
  await expect(text).toHaveValue(next)
  await enter.fill(old)
  await btn(v, 'Check code').click()
  await expect(v.getByRole('alert')).toContainText('isn’t this device’s')
  await expect(btn(v, 'Add')).toHaveCount(0)
  await enter.fill(next)
  await btn(v, 'Check code').click()
  await expect(btn(v, 'Sam')).toHaveCount(0)
  await expect(v).toContainText('Personal Ask stays off')
  await v.getByLabel('Screen name').fill('Library')
  await btn(v, 'They don’t match').click()
  await expect(v.getByRole('alert')).toContainText('Nothing was added')
  await btn(v, 'Try again').click()
  await scan(v)
  await expect(v.getByLabel('Screen name')).toHaveValue('Library')
  await p.clock.setFixedTime(new Date('2026-12-14T19:09:00Z'))
  await btn(v, 'Add').click()
  await expect(v.getByRole('alert')).toContainText('pairing has ended')
  await btn(v, 'Try again').click()
  await p.clock.setFixedTime(new Date('2026-12-14T19:20:00Z'))
  await btn(v, 'Scan with the other device').click()
  await expect(v.getByRole('alert')).toContainText('pairing has ended')
  await btn(v, 'Try again').click()
  await scan(v)
  await btn(v, 'Add').click()
  await expect(v).toContainText('Library joined.')
  await btn(v, 'Go to Today').click()
  await btn(dialog(v), 'Done').click()
  await expect(p.getByLabel('Device', { exact: true }).locator('option')).toHaveCount(5)
  await expect(btn(v, 'Ask')).toHaveCount(0)
  await clean(p)
})

test.describe('Shared setup by touch', () => {
  test.use({ hasTouch: true, isMobile: true })
  test('The Family Screen code stays usable in a narrow split and after rotation at largest type', async ({
    page: p,
  }) => {
    await p.setViewportSize({ width: 320, height: 568 })
    await openScenario(p, '/?layout=tablet&scene=joinFrame&fit=1&text=largest')
    const v = view(p)
    const reveal = btn(v, 'Can’t scan? Show as text')
    await expect(reveal).toBeVisible({ timeout: 15000 })
    await p.evaluate(() => document.fonts.ready)
    const brand = v.getByRole('heading', { name: 'Homefellow' })
    expect(
      await brand.evaluate((el) => {
        const range = document.createRange()
        range.selectNodeContents(el)
        return range.getClientRects().length
      }),
    ).toBe(1)
    await reveal.tap()
    const field = v.getByLabel('Local pairing code text')
    const code = await field.inputValue()
    await p.setViewportSize({ width: 1024, height: 768 })
    await expect(field).toHaveValue(code)
    await btn(v, 'Scan with the other device').tap()
    await expect(v.locator('.numbers strong')).toHaveCount(2)
    await p.setViewportSize({ width: 768, height: 1024 })
    await btn(v, 'They don’t match').tap()
    await btn(v, 'Try again').tap()
    await reveal.tap()
    await expect(field).not.toHaveValue(code)
    await btn(v, 'Set up for myself instead').tap()
    await expect(v.getByLabel('Household name')).toBeVisible()
    await clean(p)
  })
})
