import { devices, type Page } from '@playwright/test'
import { test, expect, btn, view, clean, dialog, start, openDemo, openLists } from './helpers'

test.use({ userAgent: devices['Pixel 7'].userAgent, hasTouch: true, isMobile: true })

// Leave the browser's own close request enabled and prevent Homefellow's
// keyboard handler from seeing the key. Both engines supply a real
// CloseWatcher. No fake navigation, popstate event or close callback.
async function platformBack(p: Page) {
  await p.addInitScript(() => {
    window.addEventListener(
      'keydown',
      (e) => {
        if (e.key === 'Escape') e.stopImmediatePropagation()
      },
      true,
    )
  })
  return () => p.keyboard.press('Escape')
}

test('Platform Back steps through the intro and unsaved household roster without creating a household', async ({
  page: p,
}) => {
  const back = await platformBack(p)
  await p.setViewportSize({ width: 360, height: 640 })
  await openDemo(p, '/')
  const v = view(p),
    opening = btn(v, 'Explore the Riveras')
  await opening.tap()
  await btn(v, 'Next').tap()
  await expect(v).toContainText('Meet Jo')
  await back()
  await expect(v).toContainText('Meet Sam')
  await back()
  await expect(opening).toBeVisible()
  await btn(v, 'Start a household').tap()
  await v.getByLabel('Household name').fill('The Riveras')
  await btn(v, 'You').tap()
  const field = v.getByLabel('Your name', { exact: true })
  await field.fill('Sam')
  await back()
  await expect(field).toHaveCount(0)
  await expect(v.getByLabel('Household name')).toHaveValue('The Riveras')
  await back()
  await expect(opening).toBeVisible()
  await expect(v.locator('nav')).toHaveCount(0)
  await clean(p)
})

test('Platform Back returns through a kitchen wizard, confirms discard, then leaves each tab once', async ({
  page: p,
}) => {
  const back = await platformBack(p)
  await start(p, 'auto', 390, 844)
  const v = view(p),
    nav = v.locator('nav'),
    m = dialog(v)
  const visits = () => p.evaluate(() => [location.href, history.length])
  const initial = await visits()
  await btn(nav, 'Household').tap()
  const kitchen = v.getByRole('region', { name: 'Kitchen', exact: true })
  await kitchen.locator('.areaToggle').tap()
  await btn(kitchen, 'Fridge').tap()
  await btn(m, 'LG').tap()
  await expect(btn(m, '5 to 10 years')).toBeVisible()
  await back()
  await expect(btn(m, 'LG')).toHaveAttribute('aria-pressed', 'true')
  await back()
  await expect(m).toHaveAccessibleName('Discard changes?')
  await back()
  await expect(btn(m, 'LG')).toHaveAttribute('aria-pressed', 'true')
  await back()
  await btn(m, 'Discard').tap()
  await expect(m).toHaveCount(0)
  await expect(btn(kitchen, 'Fridge')).toBeVisible()
  await back()
  await expect(btn(nav, 'Today')).toHaveAttribute('aria-current', 'page')
  await openLists(v, true)
  await btn(v, /^Groceries/).tap()
  await expect(v.locator('.shopping')).toBeVisible()
  await back()
  await expect(v.locator('.listIndex')).toBeVisible()
  await back()
  await expect(v.locator('.appLibrary')).toBeVisible()
  await back()
  await expect(btn(nav, 'Today')).toHaveAttribute('aria-current', 'page')
  await back()
  expect(await visits()).toEqual(initial)
  await clean(p)
})

test('Platform Back restores a Today query and closes search before leaving the board', async ({
  page: p,
}) => {
  const back = await platformBack(p)
  await start(p, 'auto', 390, 844)
  const v = view(p),
    top = v.locator('.boardHeader')
  await btn(top, 'Search').tap()
  const q = top.getByRole('searchbox')
  await q.fill('Biscuit')
  await btn(v.locator('.placeResults'), 'Biscuit Cocker spaniel').tap()
  await expect(v.locator('.entityPage')).toContainText('Cocker spaniel')
  await back()
  await expect(q).toHaveValue('Biscuit')
  await expect(q).not.toBeFocused()
  await back()
  await expect(q).toHaveCount(0)
  await expect(v.locator('.schedule')).toContainText('Soccer')
  await clean(p)
})

test('Platform Back closes a note, then the event card, on a short landscape tablet', async ({
  page: p,
}) => {
  const back = await platformBack(p)
  await start(p, 'auto', 680, 540)
  const v = view(p),
    m = dialog(v),
    nav = v.locator('nav'),
    dentist = btn(v.locator('.schedule'), /Dentist/)
  await dentist.tap()
  await expect(m).toHaveAttribute('aria-modal', 'false')
  const close = btn(m, 'Close')
  await expect(close).toBeInViewport()
  await close.focus()
  await p.keyboard.press('Shift+Tab')
  await expect(nav.locator(':focus')).toHaveCount(1)
  await p.keyboard.press('Tab')
  await expect(close).toBeFocused()
  await btn(m, 'Add a note').tap()
  await expect(m.getByLabel('Note', { exact: true })).toBeVisible()
  await expect(nav).toHaveJSProperty('inert', true)
  await back()
  await expect(m).toContainText('Dentist')
  await expect(btn(m, 'Add a note')).toBeFocused()
  await expect(nav).toHaveJSProperty('inert', false)
  await back()
  await expect(m).toBeHidden()
  await expect(dentist).toBeFocused()
  await clean(p)
})

test('A direct Ask visit leaves platform Back alone until the visitor opens Chats', async ({
  page: p,
}) => {
  const back = await platformBack(p)
  await p.setViewportSize({ width: 390, height: 844 })
  await openDemo(p, '/?scene=tryAsk&example=trip&inspect=1')
  const v = view(p)
  await expect(v.locator('.demoQuestions button')).toHaveCount(3)
  await back()
  await expect(v.locator('.demoQuestions button')).toHaveCount(3)
  await btn(v, 'Chats').tap()
  await expect(dialog(v)).toContainText('No chats yet')
  await back()
  await expect(dialog(v)).toHaveCount(0)
  await expect(v.locator('.demoQuestions button')).toHaveCount(3)
  await clean(p)
})

test('Kitchen Back closes the menu, day and person filter in order, then returns to Today', async ({
  page: p,
}) => {
  const back = await platformBack(p)
  await p.setViewportSize({ width: 1280, height: 800 })
  await openDemo(p, '/?preview=1&layout=frame&fit=1&scene=today')
  const v = view(p),
    m = dialog(v),
    nav = v.locator('nav')
  await btn(v, 'Eli').tap()
  await expect(v.getByText('Soccer')).toHaveCount(0)
  await btn(v, /Dentist/).tap()
  await expect(v.locator('.frameDay')).toContainText('Dentist')
  await back()
  await expect(v.locator('.frameDay')).toHaveCount(0)
  await expect(btn(v, 'Eli')).toHaveAttribute('aria-pressed', 'true')
  await btn(nav, 'Apps').tap()
  await back()
  await expect(m).toHaveCount(0)
  await expect(btn(v, 'Eli')).toHaveAttribute('aria-pressed', 'true')
  await back()
  await expect(btn(v, 'All')).toHaveAttribute('aria-pressed', 'true')
  await expect(v.getByText('Soccer')).toBeVisible()
  await btn(nav, 'Lists').tap()
  await btn(v, 'Type it').tap()
  await m.getByRole('textbox').fill('Unsaved')
  await back()
  await expect(m).toHaveCount(0)
  await expect(btn(nav, 'Lists')).toHaveAttribute('aria-current', 'page')
  await expect(v).not.toContainText('Unsaved')
  await back()
  await expect(btn(nav, 'Today')).toHaveAttribute('aria-current', 'page')
  await expect(btn(nav, 'Household')).toHaveCount(0)
  await expect(btn(nav, 'Ask')).toHaveCount(0)
  await clean(p)
})

test('An Android browser without CloseWatcher keeps explicit Back and Escape usable', async ({
  page: p,
}) => {
  await p.addInitScript(() => Reflect.deleteProperty(window, 'CloseWatcher'))
  await start(p, 'auto', 390, 844)
  const v = view(p)
  await btn(v.locator('nav'), 'Household').tap()
  await btn(v, 'Search Household').tap()
  await v.getByRole('searchbox').fill('Biscuit')
  await btn(v.locator('.placeResults'), 'Biscuit Cocker spaniel').tap()
  await btn(v, 'Back').tap()
  await expect(v.getByRole('searchbox')).toHaveValue('Biscuit')
  await p.keyboard.press('Escape')
  await expect(v.locator('.areaPanel')).toHaveCount(8)
  await p.keyboard.press('Escape')
  await expect(v.locator('.schedule')).toBeVisible()
  await clean(p)
})

test('A joining copy keeps its identity and calendar choices through Back and reload', async ({
  page: p,
}) => {
  const back = await platformBack(p)
  await start(p, 'auto', 390, 844, true)
  const v = view(p)
  await btn(v, 'I have an invite').tap()
  await btn(v, 'A grown-up').tap()
  await btn(v, 'Accept local invite').tap()
  await btn(v, 'Someone else').tap()
  await v.getByRole('textbox', { name: 'Name' }).fill('Sam')
  await back()
  await expect(v).toContainText('Which one are you?')
  await btn(v, 'Jo').tap()
  await btn(v, 'Next').tap()
  await btn(v, 'Try a sample calendar').tap()
  await v.getByLabel('Family', { exact: true }).selectOption('linked')
  await v.getByLabel('Work', { exact: true }).selectOption('everything')
  await btn(v, 'Continue').tap()
  await expect(v).toContainText('Team meeting')
  await p.reload()
  await expect(v).toContainText('Team meeting')
  await back()
  await expect(v.getByLabel('Family', { exact: true })).toHaveValue('linked')
  await expect(v.getByLabel('Work', { exact: true })).toHaveValue('everything')
  await back()
  await expect(btn(v, 'Try a sample calendar')).toBeVisible()
  await back()
  await expect(v).toContainText('Hi, Jo.')
  await clean(p)
})

test('Closing tablet Photos after folding restores the collection index and the app library', async ({
  page: p,
}) => {
  const back = await platformBack(p)
  await start(p, 'auto', 1194, 834)
  const v = view(p)
  await btn(v.locator('nav'), 'Apps').tap()
  await btn(v.locator('.appLibrary'), 'Photos').tap()
  await btn(v.locator('.collectionList'), /Kitchen frame/).tap()
  await expect(v.locator('.libraryDetail h1')).toHaveText('Kitchen frame')
  await p.setViewportSize({ width: 390, height: 844 })
  // Both layouts have this title. Back closes the whole app in the tablet
  // split view, so wait for the phone navigation stack before pressing it.
  await expect(v.locator('.viewport')).toHaveAttribute('data-layout', 'phone')
  await expect(v.locator('.libraryDetail')).toHaveCount(0)
  await expect(v.locator('.photoCollection h1')).toHaveText('Kitchen frame')
  await back()
  await expect(v.locator('.collectionList')).toContainText('Summer at the lake')
  await back()
  await expect(v.locator('.appLibrary')).toBeVisible()
  await clean(p)
})
