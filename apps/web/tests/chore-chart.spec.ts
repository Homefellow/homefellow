import { test, expect, start, dialog, view, btn, device, clean, openScenario } from './helpers'
import type { Locator, Page } from '@playwright/test'

const forEli = (v: Locator) => v.getByRole('region', { name: 'Eli’s chores' })
const balance = (v: Locator) => forEli(v).locator('.stars')
const movie = (v: Locator) => v.getByRole('group', { name: 'Movie night' })
const feed = (v: Locator) => btn(forEli(v), /^Feed Biscuit/)
const typeName = (v: Locator, text: string) => dialog(v).getByLabel('Name').fill(text)

async function openChart(v: Locator) {
  await btn(v.locator('nav'), 'Apps').click()
  const library = v.locator('.appLibrary')
  await btn(library, 'Chores').click()
  await expect(v.locator('.choresPage')).toBeVisible()
}

async function charts(p: Page) {
  await start(p, 'phone', 1500, 960)
  await btn(p, 'Side by side').click()
  await p.getByLabel('Second device').selectOption('1')
  const sam = view(p),
    jo = p.locator('.pane[data-device="1"]')
  for (const v of [sam, jo]) await openChart(v)
  return [sam, jo]
}

for (const layout of ['phone', 'tablet']) {
  test('A child sees and ticks their own chores from Today on a ' + layout, async ({ page: p }) => {
    await start(p, layout)
    const v = view(p),
      tile = v.locator('.widget.chores')
    await device(p, 3)
    await expect(tile).toContainText('Your chores')
    await expect(tile).toContainText('Movie night: 12 of 15')
    await expect(tile).toContainText('A day at the lake, together: 20 of 40')
    await expect(tile).not.toContainText(/Nora|Set the table/)
    await btn(v.locator('.filters'), 'Nora').click()
    await expect(tile).toContainText('No chores today')
    await btn(v.locator('.filters'), 'All').click()
    const biscuit = btn(tile, /^Feed Biscuit/)
    await expect(biscuit.locator('.choreCheck')).toHaveCSS('border-left-width', '2px')
    await biscuit.click()
    await expect(biscuit).toBeDisabled()
    await expect(v.getByRole('status')).toContainText('You got 2 stars')
    await expect(btn(v, 'Undo')).toHaveCount(0)
    await expect(tile).toContainText('14 of 15')
    await btn(tile, /^Make the bed/).click()
    await expect(dialog(v).getByRole('heading', { name: 'Eli reached movie night' })).toBeVisible()
    await btn(dialog(v), 'Back to chores').click()
    await btn(tile, /^Your chores/).click()
    await expect(balance(v)).toHaveText('15')
    await expect(movie(v)).toContainText('Reached')
    await expect(btn(v, 'Mark given')).toHaveCount(0)
    await device(p, 0)
    await expect(btn(tile, /^Feed Biscuit/)).toBeDisabled()
    await expect(btn(tile, /^Set the table/)).toBeEnabled()
    await btn(tile, 'Stars').click()
    await expect(btn(movie(v), 'Mark given')).toBeVisible()
    await clean(p)
  })
}

test('A confirmation for an old tick cannot undo a second tick of the same chore', async ({
  page: p,
}) => {
  const [sam, jo] = await charts(p)
  await feed(jo).click()
  await feed(sam).click()
  await expect(dialog(sam)).toContainText('ticked by Jo')
  await feed(jo).click()
  await btn(dialog(jo), 'Take back').click()
  await expect(balance(jo)).toHaveText('12')
  await feed(jo).click()
  await expect(balance(jo)).toHaveText('14')
  await btn(dialog(sam), 'Take back').click()
  await expect(sam).toContainText('This tick changed')
  await expect(balance(sam)).toHaveText('14')
  await expect(feed(jo)).toHaveAttribute('aria-pressed', 'true')
  await clean(p)
})

test('The reward heading, count and return button fit together at the largest size on a small phone', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 320, height: 568 })
  await openScenario(p, '/?scene=rewardReached&layout=phone&fit=1&text=largest')
  const m = dialog(view(p))
  const heading = m.locator('.reached h1')
  await expect(heading).toHaveText('Eli reached movie night')
  await expect(heading).toBeInViewport({ ratio: 1 })
  await expect(m.locator('.reached p')).toBeInViewport({ ratio: 1 })
  await expect(btn(m, 'Back to chores')).toBeInViewport({ ratio: 1 })
  await btn(m, 'Back to chores').click()
  await expect(balance(view(p))).toHaveText('15')
  await clean(p)
})

test('An empty chart leads to the Household tab on a new phone', async ({ page: p }) => {
  await start(p, 'auto', 390, 844, true)
  await p.getByLabel('Household name').fill('Rivera Studio')
  await btn(p, 'Start a household').click()
  await btn(p, 'You').click()
  await p.getByLabel('Your name').fill('Sam')
  await btn(p, 'Add').click()
  await btn(p, "It's just me").click()
  await btn(p, 'Not now').click()
  await btn(p, 'Go to Today').click()
  const v = view(p)
  await btn(v.locator('nav'), 'Apps').click()
  await btn(v.locator('.appLibrary'), 'Set up Chores').click()
  await btn(dialog(v), 'Turn On').click()
  await btn(v.locator('.appLibrary'), 'Chores').click()
  await expect(v.locator('.choresPage')).toContainText('Add children in Household')
  await btn(v, 'Go to Household').click()
  await expect(btn(v.locator('nav'), 'Household')).toHaveAttribute('aria-current', 'page')
  await expect(btn(v, 'Person or pet')).toBeVisible()
  await clean(p)
})

test('A weekly chore shows its value and weekday and swipes away without taking earned stars', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  await openChart(v)
  await btn(v, 'Add').click()
  await btn(m, 'New chore').click()
  await btn(m, 'Water the plants').click()
  await btn(m, 'Eli').click()
  await btn(m, 'Once a week').click()
  await btn(m, '2 stars').click()
  await btn(m, 'Add chore').click()
  const water = btn(forEli(v), /^Water the plants/)
  await expect(water).toContainText('Mondays')
  await water.click()
  await expect(water).toContainText('ticked by Sam')
  await expect(balance(v)).toHaveText('14')
  const all = btn(v.locator('.allChores'), /^Water the plants/)
  await expect(all).toHaveAccessibleName(/Mondays · Eli.*2 stars/)
  await all.scrollIntoViewIfNeeded()
  const box = (await all.boundingBox())!
  await p.mouse.move(box.x + box.width * 0.8, box.y + box.height / 2)
  await p.mouse.down()
  await p.mouse.move(box.x + box.width * 0.25, box.y + box.height / 2, { steps: 8 })
  await p.mouse.up()
  await btn(v, 'Remove Water the plants').click()
  await expect(all).toHaveCount(0)
  await expect(balance(v)).toHaveText('14')
  await btn(v, 'Undo').click()
  await expect(water).toHaveAttribute('aria-pressed', 'true')
  await device(p, 1)
  await openChart(v)
  await water.click()
  await expect(m).toContainText('Take back Eli’s 2 stars?')
  await expect(m).toContainText('ticked by Sam')
  await btn(m, 'Take back').click()
  await expect(balance(v)).toHaveText('12')
  await clean(p)
})

test('A reward menu edits and removes with Undo on a Mac, and is unavailable on a child’s device', async ({
  page: p,
}) => {
  await start(p, 'mac')
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Chores').click()
  await movie(v).press('Shift+F10')
  await btn(m, 'Edit reward').click()
  await btn(m, 'Movie').click()
  await btn(m, '20').click()
  await btn(m, 'Save').click()
  await expect(movie(v)).toContainText('12 of 20 stars')
  await movie(v).click({ button: 'right' })
  await btn(m, 'Remove reward').click()
  await expect(movie(v)).toHaveCount(0)
  await expect(balance(v)).toHaveText('12')
  await btn(v, 'Undo').click()
  await expect(movie(v)).toContainText('12 of 20 stars')
  await device(p, 3)
  // The Mac uses the family tiles on Today for every device.
  await expect(btn(v.locator('.widget.chores'), /^Set the table/)).toBeVisible()
  await expect(btn(v.locator('.widget.chores'), /^Feed Biscuit/)).toBeVisible()
  await btn(v.locator('nav'), 'Chores').click()
  await expect(movie(v)).not.toHaveAttribute('aria-keyshortcuts', 'Shift+F10')
  await movie(v).click({ button: 'right' })
  await expect(m).toHaveCount(0)
  await expect(btn(v, 'Edit Movie night')).toHaveCount(0)
  await expect(movie(v)).toContainText('12 of 20 stars')
  await clean(p)
})

test('Two grown-ups cannot overwrite each other’s chore text or replace a new reward by accident', async ({
  page: p,
}) => {
  const [sam, jo] = await charts(p)
  for (const v of [sam, jo]) {
    await feed(v).press('Shift+F10')
    await btn(dialog(v), 'Edit chore').click()
  }
  await typeName(sam, 'Feed Biscuit at six')
  await typeName(jo, 'Feed Biscuit at noon')
  for (const v of [jo, sam]) await btn(dialog(v), 'Save').click()
  await expect(sam).toContainText('This chore changed')
  await expect(dialog(sam).getByLabel('Name')).toHaveValue('Feed Biscuit at six')
  await btn(dialog(sam), 'Cancel').click()
  await expect(feed(sam)).toContainText('Feed Biscuit at noon')
  for (const v of [sam, jo]) {
    await btn(v, 'New reward').click()
    await btn(dialog(v), 'Eli').click()
  }
  await typeName(sam, 'Camping')
  await typeName(jo, 'Swimming')
  for (const v of [jo, sam]) await btn(dialog(v), 'Add reward').click()
  await expect(sam).toContainText('now saving for Swimming')
  await expect(dialog(sam)).toContainText('This replaces Swimming')
  await expect(jo.locator('.goals')).toContainText('Swimming')
  await btn(dialog(sam), 'Add reward').click()
  await expect(jo.locator('.goals')).toContainText('Camping')
  await expect(jo.locator('.goals')).toContainText('12 of 15')
  await clean(p)
})

test('A second confirmation cannot consume new stars after a reset, and the family goal is independent', async ({
  page: p,
}) => {
  const [sam, jo] = await charts(p)
  await feed(sam).click()
  await btn(forEli(sam), /^Make the bed/).click()
  await btn(dialog(sam), 'Back to chores').click()
  await expect(movie(jo)).toContainText('Reached')
  for (const v of [sam, jo]) await btn(movie(v), 'Mark given').click()
  await btn(dialog(jo), 'Given').click()
  await expect(jo).toContainText('Movie night, given. Eli starts again.')
  await expect(balance(jo)).toHaveText('0')
  await btn(jo, 'Add').click()
  await btn(dialog(jo), 'New chore').click()
  await btn(dialog(jo), 'Set the table').click()
  await btn(dialog(jo), 'Eli').click()
  await btn(dialog(jo), 'Add chore').click()
  await btn(forEli(jo), /^Set the table/).click()
  await expect(sam.locator('.kid .stars').first()).toHaveText('1')
  await btn(dialog(sam), 'Given').click()
  await expect(sam).toContainText('reward or star count changed')
  for (const v of [sam, jo]) {
    await expect(balance(v)).toHaveText('1')
    await expect(movie(v)).toContainText('1 of 15')
    await expect(v.locator('.goals')).toContainText('24 of 40')
  }
  await clean(p)
})

test('Largest phone type stacks the stars and keeps reward actions reachable by touch', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 320, height: 568 })
  await openScenario(p, '/?scene=chores&layout=phone&fit=1&text=largest')
  const v = view(p),
    m = dialog(v)
  const line = forEli(v).locator('h2')
  await expect(line).toBeVisible()
  const name = (await line.boundingBox())!,
    stars = (await balance(v).boundingBox())!
  expect(stars.y).toBeGreaterThan(name.y + name.height)
  await expect(feed(v).locator('.tileIcon')).toBeHidden()
  await expect(feed(v).locator('.worth')).toHaveCSS('display', 'flex')
  await movie(v).scrollIntoViewIfNeeded()
  const touch = {
    pointerType: 'touch',
    pointerId: 3,
    isPrimary: true,
    button: 0,
    clientX: 125,
    clientY: 204,
  }
  await movie(v).dispatchEvent('pointerdown', touch)
  await expect(btn(m, 'Edit reward')).toBeVisible()
  await movie(v).dispatchEvent('pointerup', touch)
  await btn(m, 'Edit reward').click()
  await btn(m, '30').click()
  await btn(m, 'Save').click()
  await expect(movie(v)).toContainText('12 of 30')
  await clean(p)
})

test('A tablet keeps Back on one line and centers the Chores heading through rotation at large type', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 834, height: 1210 })
  await openScenario(p, '/?scene=apps&layout=tablet&fit=1&text=largest')
  const v = view(p),
    header = v.locator('.choresPage .pageHeader')
  await btn(v.locator('.appLibrary'), 'Chores').click()
  const back = btn(header, 'Back'),
    add = btn(header, 'Add')
  for (const [width, height] of [
    [834, 1210],
    [1210, 834],
  ]) {
    await p.setViewportSize({ width, height })
    await expect(back).toBeInViewport()
    await expect(add).toBeInViewport()
    await p.evaluate(() => document.fonts.ready)
    expect(
      await back.evaluate((el) => {
        const r = document.createRange()
        r.selectNodeContents(el.lastChild!)
        return r.getClientRects().length
      }),
    ).toBe(1)
    const heading = (await header.getByRole('heading', { name: 'Chores' }).boundingBox())!
    const bar = (await header.boundingBox())!
    expect(Math.abs(heading.x + heading.width / 2 - (bar.x + bar.width / 2))).toBeLessThan(2)
  }
  await back.click()
  await expect(v.locator('.appLibrary')).toBeVisible()
  await clean(p)
})
