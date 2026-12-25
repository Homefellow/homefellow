import { test, expect, openScenario, view, btn, clean, device, dialog } from './helpers'

for (const [layout, name, merge] of [
  ['phone', 'Sam', true],
  ['tablet', 'Sam', false],
  ['mac', 'Rivera', false],
] as const) {
  test(
    layout +
      ' enters a name before the first copy arrives and keeps the local to-do through ' +
      (merge
        ? 'a reviewed merge and Undo'
        : name === 'Sam'
          ? 'keeping separate people'
          : 'a distinct name'),
    async ({ page: p }) => {
      await p.setViewportSize({ width: 1440, height: 960 })
      await p.clock.install()
      await openScenario(p, '/?scene=waiting&layout=' + layout)
      const v = view(p)
      const carry = btn(v, 'Carry on without it')
      await expect(v).toContainText('Waiting for another device', { timeout: 15000 })
      await expect(carry).toHaveCount(0)
      await p.clock.fastForward(61000)
      await expect(carry).toBeVisible({ timeout: 3000 })
      await carry.click()
      await expect(v).toContainText('Which one are you?')
      await expect(v).toContainText('Add yourself by name')
      await btn(v, 'Someone else').click()
      await v.getByLabel('Name', { exact: true }).fill(name)
      await btn(v, 'Add me').click()
      await btn(v, 'Go to Today').click()
      await expect(v.locator('.copyGap')).toContainText('Some changes')
      await expect(v.locator('.widget.groceries')).toHaveCount(0)
      await v.locator('.device').focus()
      await p.keyboard.press('Meta+Shift+t')
      await dialog(v).getByLabel('Title', { exact: true }).fill('Bring paper lanterns')
      await btn(dialog(v), 'Add to-do').click()
      await expect(dialog(v)).toHaveCount(0)
      await btn(v.locator('.copyGap'), 'Resume local sync').click()
      await expect(v.locator('.copyGap')).toHaveCount(0)
      await expect(v.getByText('Dentist').first()).toBeVisible()
      const prompt = v.getByRole('group', { name: 'Two people with the same name' })
      const same = btn(prompt, 'They’re the same person')
      if (name === 'Sam') {
        await expect(prompt).toContainText('two people named Sam')
        if (merge) {
          await same.click()
          await expect(prompt).toHaveCount(0)
          await btn(v, 'Undo').click()
          await expect(same).toBeVisible()
          await same.click()
        } else await btn(prompt, 'They’re different people').click()
      }
      await expect(prompt).toHaveCount(0)
      await btn(v.locator('nav'), 'Household').click()
      await expect(btn(v.locator('.cast'), name)).toHaveCount(merge || name !== 'Sam' ? 1 : 2)
      await btn(v.locator('nav'), 'Today').click()
      await expect(prompt).toHaveCount(0)
      await btn(p, 'Preview controls').click()
      await device(p, 0)
      await v.locator('.device').focus()
      await p.keyboard.press('Meta+Alt+t')
      await expect(v).toContainText('Bring paper lanterns')
      await clean(p)
    },
  )
}

test('App choices and a household name can arrive before the original time zone or roster', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 1440, height: 960 })
  await p.clock.install()
  await openScenario(p, '/?scene=waiting&layout=phone')
  const v = view(p),
    m = dialog(v)
  await expect(v).toContainText('Waiting for another device', { timeout: 15000 })
  await p.clock.fastForward(61000)
  await btn(v, 'Carry on without it').click()
  await btn(v, 'Someone else').click()
  await v.getByLabel('Name', { exact: true }).fill('Alex')
  await btn(v, 'Add me').click()
  await btn(v, 'Go to Today').click()
  await btn(v.locator('nav'), 'Apps').click()
  await btn(v, 'Set up Lists').click()
  await btn(m, 'Turn On').click()
  await expect(btn(v.locator('.appLibrary'), 'Lists')).toBeVisible()
  await btn(v.locator('nav'), 'Today').click()
  await btn(v, 'Settings').click()
  await expect(v.getByLabel('First day of the week')).toHaveValue('monday')
  await expect(v).toContainText('Until a copy arrives')
  await btn(v, /^Time zone/).click()
  await m.locator('.zoneRow[aria-pressed=false]').first().click()
  await expect(m).toContainText('Enter a household name in Settings or wait for a copy')
  await btn(m, 'Close').click()
  await btn(v, /^Name/).click()
  await expect(m.getByLabel('Household name')).toHaveValue('')
  await m.getByLabel('Household name').fill('Rivera house')
  await btn(m, 'Save').click()
  await expect(m).toHaveCount(0)
  await expect(v).toContainText('Rivera house')
  await btn(v.locator('.copyGap'), 'Resume local sync').click()
  await expect(v.locator('.copyGap')).toHaveCount(0)
  await expect(v).toContainText('Rivera house')
  await btn(v, 'Done').click()
  await expect(v.getByText('Dentist').first()).toBeVisible()
  await btn(p, 'Preview controls').click()
  await device(p, 0)
  await btn(v, 'Settings').click()
  await expect(v).toContainText('Rivera house')
  await clean(p)
})
