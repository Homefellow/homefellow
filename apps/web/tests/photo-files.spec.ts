import { test, expect, btn, view, dialog, device, scene, start, clean } from './helpers'
import { readFile } from 'node:fs/promises'
import { unzipSync } from 'fflate'
import type { Page, Locator } from '@playwright/test'
test.use({ hasTouch: true, reducedMotion: 'reduce' })

// A fictional JPEG from the app with orientation 6 and a parent Exif IFD.
// The day belongs to the pick. Neither that header nor its marker may be
// present in the proof that reaches other devices or a downloaded kit.
async function rotated(day = '2024:02:29', digitized = false) {
  const jpeg = await readFile('ui/album/sunset.jpg')
  const exif = Buffer.alloc(88)
  exif.write('II')
  exif.writeUInt16LE(42, 2)
  exif.writeUInt32LE(8, 4)
  exif.writeUInt16LE(2, 8)
  exif.writeUInt16LE(0x112, 10)
  exif.writeUInt16LE(3, 12)
  exif.writeUInt32LE(1, 14)
  exif.writeUInt16LE(6, 18)
  exif.writeUInt16LE(0x8769, 22)
  exif.writeUInt16LE(4, 24)
  exif.writeUInt32LE(1, 26)
  exif.writeUInt32LE(38, 30)
  exif.writeUInt16LE(1, 38)
  exif.writeUInt16LE(digitized ? 0x9004 : 0x9003, 40)
  exif.writeUInt16LE(2, 42)
  exif.writeUInt32LE(20, 44)
  exif.writeUInt32LE(56, 48)
  exif.write(day + ' 12:34:56\0Camera-X', 56)
  const header = Buffer.from([0xff, 0xe1, 0, exif.length + 8, 69, 120, 105, 102, 0, 0])
  return {
    name: 'fictional-location.jpg',
    mimeType: 'image/jpeg',
    buffer: Buffer.concat([jpeg.subarray(0, 2), header, exif, jpeg.subarray(2)]),
  }
}

const broken = { name: 'broken.jpg', mimeType: 'image/jpeg', buffer: Buffer.from([255, 216, 255, 217]) }
async function newCollection(p: Page, layout = 'phone', kind?: RegExp) {
  await start(p, layout)
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Household').click()
  await btn(v, 'Photos').click()
  await btn(v, 'New collection').click()
  await m.getByLabel('Title').fill('Lake week')
  if (kind) await btn(m, kind).click()
  await btn(m, 'Create').click()
  await expect(v).toContainText('No photos yet')
  return { v, m, grid: v.locator('.photoCollection .photoGrid') }
}
async function upload(v: Locator) {
  const m = dialog(v)
  await btn(v, 'Add photos').first().click()
  return m.getByLabel('Photo files')
}

test('Personal photo files become upright dated proofs, stay offline and reach Jo and a card kit after sync', async ({
  page: p,
}) => {
  test.setTimeout(80000)
  const { v, m, grid } = await newCollection(p, 'phone', /Holiday cards The photos/)
  await btn(p, 'Pause sync').click()
  const chosen = [
    await rotated(),
    broken,
    { name: 'second.jpg', mimeType: 'image/jpeg', buffer: await readFile('ui/album/jo.jpg') },
  ]
  const chooser = p.waitForEvent('filechooser')
  await btn(v, 'Add photos').first().tap()
  await btn(m, 'Choose photos').tap()
  await (await chooser).setFiles(chosen)
  await expect(m).toContainText('Couldn’t open 1 file')
  await expect(m).toContainText('February 29, 2024')
  await expect(m).not.toContainText('fictional-location')
  await m.getByLabel('Caption for photo 1').fill('Late sunset')
  await m.getByLabel('Caption for photo 2').fill('At the cabin')
  await btn(m, 'Add 2').tap()
  await expect(grid.locator('img')).toHaveCount(2)
  await expect(v).toContainText('Added 2 photos')
  const photo = grid.getByAltText('Late sunset')
  await expect(photo).toHaveJSProperty('naturalWidth', 1024)
  await expect(photo).toHaveJSProperty('naturalHeight', 1536)
  const src = (await photo.getAttribute('src'))!
  expect(src).toMatch(/^data:image\/jpeg;base64,/)
  const bytes = Buffer.from(src.split(',')[1], 'base64')
  expect(bytes.length).toBeLessThanOrEqual(900 * 1024)
  for (const word of ['Camera-X', '2024:02:29', 'Exif', 'fictional-location'])
    expect(bytes.includes(word)).toBe(false)
  await (await upload(v)).setInputFiles(chosen[0])
  await btn(m, 'Add 1').click()
  await expect(v).toContainText('That photo is here already')
  await expect(grid.locator('img')).toHaveCount(2)
  await device(p, 1)
  await scene(p, 'photos')
  await btn(v, /^Lake week/).click()
  await expect(v).toContainText('No photos yet')
  await btn(p, 'Resume sync').click()
  await expect(photo).toHaveAttribute('src', src)
  await btn(grid, 'Late sunset').tap()
  await expect(m).toContainText('Taken February 29, 2024')
  await expect(m).toContainText('Picked by Sam')
  await btn(m, 'Like').click()
  await p.keyboard.press('Escape')
  await btn(v, 'Export card kit').click()
  await expect(btn(m, 'Late sunset')).toHaveAttribute('aria-pressed', 'true')
  await expect(btn(m, 'At the cabin')).toHaveAttribute('aria-pressed', 'false')
  await btn(m, 'At the cabin').click()
  await expect(m).toContainText('2 photos')
  const download = p.waitForEvent('download')
  await btn(m, 'Download card kit').click()
  const files = unzipSync(new Uint8Array(await readFile(await (await download).path())))
  expect(Buffer.from(files['01-late-sunset.jpg']).equals(bytes)).toBe(true)
  await device(p, 0)
  await p.reload()
  await scene(p, 'photos')
  await btn(v, /^Lake week/).click()
  await expect(photo).toHaveAttribute('src', src)
  await btn(grid, 'Late sunset').click()
  await expect(m).toContainText('Jo likes this')
  await btn(m, 'Take out').tap()
  await expect(photo).toHaveCount(0)
  await btn(v, 'Undo').tap()
  await expect(photo).toHaveAttribute('src', src)
  await clean(p)
})

test('A child can add a date-free proof and remove a whole selection with Undo. Cancelling an encode keeps the collection empty', async ({
  page: p,
}) => {
  const { v, m, grid } = await newCollection(p)
  await device(p, 3)
  await scene(p, 'photos')
  await btn(v, /^Lake week/).click()
  await (
    await upload(v)
  ).setInputFiles([
    broken,
    { name: 'wrong.svg', mimeType: 'image/svg+xml', buffer: Buffer.from('<svg/>') },
  ])
  await expect(m).toContainText('Couldn’t open 2 files')
  await expect(btn(m, 'Add 0')).toBeDisabled()
  await btn(m, 'Cancel').tap()
  const files = [
    await rotated('2026:02:29'),
    { name: 'jo.jpg', mimeType: 'image/jpeg', buffer: await readFile('ui/album/jo.jpg') },
  ]
  await m.getByLabel('Photo files').setInputFiles(files)
  await m.getByLabel('Caption for photo 1').fill('Day unknown')
  await p.evaluate(() => {
    const encode = HTMLCanvasElement.prototype.toBlob
    HTMLCanvasElement.prototype.toBlob = function (...args) {
      HTMLCanvasElement.prototype.toBlob = encode
      Object.assign(window, { resumeProof: () => encode.apply(this, args) })
    }
  })
  await btn(m, 'Add 2').click()
  await expect(m).toContainText('Adding 1 of 2')
  await btn(m, 'Cancel').click()
  await p.evaluate(() => (window as any).resumeProof())
  await p.keyboard.press('Escape')
  await expect(v).toContainText('No photos yet')
  await (await upload(v)).setInputFiles(files)
  await m.getByLabel('Caption for photo 1').fill('Day unknown')
  await btn(m, 'Add 2').click()
  await expect(grid.locator('img')).toHaveCount(2)
  await btn(v, 'Undo').click()
  await expect(v).toContainText('No photos yet')
  await (await upload(v)).setInputFiles(files)
  await m.getByLabel('Caption for photo 1').fill('Day unknown')
  await btn(m, 'Add 2').click()
  await btn(grid, 'Day unknown').tap()
  await expect(m).not.toContainText('Taken')
  await expect(m).toContainText('Picked by Eli')
  await expect(btn(m, 'Take out')).toHaveCount(0)
  await btn(m, 'Like').tap()
  await expect(m).toContainText('Eli likes this')
  await btn(m, 'Liked').tap()
  await expect(m).not.toContainText('likes this')
  await clean(p)
})

test('Drop on a Mac collection, review before saving and limit a large transparent PNG to 2048 pixels', async ({
  page: p,
}) => {
  await start(p)
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Photos').click()
  const target = v.locator('.photoCollection')
  await btn(target, 'Add photos').click()
  await btn(m, /^From files/).click()
  await m.getByLabel('Photo files').setInputFiles(await rotated('2023:06:01', true))
  await expect(m).toContainText('June 1, 2023')
  await btn(m, 'Cancel').click()
  await p.keyboard.press('Escape')
  await expect(m).toHaveCount(0)
  const dataTransfer = await p.evaluateHandle(async () => {
    const canvas = document.createElement('canvas')
    canvas.width = 4096
    canvas.height = 1536
    const context = canvas.getContext('2d')!
    context.fillStyle = '#146'
    context.fillRect(10, 10, 1200, 1000)
    const png = await new Promise<Blob>((resolve) => canvas.toBlob((b) => resolve(b!), 'image/png'))
    const transfer = new DataTransfer()
    transfer.items.add(new File([png], 'lake.png', { type: 'image/png' }))
    return transfer
  })
  await target.dispatchEvent('dragover', { dataTransfer })
  await expect(target).toContainText('Drop to add')
  await target.dispatchEvent('drop', { dataTransfer })
  await expect(target).not.toContainText('Drop to add')
  await expect(target.locator('.photoCell')).toHaveCount(6)
  await m.getByLabel('Caption for photo 1').fill('Lake illustration')
  await btn(m, 'Add 1').click()
  const image = target.getByAltText('Lake illustration')
  await expect(image).toHaveJSProperty('naturalWidth', 2048)
  await expect(image).toHaveJSProperty('naturalHeight', 768)
  expect(
    await image.evaluate((img: HTMLImageElement) => {
      const context = document.createElement('canvas').getContext('2d')!
      context.drawImage(img, 1700, 400, 1, 1, 0, 0, 1, 1)
      return [...context.getImageData(0, 0, 1, 1).data]
    }),
  ).toEqual([255, 255, 255, 255])
  await expect(target.locator('.photoCell')).toHaveCount(7)
  await clean(p)
})

test('Review caps a frame at sixty, keeps the unselected file out and reveals only this frame on Kitchen', async ({
  page: p,
}) => {
  test.setTimeout(100000)
  const { v, m, grid } = await newCollection(p, 'phone', /Frame Shown/)
  const input = await upload(v)
  await input.evaluate(async (input: HTMLInputElement) => {
    const photos = new DataTransfer()
    const c = document.createElement('canvas')
    c.width = c.height = 16
    const ctx = c.getContext('2d')!
    for (let i = 0; i < 61; i++) {
      ctx.fillStyle = 'rgb(' + 4 * i + ', ' + (255 - 4 * i) + ', 64)'
      ctx.fillRect(0, 0, 16, 16)
      const image = await new Promise<Blob>((done) => c.toBlob((b) => done(b!)))
      photos.items.add(new File([image], i + '.png', { type: 'image/png' }))
    }
    input.files = photos.files
    input.dispatchEvent(new Event('change', { bubbles: true }))
  })
  await expect(m).toContainText('Room for 60 photos')
  await expect(btn(m, 'Photo 61')).toBeDisabled()
  await btn(m, 'Photo 1').click()
  await btn(m, 'Photo 61').click()
  await expect(btn(m, 'Photo 1')).toBeDisabled()
  await m.getByLabel('Caption for photo 61').fill('The last one')
  await btn(m, 'Add 60').click()
  await expect(v).toContainText('This collection has 60 photos.', { timeout: 25000 })
  await expect(grid.locator('img')).toHaveCount(60)
  await expect(btn(grid, 'The last one')).toHaveCount(1)
  await expect(btn(v, 'Add photos')).toHaveCount(0)
  const srcs = await grid
    .locator('img')
    .evaluateAll((imgs) => imgs.map((img) => img.getAttribute('src')))
  expect(new Set(srcs).size).toBe(60)
  await device(p, 2)
  await scene(p, 'framePhotos')
  await expect(m).not.toContainText('Lake week')
  await m.getByLabel('Grown-up code').fill('2468')
  await btn(m, 'Open photo frame').click()
  await expect(m).not.toContainText('holiday cards')
  await btn(m, 'Lake week').click()
  await m.getByRole('switch', { name: 'Show photos while resting' }).check()
  await btn(m, 'Done').click()
  await btn(v.locator('nav'), 'Today').click()
  const slide = v.locator('.photoButton img')
  await expect(slide).toHaveAttribute('src', /^data:image\/jpeg/)
  expect(srcs).toContain(await slide.getAttribute('src'))
  await device(p, 0)
  await btn(v, 'More').click()
  await btn(m, 'Edit').click()
  await btn(m, /Collection Photos to pick/).click()
  await btn(m, 'Save').click()
  await device(p, 2)
  await expect(slide).toHaveAttribute('src', /\/art\/paintings\//)
  await clean(p)
})

async function frameCopies(p: Page) {
  await expect(p.locator('.stage')).toHaveAttribute('aria-busy', 'false')
  return p.evaluate(async () => {
    const request = <T>(r: IDBRequest<T>) =>
      new Promise<T>((resolve, reject) => {
        r.onsuccess = () => resolve(r.result)
        r.onerror = () => reject(r.error)
      })
    const db = await request(indexedDB.open('homefellow-local-demo'))
    const tx = db.transaction(['frames', 'homes'])
    const [frames, home] = await Promise.all([
      request(tx.objectStore('frames').getAll()),
      request(tx.objectStore('homes').get('riveras')),
    ])
    db.close()
    // A reset leaves a revision only, so stale tabs can't write the old household back.
    if (!frames.length && !home?.image) return []
    const files = home.image.files as [string, Uint8Array][]
    const contents = JSON.stringify(localStorage)
    if (
      contents.includes('fictional-location') ||
      contents.includes('Camera-X') ||
      contents.includes('blob:')
    )
      throw Error('Leaked tablet preferences')
    return Promise.all(
      frames
        .sort((a, b) => a.order - b.order)
        .map(async ({ jpeg, id }: { jpeg: ArrayBuffer; id: string }) => {
          const bytes = new Uint8Array(jpeg)
          if (bytes[0] !== 255 || bytes[1] !== 216) throw Error('Expected a local JPEG')
          const image = await createImageBitmap(new Blob([bytes], { type: 'image/jpeg' }))
          const dimensions = [image.width, image.height]
          image.close()
          const text = new TextDecoder('latin1').decode(bytes)
          const offset = Math.floor(bytes.length / 2)
          const sample = text.slice(offset, offset + 96)
          if (/Camera-X|fictional-location|Exif\x00/.test(text))
            throw Error('Original metadata still present')
          for (const [name, data] of files) {
            const file = new TextDecoder('latin1').decode(data)
            if (name.includes(id) || file.includes(id) || file.includes(sample))
              throw Error('Tablet photo entered the synced store')
          }
          return dimensions
        }),
    )
  })
}

async function openFrame(v: Locator) {
  const m = dialog(v)
  await btn(v.locator('nav'), 'Apps').tap()
  await btn(m, 'Family Screen help').tap()
  await btn(m, 'Photo frame').tap()
  await expect(m.locator('input[type=file]')).toHaveCount(0)
  await m.getByLabel('Grown-up code').fill('2468')
  await btn(m, 'Open photo frame').tap()
  await btn(m, 'Add photos').tap()
  return m
}

test('Kitchen keeps only reviewed tablet photos across reload, rotation and rest. Night, another screen and reset stay clear', async ({
  page: p,
}, info) => {
  test.setTimeout(90000)
  await start(p, 'frame', 1440, 960)
  const v = view(p),
    m = await openFrame(v)
  const select = m.getByLabel('Choose photos from this device')
  const portrait = await rotated()
  await select.setInputFiles(portrait)
  await expect(btn(m, 'Add 1 photo')).toBeEnabled()
  await btn(m, 'Cancel').tap()
  expect(await frameCopies(p)).toEqual([])
  await btn(m, 'Add photos').tap()
  const chooser = p.waitForEvent('filechooser')
  await btn(m, 'Choose photos from this device').tap()
  await (
    await chooser
  ).setFiles([
    portrait,
    broken,
    { name: 'second.jpg', mimeType: 'image/jpeg', buffer: await readFile('ui/album/jo.jpg') },
    { name: 'third.jpg', mimeType: 'image/jpeg', buffer: await readFile('ui/album/biscuit.jpg') },
  ])
  await expect(m).toContainText('Couldn’t read 1 photo')
  await expect(m).not.toContainText('fictional-location')
  await btn(m, 'Remove selected photo 2').tap()
  await expect(btn(m, 'Add 2 photos')).toBeEnabled()
  await p.setViewportSize({ width: 834, height: 1194 })
  await expect
    .poll(async () => v.locator('.viewport').evaluate((el) => el.clientHeight > el.clientWidth))
    .toBe(true)
  await expect(btn(m, 'Cancel')).toBeInViewport({ ratio: 0.95 })
  await expect(btn(m, 'Add 2 photos')).toBeInViewport({ ratio: 0.95 })
  await p.screenshot({ path: info.outputPath('picker.png') })
  await clean(p)
  await btn(m, 'Add 2 photos').tap()
  await m.getByRole('switch', { name: 'Shuffle order' }).uncheck()
  await btn(m, '3 min').tap()
  await btn(m, 'Done').tap()
  await btn(v.locator('nav'), 'Today').tap()
  const img = v.locator('.photoButton img')
  await expect(img).toHaveAttribute('src', /^blob:/)
  const files = await frameCopies(p)
  expect(files).toHaveLength(2)
  expect(files[0][1]).toBeGreaterThan(files[0][0])
  expect(Math.max(...files.flat())).toBeLessThanOrEqual(1920)
  await p.setViewportSize({ width: 1440, height: 960 })
  await p.reload()
  await device(p, 2)
  await expect(img).toHaveAttribute('src', /^blob:/)
  expect(
    await img.evaluate(async (image: HTMLImageElement) => {
      await image.decode()
      return [image.naturalWidth, image.naturalHeight]
    }),
  ).toEqual(files[0])
  await btn(v, 'Photos · Rest').tap()
  await expect(v.locator('.restImage')).toHaveAttribute('style', /blob:/)
  await p.screenshot({ path: info.outputPath('resting.png') })
  await btn(v, /^Wake/).tap()
  await scene(p, 'night')
  await expect(v.locator('.resting.night')).toBeVisible()
  await expect(v.locator('[src^=blob],.restImage')).toHaveCount(0)
  await device(p, 0)
  await scene(p, 'pair')
  await btn(v, /^A Family Screen/).click()
  await v.getByLabel('Device name').fill('Porch')
  await btn(v, 'Join local device').click()
  await btn(v, 'Open this device').click()
  await scene(p, 'framePhotos')
  await expect(m).toContainText('0 photos')
  await expect(v.locator('[src^=blob]')).toHaveCount(0)
  await device(p, 2)
  await scene(p, 'framePhotos')
  await m.getByLabel('Grown-up code').fill('2468')
  await btn(m, 'Open photo frame').tap()
  await btn(m, 'Remove photo 1 from this tablet').tap()
  await btn(m, 'Remove all photos').tap()
  await btn(m, 'Cancel').tap()
  expect(await frameCopies(p)).toEqual([files[1]])
  await btn(m, 'Remove all photos').tap()
  await btn(m, 'Remove all').tap()
  expect(await frameCopies(p)).toEqual([])
  await btn(m, 'Add photos').tap()
  await select.setInputFiles(portrait)
  await btn(m, 'Add 1 photo').tap()
  await btn(m, 'Done').tap()
  expect(await frameCopies(p)).toEqual([files[0]])
  p.once('dialog', (d) => d.accept())
  await btn(p, 'Reset').click()
  await expect.poll(() => frameCopies(p)).toEqual([])
  await clean(p)
})

test('Changing the screen code remotely discards a pending tablet import. The old code cannot reopen the picker', async ({
  page: p,
}) => {
  await start(p, 'phone', 1550, 952)
  await btn(p, 'Side by side').click()
  const k = p.locator('[data-device="2"]'),
    sam = p.locator('[data-device="0"]')
  const picker = await openFrame(k),
    m = dialog(sam)
  await picker.getByLabel('Choose photos from this device').setInputFiles(await rotated())
  await expect(btn(picker, 'Add 1 photo')).toBeEnabled()
  await btn(sam, 'Settings').click()
  await btn(sam, 'Devices').click()
  await btn(m, /^Kitchen/).click()
  await btn(m, /Grown-up code/).click()
  await m.getByLabel('New code').fill('8642')
  await m.getByLabel('Confirm code').fill('8642')
  await btn(m, 'Save').click()
  const code = picker.getByLabel('Grown-up code')
  await expect(code).toBeVisible()
  await expect(picker.locator('img,input[type=file]')).toHaveCount(0)
  await code.fill('2468')
  await btn(picker, 'Open photo frame').click()
  await expect(picker).toContainText('That’s not it')
  await code.fill('8642')
  await btn(picker, 'Open photo frame').click()
  await expect(picker).toContainText('0 photos')
  expect(await frameCopies(p)).toEqual([])
  await clean(p)
})

test('Tablet selection limits, retry after a failed local write and safe bulk removal', async ({
  page: p,
}) => {
  test.setTimeout(100000)
  await start(p, 'frame', 1350, 930)
  const v = view(p),
    m = await openFrame(v)
  for (let i = 0; i < 4; i++) {
    if (i) await btn(m, 'Add photos').tap()
    const input = m.getByLabel('Choose photos from this device')
    await input.evaluate(async (input: HTMLInputElement) => {
      const photos = new DataTransfer()
      const c = document.createElement('canvas')
      c.width = c.height = 20
      const png = await new Promise<Blob>((resolve) => c.toBlob((b) => resolve(b!)))
      for (let i = 0; i < 51; i++) photos.items.add(new File([png], i + '.png', { type: 'image/png' }))
      input.files = photos.files
      input.dispatchEvent(new Event('change', { bubbles: true }))
    })
    await expect(m).toContainText('Only the first 50 photos fit', { timeout: 20000 })
    await expect(btn(m, 'Biscuit')).toBeDisabled()
    await expect(btn(m, 'Add 50 photos')).toBeInViewport()
    if (i === 0)
      await p.evaluate(() => {
        const put = IDBObjectStore.prototype.put
        IDBObjectStore.prototype.put = function (value, key) {
          if (this.name === 'frames') {
            IDBObjectStore.prototype.put = put
            throw new DOMException('Full', 'QuotaExceededError')
          }
          return put.call(this, value, key)
        }
      })
    await btn(m, 'Add 50 photos').tap()
    if (i === 0) {
      const notice = p.getByRole('alert')
      await expect(notice).toContainText('out of space')
      await btn(notice, 'Try saving again').click()
      await expect(notice).toHaveCount(0)
    }
    await expect(m.locator('.frameExamples button')).toHaveCount((i + 1) * 50)
    await expect(p.locator('.stage')).toHaveAttribute('aria-busy', 'false')
  }
  await expect(btn(m, 'Add photos')).toBeDisabled()
  await expect(m).toContainText('up to 200 photos')
  await p.reload()
  await device(p, 2)
  await scene(p, 'framePhotos')
  await m.getByLabel('Grown-up code').fill('2468')
  await btn(m, 'Open photo frame').tap()
  await expect(m.locator('.frameExamples button')).toHaveCount(200)
  await btn(m, 'Remove all photos').tap()
  await btn(m, 'Remove all').tap()
  await expect(btn(m, 'Add photos')).toBeEnabled()
  expect(await frameCopies(p)).toEqual([])
  await clean(p)
})
