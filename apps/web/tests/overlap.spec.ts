import { test, expect, start, btn, view, dialog, clean } from './helpers'
import type { Page } from '@playwright/test'

async function phones(p: Page) {
  await start(p, 'phone', 1500, 920)
  await btn(p, 'Side by side').click()
  await p.getByLabel('Second device').selectOption('1')
  return [view(p), p.locator('.pane[data-device="1"]')] as const
}

test('Moving an event while the other parent edits its title and note keeps the move and attendees through Undo', async ({
  page: p,
}) => {
  const [sam, jo] = await phones(p),
    title = 'Science museum trip'
  for (const phone of [sam, jo]) {
    await btn(phone.locator('nav'), 'Planner').click()
    await btn(phone, /Eli’s field trip/).click()
    await btn(dialog(phone), 'Edit').click()
  }
  await dialog(sam).getByLabel('Title').fill(title)
  await dialog(sam).getByLabel('Note', { exact: true }).fill('Take a raincoat')
  await btn(dialog(jo), 'Another day').click()
  await btn(dialog(jo), 'Saturday, December 19, 2026').click()
  await dialog(jo).getByLabel('Place').fill('North entrance')
  await btn(dialog(jo), 'Jo').click()
  await btn(dialog(jo), 'Save').click()
  await expect(dialog(sam).getByLabel('Title')).toHaveValue(title)
  await btn(dialog(sam), 'Save').click()
  const trip = jo.locator('.agendaDay').filter({ has: btn(p, 'Saturday, December 19') })
  await expect(btn(trip, /Science museum trip/)).toBeVisible()
  await btn(sam, 'Undo').click()
  await expect(btn(trip, /Eli’s field trip/)).toBeVisible()
  await btn(trip, /Eli’s field trip/).click()
  await expect(dialog(jo)).toContainText('North entrance')
  await expect(dialog(jo)).not.toContainText('Take a raincoat')
  await expect(dialog(jo)).toContainText('Jo')
  await expect(dialog(jo)).toContainText('Pack a lunch for Eli')
  await clean(p)
})

test('A saved photo collection combines two open drafts, including an independent clear', async ({
  page: p,
}) => {
  const [sam, jo] = await phones(p)
  for (const phone of [sam, jo]) {
    await btn(phone.locator('nav'), 'Household').click()
    await btn(phone, 'Photos').click()
    await btn(phone, /^2026 holiday cards/).click()
    await btn(phone, 'More').click()
    await btn(dialog(phone), 'Edit').click()
  }
  await dialog(sam).getByLabel('Title').fill('Winter cards')
  await dialog(jo).getByLabel('Note').fill('')
  await btn(dialog(jo), 'Save').click()
  await btn(dialog(sam), 'Save').click()
  for (const phone of [sam, jo]) {
    await expect(phone.locator('h1')).toHaveText('Winter cards')
    await expect(phone).not.toContainText('Pick by December 1')
    await expect(phone.locator('.photoGrid img')).toHaveCount(6)
  }
  await btn(sam, 'Undo').click()
  await expect(jo.locator('h1')).toHaveText('2026 holiday cards')
  await expect(jo).not.toContainText('Pick by December 1')
  await clean(p)
})

test('A list icon and a name change from separate phones both persist', async ({ page: p }) => {
  const [sam, jo] = await phones(p)
  for (const phone of [sam, jo]) {
    await btn(phone.locator('nav'), 'Apps').click()
    await btn(phone.locator('.appLibrary'), /^Lists/).click()
    await btn(phone, /^Groceries/).click()
    await btn(phone, 'More').click()
    await btn(dialog(phone), 'Edit list').click()
  }
  await dialog(sam).getByLabel('Name', { exact: true }).fill('Market run')
  await btn(dialog(jo), 'Picture basket').click()
  await btn(dialog(jo), 'Save').click()
  await btn(dialog(sam), 'Save').click()
  for (const phone of [sam, jo]) {
    await expect(phone.getByLabel('Add to Market run')).toBeVisible()
    await btn(phone, 'More').click()
    await btn(dialog(phone), 'Edit list').click()
    await expect(btn(dialog(phone), 'Picture basket')).toHaveAttribute('aria-pressed', 'true')
  }
  await clean(p)
})

test('A stale Household edit must reopen to keep the other phone’s rename and new nickname', async ({
  page: p,
}) => {
  const [sam, jo] = await phones(p)
  for (const phone of [sam, jo]) {
    await btn(phone.locator('nav'), 'Household').click()
    await btn(phone.locator('.home .cast'), 'Biscuit').click()
    await btn(phone.locator('.entityPage'), 'Edit').click()
  }
  await dialog(sam).getByLabel('Another name').fill('Little Biscuit')
  await dialog(jo).getByLabel('Name', { exact: true }).fill('Biscuit Rivera')
  await dialog(jo).getByLabel('Another name').fill('Bee')
  await btn(dialog(jo), 'Save').click()
  await btn(dialog(sam), 'Save').click()
  await expect(dialog(sam)).toContainText('This record changed')
  await expect(dialog(sam).getByLabel('Another name')).toHaveValue('Little Biscuit')
  await expect(jo.locator('.entityPage')).not.toContainText('Little Biscuit')
  await btn(dialog(sam), 'Cancel').click()
  await btn(sam.locator('.entityPage'), 'Edit').click()
  await expect(dialog(sam)).toContainText('Bee')
  await dialog(sam).getByLabel('Another name').fill('Little Biscuit')
  await btn(dialog(sam), 'Save').click()
  for (const phone of [sam, jo]) {
    const detail = phone.locator('.entityPage')
    await expect(detail).toContainText('Biscuit Rivera')
    await expect(detail).toContainText('Bee')
    await expect(detail).toContainText('Little Biscuit')
  }
  await btn(sam, 'Undo').click()
  await expect(jo.locator('.entityPage')).toContainText('Biscuit Rivera')
  await expect(jo.locator('.entityPage')).toContainText('Bee')
  await expect(jo.locator('.entityPage')).not.toContainText('Little Biscuit')
  await clean(p)
})

test('Two parents can rename a chore and its reward while changing their star values independently', async ({
  page: p,
}) => {
  const [sam, jo] = await phones(p)
  const openChore = async (phone: typeof sam, name: RegExp) => {
    await btn(phone.locator('.children'), name).press('Shift+F10')
    await btn(dialog(phone), 'Edit chore').click()
  }
  for (const phone of [sam, jo]) {
    await btn(phone.locator('nav'), 'Apps').click()
    await btn(phone.locator('.appLibrary'), /^Chores/).click()
    await openChore(phone, /^Feed Biscuit/)
  }
  await dialog(sam).getByLabel('Name').fill('Feed Biscuit breakfast')
  await btn(dialog(jo), '3 stars').click()
  for (const phone of [jo, sam]) await btn(dialog(phone), 'Save').click()
  for (const phone of [sam, jo]) {
    await openChore(phone, /^Feed Biscuit breakfast/)
    await expect(btn(dialog(phone), '3 stars')).toHaveAttribute('aria-pressed', 'true')
    await btn(dialog(phone), 'Cancel').click()
    await btn(phone, 'Edit Movie night').click()
  }
  await dialog(sam).getByLabel('Name').fill('Movie night with Biscuit')
  await btn(dialog(jo), '20').click()
  for (const phone of [jo, sam]) await btn(dialog(phone), 'Save').click()
  for (const phone of [sam, jo]) {
    await expect(phone.locator('.goals')).toContainText('Movie night with Biscuit')
    await expect(phone.locator('.goals')).toContainText('12 of 20')
  }
  await btn(sam.locator('.children'), /^Feed Biscuit breakfast/).click()
  for (const phone of [sam, jo]) await expect(phone.locator('.goals')).toContainText('15 of 20')
  await clean(p)
})

test('Two disconnected checkmarks survive a merge and undoing one leaves the other person’s completion', async ({
  page: p,
}) => {
  const [sam, jo] = await phones(p)
  const tasks = (phone: typeof sam) => phone.locator('.widget.todos')
  const open = (phone: typeof sam) => tasks(phone).getByRole('checkbox', { name: 'Complete Buy stamps' })
  const held = (phone: typeof sam) =>
    tasks(phone).getByRole('checkbox', { name: /Not done after all .*Buy stamps/ })
  await btn(p, 'Pause sync').click()
  await open(jo).click()
  await expect(open(sam)).not.toBeChecked()
  await open(sam).click()
  await btn(p, 'Resume sync').click()
  await expect(held(sam)).toBeChecked()
  await expect(held(jo)).toBeChecked()
  await btn(sam, 'Undo').click()
  await expect(tasks(sam)).not.toContainText('Buy stamps')
  await expect(held(jo)).toBeChecked()
  await btn(tasks(sam), 'All to-dos').click()
  await btn(sam, /^Done lately/).click()
  await btn(sam.locator('.taskSections'), /^Buy stamps/).click()
  await expect(dialog(sam)).toContainText('Done December 14 by Jo')
  await held(jo).click()
  await expect(open(jo)).not.toBeChecked()
  await expect(dialog(sam)).not.toContainText('Done December 14 by Jo')
  await clean(p)
})

test('Two open to-do edits keep an independently written note when a title is saved', async ({
  page: p,
}) => {
  const [sam, jo] = await phones(p)
  for (const phone of [sam, jo]) {
    await btn(phone.locator('.widget.todos'), 'All to-dos').click()
    await btn(phone.locator('.taskSections'), /^Buy stamps/).click()
    await btn(dialog(phone), 'Edit').click()
  }
  await dialog(sam).getByLabel('Title').fill('Buy holiday stamps')
  await dialog(jo).getByLabel('Note (optional)').fill('Ask about international rates')
  for (const phone of [jo, sam]) await btn(dialog(phone), 'Save').click()
  for (const phone of [sam, jo]) {
    await expect(dialog(phone)).toContainText('Buy holiday stamps')
    await expect(dialog(phone)).toContainText('Ask about international rates')
  }
  await clean(p)
})

test('A stale title or removal keeps the to-do draft, and agreeing on the title only saves the new note', async ({
  page: p,
}) => {
  const [sam, jo] = await phones(p)
  for (const v of [sam, jo]) {
    await btn(v.locator('.widget.todos'), /^Buy stamps/).click()
    await btn(dialog(v), 'Edit').click()
  }
  const editor = dialog(sam)
  await editor.getByLabel('Title').fill('Buy two stamps')
  await editor.getByLabel('Note (optional)').fill('Post office')
  await dialog(jo).getByLabel('Title').fill('Buy four stamps')
  await btn(dialog(jo), 'Save').click()
  await btn(editor, 'Save').click()
  await expect(editor).toContainText('This to-do changed')
  await expect(editor.getByLabel('Title')).toHaveValue('Buy two stamps')
  await expect(dialog(jo)).not.toContainText('Post office')
  await btn(editor, 'Remove to-do').click()
  await btn(editor, 'Remove').click()
  await expect(editor).toContainText('This to-do changed')
  await btn(editor, 'Cancel').click()
  await editor.getByLabel('Title').fill('Buy four stamps')
  await btn(editor, 'Save').click()
  await expect(dialog(jo)).toContainText('Post office')
  await btn(sam, 'Undo').click()
  await expect(dialog(jo)).not.toContainText('Post office')
  await expect(dialog(jo)).toContainText('Buy four stamps')
  await clean(p)
})

test('Retiming cannot undo a completion just made by another phone', async ({ page: p }) => {
  const [sam, jo] = await phones(p)
  const m = dialog(sam)
  await btn(sam.locator('.widget.todos'), /^Buy stamps/).click()
  await btn(m, 'Edit').click()
  await btn(m, 'By a day').click()
  await btn(m, 'Saturday, December 19, 2026').click()
  await jo.getByRole('checkbox', { name: 'Complete Buy stamps' }).click()
  await btn(m, 'Save').click()
  await expect(m).toContainText('This to-do changed')
  await btn(m, 'Cancel').click()
  await btn(m, 'Discard').click()
  await expect(m).toContainText('Done December 14 by Jo')
  await btn(m, 'Edit').click()
  await btn(m, 'By a day').click()
  await btn(m, 'Saturday, December 19, 2026').click()
  await btn(m, 'Save').click()
  await expect(m).toContainText('done December 14 by Jo')
  await btn(m, 'Keep it done').click()
  await btn(m, 'Not now').click()
  await expect(m).toContainText('Done December 14 by Jo')
  await btn(m, 'Edit').click()
  await expect(btn(m, 'By December 19')).toHaveAttribute('aria-pressed', 'true')
  await btn(m, 'Sunday, December 20, 2026').click()
  await btn(m, 'Save').click()
  await btn(m, 'Mark it not done').click()
  await expect(m).not.toContainText('Done December 14')
  await expect(m).toContainText('By Sunday, December 20')
  await btn(sam, 'Undo').click()
  await expect(m).toContainText('Done December 14 by Jo')
  await clean(p)
})

test('Conflicting changes to the event time or family note preserve the latest save and the open draft', async ({
  page: p,
}) => {
  const [sam, jo] = await phones(p)
  for (const v of [sam, jo]) {
    await btn(v.locator('nav'), 'Planner').click()
    await btn(v, /Eli’s field trip/).click()
    await btn(dialog(v), 'Edit').click()
    await btn(dialog(v), 'Another day').click()
    await btn(dialog(v), v === sam ? 'Saturday, December 19, 2026' : 'Sunday, December 20, 2026').click()
  }
  const m = dialog(sam)
  await m.getByLabel('Title').fill('Museum visit')
  await btn(dialog(jo), 'Save').click()
  await btn(m, 'Save').click()
  await expect(m).toContainText('This event changed')
  await expect(m.getByLabel('Title')).toHaveValue('Museum visit')
  await btn(m, 'Cancel').click()
  await btn(m, 'Discard').click()
  await expect(m).toContainText('Sunday, December 20')
  await expect(m).toContainText('Eli’s field trip')
  await btn(m, 'Close').click()
  for (const v of [sam, jo]) {
    await btn(v.locator('nav'), 'Today').click()
    await btn(v, /Dentist/).click()
    await btn(dialog(v), 'Add a note').click()
    await dialog(v)
      .getByLabel('Note', { exact: true })
      .fill(v === sam ? 'Bring a book' : 'Bring a puzzle')
  }
  await btn(dialog(jo), 'Save').click()
  await btn(m, 'Save').click()
  await expect(m).toContainText('This event changed')
  await expect(m.getByLabel('Note', { exact: true })).toHaveValue('Bring a book')
  await btn(m, 'Cancel').click()
  await btn(m, 'Discard').click()
  await expect(btn(m, /Bring a puzzle/)).toContainText('Jo, December 14')
  await clean(p)
})

test('Renaming the household preserves a different time zone and week start saved by the other phone, even after Undo', async ({
  page: p,
}) => {
  const [sam, jo] = await phones(p)
  for (const phone of [sam, jo]) {
    await btn(phone, 'Settings').click()
    await btn(phone, /^Name/).click()
  }
  const name = dialog(sam).getByLabel('Household name')
  const address = dialog(sam).getByLabel('Address', { exact: true })
  await name.fill('The Rivera family')
  await address.fill('21 Rivera Lane')
  const edit = dialog(jo)
  await edit.getByLabel('Find a time zone').fill('New York')
  const zone = edit.getByLabel('Time zone', { exact: true })
  await zone.selectOption('America/New_York')
  await edit.getByLabel('First day of the week').selectOption('monday')
  await btn(edit, 'Save').click()
  await expect(name).toHaveValue('The Rivera family')
  await btn(dialog(sam), 'Save').click()
  await expect(btn(jo, /^Name/)).toContainText('The Rivera family')
  const week = () => jo.getByLabel('First day of the week', { exact: true })
  await expect(week()).toHaveValue('monday')
  await btn(jo, /^Time zone/).click()
  await expect(btn(edit, /New York/)).toHaveAttribute('aria-pressed', 'true')
  await btn(edit, 'Close').click()
  await btn(jo, /^Name/).click()
  await expect(zone).toHaveValue('America/New_York')
  await expect(edit.getByLabel('Address', { exact: true })).toHaveValue('21 Rivera Lane')
  await btn(edit, 'Cancel').click()
  await btn(sam, 'Undo').click()
  await expect(btn(jo, /^Name/)).toContainText('The Riveras')
  await expect(week()).toHaveValue('monday')
  await btn(jo, /^Time zone/).click()
  await expect(btn(edit, /New York/)).toHaveAttribute('aria-pressed', 'true')
  await btn(edit, 'Close').click()
  await btn(jo, /^Name/).click()
  await expect(zone).toHaveValue('America/New_York')
  await expect(edit.getByLabel('Address', { exact: true })).toHaveValue('')
  await clean(p)
})

test('Pet detail, private note and removal drafts reject stale saves and preserve provenance', async ({
  page: p,
}) => {
  const [sam, jo] = await phones(p)
  const page = (v: typeof sam) => v.locator('.entityPage')
  const born = (v: typeof sam) => btn(page(v).locator('.factGrid'), /^Born/)
  const note = (v: typeof sam) => btn(page(v), /^Groomed/)
  for (const v of [sam, jo]) {
    await btn(v.locator('nav'), 'Household').click()
    await btn(v.locator('.home .cast'), 'Biscuit').click()
    await born(v).click()
  }
  await dialog(sam).getByLabel('Born month').selectOption('08')
  await dialog(jo).getByLabel('Born month').selectOption('09')
  await btn(dialog(jo), 'Save').click()
  await btn(dialog(sam), 'Save').click()
  await expect(dialog(sam)).toContainText('This record changed')
  await btn(dialog(sam), 'Cancel').click()
  await expect(born(sam)).toContainText('September 2022')
  await born(sam).click()
  await expect(dialog(sam)).toContainText('Set by Jo')
  await btn(dialog(sam), 'Cancel').click()
  for (const v of [sam, jo]) await note(v).click()
  await dialog(sam).getByLabel('Note', { exact: true }).fill('Stale text')
  await dialog(jo).getByLabel('Note', { exact: true }).fill('Groomed and washed')
  await dialog(jo)
    .getByRole('switch', { name: /Private/ })
    .click()
  await btn(dialog(jo), 'Save').click()
  await btn(dialog(sam), 'Save').click()
  await expect(dialog(sam)).toContainText('This record changed')
  await btn(dialog(sam), 'Remove').click()
  await expect(dialog(sam)).toContainText('This record changed')
  await btn(dialog(sam), 'Cancel').click()
  await expect(note(sam)).toContainText('Private')
  await expect(note(sam)).toContainText('Groomed and washed')
  await btn(jo, 'Undo').click()
  await expect(note(sam)).not.toContainText('Private')
  await expect(note(sam)).toContainText('shorter cut')
  await clean(p)
})

test('Deleting a saved item restores search and drops the stale page from the second phone’s parked tab', async ({
  page: p,
}) => {
  const [sam, jo] = await phones(p)
  for (const phone of [sam, jo]) {
    await btn(phone.locator('nav'), 'Household').click()
    await btn(phone, 'Search').click()
    await phone.getByRole('searchbox').fill('Honda')
    await btn(phone, /^The Honda/)
      .first()
      .click()
    await expect(phone.locator('.entityPage h1')).toHaveText('The Honda')
  }
  await p.keyboard.press('Control+1')
  await expect(btn(jo.locator('nav'), 'Today')).toBeVisible()
  await btn(sam.locator('.entityPage'), 'More').click()
  await btn(dialog(sam), 'Delete The Honda…').click()
  await btn(dialog(sam), 'Delete').click()
  await btn(jo.locator('nav'), 'Household').click()
  for (const phone of [sam, jo]) {
    await expect(phone.getByRole('searchbox')).toHaveValue('Honda')
    await expect(btn(phone, /^The Honda/)).toHaveCount(0)
    await expect(phone).not.toContainText('This page is no longer here')
  }
  await btn(sam, 'Undo').click()
  await btn(jo, /^The Honda/)
    .first()
    .click()
  await expect(jo.locator('.entityPage')).toContainText('CR-V')
  await clean(p)
})

test('Two collection titles require review, and changing a holiday collection retires the other open export', async ({
  page: p,
}) => {
  const [sam, jo] = await phones(p)
  for (const phone of [sam, jo]) {
    await btn(phone.locator('nav'), 'Household').click()
    await btn(phone, 'Photos').click()
    await btn(phone, /^2026 holiday cards/).click()
    await btn(phone, 'More').click()
    await btn(dialog(phone), 'Edit').click()
  }
  await dialog(sam).getByLabel('Title').fill('Sam’s cards')
  await dialog(jo).getByLabel('Title').fill('Family cards')
  await btn(dialog(jo), 'Save').click()
  await btn(dialog(sam), 'Save').click()
  await expect(dialog(sam)).toContainText('This collection changed')
  await expect(dialog(sam).getByLabel('Title')).toHaveValue('Sam’s cards')
  await btn(dialog(sam), 'Cancel').click()
  await expect(sam.locator('h1')).toHaveText('Family cards')
  await btn(sam, 'Export card kit').click()
  const download = btn(dialog(sam), 'Download card kit')
  await expect(download).toBeEnabled()
  await btn(jo.locator('.photoGrid'), 'Golden hour').click()
  await btn(dialog(jo), 'Take out').click()
  await expect(dialog(sam)).toContainText('3 photos')
  await expect(btn(dialog(sam), 'Golden hour')).toHaveCount(0)
  await expect(download).toBeEnabled()
  await btn(jo, 'More').click()
  await btn(dialog(jo), 'Edit').click()
  await btn(dialog(jo), /Collection Photos to pick/).click()
  await btn(dialog(jo), 'Save').click()
  await expect(dialog(sam)).toContainText('no longer a holiday card')
  await expect(download).toHaveCount(0)
  await clean(p)
})

test('Choosing photos and removing a collection require the current destination and selection', async ({
  page: p,
}) => {
  const [sam, jo] = await phones(p)
  for (const phone of [sam, jo]) {
    await btn(phone.locator('nav'), 'Household').click()
    await btn(phone, 'Photos').click()
    await btn(phone, /^Summer at the lake/).click()
  }
  await btn(sam, 'Add photos').click()
  await btn(dialog(sam), /Sam Choose/).click()
  await expect(btn(dialog(sam), 'Add 1')).toBeEnabled()
  await btn(jo, 'More').click()
  await btn(dialog(jo), 'Edit').click()
  await btn(dialog(jo), /Frame Shown/).click()
  await btn(dialog(jo), 'Save').click()
  await expect(dialog(sam)).toContainText('This collection changed')
  await expect(btn(dialog(sam), 'Add 1')).toBeDisabled()
  await btn(dialog(sam), 'Cancel').click()
  await expect(sam.locator('.photoGrid img')).toHaveCount(2)
  await btn(sam, 'More').click()
  await btn(dialog(sam), 'Remove').click()
  await expect(btn(dialog(sam), 'Remove')).toBeEnabled()
  await btn(jo, 'Add photos').click()
  await btn(dialog(jo), /Jo Choose/).click()
  await btn(dialog(jo), 'Add 1').click()
  await expect(dialog(sam)).toContainText('Check the latest photos')
  await expect(btn(dialog(sam), 'Remove')).toBeDisabled()
  await btn(dialog(sam), 'Close').click()
  await expect(sam.locator('.photoGrid img')).toHaveCount(3)
  await clean(p)
})
