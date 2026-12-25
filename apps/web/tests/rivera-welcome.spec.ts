import { test, expect, view, btn, clean } from './helpers'

const chapters = ['Meet Sam', 'Meet Jo', 'Eli & Nora', 'And Biscuit', 'The week ahead']
test('Meet the Riveras leads into the real household, and reload resumes it directly', async ({
  page: p,
}) => {
  const art: string[] = [],
    requests: string[] = []
  p.on('request', (r) => {
    const path = new URL(r.url()).pathname
    if (path.startsWith('/art/riveras/')) art.push(path)
    if (/^\/(ask\/|voice\/|prepare\.js)/.test(path)) requests.push(path)
  })
  await p.setViewportSize({ width: 390, height: 844 })
  await p.goto('/')
  const v = view(p)
  await expect(btn(p, 'Explore the Riveras')).toBeVisible()
  expect(art).toEqual([])
  await btn(p, 'Explore the Riveras').click()
  const intro = v.getByRole('region', { name: 'Meet the Riveras' })
  for (const [i, title] of chapters.entries()) {
    await expect(intro.getByRole('heading')).toHaveText(title)
    await expect(intro.getByRole('img')).toHaveCount(1)
    await intro.getByRole('img').evaluate((el: HTMLImageElement) => el.decode())
    await expect(intro.locator('.here')).toHaveCount(1)
    if (i === 0) await expect(intro).toContainText('Pack Eli’s swim bag')
    if (i === 1) await expect(intro).toContainText('Parent-teacher evening')
    if (i === 2) await expect(intro).toContainText('Movie night')
    if (i === 3) await expect(intro).toContainText('Biscuit’s groomer')
    if (i === 4) await expect(intro).toContainText('Pack a lunch for Eli')
    await clean(p)
    if (i !== 4) await btn(intro, 'Next').click()
  }
  expect(new Set(art).size).toBe(5)
  expect(requests).toEqual([])
  await btn(intro, 'Open Homefellow').click()
  await expect(v.getByText('Dentist').first()).toBeVisible({ timeout: 20000 })
  expect(requests).toEqual(['/prepare.js'])
  await btn(v, 'Calendar').click()
  await expect(btn(v, /Eli’s field trip/)).toBeVisible()
  await expect(btn(v, /Pack a lunch/)).toBeVisible()
  art.length = 0
  await p.reload()
  await expect(v.getByText('Dentist').first()).toBeVisible({ timeout: 20000 })
  await expect(intro).toHaveCount(0)
  expect(art).toEqual([])
  await clean(p)
})

test('Keyboard, Back and skip keep a typed name and let you leave before starting the demo', async ({
  page: p,
}) => {
  await p.goto('/')
  const v = view(p)
  const name = v.getByLabel('Household name')
  const explore = btn(v, 'Explore the Riveras')
  await name.fill('The Cedars')
  await explore.press('Enter')
  await expect(v.getByRole('heading')).toHaveText(chapters[0])
  await p.keyboard.press('ArrowRight')
  await expect(v.getByRole('heading')).toHaveText(chapters[1])
  await p.keyboard.press('ArrowLeft')
  await btn(v, 'Back').click()
  await expect(explore).toBeFocused()
  await expect(name).toHaveValue('The Cedars')
  await explore.click()
  await btn(v, 'Next').click()
  await p.keyboard.press('Escape')
  await expect(name).toHaveValue('The Cedars')
  await btn(v, 'Start a household').click()
  await expect(v.getByText('Who lives here?')).toBeVisible()
  await expect(v.locator('.riveraWelcome')).toHaveCount(0)
  await clean(p)
})

test.describe('Touch introduction', () => {
  test.use({ hasTouch: true, isMobile: true, reducedMotion: 'reduce', colorScheme: 'dark' })
  test('swipe either way, rotate and enter from the short screen', async ({ page: p }) => {
    await p.setViewportSize({ width: 320, height: 568 })
    await p.goto('/?scene=welcome')
    const v = view(p)
    await btn(v, 'Explore the Riveras').tap()
    const slide = v.locator('.riveraWelcome')
    const swipe = async (toLeft: boolean) => {
      const art = await slide.locator('figure').boundingBox()
      if (!art) throw Error('Missing family illustration')
      const x = art.x + art.width * (toLeft ? 0.8 : 0.2),
        y = art.y + art.height / 2
      await p.mouse.move(x, y)
      await p.mouse.down()
      await p.mouse.move(x + (toLeft ? -95 : 95), y + 4, { steps: 6 })
      await p.mouse.up()
    }
    await swipe(true)
    await expect(slide.getByRole('heading')).toHaveText('Meet Jo')
    await swipe(false)
    await expect(slide.getByRole('heading')).toHaveText('Meet Sam')
    for (const [i, title] of chapters.entries()) {
      await p.setViewportSize(i % 2 ? { width: 568, height: 320 } : { width: 320, height: 568 })
      await expect(slide.getByRole('heading')).toHaveText(title)
      await p.evaluate(() => document.fonts.ready)
      await expect(btn(v, 'Back')).toBeInViewport({ ratio: 1 })
      await expect(btn(v, i === 4 ? 'Open Homefellow' : 'Next')).toBeInViewport({ ratio: 1 })
      await expect(slide.locator('img[aria-hidden=false]')).toHaveCSS('transition-duration', '0s')
      await expect
        .poll(() => slide.locator('.riveraBody').evaluate((e) => e.scrollHeight - e.clientHeight))
        .toBeLessThanOrEqual(1)
      if (i < 4) await btn(v, 'Next').tap()
    }
    await btn(v, 'Back').tap()
    await btn(v, 'Skip intro').tap()
    await expect(v.getByText('Dentist').first()).toBeVisible({ timeout: 20000 })
    await clean(p)
  })
})
