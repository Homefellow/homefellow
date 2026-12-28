import { devices, type Locator } from '@playwright/test'
import {
  btn,
  clean,
  device,
  dialog,
  expect,
  openLists,
  openScenario,
  start,
  test,
  view,
} from './helpers'

test.use({ userAgent: devices['Pixel 7'].userAgent, isMobile: true, hasTouch: true })

async function fits(pane: Locator) {
  await expect(pane).toBeVisible()
  await expect.poll(() => pane.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(2)
}

test('Compact Lists counts the work and exposes Clear with Undo, Share, and private and child boundaries', async ({
  page: p,
}) => {
  await start(p, 'auto', 360, 640)
  const v = view(p),
    m = dialog(v),
    shopping = v.locator('.shopping')
  await openLists(v, true)
  await expect(v.locator('.listIndex .pageHeader')).toContainText('4 lists · 19 to get')
  await btn(v, /^Groceries/).tap()
  await expect(shopping).toContainText('Swipe for options')
  await expect(btn(v, 'Ticked off 4')).toHaveAttribute('aria-expanded', 'false')
  await btn(v, 'Clear').tap()
  await expect(v.locator('.tickedDrawer')).toHaveCount(0)
  await btn(v, 'Undo').tap()
  await btn(v, 'Ticked off 4').tap()
  await expect(v.getByRole('checkbox', { name: 'Bread' })).toBeChecked()
  await btn(v, 'List options').tap()
  await btn(m, 'Share').tap()
  const share = await m.getByLabel('List to share').inputValue()
  expect(share).toContain('Cheddar')
  expect(share).not.toMatch(/Bread|Birthday|Bicycle/)
  await btn(m, 'Close').tap()
  if (await m.isVisible()) await btn(m, 'Close').tap()
  await btn(shopping, 'Back').tap()
  await btn(v, /^Birthday gifts/).tap()
  await btn(v, 'List options').tap()
  await expect(m).toBeVisible()
  await expect(btn(v, 'Share')).toHaveCount(0)
  await btn(m, 'Close').tap()
  await btn(p, 'Preview controls').tap()
  await device(p, 3)
  await btn(p, 'Hide controls').tap()
  await openLists(v, true)
  await btn(v, /^Groceries/).tap()
  await expect(btn(v, 'Ticked off 4')).toBeVisible()
  await expect(shopping).not.toContainText('Swipe for options')
  await expect(btn(v, /^(Clear|List options)$/)).toHaveCount(0)
  await expect(v.locator('.swipeRow')).toHaveCount(0)
  await clean(p)
})

test('Lists retains selection and drafts when a foldable shrinks, rotates, and visits tablet Settings', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 600, height: 935 })
  await openScenario(p, '/?scene=apps&fit=1')
  const v = view(p),
    nav = v.locator('nav'),
    index = v.locator('.listIndex'),
    shopping = v.locator('.shopping')
  const add = shopping.getByLabel('Add to Groceries')
  await btn(v, 'Lists').tap()
  await fits(index)
  await fits(shopping)
  await expect(index).toHaveCSS('width', '300px')
  await add.fill('Oat milk')
  await p.setViewportSize({ width: 390, height: 844 })
  await expect(index).toHaveCount(0)
  await expect(add).toHaveValue('Oat milk')
  await p.setViewportSize({ width: 834, height: 1194 })
  await expect(index).toHaveCSS('width', '417px')
  await btn(index, /^Costco/).tap()
  const costco = shopping.getByLabel('Add to Costco')
  await costco.fill('Oranges')
  await btn(nav, 'Settings').tap()
  await expect(btn(nav, 'Settings')).toHaveAttribute('aria-current', 'page')
  await expect(v.locator('.settingsMenu')).toHaveCSS('width', '417px')
  await btn(v.locator('.settingsMenu'), 'Devices').tap()
  await expect(v.locator('.settingsDetail h2').first()).toHaveText('Devices')
  await p.setViewportSize({ width: 1194, height: 834 })
  await btn(nav, 'Expand sidebar').tap()
  await expect(v.locator('.settingsMenu')).toHaveCSS('width', '360px')
  await btn(nav, 'Settings').tap()
  await btn(nav, 'Planner').tap()
  await btn(nav, 'Apps').tap()
  await expect(costco).toHaveValue('Oranges')
  await btn(shopping, 'Add').tap()
  await expect(shopping.getByRole('checkbox', { name: 'Oranges' })).toBeVisible()
  await btn(index, /^Groceries/).tap()
  await expect(add).toHaveValue('Oat milk')
  await p.setViewportSize({ width: 1280, height: 800 })
  await expect(index).toHaveCSS('width', '412px')
  await expect(btn(shopping, 'Share')).toBeVisible()
  await btn(index, 'Back').tap()
  await expect(v.locator('.appLibrary')).toBeVisible()
  await clean(p)
})

test('Android tablet search, Photos and Address book preserve change of selection from one to two panes and back', async ({
  page: p,
}) => {
  const portrait = { width: 834, height: 1194 },
    landscape = { width: 1194, height: 834 }
  await p.setViewportSize(portrait)
  await openScenario(p, '/?scene=apps&fit=1')
  const v = view(p),
    library = v.locator('.appLibrary')
  const field = library.getByRole('searchbox')
  await field.fill('Costco')
  await btn(library, 'Costco').tap()
  await expect(v.locator('.shopping h1')).toHaveText('Costco')
  await btn(v.locator('.listIndex'), 'Back').tap()
  await expect(field).toHaveValue('Costco')
  await btn(library, 'Clear search').tap()
  await expect(field).toHaveValue('')
  await btn(library, 'Photos').tap()
  await expect(v.locator('.collectionList')).toContainText('3 collections · 13 photos')
  await expect(v.locator('.libraryDetail')).toHaveCount(0)
  await btn(v, /Summer at the lake/).tap()
  await p.setViewportSize(landscape)
  await expect(v.locator('.collectionList')).toHaveCSS('width', '360px')
  await expect(v.locator('.libraryDetail h1')).toHaveText('Summer at the lake')
  await btn(v, /Kitchen frame/).tap()
  await expect(v.locator('.libraryDetail h1')).toHaveText('Kitchen frame')
  await expect(btn(v, 'Add photos')).toBeVisible()
  await p.setViewportSize(portrait)
  await expect(v.locator('.photoCollection h1')).toHaveText('Kitchen frame')
  await btn(v, 'Back').tap()
  await btn(v.locator('.collectionList'), 'Back').tap()
  await btn(library, 'Address book').tap()
  await expect(v.locator('.contactList')).toContainText('7 households')
  await expect(v.locator('.libraryDetail')).toHaveCount(0)
  await p.setViewportSize(landscape)
  await v.locator('.addressLibrary').getByRole('searchbox').fill('Coach')
  await expect(v.locator('.libraryDetail h1')).toHaveText('Coach Dana')
  await fits(v.locator('.contactList'))
  await btn(v, 'Address book options').tap()
  await btn(dialog(v), 'Import CSV').tap()
  await expect(dialog(v).locator('input[type=file]')).toHaveCount(1)
  await btn(dialog(v), 'Cancel').tap()
  await expect(v.locator('.libraryDetail h1')).toHaveText('Coach Dana')
  await btn(v.locator('.contactList'), 'Add a household').tap()
  await expect(dialog(v).getByLabel('Name on the envelope')).toBeVisible()
  await clean(p)
})

test('Address check uses the selected household and the switches update only this year even while browsing 2025', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 1100, height: 760 })
  await openScenario(p, '/?scene=contacts&fit=1')
  const v = view(p),
    index = v.locator('.contactList'),
    detail = v.locator('.contactPage'),
    m = dialog(v)
  await btn(index, '2025').tap()
  await btn(index, /Aunt Sarah/).tap()
  const archived = index.getByRole('group', { name: '2025 cards for Aunt Sarah' })
  const snapshot = await archived
    .locator('button')
    .evaluateAll((rows) => rows.map((b) => b.getAttribute('aria-pressed')))
  await btn(detail, 'Send address check').tap()
  await expect(m.getByRole('textbox')).toHaveValue(/Hi Sarah,.*400 Lake Shore Dr/)
  await btn(m, 'Close').tap()
  const sent = detail.getByRole('switch', { name: 'Sent', exact: true })
  await expect(sent).not.toBeChecked()
  await sent.tap()
  await expect(sent).toBeChecked()
  expect(
    await archived
      .locator('button')
      .evaluateAll((rows) => rows.map((b) => b.getAttribute('aria-pressed'))),
  ).toEqual(snapshot)
  await btn(index, '2026').tap()
  const card = index.getByRole('group', { name: '2026 cards for Aunt Sarah' })
  await expect(btn(card, 'Sent')).toHaveAttribute('aria-pressed', 'true')
  await p.setViewportSize({ width: 390, height: 844 })
  await expect(sent).toBeChecked()
  await btn(detail, 'Back').tap()
  await expect(btn(card, 'Sent')).toHaveAttribute('aria-pressed', 'true')
  await clean(p)
})

test('Largest text fits the grocery drawer, entry and active list above the phone bar', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 320, height: 568 })
  await openScenario(p, '/?scene=groceries&fit=1&text=largest')
  const v = view(p),
    shopping = v.locator('.shopping'),
    drawer = v.locator('.tickedDrawer')
  await fits(shopping)
  const input = shopping.getByLabel('Add to Groceries')
  await input.fill('Red apples')
  await btn(shopping.locator('.addItem'), 'Add').tap()
  await expect(input).toHaveValue('')
  await expect(shopping.getByRole('checkbox', { name: 'Red apples' })).toBeVisible()
  await btn(drawer, 'Ticked off 4').tap()
  await fits(shopping)
  await fits(drawer)
  await expect(drawer.getByRole('checkbox', { name: 'Bread' })).toBeChecked()
  await btn(drawer, 'Ticked off 4').tap()
  await btn(shopping, 'Back').tap()
  await fits(v.locator('.listIndex'))
  await expect(v.locator('.listIndex')).toContainText('4 lists · 20 to get')
  await clean(p)
})
