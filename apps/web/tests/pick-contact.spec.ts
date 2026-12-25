import type { Page } from '@playwright/test'
import { test, expect, btn, start, view, dialog, clean, device, openScenario } from './helpers'

// The test profile has no address book. Stand in for a browser that
// exposes the single-contact picker, including a restricted property set.
type Result = 'one' | 'denied' | 'cancel' | 'empty' | 'two' | 'late' | 'company' | 'unnamed'
async function contacts(
  p: Page,
  results: Result[],
  properties = ['name', 'email', 'tel', 'address', 'icon'],
) {
  await p.addInitScript(
    ({ results, properties }) => {
      const calls: { names: string[]; multiple: boolean }[] = []
      Object.assign(window, { contactCalls: calls })
      const first = {
        name: ['Rivera Plumbing', 'Another name'],
        email: ['office@rivera.example', 'elsewhere@example.test'],
        tel: ['(312) 555-0161', '(312) 555-0111'],
        address: [
          {
            addressLine: ['62 Linden Road', 'Unit 9'],
            city: 'Brookfield',
            region: 'IL',
            postalCode: '60513',
            country: 'US',
            organization: 'Alder Plumbing',
          },
          { addressLine: ['Omitted'] },
        ],
        icon: ['discard'],
        extra: 'unselected',
        account: 'NO-ACCOUNT',
      }
      Object.defineProperty(navigator, 'contacts', {
        configurable: true,
        value: {
          getProperties: async () => properties,
          select: async (names: string[], options: { multiple: boolean }) => {
            calls.push({ names, multiple: options.multiple })
            switch (results.shift()) {
              case 'late':
                await new Promise<void>((resolve) =>
                  window.addEventListener('contact-end', () => resolve(), { once: true }),
                )
                return [first]
              case 'denied':
                throw new DOMException('No permission', 'NotAllowedError')
              case 'cancel':
                throw new DOMException('Cancelled', 'AbortError')
              case 'empty':
                return []
              case 'two':
                return [first, first]
              case 'company':
                return [{ ...first, name: [] }]
              case 'unnamed':
                return [{ tel: ['(312) 555-0133'] }]
              default:
                return [first]
            }
          },
        },
      })
    },
    { results, properties },
  )
}
const calls = (p: Page) =>
  p.evaluate(() => (window as unknown as { contactCalls: unknown[] }).contactCalls)
async function openPicker(p: Page, layout = 'phone') {
  await start(p, layout, 1430, 982)
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Household').click()
  await btn(v.locator('.home .pageHeader'), 'Add').click()
  await btn(m, /^Someone who helps/).click()
  await btn(m, 'Plumber').click()
  await btn(m, /^Choose from Contacts/).click()
  await expect(btn(m, /^Riverbank Plumber/)).toBeVisible()
  return { v, m, pick: btn(m, 'Choose a contact on this device'), use: btn(m, 'Use this contact') }
}
test('One selected contact can be reviewed and edited before sharing a provider with Jo', async ({
  page: p,
}) => {
  await contacts(p, ['one'])
  const { v, m, pick, use } = await openPicker(p)
  await expect(pick).toBeVisible()
  expect(await calls(p)).toEqual([])
  await pick.click()
  await expect(use).toBeVisible()
  const [request] = (await calls(p)) as { names: string[]; multiple: boolean }[]
  expect(request.multiple).toBe(false)
  expect(request.names.sort()).toEqual(['address', 'email', 'name', 'tel'])
  await expect(m).toContainText('Rivera Plumbing')
  await expect(m).toContainText('office@rivera.example')
  await expect(m).toContainText('62 Linden Road, Unit 9, Brookfield, IL 60513, US')
  await expect(m).not.toContainText(/Another name|elsewhere|Omitted|NO-ACCOUNT|0111/)
  await use.click()
  await expect(btn(m, 'The whole household')).toHaveAttribute('aria-pressed', 'false')
  await btn(m, 'The whole household').click()
  await btn(m, 'Next').click()
  const field = (name: string) => m.getByLabel(name, { exact: true })
  await expect(field('Phone')).toHaveValue('(312) 555-0161')
  await expect(field('Website')).toHaveValue('')
  await expect(m.getByRole('heading', { name: 'Account number' })).toBeVisible()
  await expect(field('Number')).toHaveValue('')
  await field('Phone').fill('(312) 555-0147')
  await btn(m, 'Add Rivera Plumbing').click()
  await expect(v.locator('.entityPage')).toContainText('555-0147')
  await p.reload()
  await device(p, 1)
  await btn(v.locator('nav'), 'Household').click()
  await btn(v, 'Search').click()
  await v.getByRole('searchbox').fill('Rivera Plumbing')
  await btn(v, /^Rivera Plumbing/)
    .first()
    .click()
  const provider = v.locator('.entityPage')
  await expect(provider).toContainText('The whole household')
  await expect(provider).toContainText('555-0147')
  await expect(provider).not.toContainText(/555-0161|Another name|NO-ACCOUNT/)
  await clean(p)
})
test('Cancelling, denial and unexpected results never choose an example or assign a subject', async ({
  page: p,
}) => {
  await contacts(p, ['cancel', 'empty', 'denied', 'two', 'company'])
  const { m, pick, use } = await openPicker(p, 'tablet')
  for (const text of [
    /No contact chosen/,
    /No contact chosen/,
    /Couldn’t open Contacts/,
    /Choose just one contact/,
  ]) {
    await pick.click()
    await expect(m.getByRole('status').filter({ hasText: text })).toBeVisible()
    await expect(use).toHaveCount(0)
    await expect(btn(m, 'Type a name')).toBeEnabled()
  }
  await pick.click()
  await expect(m).toContainText('Alder Plumbing')
  await btn(m, 'Discard contact').click()
  await expect(pick).toBeFocused()
  await expect(m).not.toContainText('555-0161')
  await btn(m, /^Riverbank Plumber/).click()
  await expect(btn(m, 'The whole household')).toHaveAttribute('aria-pressed', 'false')
  await btn(m, 'Skip').click()
  await expect(m.getByLabel('Phone', { exact: true })).toHaveValue('(312) 555-0167')
  await clean(p)
})
test('A late selection cannot cross Back or a device switch or replace a later draft', async ({
  page: p,
}) => {
  await contacts(p, ['late', 'late', 'unnamed'], ['tel'])
  const { m, pick, use } = await openPicker(p)
  const finish = () => p.evaluate(() => window.dispatchEvent(new Event('contact-end')))
  await pick.click()
  await btn(m, 'Back').click()
  await btn(m, /^Choose from Contacts/).click()
  await finish()
  await expect(use).toHaveCount(0)
  await pick.click()
  await device(p, 1)
  await finish()
  await device(p, 0)
  await expect(use).toHaveCount(0)
  await expect(pick).toBeEnabled()
  await pick.click()
  await expect(use).toBeDisabled()
  const name = m.getByLabel('Contact name')
  await name.pressSequentially('Linden Plumbing')
  await expect(name).toHaveValue('Linden Plumbing')
  await use.click()
  await btn(m, 'Skip').click()
  await expect(m.getByLabel('Phone', { exact: true })).toHaveValue('(312) 555-0133')
  await expect(m.getByLabel('Email', { exact: true })).toHaveValue('')
  expect(await calls(p)).toEqual(Array(3).fill({ names: ['tel'], multiple: false }))
  await clean(p)
})
test('An unsupported contact picker still offers the example and typing from a direct catalog shortcut', async ({
  page: p,
}) => {
  await contacts(p, ['one'], ['icon'])
  await p.setViewportSize({ width: 320, height: 568 })
  await openScenario(p, '/?scene=add&layout=phone&fit=1&text=largest')
  const m = dialog(view(p))
  await m.getByRole('searchbox').fill('vet')
  await btn(m, /^Choose one from Contacts/).click()
  await expect(btn(m, 'Choose a contact on this device')).toHaveCount(0)
  await expect(btn(m, 'Type a name')).toBeEnabled()
  await expect(btn(m, /^Riverbank/)).toBeEnabled()
  expect(await calls(p)).toHaveLength(0)
  await clean(p)
})
test('A small phone at largest text starts with the selected name and can go back to the picker', async ({
  page: p,
}) => {
  await contacts(p, ['one'])
  await p.setViewportSize({ width: 320, height: 568 })
  await openScenario(p, '/?scene=add&layout=phone&fit=1&text=largest')
  const m = dialog(view(p))
  await m.getByRole('searchbox').fill('vet')
  await btn(m, /^Choose one from Contacts/).click()
  const pick = btn(m, 'Choose a contact on this device')
  await pick.click()
  const title = m.getByRole('heading', { name: 'Rivera Plumbing' })
  await expect(title).toBeFocused()
  await expect(title).toBeInViewport({ ratio: 0.95 })
  const accept = btn(m, 'Use this contact')
  await accept.scrollIntoViewIfNeeded()
  await expect(accept).toBeInViewport({ ratio: 0.95 })
  expect(
    await accept.evaluate((el) => {
      const label = document.createRange()
      label.selectNodeContents(el)
      return label.getClientRects().length
    }),
  ).toBeLessThanOrEqual(2)
  await btn(m, 'Discard contact').click()
  await expect(pick).toBeFocused()
  await expect(pick).toBeInViewport()
  await clean(p)
})
