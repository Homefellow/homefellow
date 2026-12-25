import { test, expect, start, view, btn, dialog, device, clean } from './helpers'

for (const layout of ['phone', 'tablet', 'mac']) {
  test(
    'Choose a time zone using the city and local name, confirm on another device and a child on ' +
      layout,
    async ({ page: p }) => {
      await start(p, layout)
      const v = view(p),
        m = dialog(v),
        settings = btn(v, 'Settings')
      await settings.click()
      const row = btn(v, /^Time zone/)
      await expect(row).toContainText('Central Time')
      await row.click()
      const search = m.getByLabel('Find a time zone')
      await expect(btn(m, /Chicago/)).toHaveAttribute('aria-pressed', 'true')
      await search.fill('impossible zone')
      await expect(m).toContainText('No matching time zones')
      await search.fill('new_york')
      await expect(btn(m, /New York/)).toHaveCount(1)
      await btn(m, 'Close').click()
      await expect(row).toContainText('Central Time')
      await row.click()
      await search.fill('pacific time')
      await expect(btn(m, /Chicago/)).toHaveCount(0)
      await btn(m, /Los Angeles/).click()
      await expect(m).toHaveCount(0)
      await expect(row).toContainText('Pacific Time')
      await expect(btn(v, /^Name/)).toContainText('The Riveras')
      await device(p, 1)
      await settings.click()
      await expect(row).toContainText('Pacific Time')
      await row.click()
      await search.fill('los angeles')
      await expect(btn(m, /Los Angeles/)).toHaveAttribute('aria-pressed', 'true')
      await btn(m, 'Close').click()
      await device(p, 3)
      await settings.click()
      await expect(v).toContainText('Pacific Time')
      await expect(row).toHaveCount(0)
      await expect(v.getByLabel('First day of the week')).toBeDisabled()
      await expect(btn(v, /Invite someone|Recovery code|Someone moving out/)).toHaveCount(0)
      const calendars = btn(v.locator('.settingsMenu'), 'Calendars')
      if (layout === 'phone') await expect(btn(v, /^(Weather|Household apps)/)).toHaveCount(0)
      else await calendars.click()
      const destination = v.getByLabel('New events go to')
      await expect(destination).toBeEnabled()
      await destination.selectOption({ label: 'Kids' })
      await expect(destination.locator('option:checked')).toHaveText('Kids')
      await device(p, 0)
      await p.reload()
      await settings.click()
      await expect(row).toContainText('Pacific Time')
      if (await calendars.isVisible()) await calendars.click()
      await expect(destination.locator('option:checked')).toHaveText('Kids')
      await clean(p)
    },
  )
}
test('About remembers the last completed sync across launches and opens both desktop licences in place', async ({
  page: p,
}) => {
  await start(p, 'mac')
  const v = view(p),
    m = dialog(v),
    detail = v.locator('.settingsDetail')
  const about = async () => {
    await btn(v, 'Settings').click()
    await btn(v.locator('.settingsMenu'), 'About').click()
  }
  await about()
  await btn(detail, 'Sync now').click()
  await expect(detail).toContainText(/Last caught up\s*Just now/)
  await expect(p.locator('.stage')).toHaveAttribute('aria-busy', 'false')
  await p.clock.setFixedTime(new Date('2026-12-14T19:05:00Z'))
  await p.reload()
  await about()
  await expect(detail).toContainText(/Last caught up\s*7 minutes ago/)
  await btn(detail, 'Copy diagnostics').click()
  const report = detail.locator('pre')
  await expect(report).toContainText('Last caught up · 7 minutes ago')
  await expect(report).toContainText('Keeps up to date through · encrypted local mailbox')
  await expect(report).not.toContainText(/Rivera|Biscuit|Sam|Nora|[a-f0-9]{32}/)
  await expect(detail).toContainText('Qwen3.5-0.8B')
  for (const font of ['Gloock', 'Onest']) {
    const button = btn(detail, new RegExp('^' + font))
    await button.click()
    await expect(button).toHaveAttribute('aria-expanded', 'true')
    await expect(detail.locator('.fontLicence')).toContainText('PERMISSION & CONDITIONS')
    await expect(detail.locator('.fontLicence')).not.toContainText('-------')
    await expect(m).toHaveCount(0)
    await button.click()
    await expect(detail.locator('.fontLicence')).toHaveCount(0)
  }
  await clean(p)
})
