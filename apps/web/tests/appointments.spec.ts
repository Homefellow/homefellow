import type { Locator } from '@playwright/test'
import { btn, clean, dialog, expect, openScenario, start, test, view } from './helpers'

test.describe('Large text booking', () => {
  test.use({ hasTouch: true, viewport: { width: 320, height: 568 } })
  test('The full appointment date and Undo stay visible together on a small phone', async ({
    page: p,
  }) => {
    await openScenario(p, '/?scene=todos&layout=phone&fit=1&text=largest')
    const v = view(p),
      m = dialog(v)
    await grooming(v).tap()
    await btn(m, 'Book an appointment').tap()
    await btn(m, /^Biscuit’s grooming/).tap()
    const confirmation = m.getByRole('status')
    await expect(confirmation).toContainText('Booked for Tuesday, December 15, 10 am')
    const message = confirmation.locator(':scope > span')
    await expect(message).toBeInViewport({ ratio: 0.98 })
    expect(await message.evaluate((el) => el.scrollHeight <= el.clientHeight + 1)).toBe(true)
    const undo = btn(confirmation, 'Undo')
    await expect(undo).toBeInViewport({ ratio: 0.98 })
    expect(
      await undo.evaluate((el) => {
        const range = document.createRange()
        range.selectNodeContents(el)
        return range.getClientRects().length
      }),
    ).toBe(1)
    await undo.tap()
    await expect(m).toContainText('Not booked yet')
    await clean(p)
  })
})

const grooming = (v: Locator) => btn(v.locator('.taskSections'), 'Take Biscuit to the groomer')
async function all(v: Locator) {
  await btn(v.locator('.widget.todos'), 'All to-dos').click()
  await expect(grooming(v)).toHaveAccessibleDescription(/Every 8 weeks, next the week of December 13/)
}

test('Book the next round from a completed call, keep the prefilled household and week, and undo both event and link', async ({
  page: p,
}) => {
  await start(p, 'phone', 1500, 920)
  await btn(p, 'Side by side').click()
  await p.getByLabel('Second device').selectOption('1')
  const sam = view(p),
    jo = p.locator('.pane[data-device="1"]'),
    m = dialog(sam)
  for (const v of [sam, jo]) await all(v)
  await btn(sam.locator('.taskSections'), 'Book Biscuit’s grooming').click()
  await btn(m, 'Done').click()
  await btn(m, 'Add it').click()
  await expect(m.getByLabel('Title')).toHaveValue('Take Biscuit to the groomer')
  await expect(btn(m, 'Biscuit')).toHaveAttribute('aria-pressed', 'true')
  await expect(btn(m, 'Paws & Claws')).toHaveAttribute('aria-pressed', 'true')
  await expect(m.getByLabel('Repeat', { exact: true })).toHaveCount(0)
  await expect(btn(m, 'Add to today')).toBeEnabled()
  await btn(m, 'Cancel').click()
  await expect(m).toHaveAccessibleName('Is it on the calendar?')
  await btn(m, 'Add it').click()
  await m.getByLabel('Title').fill('Paws & Claws trim')
  await btn(m, 'Add to today').click()
  await expect(m).toHaveCount(0)
  await expect(grooming(jo)).toHaveAccessibleDescription('Every 8 weeks, next December 14')
  await grooming(jo).click()
  await expect(dialog(jo)).toContainText('Booked for Monday, December 14')
  await expect(dialog(jo)).toContainText('Last done October 24')
  await expect(btn(dialog(jo), /Paws & Claws trim/)).toBeVisible()
  await btn(sam, 'Undo').click()
  await expect(dialog(jo)).toContainText('Not booked yet')
  await expect(dialog(jo)).toContainText('Next the week of December 13')
  await expect(dialog(jo)).not.toContainText('Paws & Claws trim')
  await btn(dialog(jo), 'Close').click()
  await btn(jo.locator('nav'), 'Planner').click()
  await expect(jo.locator('.agendaDay').first()).toBeVisible()
  await expect(jo).not.toContainText('Paws & Claws trim')
  await clean(p)
})

test('A booking made while another parent drafts an appointment cannot be overwritten or leave an extra event', async ({
  page: p,
}) => {
  await start(p, 'phone', 1500, 920)
  await btn(p, 'Side by side').click()
  await p.getByLabel('Second device').selectOption('1')
  const sam = view(p),
    jo = p.locator('.pane[data-device="1"]'),
    m = dialog(sam)
  for (const v of [sam, jo]) {
    await all(v)
    await grooming(v).click()
    await btn(dialog(v), 'Book an appointment').click()
  }
  await btn(m, 'Add an event').click()
  await m.getByLabel('Title').fill('Duplicate trim')
  await btn(dialog(jo), /^Biscuit’s grooming/).click()
  await btn(m, 'Add to today').click()
  await expect(m).toContainText('This to-do changed')
  await expect(m.getByLabel('Title')).toHaveValue('Duplicate trim')
  await btn(m, 'Cancel').click()
  await btn(m, 'Discard').click()
  await expect(m).toContainText('Reopen it')
  await btn(m, 'Close').click()
  await expect(m).toContainText('Booked for Tuesday, December 15, 10 am')
  await btn(m, 'Change appointment').click()
  await expect(m).not.toContainText('Duplicate trim')
  await btn(m, 'Unlink appointment').click()
  await expect(dialog(jo)).toContainText('Not booked yet')
  await btn(sam, 'Undo').click()
  await expect(dialog(jo)).toContainText('Booked for Tuesday, December 15, 10 am')
  await clean(p)
})

test('Undated to-do feedback opens the saved task and a remote deletion safely closes the edit path', async ({
  page: p,
}) => {
  await start(p, 'tablet', 1800, 1130)
  await btn(p, 'Side by side').click()
  await p.getByLabel('Second device').selectOption('1')
  const sam = view(p),
    jo = p.locator('.pane[data-device="1"]'),
    m = dialog(sam)
  await btn(sam, 'Add to To-dos').click()
  await m.getByLabel('Title').fill('Clean the fish tank')
  await btn(m, 'Add to-do').click()
  await expect(sam.locator('[data-recent]')).toContainText('Clean the fish tank')
  await btn(sam, 'View to-do').click()
  await expect(m).toContainText('No particular day')
  await btn(m, 'Edit').click()
  await m.getByLabel('Title').fill('Scrub the fish tank')
  await btn(jo.locator('.widget.todos'), 'Clean the fish tank').click()
  await btn(dialog(jo), 'More').click()
  await btn(dialog(jo), 'Remove to-do').click()
  await btn(dialog(jo), 'Remove').click()
  await btn(m, 'Save').click()
  await expect(m).toContainText('This to-do changed')
  await expect(m.getByLabel('Title')).toHaveValue('Scrub the fish tank')
  await btn(m, 'Cancel').click()
  await btn(m, 'Discard').click()
  await expect(m).toContainText('no longer here')
  await btn(jo, 'Undo').click()
  await expect(m).toContainText('Clean the fish tank')
  await clean(p)
})

test('Jo can correct a completion and reconnect the moved appointment in January', async ({
  page: p,
}) => {
  await start(p, 'phone', 1500, 920)
  await btn(p, 'Side by side').click()
  await p.getByLabel('Second device').selectOption('1')
  const sam = view(p),
    jo = p.locator('.pane[data-device="1"]')
  for (const v of [sam, jo]) await all(v)
  const m = dialog(sam),
    review = dialog(jo)
  await grooming(sam).click()
  await btn(m, 'Book an appointment').click()
  await btn(m, /^Biscuit’s grooming/).click()
  await btn(m, /^Biscuit’s grooming/).click()
  await btn(m, 'Edit').click()
  await btn(m, 'Another day').click()
  await btn(m, 'Next month').click()
  await btn(m, 'Wednesday, January 6, 2027').click()
  await btn(m, 'Save').click()
  await grooming(sam).click()
  await expect(m).toContainText('Booked for Wednesday, January 6, 10 am')
  await btn(m, 'Done').click()
  await grooming(jo).click()
  await btn(review, 'Not done after all').click()
  await expect(grooming(jo)).toHaveAccessibleDescription(/Every 8 weeks, next the week of December 13/)
  await grooming(jo).click()
  await expect(review).toContainText('Last done October 24')
  await btn(review, 'Book an appointment').click()
  await expect(btn(review, 'Previous week')).toBeDisabled()
  await expect(btn(review, /^Biscuit’s grooming/)).toHaveCount(0)
  for (let i = 0; i < 3; i++) await btn(review, 'Next week').click()
  await expect(review).toContainText('Week of January 3, 2027')
  await expect(btn(review, /^Biscuit’s grooming/)).toHaveCount(1)
  await btn(review, 'Previous week').click()
  await expect(btn(review, /^Biscuit’s grooming/)).toHaveCount(0)
  await btn(review, 'Close').click()
  await expect(review).toContainText('Not booked yet')
  await btn(review, 'Book an appointment').click()
  await expect(review).toContainText('Week of December 13, 2026')
  for (let i = 0; i < 3; i++) await btn(review, 'Next week').click()
  await btn(review, /^Biscuit’s grooming/).click()
  await expect(review).toContainText('Booked for Wednesday, January 6, 10 am')
  await grooming(sam).click()
  await expect(m).toContainText('Booked for Wednesday, January 6, 10 am')
  await expect(m).toContainText('Last done October 24')
  await clean(p)
})
