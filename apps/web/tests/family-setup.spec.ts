import { test, expect, view, start, btn, clean } from './helpers'

test('Start on Mac with Return, name all four people, carry an unfinished pet into the example and skip without saving plans', async ({
  page: p,
}) => {
  await start(p, 'mac', 1520, 940, true)
  const v = view(p),
    add = v.locator('.addMember input'),
    sample = v.locator('.weekColumns')
  await btn(v, 'Start a household').click()
  const name = v.getByLabel('Household name')
  await expect(name).toBeFocused()
  await expect(btn(v, "It's just me")).toBeDisabled()
  await name.fill('The Riveras')
  await name.press('Enter')
  await expect(v.getByLabel('Your name')).toBeFocused()
  async function enter(value: string) {
    await add.fill(value)
    await add.press('Enter')
  }
  await enter('Sam')
  await expect(add).toBeFocused()
  await enter('Jo')
  await add.press('Enter')
  await expect(add).toHaveCount(0)
  await btn(v, 'Add a child').click()
  await enter('Eli')
  await enter('Nora')
  await btn(v, 'Add a pet').click()
  await add.fill('Biscuit')
  await expect(btn(v, 'Add a grown-up')).toBeDisabled()
  await expect(btn(v, 'No pets')).toBeDisabled()
  await btn(v, "That's everyone").click()
  await expect(sample).toContainText('The Riveras’ week')
  await expect(sample.locator('strong')).toHaveText(['Sam', 'Jo', 'Eli', 'Nora', 'Everyone'])
  await expect(sample).toContainText('Football')
  await expect(sample).toContainText('Swimming')
  await expect(sample).toContainText('Biscuit: vet')
  await p.setViewportSize({ width: 900, height: 640 })
  // Overlay scrollbars can leave just enough room for the fifth column.
  const room = await sample.evaluate((el) => el.clientWidth)
  await expect(sample.locator('strong')).toHaveText(
    room >= 532 ? ['Sam', 'Jo', 'Eli', 'Nora', 'Everyone'] : ['Sam', 'Jo', 'Eli', 'Everyone'],
  )
  await clean(p)
  await p.reload()
  await expect(v.locator('.weekSample')).toContainText('Football')
  await p.getByLabel('Layout', { exact: true }).selectOption('mac')
  await expect(sample).toContainText('Biscuit: vet')
  await btn(v, 'Not now').click()
  await expect(btn(v, 'Jo’s phone')).toBeEnabled()
  await btn(v, 'Enter your home').click()
  await expect(v).toContainText('What’s coming up first?')
  await btn(v.locator('nav'), 'Planner').click()
  await expect(v.locator('.calendar')).not.toContainText(
    /Dentist|Yoga|Swimming|Football|Biscuit: vet|Pizza night/,
  )
  await btn(v.locator('nav'), 'Household').click()
  await expect(v.locator('.home')).toContainText('Biscuit')
  await clean(p)
})

test('A child and a pet get the two setup examples on a phone and a typed name stays in its row until added', async ({
  page: p,
}) => {
  await start(p, 'phone', 1240, 960, true)
  const v = view(p),
    field = v.locator('.addMember input')
  await v.getByLabel('Household name').fill('Rivera Studio')
  await btn(v, 'Start a household').click()
  for (const [who, name] of [
    ['grown-up', 'Sam'],
    ['child', 'Eli'],
    ['pet', 'Biscuit'],
  ]) {
    await btn(v, who === 'grown-up' ? 'You' : 'Add a ' + who).click()
    await field.fill(name)
    if (who !== 'child') await expect(btn(v, 'Add a child')).toBeDisabled()
    if (who === 'pet') await expect(btn(v, "That's everyone")).toBeDisabled()
    await btn(v, 'Add').click()
  }
  await btn(v, "That's everyone").click()
  const sample = v.locator('.weekSample')
  await expect(sample).toContainText('Eli')
  await expect(sample).toContainText('Football')
  await expect(sample).toContainText('Ridgeway Park')
  await expect(sample).toContainText('Biscuit to the vet')
  await expect(sample).not.toContainText('Dentist')
  await btn(v, 'Try a sample calendar').click()
  await btn(v, 'Continue').click()
  await expect(sample).toContainText('Dentist')
  await expect(sample).not.toContainText('Biscuit to the vet')
  await btn(v, 'Back').click()
  await btn(v, 'Not now').click()
  await btn(v, 'Go to Today').click()
  await expect(v).toContainText('What’s coming up first?')
  await btn(v, 'Calendar').click()
  await expect(v.locator('.calendar')).not.toContainText(/Dentist|Football|Biscuit to the vet/)
  await clean(p)
})

test('A child added first can become a grown-up without taking over this device or losing their face', async ({
  page: p,
}) => {
  await start(p, 'phone', 1360, 950, true)
  const v = view(p)
  await v.getByLabel('Household name').fill('The Riveras')
  await btn(v, 'Start a household').click()
  await btn(v, 'Add a child').click()
  await v.getByLabel('Add a child').fill('Jo')
  await btn(v, 'Add').click()
  const pastel = () =>
    btn(v, 'Jo')
      .locator('.face')
      .evaluate((el) => getComputedStyle(el).backgroundColor)
  const fill = await pastel()
  await btn(v, 'You').click()
  await v.getByLabel('Your name').fill('Sam')
  await btn(v, 'Add').click()
  await btn(v, 'Jo').click()
  const m = v.getByRole('dialog')
  await m.getByLabel('Role').selectOption('adult')
  await m.getByLabel('Name', { exact: true }).fill('The Riveras')
  await expect(m.locator('.draftFace .face')).toHaveText('R')
  await expect(m.locator('.draftFace .face')).toHaveCSS('background-color', fill)
  await m.getByLabel('Name', { exact: true }).fill('Jo')
  await btn(m, 'Done').click()
  await expect(btn(v, 'Sam You')).toBeVisible()
  await p.reload()
  await expect(btn(v, 'Sam You')).toBeVisible()
  // Reload at this desktop width uses Mac's tint. The phone keeps its stable pastel.
  await expect(v.locator('.viewport.mac')).toBeVisible()
  expect(await pastel()).not.toBe(fill)
  await p.getByLabel('Layout', { exact: true }).selectOption('phone')
  expect(await pastel()).toBe(fill)
  await p.getByLabel('Layout', { exact: true }).selectOption('mac')
  await btn(v, 'Sam You').click()
  await expect(m.getByLabel('Role')).toHaveCount(0)
  await btn(m, 'Done').click()
  await btn(v, "That's everyone").click()
  await btn(v, 'Not now').click()
  await btn(v, 'Jo’s phone').click()
  await expect(v).toContainText('Device joined')
  await btn(v, 'Enter your home').click()
  const devices = p.getByLabel('Device', { exact: true })
  await expect(devices.locator('option')).toHaveText(['Sam', 'Jo'])
  await expect(devices).toHaveValue('0')
  await clean(p)
})
