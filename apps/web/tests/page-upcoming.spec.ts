import { devices, type Locator } from '@playwright/test'
import { test, expect, btn, view, clean, start, dialog, scene, openScenario } from './helpers'

const grooming = 'Take Biscuit to the groomer'
const due = 'Every 8 weeks, next the week of December 13'
const next = 'Every 8 weeks, next the week of February 7'
const after = 'Done today. Next, the week of February 7.'
const fill = (meter: Locator) =>
  meter.locator('i').evaluateAll((parts) => parts.map((p) => parseFloat((p as HTMLElement).style.width)))

test('A repeating check on a provider page pins the next week locally. The other device sees the new date and both follow Undo', async ({
  page: p,
}) => {
  await start(p, 'phone', 1480, 988)
  await btn(p, 'Side by side').click()
  await p.getByLabel('Second device').selectOption('1')
  const sam = view(p),
    jo = p.locator('.pane[data-device="1"]')
  const current = sam.locator('.nextUp'),
    meter = current.locator('.rhythm')
  const check = current.getByRole('checkbox')
  for (const device of [sam, jo]) {
    await btn(device.locator('.boardHeader'), 'Search').click()
    await device.getByRole('searchbox').fill('Paws')
    await btn(device.locator('.placeResults'), /^Paws & Claws/).click()
    await expect(device.locator('.nextUp')).toContainText(due)
  }
  await expect(meter).toContainText('Last done October 24')
  await expect(meter).toContainText('Every 8 weeks')
  const bars = await fill(meter)
  expect(bars.slice(0, 7)).toEqual(Array(7).fill(100))
  expect(bars[7]).toBeCloseTo((100 * 2) / 7, 2)
  await check.click()
  await expect(check).toBeChecked()
  await expect(check).toBeDisabled()
  await expect(current).toContainText(after)
  await expect(meter).toContainText('Today')
  expect(await fill(meter)).toEqual(Array(8).fill(0))
  const other = jo.locator('.nextUp')
  await expect(other).toContainText(next)
  await expect(other).not.toContainText(after)
  await expect(other.getByRole('checkbox')).not.toBeChecked()
  await btn(sam, 'Undo').click()
  await expect(check).not.toBeChecked()
  await expect(other).toContainText(due)
  expect(await fill(meter)).toEqual(bars)
  await check.click()
  await expect(other).toContainText(next)
  await p.reload()
  await scene(p, 'paws')
  await expect(view(p).locator('.nextUp')).toContainText(next)
  await expect(view(p).locator('.rhythm')).toContainText('Last done December 14')
  await scene(p, 'biscuit')
  await expect(view(p).locator('.upcoming')).toContainText(next)
  await expect(view(p).locator('.upcoming')).toContainText('Book Biscuit’s grooming')
  await clean(p)
})

for (const layout of ['phone', 'tablet', 'mac']) {
  test(
    layout +
      ' opens the six remaining entries for Eli, with a linked task, field trip, calendar stripe and one birthday',
    async ({ page: p }) => {
      await start(p, layout)
      await scene(p, 'eli')
      const v = view(p),
        m = dialog(v),
        coming = v.locator('.upcoming'),
        rest = v.locator('.allComing')
      await expect(coming.locator('.nextUp')).toContainText('Dentist')
      await expect(coming.locator('.nextUp')).toContainText('Today, 9 am · Dr. Lee')
      await expect(coming.locator('.pageRule').first()).toHaveCSS('background-color', 'rgb(63, 138, 78)')
      await expect(coming.locator('.activity')).toHaveCount(4)
      await expect(btn(coming, 'Pack Eli’s swim bag')).toHaveAccessibleDescription('Due today · Sam')
      await btn(coming, 'See all 6').click()
      await expect(rest.locator('.activity')).toHaveCount(6)
      await expect(rest).not.toContainText('Dentist')
      await expect(rest.locator('.birthday')).toHaveCount(1)
      await expect(rest.locator('.birthday')).toContainText('Turns 9')
      await btn(rest, /^Eli’s field trip/).click()
      await expect(m).toContainText('Science Museum')
      await p.keyboard.press('Escape')
      await expect(rest).toBeVisible()
      await btn(rest, /^Pack a lunch/).click()
      await expect(m.locator('h1')).toHaveText('Pack a lunch for Eli')
      await p.keyboard.press('Escape')
      await btn(v, layout === 'mac' ? 'Close' : 'Back').click()
      await expect(coming).toBeVisible()
      await clean(p)
    },
  )
}

test('Swift date leaves use the due day while the repeating task line describes its target week', async ({
  page: p,
}) => {
  await openScenario(p, '/?layout=phone&scene=biscuit&fit=1')
  const v = view(p),
    rest = v.locator('.upcoming .activity')
  await expect(rest.nth(1)).toContainText('Biscuit’s grooming')
  await expect(rest.nth(2)).toContainText(due)
  await expect(rest.nth(2).locator('time')).toHaveAttribute('datetime', '2026-12-19')
  await btn(rest.nth(2), /^Open Take Biscuit/).click()
  await expect(dialog(v)).toContainText(grooming)
  await clean(p)
})

test.describe('A short touch screen', () => {
  test.use({ hasTouch: true, isMobile: true })
  test('Today, the checkbox and task title stay readable and separately tappable at the largest size', async ({
    page: p,
  }) => {
    await p.setViewportSize({ width: 320, height: 568 })
    await openScenario(p, '/?scene=eli&layout=phone&fit=1&text=largest')
    const v = view(p),
      title = 'Pack Eli’s swim bag',
      row = v.locator('.upcoming .activity').filter({ hasText: title })
    const leaf = row.locator('.openLeaf'),
      tick = row.getByRole('checkbox')
    await expect(leaf.locator('time')).toHaveAttribute('datetime', '2026-12-14')
    await expect(leaf.locator('small')).toHaveText('Today')
    expect((await btn(row, title).boundingBox())!.width).toBeGreaterThan(190)
    for (const open of [leaf, btn(row, title)]) {
      await open.tap()
      await expect(dialog(v)).toContainText(title)
      await p.keyboard.press('Escape')
      await expect(dialog(v)).toHaveCount(0)
    }
    await tick.tap()
    await btn(v, 'Undo').tap()
    await expect(tick).not.toBeChecked()
    await clean(p)
  })
  test('Completing a repeat at the largest type size shows the next date and Undo together', async ({
    page: p,
  }) => {
    await p.setViewportSize({ width: 320, height: 568 })
    await openScenario(p, '/?scene=paws&layout=phone&fit=1&text=largest')
    const v = view(p),
      task = v.locator('.nextUp .todoRow')
    await task.getByRole('checkbox').tap()
    await expect(task.locator('small')).toHaveText(after)
    await expect(task.locator('small')).toBeInViewport({ ratio: 0.98 })
    await expect(btn(v, 'Undo')).toBeInViewport({ ratio: 0.98 })
    await btn(v, 'Undo').tap()
    await expect(task).toContainText(due)
    await clean(p)
  })
})

test.describe('Android page schedule', () => {
  test.use({ userAgent: devices['Pixel 7'].userAgent, hasTouch: true, isMobile: true })
  test('Use the target week for both the date and the position, and open an event from the full sheet', async ({
    page: p,
  }) => {
    await p.setViewportSize({ width: 390, height: 844 })
    await openScenario(p, '/?scene=biscuit&fit=1')
    const v = view(p),
      rest = v.locator('.upcoming .activity')
    await expect(rest.nth(1)).toContainText(due)
    await expect(rest.nth(1).locator('time')).toHaveAttribute('datetime', '2026-12-13')
    await expect(rest.nth(2)).toContainText('Biscuit’s grooming')
    await btn(rest.nth(1), grooming).tap()
    await expect(dialog(v)).toContainText('Book an appointment')
    await p.keyboard.press('Escape')
    await openScenario(p, '/?scene=eli&fit=1')
    await btn(v, 'See all 6').tap()
    const more = dialog(v)
    await expect(more).toHaveAccessibleName('Coming up')
    await btn(more, /^Eli’s field trip/).tap()
    await expect(more).toContainText('Science Museum')
    await p.keyboard.press('Escape')
    await expect(more).toHaveCount(0)
    await expect(btn(v, 'See all 6')).toBeVisible()
    await clean(p)
  })
})
