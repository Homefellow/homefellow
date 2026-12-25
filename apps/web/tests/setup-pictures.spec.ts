import { readFile } from 'node:fs/promises'
import { test, expect, view, start, btn, dialog, device, clean } from './helpers'

test.describe('Family pictures at setup', () => {
  test.use({ hasTouch: true })
  test('A phone keeps only the fitted portrait in its draft, then both devices see the saved photo', async ({
    page: p,
  }) => {
    await start(p, 'phone', 1420, 960, true)
    const v = view(p),
      m = dialog(v)
    await v.getByLabel('Household name').fill('The Riveras')
    await btn(v, 'Start a household').tap()
    await btn(v, 'You').tap()
    await v.getByLabel('Your name').fill('Sam')
    await btn(v, 'Add').tap()
    const sam = btn(v, /^Sam/)
    await sam.tap()
    await btn(m, 'Dark curly hair, a full beard and a red jumper').tap()
    const file = m.locator('input[type=file]')
    await file.setInputFiles({
      name: 'not-a-picture.txt',
      mimeType: 'text/plain',
      buffer: Buffer.from('fictional'),
    })
    await expect(m.getByRole('alert')).toContainText('picture')
    const photo = await readFile('dist/art/album/sam.jpg')
    const input = { name: 'summer-portrait.jpg', mimeType: 'image/jpeg', buffer: photo }
    await file.setInputFiles(input)
    await expect(btn(m, 'Use photo')).toBeEnabled()
    await p.keyboard.press('Escape')
    await expect(btn(m, 'Dark curly hair, a full beard and a red jumper')).toHaveAttribute(
      'aria-pressed',
      'true',
    )
    await file.setInputFiles(input)
    await m.getByRole('slider', { name: 'Size' }).press('ArrowRight')
    await btn(p, 'Rotate').tap()
    await expect(m.getByRole('slider', { name: 'Size' })).toHaveValue('1.01')
    await btn(m, 'Use photo').tap()
    const preview = m.getByAltText('Fitted picture')
    const cropped = await preview.getAttribute('src')
    expect(cropped).toMatch(/^data:image\/jpeg;base64,/)
    expect(cropped).not.toContain(photo.toString('base64'))
    await btn(m, 'Done').tap()
    await expect(sam.locator('img')).toHaveAttribute('src', cropped!)
    await p.reload()
    await expect(sam.locator('img')).toHaveAttribute('src', cropped!)
    await sam.tap()
    await btn(m, 'Your letter').tap()
    await expect(m.getByAltText('Fitted picture')).toHaveCount(0)
    await p.keyboard.press('Escape')
    await expect(sam.locator('img')).toHaveAttribute('src', cropped!)
    await btn(v, "It's just me").tap()
    await btn(v, 'Not now').tap()
    await btn(v, /^Sam’s (phone|tablet)$/)
      .first()
      .tap()
    await expect(v).toContainText('Device joined')
    await btn(v, /Enter your home|Go to Today/).tap()
    await expect(v.locator('nav')).toBeVisible()
    expect(await p.evaluate(() => Object.values(localStorage).join(' '))).not.toContain(
      'data:image/jpeg',
    )
    for (const i of [0, 1]) {
      await device(p, i)
      await btn(v.locator('nav'), 'Household').tap()
      await expect(btn(v.locator('.familyPortraits'), 'Sam').locator('img')).toHaveAttribute(
        'src',
        cropped!,
      )
    }
    await clean(p)
  })
})

test('Joining lets a new adult fit a picture and keeps the crop on re-entry and on another device', async ({
  page: p,
}) => {
  await start(p, 'tablet', 1430, 1050, true)
  const v = view(p),
    m = dialog(v)
  await btn(v, 'I have an invite').click()
  await btn(v, 'A grown-up').click()
  await btn(v, 'Accept local invite').click()
  await btn(v, 'Someone else').click()
  await v.getByRole('textbox', { name: 'Name' }).fill('Rivera')
  await btn(v, 'Add me').click()
  await btn(v, 'Choose a sample photo').click()
  await btn(v, 'Skipping stones').click()
  await expect(m.getByRole('heading', { name: 'Fit Rivera’s photo' })).toBeVisible()
  await btn(m, 'Cancel').click()
  await expect(v.locator('.joining .line .face img')).toHaveCount(0)
  await btn(v, 'Golden hour').click()
  const zoom = m.getByRole('slider')
  await zoom.press('PageUp')
  await btn(m, 'Use photo').click()
  const added = v.locator('.joining .line .face img').first()
  await expect(added).toHaveAttribute('src', /^data:image\/jpeg;base64,/)
  const src = await added.getAttribute('src')
  await p.reload()
  await expect(v).toContainText('Hi, Rivera.')
  await expect(added).toHaveAttribute('src', src!)
  await btn(v, 'Go to Today').click()
  await device(p, 1)
  await btn(v.locator('nav'), 'Household').click()
  await expect(btn(v.locator('.familyPortraits'), 'Rivera').locator('img')).toHaveAttribute('src', src!)
  await clean(p)
})
