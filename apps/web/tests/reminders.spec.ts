import { test, expect, start, scene, btn, view, device, dialog, clean } from './helpers'

test('The first dated task offers local reminders. Not now lasts exactly seven days on only that device', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  async function add(title: string, dated = true) {
    await scene(p, 'newTodo')
    await m.getByLabel('Title').fill(title)
    if (dated) {
      await btn(m, 'By a day').click()
      await btn(m, 'Tuesday, December 22, 2026').click()
    }
    await btn(m, 'Add to-do').click()
    await expect(v.getByRole('status')).toContainText('To-do added')
  }
  const offer = 'Homefellow can remind you the morning something is due.'
  await add('Order gift wrap', false)
  await expect(m).toHaveCount(0)
  await add('Collect gift wrap')
  await expect(m).toContainText(offer)
  await btn(m, 'Not now').click()
  await device(p, 1)
  await add('Collect envelopes')
  await expect(m).toContainText(offer)
  await btn(m, 'Preview reminders').click()
  await expect(m.getByLabel('Morning time')).toHaveValue('08:00')
  await m.getByLabel('Morning time').fill('07:10')
  await expect(btn(m, /^Collect envelopes/).first()).toContainText('7:10 am')
  await btn(m, 'Done').click()
  await device(p, 0)
  await p.clock.setFixedTime(new Date('2026-12-21T18:57:59Z'))
  await p.reload()
  await p.getByLabel('Layout', { exact: true }).selectOption('phone')
  await add('Check dates')
  await expect(m).toHaveCount(0)
  await p.clock.setFixedTime(new Date('2026-12-21T18:58:00Z'))
  await p.reload()
  await p.getByLabel('Layout', { exact: true }).selectOption('phone')
  await add('Pick a time')
  await expect(m).toContainText(offer)
  await btn(m, 'Preview reminders').click()
  await expect(m.getByLabel('Morning time')).toHaveValue('08:00')
  await btn(m, 'Done').click()
  await add('Collect stamps')
  await expect(m).toHaveCount(0)
  await device(p, 1)
  await scene(p, 'reminders')
  await expect(m.getByLabel('Morning time')).toHaveValue('07:10')
  await clean(p)
})

test('Reminder previews open details and support Done, Skip this time and Undo without scheduling anything', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  await scene(p, 'reminders')
  const pack = btn(m, /^Pack a lunch for Eli/),
    groom = btn(m, /^Take Biscuit to the groomer/)
  await expect(pack).toContainText('December 16 · 8 am · Due today')
  await pack.click()
  await expect(m).toHaveAccessibleName('To-do')
  await btn(m, 'Close').click()
  await pack.press('Shift+F10')
  await expect(m).toHaveAccessibleName('Reminder')
  await expect(btn(m, 'Skip this time')).toHaveCount(0)
  await btn(m, 'Done').click()
  await expect(pack).toHaveCount(0)
  await btn(v, 'Undo').click()
  await expect(pack).toBeVisible()
  await expect(groom).toContainText('December 19 · 8 am · Due this week')
  await groom.click({ button: 'right' })
  await btn(m, 'Skip this time').click()
  await expect(v.getByRole('status')).toContainText('Skipped')
  await expect(m).not.toContainText('December 19')
  await btn(v, 'Undo').click()
  await expect(groom).toContainText('December 19')
  await clean(p)
})

test('A remote completion closes off stale reminder actions without a second tick', async ({
  page: p,
}) => {
  await start(p, 'tablet', 1570, 942)
  await btn(p, 'Side by side').click()
  await p.getByLabel('Second device').selectOption('1')
  const sam = view(p),
    jo = p.locator('.pane[data-device="1"]')
  await scene(p, 'reminders')
  const groom = /^Take Biscuit to the groomer/
  await btn(dialog(sam), groom).press('Shift+F10')
  await expect(btn(dialog(sam), 'Skip this time')).toBeVisible()
  await jo.getByRole('checkbox', { name: 'Complete Take Biscuit to the groomer' }).click()
  await expect(dialog(sam)).toContainText('This reminder is no longer in the plan.')
  await expect(btn(dialog(sam), 'Done')).toHaveCount(0)
  await btn(dialog(sam), 'Close').click()
  await expect(dialog(sam)).not.toContainText('December 19')
  await btn(jo, 'Undo').click()
  await expect(btn(dialog(sam), groom)).toContainText('December 19')
  await clean(p)
})

test('A revised title on the same date requires a fresh reminder before acting', async ({ page: p }) => {
  await start(p, 'tablet', 1570, 942)
  await btn(p, 'Side by side').click()
  await p.getByLabel('Second device').selectOption('1')
  const sam = view(p)
  const jo = p.locator('.pane[data-device="1"]')
  await scene(p, 'reminders')
  const groom = /^Take Biscuit to the groomer/
  await btn(dialog(sam), groom).press('Shift+F10')
  await expect(btn(dialog(sam), 'Skip this time')).toBeVisible()
  await btn(jo.locator('.widget.todos'), groom).press('Shift+F10')
  await btn(dialog(jo), 'Edit').click()
  await dialog(jo).getByLabel('Title', { exact: true }).fill('Take Biscuit to the new groomer')
  await btn(dialog(jo), 'Save').click()
  await expect(dialog(sam)).toContainText('This reminder is no longer in the plan.')
  await expect(btn(dialog(sam), 'Done')).toHaveCount(0)
  await expect(btn(dialog(sam), 'Skip this time')).toHaveCount(0)
  await btn(dialog(sam), 'Close').click()
  const current = btn(dialog(sam), /^Take Biscuit to the new groomer/)
  await expect(current).toContainText('December 19')
  await current.press('Shift+F10')
  await btn(dialog(sam), 'Done').click()
  await expect(jo.locator('.widget.todos')).not.toContainText('Take Biscuit to the new groomer')
  await btn(sam, 'Undo').click()
  await expect(current).toContainText('December 19')
  await clean(p)
})
