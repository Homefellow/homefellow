import { devices, type Locator } from '@playwright/test'
import { test, expect, btn, view, dialog, openScenario, clean } from './helpers'

const edge = (target: Locator) =>
  target.evaluate((e) => {
    const b = e.getBoundingClientRect()
    return { top: b.top, bottom: b.bottom, width: b.width, left: b.left, right: b.right }
  })
const profile = (v: Locator) => v.locator('.profile')
const picture = (v: Locator) => profile(v).locator('.face')
const heading = (v: Locator) => profile(v).locator('h1')
const side = (v: Locator) => v.locator('.pageSide')
const toolbar = (v: Locator) => v.locator('.entityBar')
const scroller = (v: Locator) => v.locator('.scroll:has(> .entityPage)')

test('Biscuit’s page keeps its linked event action alongside the native quick actions', async ({
  page: p,
}) => {
  await openScenario(p, '/?scene=biscuit&layout=phone&fit=1')
  const v = view(p),
    m = dialog(v)
  await btn(v, 'Add to page').click()
  await expect(m.locator('.sheetBody button')).toHaveText(['To-do about Biscuit', 'Note', 'Detail'])
  await btn(m, 'Detail').click()
  await expect(m).toContainText('Add a detail')
  await p.keyboard.press('Escape')
  await btn(toolbar(v), 'More').click()
  await btn(m, 'Event').click()
  await expect(btn(m, 'Biscuit')).toHaveAttribute('aria-pressed', 'true')
  await m.getByLabel('Title').fill('A walk on the trail')
  await btn(m, 'Add to today').click()
  await expect(m).toHaveCount(0)
  await expect(v.locator('.upcoming')).toContainText('A walk on the trail')
  await btn(v, 'Undo').click()
  await expect(v.locator('.upcoming')).not.toContainText('A walk on the trail')
  await clean(p)
})

test.describe('Household page layouts', () => {
  test.use({ hasTouch: true, isMobile: true })
  for (const large of [false, true])
    test(
      'iPhone and iPad position the portrait, next task and lookup fields using ' +
        (large ? 'larger' : 'standard') +
        ' type',
      async ({ page: p }) => {
        await p.setViewportSize({ width: 390, height: 844 })
        await openScenario(p, '/?scene=biscuit&fit=1' + (large ? '&text=largest' : ''))
        const v = view(p)
        const face = picture(v),
          name = heading(v)
        await expect(name).toHaveText('Biscuit')
        if (large) expect((await edge(face)).bottom).toBeLessThan((await edge(name)).top)
        else {
          await expect(face).toHaveCSS('width', '64px')
          expect((await edge(face)).right).toBeLessThan((await edge(name)).left)
        }
        const wash = v.locator('.pageWash [data-portrait]')
        await expect(wash).toHaveCSS('filter', /blur\(/)
        const page = scroller(v)
        await page.evaluate((el) => (el.scrollTop = el.scrollHeight))
        await expect(btn(toolbar(v), 'Back')).toBeInViewport({ ratio: 0.99 })
        await expect(toolbar(v).locator('.barTitle')).toHaveText('Biscuit')
        await expect(toolbar(v).locator('.barTitle')).toBeVisible()
        await btn(v, 'Add a note').tap()
        await btn(dialog(v), 'Cancel').tap()
        await expect(btn(v, 'Add a note')).toBeInViewport({ ratio: 0.98 })
        await page.evaluate((el) => (el.scrollTop = 0))
        await expect(toolbar(v).locator('.barTitle')).toBeHidden()
        await p.setViewportSize({ width: 834, height: 1194 })
        await expect(v.locator('.viewport.tablet')).toBeVisible()
        await expect(side(v)).toHaveCSS('display', large ? 'contents' : 'flex')
        if (!large) {
          await expect(face).toHaveCSS('width', '112px')
          expect(Math.round((await edge(side(v))).width)).toBe(320)
          await p.setViewportSize({ width: 759, height: 1050 })
          await expect(side(v)).toHaveCSS('display', 'contents')
          await p.setViewportSize({ width: 760, height: 1050 })
          await expect(side(v)).toHaveCSS('display', 'flex')
        }
        await clean(p)
      },
    )
})

test.describe('Android details', () => {
  test.use({ hasTouch: true, isMobile: true, userAgent: devices['Pixel 7'].userAgent })
  test('Phone to tablet to phone preserves the link, the page draft and the actions', async ({
    page: p,
  }) => {
    await p.setViewportSize({ width: 390, height: 844 })
    await openScenario(p, '/?scene=honda&fit=1')
    const v = view(p),
      m = dialog(v),
      bar = toolbar(v)
    await expect(picture(v)).toHaveCSS('width', '64px')
    expect((await edge(picture(v))).right).toBeLessThan((await edge(heading(v))).left)
    await expect(btn(v.locator('.pageLinks'), 'Choose a provider')).toBeVisible()
    await expect(btn(v.locator('.entityFoot'), 'Add to page')).toBeInViewport()
    await btn(v, 'Add to page').tap()
    const todo = btn(m, 'To-do about the Honda')
    await expect(todo).toBeVisible()
    expect((await edge(m)).top).toBeGreaterThan(300)
    await todo.tap()
    await expect(m).toContainText('The Honda')
    await btn(m, 'Cancel').tap()
    await p.setViewportSize({ width: 834, height: 1194 })
    await expect(btn(bar, 'Edit')).toBeVisible()
    await expect(btn(bar, 'Add to page')).toBeVisible()
    await expect(v.locator('.entityFoot')).toHaveCount(0)
    await btn(bar, 'Add to page').tap()
    await expect(btn(m, 'Note')).toBeVisible()
    expect((await edge(m)).top).toBeLessThan(150)
    await btn(m, 'Note').tap()
    const note = m.getByLabel('Note', { exact: true })
    await note.fill('Keep the inspection papers')
    await p.setViewportSize({ width: 360, height: 690 })
    await expect(note).toHaveValue('Keep the inspection papers')
    await btn(m, 'Save').tap()
    await expect(v.locator('.pageNotes')).toContainText('Keep the inspection papers')
    await expect(btn(v.locator('.entityFoot'), 'Add to page')).toBeInViewport()
    await btn(v, 'Undo').tap()
    await expect(v.locator('.pageNotes')).not.toContainText('Keep the inspection papers')
    await clean(p)
  })
  test('Side facts scroll independently, survive a visit to a provider and rejoin the page at the narrow width', async ({
    page: p,
  }) => {
    await p.setViewportSize({ width: 900, height: 479 })
    await openScenario(p, '/?scene=biscuit&fit=1')
    const v = view(p),
      pane = side(v),
      main = scroller(v)
    await expect(pane).toHaveCSS('display', 'contents')
    await expect(btn(v.locator('.entityFoot'), 'Add to page')).toBeInViewport()
    await p.setViewportSize({ width: 900, height: 480 })
    await expect(pane).toHaveCSS('width', '360px')
    await expect(pane).toHaveCSS('height', '480px')
    const before = await edge(pane)
    const scroll = (l: Locator) => l.evaluate((e) => e.scrollTop)
    await main.evaluate((el) => (el.scrollTop = el.scrollHeight))
    await expect(toolbar(v).locator('.barTitle')).toBeVisible()
    await expect(btn(toolbar(v), 'Back')).toBeInViewport()
    expect(await edge(pane)).toEqual(before)
    const y = await scroll(main)
    expect(y).toBeGreaterThan(0)
    await pane.evaluate((el) => (el.scrollTop = el.scrollHeight))
    await expect.poll(() => scroll(pane)).toBeGreaterThan(0)
    expect(await scroll(main)).toBe(y)
    await btn(pane, 'Add a detail').tap()
    await expect(dialog(v)).toContainText('Add a detail')
    await p.keyboard.press('Escape')
    await btn(pane, /^Paws & Claws/).scrollIntoViewIfNeeded()
    await expect.poll(() => scroll(main)).toBe(y)
    const sideY = await scroll(pane)
    await btn(pane, /^Paws & Claws/).tap()
    await expect(heading(v)).toHaveText('Paws & Claws')
    await btn(toolbar(v), 'Back').tap()
    await expect(heading(v)).toHaveText('Biscuit')
    await expect.poll(() => scroll(main)).toBe(y)
    await expect.poll(() => scroll(pane)).toBe(sideY)
    await p.setViewportSize({ width: 840, height: 510 })
    await expect(pane).toHaveCSS('display', 'contents')
    await expect(btn(v.locator('.entityFoot'), 'Add to page')).toBeInViewport()
    await btn(v.locator('.pageLinks'), /^Paws & Claws/).tap()
    await expect(heading(v)).toHaveText('Paws & Claws')
    await clean(p)
  })
})
