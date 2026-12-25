import { test, expect, openScenario, view, btn, clean, openLists } from './helpers'
import type { Locator } from '@playwright/test'

const hold = (v: Locator) => btn(v, 'Hold another device next to this one')
async function match(v: Locator) {
  await btn(v, 'Show this device’s code').click()
  await expect(v.getByRole('img', { name: 'Local pairing code' })).toBeVisible()
  await btn(v, 'Scan with the other device').click()
  const numbers = v.locator('.numbers strong')
  await expect(numbers).toHaveCount(2)
  await expect(numbers.first()).toHaveText(/^\d{3} \d{3}$/)
  await expect(numbers.last()).toHaveText((await numbers.first().innerText()).trim())
  await expect(v).toContainText('already belongs')
  await expect(v).not.toContainText('Whose is this?')
  await expect(btn(v, 'Add')).toHaveCount(0)
}

for (const layout of ['phone', 'tablet', 'mac']) {
  for (const scene of ['waiting', 'overdue']) {
    test(
      layout + ' brings an enrolled ' + scene + ' device up to date nearby without another admission',
      async ({ page: p }) => {
        await p.setViewportSize({ width: 1440, height: 960 })
        await openScenario(p, '/?scene=' + scene + '&layout=' + layout)
        const v = view(p)
        const first = scene === 'waiting'
        const id = first ? '4' : '1'
        await expect(v).toContainText('Waiting for another device', { timeout: 15000 })
        await btn(p, 'Preview controls').click()
        const choice = p.getByLabel('Device', { exact: true })
        await expect(choice).toHaveValue(id)
        await expect(hold(v)).toBeVisible()
        await hold(v).click()
        await expect(v.getByLabel('Device sending the copy')).toContainText('Sam')
        await expect(v.getByLabel('Device sending the copy')).not.toContainText(/Kitchen|Eli/)
        if (layout === 'tablet') await btn(p, 'Rotate').click()
        await match(v)
        if (layout === 'phone') {
          await btn(v, 'They don’t match').click()
          await expect(v.getByRole('alert')).toContainText('No copy was sent')
          await btn(v, 'Cancel').click()
          await expect(v).toContainText('Waiting for another device')
          await hold(v).click()
          await match(v)
        }
        await btn(v, 'Bring it up to date').click()
        await expect(v).toContainText('Your home is up to date.')
        await expect(v).toContainText(first ? 'through local sync' : 'side by side')
        await expect(choice).toHaveValue(id)
        await expect(choice.locator('option')).toHaveCount(first ? 5 : 4)
        await expect(btn(p, 'Resume sync')).toBeVisible()
        await btn(v, 'Continue').click()
        if (first) {
          await expect(v).toContainText('Which one are you?')
          await expect(btn(v, 'Sam')).toHaveCount(1)
          await btn(v, 'Sam').click()
          await btn(v, 'Go to Today').click()
        } else await expect(v).not.toContainText('Which one are you?')
        await expect(v.getByText('Dentist').first()).toBeVisible()
        await openLists(v)
        await btn(v, /^Groceries/).click()
        await expect(
          v.getByRole('checkbox', { name: first ? 'Apples' : 'Ripe pears', exact: true }),
        ).toBeVisible()
        await expect(choice).toHaveValue(id)
        await clean(p)
      },
    )
  }
}

test('Changing the sender retires the old code and keeps the waiting device and its controls reachable at large text', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 320, height: 568 })
  await openScenario(p, '/?scene=waiting&fit=1&layout=phone&text=largest')
  const v = view(p)
  await expect(hold(v)).toBeVisible({ timeout: 15000 })
  await hold(v).click()
  await expect(v.getByRole('heading', { name: 'Bring in a copy' })).toBeInViewport()
  const show = btn(v, 'Show this device’s code')
  await show.click()
  await btn(v, 'Paste a code').click()
  const old = await v.getByLabel('Local pairing code text').inputValue()
  await v.getByLabel('Device sending the copy').selectOption('1')
  await show.click()
  await btn(v, 'Paste a code').click()
  await v.getByLabel('Paste local pairing code').fill(old)
  await btn(v, 'Check code').click()
  await expect(v.getByRole('alert')).toContainText('isn’t this device’s pairing code')
  await btn(v, 'Scan with the other device').click()
  await expect(v.locator('.numbers')).toContainText('Jo’s phone')
  for (const number of await v.locator('.numbers strong').all()) {
    await number.scrollIntoViewIfNeeded()
    await expect(number).toBeInViewport()
    expect(
      await number.evaluate((el) => {
        const r = document.createRange()
        r.selectNodeContents(el)
        return r.getClientRects().length === 1 && el.scrollWidth <= el.clientWidth + 1
      }),
    ).toBeTruthy()
  }
  await btn(v, 'Cancel').click()
  await expect(
    v.getByRole('heading', { name: 'Waiting for another device in your home' }),
  ).toBeInViewport()
  await expect(v.getByRole('navigation')).toHaveCount(0)
  await clean(p)
})
