import { devices, type Locator } from '@playwright/test'
import { readFileSync } from 'node:fs'
import { test, expect, start, btn, clean, scene, dialog, view, device, openScenario } from './helpers'

const portraits: { id: string; label: string }[] = JSON.parse(
  readFileSync('../../assets/faces/avatars.json', 'utf8'),
)
const minivan = 'A blue minivan with its lights on'
const bicycle = 'A yellow bicycle with a basket'
const dog = 'A brown-and-white spaniel'
const tray = (m: Locator) => m.locator('.facePicker')
const preview = (m: Locator) => m.locator('.profile img')
const dogLabels = [
  dog,
  'A scruffy grey-and-tan terrier',
  'A big black dog with a grey muzzle',
  'A fawn-and-white whippet',
  'A chocolate-brown puppy',
]
const choices = (m: Locator) =>
  tray(m)
    .locator('button:has(img)')
    .evaluateAll((buttons) => buttons.map((b) => b.getAttribute('aria-label')))

test('Mac picture choices include the visible initial and caption when creating and joining', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 1240, height: 850 })
  for (const [scene, initial, label] of [
    ['parentPicture', 'S', 'Your letter'],
    ['childPicture', 'E', 'Their letter'],
    ['joinPicture', 'A', 'Your letter'],
  ]) {
    await openScenario(p, '/?scene=' + scene + '&layout=mac&fit=1')
    const button = tray(view(p)).locator('button.trayCaption[aria-pressed]')
    await expect(button.locator('.faceLetter')).toHaveText(initial)
    await expect(button).toHaveText(initial + ' ' + label)
    await expect(button).toHaveAccessibleName(initial + ' ' + label)
    await button.press('Space')
    await expect(button).toHaveAttribute('aria-pressed', 'true')
    await clean(p)
  }
})

test.describe('Phone portraits', () => {
  test.use({ hasTouch: true, isMobile: true })
  test('Choose a painted bike for Biscuit through All faces. The preview is private until save and can be cleared across devices', async ({
    page: p,
  }, info) => {
    await start(p, 'auto', 390, 844)
    async function switchPhone(index: number, open = false) {
      await btn(p, 'Preview controls').tap()
      await device(p, index)
      if (open) await scene(p, 'biscuit')
      await btn(p, 'Hide controls').tap()
    }
    const v = view(p),
      m = dialog(v),
      page = v.locator('.entityPage')
    await btn(v.locator('nav'), 'Household').tap()
    await btn(v.locator('.home .cast'), 'Biscuit').tap()
    await btn(page, 'Change picture').tap()
    await expect(m).toHaveAccessibleName('A picture for Biscuit')
    await expect(btn(m, 'Their letter')).toHaveAttribute('aria-pressed', 'false')
    await expect(btn(m, 'Add a photo')).toBeInViewport()
    expect(await choices(m)).toEqual(dogLabels)
    await expect(btn(m, dog)).toHaveAttribute('aria-pressed', 'true')
    await expect(btn(m, 'Save')).toBeDisabled()
    await p.screenshot({ path: info.outputPath('dog.png'), animations: 'disabled' })
    await btn(m, 'All faces').tap()
    await expect(m).toHaveAccessibleName('All faces')
    const groups = m.locator('section').getByRole('heading')
    await expect(groups.first()).toHaveText('Animals')
    const labels = await m
      .locator('button:has(img)')
      .evaluateAll((list) => list.map((b) => b.getAttribute('aria-label')).sort())
    expect(labels).toEqual(
      portraits
        .filter((f) => f.id !== 'thing-01')
        .map((f) => f.label)
        .sort(),
    )
    expect(labels.length).toBe(87)
    await expect(m.locator('img[src$="thing-01.jpg"]')).toHaveCount(0)
    await expect
      .poll(() =>
        m
          .locator('button img')
          .evaluateAll((images) => images.every((i) => (i as HTMLImageElement).naturalWidth > 0)),
      )
      .toBe(true)
    await expect(btn(m, dog)).toHaveAttribute('aria-pressed', 'true')
    await p.screenshot({ path: info.outputPath('groups.png'), animations: 'disabled' })
    await btn(m, 'Cancel').tap()
    await expect(btn(m, 'Save')).toBeDisabled()
    await btn(m, 'All faces').tap()
    await btn(m, bicycle).tap()
    await expect(preview(m)).toHaveAttribute('src', /vehicle-bike.jpg$/)
    await expect(btn(m, bicycle)).toHaveAttribute('aria-pressed', 'true')
    await switchPhone(1, true)
    await expect(preview(page)).toHaveAttribute('src', /animal-01.jpg$/)
    await switchPhone(0)
    await expect(preview(m)).toHaveAttribute('src', /vehicle-bike.jpg$/)
    await btn(m, 'Save').tap()
    await expect(preview(page)).toHaveAttribute('src', /vehicle-bike.jpg$/)
    await switchPhone(1)
    await expect(preview(page)).toHaveAttribute('src', /vehicle-bike.jpg$/)
    await p.reload()
    await switchPhone(1, true)
    await btn(page, 'Change picture').tap()
    expect(await choices(m)).toEqual([bicycle, ...dogLabels])
    await btn(m, 'Their letter').tap()
    await btn(m, 'Save').tap()
    await expect(preview(page)).toHaveCount(0)
    await switchPhone(0)
    await expect(preview(page)).toHaveCount(0)
    await clean(p)
  })
  test('Your letter and age groups follow the device owner and the child. Large text keeps the last group reachable', async ({
    page: p,
  }, info) => {
    await p.setViewportSize({ width: 320, height: 568 })
    await openScenario(p, '/?scene=sam&layout=phone&fit=1&text=largest')
    const v = view(p),
      m = dialog(v)
    await btn(v, 'Change picture').tap()
    await expect(btn(m, 'Your letter')).toHaveAttribute('aria-pressed', 'false')
    const adult = 'Dark curly hair, a full beard and a red jumper',
      child = 'Curly brown hair and a mustard jumper'
    expect((await choices(m))[0]).toBe(adult)
    await expect(btn(m, child)).toHaveCount(0)
    await btn(m, 'Your letter').tap()
    await expect(btn(m, 'Your letter')).toHaveAttribute('aria-pressed', 'true')
    await btn(m, 'Cancel').tap()
    await expect(preview(v.locator('.entityPage'))).toHaveAttribute('src', /person-04.jpg$/)
    await openScenario(p, '/?scene=eli&layout=phone&fit=1&text=largest')
    await btn(v, 'Change picture').tap()
    await expect(btn(m, 'Their letter')).toBeVisible()
    expect((await choices(m))[0]).toBe(child)
    await expect(btn(m, adult)).toHaveCount(0)
    await btn(m, 'All faces').tap()
    await expect(m.locator('section').getByRole('heading').first()).toHaveText('Children')
    const last = m.locator('button:has(img)').last()
    await last.scrollIntoViewIfNeeded()
    await expect(last).toBeInViewport({ ratio: 0.95 })
    const label = (await last.getAttribute('aria-label'))!
    await p.screenshot({ path: info.outputPath('last.png'), animations: 'disabled' })
    await last.tap()
    await expect(btn(m, label)).toHaveAttribute('aria-pressed', 'true')
    await btn(m, 'Save').tap()
    await btn(v, 'Undo').tap()
    await expect(preview(v.locator('.entityPage'))).toHaveAttribute('src', /person-01.jpg$/)
    await clean(p)
  })
})
for (const layout of ['mac', 'tablet'])
  test(
    layout +
      ' car tray includes the painted van. All faces works from the keyboard and Escape preserves the draft',
    async ({ page: p }, info) => {
      await p.setViewportSize(
        layout === 'mac' ? { width: 1240, height: 850 } : { width: 1024, height: 1366 },
      )
      await openScenario(p, '/?scene=honda&layout=' + layout + '&fit=1')
      const v = view(p),
        m = dialog(v)
      await btn(v, 'Change picture').click()
      const van = btn(m, minivan)
      await expect(van).toBeVisible()
      await expect(btn(m, bicycle)).toHaveCount(0)
      await van.press('Space')
      await expect(preview(m)).toHaveAttribute('src', /vehicle-van.jpg$/)
      await m.screenshot({ path: info.outputPath('van.png'), animations: 'disabled' })
      await btn(m, 'All faces').press('Enter')
      await expect(m.locator('section').getByRole('heading').first()).toHaveText(
        layout === 'mac' ? 'Grown-ups' : 'Cars and bikes',
      )
      await p.keyboard.press('Escape')
      await expect(van).toHaveAttribute('aria-pressed', 'true')
      await btn(m, 'Save').click()
      const page = v.locator('.entityPage')
      await expect(preview(page)).toHaveAttribute('src', /vehicle-van.jpg$/)
      await btn(v, 'Undo').click()
      await expect(preview(page)).toHaveAttribute('src', /thing-vehicle-suv.jpg$/)
      await clean(p)
    },
  )
test.describe('Android faces', () => {
  test.use({ userAgent: devices['Pixel 7'].userAgent, hasTouch: true, isMobile: true })
  test('Pet kind filters the painted tray as a draft changes. Selecting a different group survives Save and Undo', async ({
    page: p,
  }, info) => {
    await p.setViewportSize({ width: 360, height: 740 })
    await openScenario(p, '/?scene=addDog&layout=phone&fit=1')
    const v = view(p),
      m = dialog(v)
    expect(await choices(m)).toEqual(dogLabels)
    await btn(m, 'Cat').tap()
    expect(await choices(m)).toEqual([
      'A tabby cat',
      'A black cat',
      'A ginger cat',
      'A fluffy white-and-grey cat',
    ])
    await btn(m, 'A tabby cat').tap()
    await btn(m, 'All faces').tap()
    await expect(m.locator('section').getByRole('heading').first()).toHaveText('Animals')
    await btn(m, 'A tortoise').tap()
    await expect(btn(m, 'A tortoise')).toHaveAttribute('aria-pressed', 'true')
    await btn(m, 'Their letter').scrollIntoViewIfNeeded()
    await p.screenshot({ path: info.outputPath('draft.png'), animations: 'disabled' })
    await btn(m, 'Add Pepper').tap()
    await expect(preview(v.locator('.entityPage'))).toHaveAttribute('src', /animal-11.jpg$/)
    await btn(v, 'Undo').tap()
    await expect(v.locator('.entityPage')).toHaveCount(0)
    await clean(p)
  })
})
