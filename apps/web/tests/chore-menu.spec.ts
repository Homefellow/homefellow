import { openScenario, btn, clean, device, dialog, expect, scene, start, test, view } from './helpers'
import type { Locator } from '@playwright/test'

const feed = (v: Locator) => btn(v.locator('.children'), /^Feed Biscuit/)
const stars = (v: Locator) => v.getByRole('region', { name: 'Eli’s chores' }).locator('.stars')

test('Chore shortcut edits one saved weekday, removes and undoes across devices', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  await scene(p, 'chores')
  await feed(v).click({ button: 'right' })
  await btn(m, 'Edit chore').click()
  await btn(m, 'Some days').click()
  await expect(btn(m, 'Friday')).toHaveAttribute('aria-pressed', 'true')
  await btn(m, 'Wednesday').click()
  await btn(m, 'Every day').click()
  await btn(m, 'Some days').click()
  await expect(btn(m, 'Wednesday')).toHaveAttribute('aria-pressed', 'false')
  await expect(btn(m, 'Friday')).toHaveAttribute('aria-pressed', 'true')
  await btn(m, 'Once a week').click()
  await expect(btn(m, 'Monday')).toHaveAttribute('aria-pressed', 'true')
  await expect(btn(m, 'Friday')).toHaveAttribute('aria-pressed', 'false')
  await m.getByLabel('Name').fill('Feed Biscuit before school')
  await btn(m, 'Save').click()
  await expect(feed(v)).toContainText('before school')
  await expect(feed(v)).toHaveAttribute('aria-pressed', 'false')
  await expect(stars(v)).toHaveText('12')
  await device(p, 1)
  await scene(p, 'chores')
  await feed(v).press('Shift+F10')
  await btn(m, 'Edit chore').click()
  await expect(btn(m, 'Once a week')).toHaveAttribute('aria-pressed', 'true')
  await btn(m, 'Remove chore').click()
  await expect(m).toContainText('stars it earned stay')
  await btn(m, 'Cancel').click()
  await expect(m.getByLabel('Name')).toHaveValue('Feed Biscuit before school')
  await btn(m, 'Cancel').click()
  await feed(v).press('Shift+F10')
  await btn(m, 'Remove chore').click()
  await expect(feed(v)).toHaveCount(0)
  await btn(v, 'Undo').click()
  await expect(feed(v)).toBeVisible()
  await device(p, 0)
  await expect(feed(v)).toContainText('before school')
  await expect(stars(v)).toHaveText('12')
  await clean(p)
})

test('A touch hold opens actions without awarding a star and only for adults', async ({ page: p }) => {
  await start(p, 'tablet')
  const v = view(p),
    m = dialog(v)
  await scene(p, 'chores')
  const row = v.locator('.choreRow').filter({ hasText: 'Feed Biscuit' })
  const touch = {
    pointerType: 'touch',
    pointerId: 2,
    isPrimary: true,
    button: 0,
    clientX: 230,
    clientY: 295,
  }
  await row.dispatchEvent('pointerdown', touch)
  await expect(btn(m, 'Edit chore')).toBeVisible()
  await row.dispatchEvent('pointerup', touch)
  await row.dispatchEvent('click', { detail: 1 })
  await btn(m, 'Close').click()
  await expect(feed(v)).toHaveAttribute('aria-pressed', 'false')
  await expect(stars(v)).toHaveText('12')
  for (const i of [2, 3]) {
    await device(p, i)
    await scene(p, 'chores')
    await expect(feed(v)).not.toHaveAttribute('aria-keyshortcuts', 'Shift+F10')
    await feed(v).click({ button: 'right' })
    await feed(v).press('Shift+F10')
    await expect(m).toHaveCount(0)
    await expect(feed(v)).toHaveAttribute('aria-pressed', 'false')
    await expect(stars(v)).toHaveText('12')
  }
  await clean(p)
})

test('New reward picks a child or the family and preserves drafts when cancelling removal', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  await scene(p, 'chores')
  await btn(v, 'New reward').click()
  await m.getByLabel('Name').fill('At the park')
  await expect(btn(m, 'Add reward')).toBeDisabled()
  await expect(btn(m, '15')).toHaveAttribute('aria-pressed', 'true')
  await btn(m, 'Eli').click()
  await expect(m).toContainText('Movie night')
  await btn(m, 'Everyone’s together').click()
  await expect(m).toContainText('A day at the lake')
  await btn(m, 'Park').click()
  await btn(m, 'Add reward').click()
  await btn(v, 'Edit At the park').click()
  await expect(btn(m, 'Park')).toHaveAttribute('aria-pressed', 'true')
  await m.getByLabel('Name').fill('At the park with Biscuit')
  await btn(m, 'Remove reward').click()
  await expect(m).toContainText('Stop saving for At the park')
  await p.keyboard.press('Escape')
  await expect(m.getByLabel('Name')).toHaveValue('At the park with Biscuit')
  await btn(m, 'Remove reward').click()
  await btn(m, 'Remove reward').click()
  await expect(btn(v, 'Edit At the park')).toHaveCount(0)
  await btn(v, 'Undo').click()
  await expect(btn(v, 'Edit At the park')).toBeVisible()
  await clean(p)
})

test('One tick can reach both the child and whole family rewards, in that order', async ({
  page: p,
}) => {
  test.setTimeout(60_000)
  await start(p, 'mac')
  await scene(p, 'chores')
  const v = view(p),
    m = dialog(v),
    eli = v.getByRole('region', { name: 'Eli’s chores' })
  for (const [reward, target] of [
    ['Movie night', '20'],
    ['A day at the lake', '30'],
  ]) {
    await btn(v, 'Edit ' + reward).click()
    await btn(m, target).click()
    await btn(m, 'Save').click()
  }
  await btn(eli, /^Make the bed/).click()
  for (const job of ['Sweep the porch', 'Collect the mail', 'Tidy the den']) {
    await btn(v, 'New chore').click()
    await m.getByLabel('Name').fill(job)
    await btn(m, 'Eli').click()
    await btn(m, '3 stars').click()
    await btn(m, 'Add chore').click()
    await expect(m).toHaveCount(0)
    await btn(eli, new RegExp('^' + job)).click()
  }
  await expect(m).toContainText('Eli reached movie night')
  await expect(btn(m, 'Next reward')).toBeFocused()
  await btn(m, 'Next reward').click()
  await expect(m).toContainText('A day at the lake, together')
  await expect(btn(m, 'Back to chores')).toBeFocused()
  await p.keyboard.press('Enter')
  await expect(stars(v)).toHaveText('22')
  await expect(m).toHaveCount(0)
  await expect(v.locator('.rewardPreview')).toHaveCount(0)
  await clean(p)
})

test('Touch reward fills the display on rotation, and the Mac keeps the stars beside its message', async ({
  page: p,
}) => {
  await p.emulateMedia({ reducedMotion: 'reduce' })
  await p.setViewportSize({ width: 320, height: 568 })
  await openScenario(p, '/?scene=rewardReached&layout=phone&fit=1')
  await expect(view(p).locator('.device')).toBeVisible({ timeout: 15000 })
  const v = view(p),
    m = dialog(v)
  for (const [width, height] of [
    [320, 568],
    [790, 320],
  ]) {
    await p.setViewportSize({ width, height })
    await expect(m).toHaveAccessibleName('Reward reached')
    await expect(m).toHaveCSS('height', height + 'px')
    await expect(m.locator('.fallingStars')).toBeHidden()
    await expect(btn(m, 'Back to chores')).toBeInViewport({ ratio: 1 })
    const photo = await m.locator('.face').boundingBox()
    expect(Math.abs(photo!.x + photo!.width / 2 - width / 2)).toBeLessThan(2)
    await clean(p)
  }
  await btn(m, 'Back to chores').click()
  await expect(stars(v)).toHaveText('15')
  await expect(v.locator('.rewardPreview')).toHaveCount(0)
  await p.emulateMedia({ reducedMotion: 'no-preference' })
  await p.setViewportSize({ width: 1200, height: 800 })
  await openScenario(p, '/?scene=rewardReached&layout=mac&fit=1')
  await expect(view(p).locator('.device')).toBeVisible({ timeout: 15000 })
  await expect(m).toHaveCSS('width', '520px')
  await expect(m).toHaveCSS('height', '440px')
  const starsOnScreen = m.locator('.fallingStars svg')
  await expect(starsOnScreen).toHaveCount(14)
  await expect(starsOnScreen.first()).toHaveCSS('animation-name', 'earnFall')
  expect(
    await starsOnScreen.evaluateAll((els) =>
      els.every(
        (s) => Math.abs(s.parentElement!.clientWidth / 2 - parseFloat(getComputedStyle(s).left)) >= 172,
      ),
    ),
  ).toBeTruthy()
  await btn(m, 'Close').click()
  await expect(m).toHaveCount(0)
  await expect(v.locator('.rewardPreview')).toHaveCount(0)
  await clean(p)
})
