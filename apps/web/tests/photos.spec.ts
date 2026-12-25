import { test, expect, view, start, btn, scene, device, clean, dialog } from './helpers'
import { unzipSync, strFromU8 } from 'fflate'
import { readFile } from 'node:fs/promises'
test('Build a photo collection, add and like from separate phones, remove and undo', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Household').click()
  await btn(v, 'Photos').click()
  await btn(v, 'New collection').click()
  await m.getByLabel('Title').fill('At home')
  await m.getByLabel('Year').selectOption('2026')
  await m.getByLabel('Note').fill('A family portrait')
  await btn(m, 'Create').click()
  await btn(v, 'Add photos').first().click()
  await btn(m, /Sam Choose/).click()
  await btn(m, /Golden hour Choose/).click()
  await m.getByLabel('Caption for Golden hour').fill('An evening walk')
  await btn(m, 'Add 2').click()
  await expect(v.locator('.photoGrid img')).toHaveCount(2)
  await btn(v, /^Like An evening walk/).click()
  await device(p, 1)
  await scene(p, 'photos')
  await btn(v, /^At home/).click()
  await expect(v).toContainText('A family portrait')
  await btn(v, /^Like An evening walk/).click()
  await btn(v, 'Add photos').click()
  await btn(m, /Jo Choose/).click()
  await btn(m, 'Add 1').click()
  // Leaving the device cancels an in-flight import. Wait for Jo’s save before checking Sam.
  await expect(m).toHaveCount(0)
  await expect(v.locator('.photoGrid img')).toHaveCount(3)
  await device(p, 0)
  await expect(v.locator('.photoGrid img')).toHaveCount(3)
  await btn(v, 'An evening walk').click()
  await expect(m).toContainText('Sam and Jo like this')
  await expect(m).toContainText('Picked by Sam')
  await btn(m, 'Take out').click()
  await expect(v.locator('.photoGrid img')).toHaveCount(2)
  await btn(v, 'Undo').click()
  await expect(v.locator('.photoGrid img')).toHaveCount(3)
  await btn(v, 'Show').click()
  await btn(m, 'Group shots').click()
  await expect(v.locator('.photoGrid img')).toHaveCount(1)
  await btn(v, 'More').click()
  await btn(m, 'Edit').click()
  await m.getByLabel('Title').fill('At home again')
  await btn(m, /Frame Shown/).click()
  await btn(m, 'Save').click()
  await expect(v.locator('header')).toContainText('At home again')
  await expect(v.locator('header')).toContainText('Frame')
  await btn(v, 'More').click()
  await btn(m, 'Remove').click()
  await btn(m, 'Remove').click()
  await expect(v).not.toContainText('At home again')
  await btn(v, 'Undo').click()
  await expect(v).toContainText('At home again')
  await device(p, 3)
  await scene(p, 'photos')
  await expect(btn(v, 'New collection')).toHaveCount(0)
  await btn(v, /^At home again/).click()
  await expect(btn(v, 'Add photos')).toBeVisible()
  await expect(btn(v, 'More')).toHaveCount(0)
  await clean(p)
})
test('Holiday cards connect to the address book and export the chosen JPEGs, message and filtered CSV', async ({
  page: p,
}) => {
  await start(p, 'mac')
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Photos').click()
  await expect(v).toContainText('6 on the 2026 card list')
  await expect(v.locator('.photoGrid img')).toHaveCount(6)
  await btn(v, 'Best shots').click()
  await btn(v, 'Hide similar shots').click()
  await expect(v.locator('.photoGrid img')).toHaveCount(4)
  await btn(v, 'Newest').click()
  await btn(v, 'Open address book').click()
  await expect(v.locator('.contactRow')).toHaveCount(6)
  await btn(v.locator('nav'), 'Photos').click()
  await btn(v, 'Export card kit').click()
  await expect(m.locator('.photoGrid [aria-pressed=true]')).toHaveCount(4)
  await btn(m, 'Golden hour').click()
  await btn(m, 'Skipping stones').click()
  await btn(m, 'Night at the cabin').click()
  await m.getByLabel('Greeting').fill('Warm wishes, Sam and Jo')
  await m.getByLabel('Addresses for').selectOption('minted')
  await expect(m).toContainText('5 photos · 5 households')
  const dl = p.waitForEvent('download')
  await btn(m, 'Download card kit').click()
  const out = await dl
  expect(out.suggestedFilename()).toBe('card-kit-2026.zip')
  const files = unzipSync(new Uint8Array(await readFile(await out.path())))
  expect(Object.keys(files)).toHaveLength(7)
  for (const [i, name] of [
    'back-home',
    'summer-days',
    'under-the-stars',
    'skipping-stones',
    'night-at-the-cabin',
  ].entries())
    expect(files['0' + (i + 1) + '-' + name + '.jpg'].slice(0, 2)).toEqual(new Uint8Array([255, 216]))
  expect(strFromU8(files['card-notes.txt'])).toContain('Warm wishes, Sam and Jo')
  const csv = strFromU8(files['recipients-minted-2026.csv'])
  expect(csv).toContain('Aunt Sarah')
  expect(csv).not.toContain('Nguyens')
  await clean(p)
})

test('Tablet albums keep independent order and filters through rotation, the correct photo and one Back step', async ({
  page: p,
}) => {
  await start(p, 'tablet', 1512, 1252)
  const v = view(p),
    m = dialog(v),
    grid = v.locator('.photoGrid'),
    toolbar = v.locator('.photoToolbar'),
    index = v.locator('.collectionList')
  await btn(v.locator('nav'), 'Apps').click()
  await btn(v.locator('.appLibrary'), 'Photos').click()
  await expect(btn(toolbar, 'New collection')).toBeVisible()
  await expect(btn(toolbar, 'Add photos')).toBeVisible()
  await expect(btn(v, 'More')).toHaveCount(1)
  await btn(v, 'Best shots').click()
  await btn(v, 'Show').click()
  await m.getByRole('switch', { name: 'Hide similar shots' }).click()
  await btn(m, 'Close').click()
  await expect(grid.locator('img')).toHaveCount(4)
  await btn(p, 'Rotate').click()
  const kitchen = btn(index, /^Kitchen frame/),
    summer = btn(index, /^Summer at the lake/)
  await summer.click()
  await expect(grid.locator('img')).toHaveCount(2)
  await expect(btn(v, 'Most liked')).toHaveAttribute('aria-pressed', 'true')
  await expect(summer).toContainText('2025 · 2 photos')
  await expect(summer).not.toContainText('like')
  await btn(grid, 'Summer days').click()
  await expect(m).toHaveAccessibleName('Summer days')
  await btn(m, 'Like').click()
  await btn(m, 'Close').click()
  await expect(summer).toContainText('2 photos · 1 like')
  await btn(v, 'Newest').click()
  await summer.press('ArrowDown')
  await expect(kitchen).toHaveAttribute('aria-current', 'true')
  await expect(kitchen).toBeFocused()
  const portraits = grid.locator('img')
  await expect(portraits).toHaveCount(5)
  const files = await portraits.evaluateAll(async (images) =>
    Promise.all(
      images.map(async (el) => {
        const image = el as HTMLImageElement
        await image.decode()
        return new URL(image.src).pathname
      }),
    ),
  )
  expect(files.sort()).toEqual(
    ['biscuit', 'eli', 'jo', 'nora', 'sam'].map((name) => '/art/album/' + name + '.jpg'),
  )
  await btn(index, /2026 holiday cards/).click()
  await expect(btn(v, 'Best shots')).toHaveAttribute('aria-pressed', 'true')
  await expect(grid.locator('img')).toHaveCount(4)
  await summer.click()
  await expect(btn(v, 'Newest')).toHaveAttribute('aria-pressed', 'true')
  await p.getByLabel('Layout', { exact: true }).selectOption('phone')
  await expect(v.locator('.collectionList')).toHaveCount(0)
  await expect(v.locator('.photoCollection h1')).toHaveText('Summer at the lake')
  await btn(v, 'Back').click()
  await expect(summer).toBeVisible()
  await device(p, 1)
  await scene(p, 'photos')
  await summer.click()
  await btn(grid, 'Summer days').click()
  await expect(m).toContainText('Sam likes this')
  await clean(p)
})
test('A tablet row menu acts on the held album or address and leaves the selected household alone', async ({
  page: p,
}) => {
  await p.clock.install({ time: new Date('2026-12-14T18:58:00Z') })
  await start(p, 'tablet', 1512, 1252)
  const v = view(p),
    m = dialog(v),
    touch = {
      pointerType: 'touch',
      pointerId: 1,
      isPrimary: true,
      button: 0,
      clientX: 155,
      clientY: 315,
    }
  await scene(p, 'photos')
  const summer = btn(v, /^Summer at the lake/)
  await summer.dispatchEvent('pointerdown', touch)
  await summer.dispatchEvent('pointermove', { ...touch, clientY: 255 })
  // Moving the finger cancels the hold, even past the menu deadline.
  await p.clock.fastForward(640)
  await expect(m).toHaveCount(0)
  await summer.dispatchEvent('pointerup', touch)
  await summer.dispatchEvent('pointerdown', touch)
  await p.clock.fastForward(640)
  await expect(m).toHaveAccessibleName('Summer at the lake')
  await summer.dispatchEvent('pointerup', touch)
  await summer.dispatchEvent('click', { detail: 1 })
  await btn(m, 'Edit').click()
  await expect(m.getByLabel('Title')).toHaveValue('Summer at the lake')
  await m.getByLabel('Title').fill('Our summer')
  await btn(m, 'Save').click()
  await expect(v.locator('.photoCollection h1')).toHaveText('2026 holiday cards')
  await expect(btn(v, /^Our summer/)).toBeVisible()
  await scene(p, 'contacts')
  const coach = btn(v.locator('.contactList'), /^Coach Dana/)
  await coach.press('Shift+F10')
  await expect(m).toHaveAccessibleName('Coach Dana')
  await btn(m, 'Copy address check').click()
  await expect(m.getByRole('textbox')).toHaveValue(/Springfield/)
  await btn(m, 'Close').click()
  await expect(coach).toBeFocused()
  await coach.click({ button: 'right' })
  await btn(m, 'Edit').click()
  await expect(m.getByLabel('Name on the envelope')).toHaveValue('Coach Dana')
  await btn(m, 'Cancel').click()
  await expect(v.locator('.contactPage h1')).toHaveText('Aunt Sarah')
  await device(p, 3)
  await scene(p, 'photos')
  const kid = btn(v, /^Our summer/)
  await expect(kid).not.toHaveAttribute('aria-keyshortcuts', 'Shift+F10')
  await kid.press('Shift+F10')
  await expect(m).toHaveCount(0)
  await clean(p)
})

test('A bad file leaves the selection intact. A second phone can export both synced pictures without the asset server', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  await scene(p, 'photos')
  await btn(v, 'New collection').click()
  await m.getByLabel('Title').fill('Winter weekend')
  await btn(m, /Holiday cards The photos/).click()
  await btn(m, 'Create').click()
  await btn(v, 'Add photos').first().click()
  await btn(m, /Sam Choose/).click()
  await btn(m, /Jo Choose/).click()
  await m.getByLabel('Caption for Sam').fill('First snow')
  let fail = true
  const requests: string[] = []
  await p.route('**/art/album/*.jpg', (route) => {
    const request = route.request()
    if (request.resourceType() !== 'fetch') return route.continue()
    requests.push(request.url())
    if (fail && request.url().endsWith('jo.jpg'))
      return route.fulfill({ contentType: 'image/jpeg', body: Buffer.from([0xff, 0xd8, 0xff, 0xd9]) })
    return route.continue()
  })
  await btn(m, 'Add 2').click()
  await expect(m).toContainText('Couldn’t open a sample photo')
  await expect(m.getByLabel('Caption for Sam')).toHaveValue('First snow')
  await expect(v.locator('.content .photoCell')).toHaveCount(0)
  fail = false
  await btn(m, 'Add 2').click()
  await expect(m).toHaveCount(0)
  await expect(v.locator('.photoGrid img[src^="data:image/jpeg"]')).toHaveCount(2)
  requests.length = 0
  fail = true
  await device(p, 1)
  await scene(p, 'photos')
  await btn(v, /^Winter weekend/).click()
  await expect(v.locator('.photoGrid img[src^="data:image/jpeg"]')).toHaveCount(2)
  await expect(v).toContainText('First snow')
  await btn(v, 'Export card kit').click()
  await expect(m.locator('.photoGrid [aria-pressed=true]')).toHaveCount(1)
  await m.locator('.photoGrid [aria-pressed=false]').click()
  const dl = p.waitForEvent('download')
  await btn(m, 'Download card kit').click()
  const files = unzipSync(new Uint8Array(await readFile(await (await dl).path())))
  const photos = Object.entries(files)
    .filter(([name]) => name.endsWith('.jpg'))
    .map(([, b]) => Buffer.from(b))
  expect(photos).toHaveLength(2)
  for (const file of ['sam', 'jo']) {
    const original = await readFile('ui/album/' + file + '.jpg')
    expect(photos.some((copy) => copy.equals(original))).toBe(true)
  }
  expect(requests).toEqual([])
  await clean(p)
})
