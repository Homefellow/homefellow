import { test, expect, btn, view, dialog, scene, device, start, clean } from './helpers'
import { arrange, type PhotoLook } from '../ui/photoCuration'
import type { Page } from '@playwright/test'

test('Photo sorting keeps a whole burst together, chooses quality before likes, preserves ties and keeps unknown distinct from none', () => {
  const look = (quality: number, faces: number | undefined, ...bits: number[]): PhotoLook => ({
    quality,
    faces,
    print: new Uint8Array([...bits, ...new Array(8 - bits.length).fill(0)]),
  })
  const photos = [
    { id: 'one', score: look(0.1, 2, 0), day: '2025-01-20' },
    { id: 'two', score: look(0.5, 3, 255), day: '2026-02-09' },
    { id: 'three', score: look(0.5, 4, 255, 255), day: '2026-02-09' },
    { id: 'four', score: look(0, 0, 0, 0, 255, 7) },
    { id: 'five', score: look(0.2, undefined, 0, 0, 0, 255, 255) },
    { id: 'missing' },
  ]
  const visible = (order: string, show: string, hide: boolean) =>
    arrange(
      photos,
      order,
      show,
      hide,
      (p) => p.score,
      (p) => p.day,
    ).map((p) => p.id)
  expect(visible('Most liked', 'All photos', true)).toEqual(['two', 'four', 'five', 'missing'])
  expect(visible('Newest', 'All photos', false)).toEqual([
    'two',
    'three',
    'one',
    'four',
    'five',
    'missing',
  ])
  expect(visible('Best shots', 'All photos', false)).toEqual([
    'two',
    'three',
    'five',
    'one',
    'four',
    'missing',
  ])
  expect(visible('Newest', 'Group shots', false)).toEqual(['two', 'three'])
  expect(visible('Most liked', 'With people', false)).toEqual(['one', 'two', 'three'])
  expect(visible('Most liked', 'Scenery', false)).toEqual(['four'])
})

async function series(p: Page) {
  const v = view(p),
    m = dialog(v)
  await btn(v, 'New collection').click()
  await m.getByLabel('Title').fill('Three views')
  await btn(m, 'Create').click()
  await btn(v, 'Add photos').first().click()
  // A low-contrast shot and a sharp version have identical edges. The
  // third photograph reverses the pattern and belongs to another moment.
  await m.getByLabel('Photo files').evaluate(async (input: HTMLInputElement) => {
    const transfer = new DataTransfer()
    const canvas = document.createElement('canvas')
    canvas.height = 160
    for (const [i, contrast] of [12, 170, -90].entries()) {
      canvas.width = 288 + 2 * i
      const ctx = canvas.getContext('2d')!
      for (let x = 0; x < 9; x++) {
        const value = 128 + ((x % 2 ? 1 : -1) * contrast) / 2
        ctx.fillStyle = 'rgb(' + value + ', ' + value + ', ' + value + ')'
        ctx.fillRect(x * 32, 0, 40, 160)
      }
      const blob = await new Promise<Blob>((resolve) => canvas.toBlob((b) => resolve(b!)))
      transfer.items.add(new File([blob], i + '.png', { type: 'image/png' }))
    }
    input.files = transfer.files
    input.dispatchEvent(new Event('change', { bubbles: true }))
  })
  for (const [i, title] of ['Quiet', 'Sharp', 'Other'].entries())
    await m.getByLabel('Caption for photo ' + (i + 1)).fill(title)
  await btn(m, 'Add 3').click()
  const grid = v.locator('.photoCollection .photoGrid')
  await expect(grid.locator('.photoCell')).toHaveCount(3)
  await btn(grid, 'Like Quiet').click()
  await expect(grid.locator('img').first()).toHaveAttribute('alt', 'Quiet')
  const narrow = async (label: string) => {
    await btn(v, 'Show').click()
    await btn(m, label).click()
  }
  return { v, m, grid, narrow }
}

test('Real proofs rank by sharpness and hide a liked near-copy. An unavailable face counter leaves counts local to the current device', async ({
  page: p,
}) => {
  await p.addInitScript(() =>
    Object.defineProperty(window, 'FaceDetector', { configurable: true, value: undefined }),
  )
  await start(p, 'phone')
  await scene(p, 'photos')
  const { v, m, grid, narrow } = await series(p)
  await btn(v, 'Best shots').click()
  await expect(grid.locator('img').first()).toHaveAttribute('alt', 'Sharp')
  await btn(v, 'Show').click()
  await m.getByRole('switch', { name: 'Hide similar shots' }).click()
  await btn(m, 'Close').click()
  await expect(grid.locator('.photoCell')).toHaveCount(2)
  await btn(v, 'Most liked').click()
  await expect(btn(grid, 'Quiet')).toHaveCount(0)
  await expect(btn(grid, 'Sharp')).toBeVisible()
  await narrow('Scenery')
  await expect(v).toContainText('No scenery here')
  await expect(v).toContainText('People unknown in 3 photos')
  await narrow('All photos')
  await btn(grid, 'Sharp').click()
  await m.getByLabel('People in this photo').selectOption('3')
  await btn(m, 'Close').click()
  await narrow('Group shots')
  await expect(grid.locator('img')).toHaveCount(1)
  await expect(btn(grid, 'Sharp')).toBeVisible()
  await device(p, 1)
  await scene(p, 'photos')
  await btn(v, /^Three views/).click()
  await narrow('Group shots')
  await expect(v).toContainText('No group shots here')
  await expect(v).toContainText('People unknown in 3 photos')
  await clean(p)
})

test('A browser face counter sees only local rasters and separates two, three and zero faces on a tablet', async ({
  page: p,
}) => {
  await p.addInitScript(() =>
    Object.defineProperty(window, 'FaceDetector', {
      value: class {
        async detect(input: HTMLCanvasElement) {
          if (!(input instanceof HTMLCanvasElement)) throw Error()
          return Array.from({ length: input.width === 288 ? 2 : input.width === 290 ? 3 : 0 })
        }
      },
    }),
  )
  await start(p, 'tablet', 1194, 834)
  await scene(p, 'photos')
  const { v, grid, narrow } = await series(p)
  await narrow('Group shots')
  await expect(grid.locator('img')).toHaveCount(1)
  await expect(btn(grid, 'Sharp')).toBeVisible()
  await narrow('With people')
  await expect(grid.locator('img')).toHaveCount(2)
  await expect(btn(grid, 'Quiet')).toBeVisible()
  await narrow('Scenery')
  await expect(grid.locator('img')).toHaveCount(1)
  await expect(btn(grid, 'Other')).toBeVisible()
  await expect(v).not.toContainText('People unknown')
  await clean(p)
})

test('Curating a nested Mac folder skips packages and hidden files, saves filtered selections together and reaches another device', async ({
  page: p,
}, info) => {
  const { mkdir, writeFile, copyFile } = await import('node:fs/promises')
  const folder = info.outputPath('Lake trip')
  await mkdir(folder + '/DCIM/roll-1', { recursive: true })
  await mkdir(folder + '/Private.photoslibrary')
  await Promise.all([
    copyFile('ui/album/jo.jpg', folder + '/DCIM/roll-1/Portrait.jpg'),
    copyFile('ui/album/sunset.jpg', folder + '/DCIM/Group.jpg'),
    copyFile('ui/album/biscuit.jpg', folder + '/Private.photoslibrary/Biscuit.jpg'),
    copyFile('ui/album/home.jpg', folder + '/.Hidden.jpg'),
    writeFile(folder + '/DCIM/clipped.jpg', 'not a photo'),
    writeFile(folder + '/DCIM/notes.txt', 'fictional example'),
  ])
  await p.addInitScript(() =>
    Object.defineProperty(window, 'FaceDetector', { configurable: true, value: undefined }),
  )
  await start(p, 'mac', 1160, 740)
  const v = view(p),
    m = dialog(v),
    detail = v.locator('.photoCollection')
  await btn(v.locator('nav'), 'Photos').click()
  await p.keyboard.press('Meta+n')
  await m.getByLabel('Title').fill('Morning')
  await btn(m, 'Create').click()
  await btn(detail, 'Curate a folder').click()
  const open = p.waitForEvent('filechooser')
  await btn(m, 'Choose a folder').click()
  await (await open).setFiles(folder)
  const pictures = m.locator('.curatedFolder')
  await expect(m).toContainText('Lake trip · 3 photos')
  await expect(pictures.getByRole('button')).toHaveCount(2)
  await expect(m).toContainText('Couldn’t open 1 of these files.')
  await expect(m).not.toContainText('Biscuit.jpg')
  await btn(pictures, 'Portrait.jpg').click()
  await btn(m, 'Mark people').click()
  await m.getByLabel('People in Group.jpg').selectOption('3')
  await m.getByLabel('People in Portrait.jpg').selectOption('1')
  await btn(m, 'Done marking').click()
  await btn(m, 'Group shots').click()
  await expect(pictures.getByRole('button')).toHaveCount(1)
  await btn(pictures, 'Group.jpg').click()
  await btn(m, 'Newest').click()
  await expect(m.getByRole('status')).toContainText('2 photos chosen · 1 hidden by the filter')
  await p.setViewportSize({ width: 900, height: 640 })
  await expect(btn(m, 'Add 2')).toBeInViewport({ ratio: 0.99 })
  await btn(m, 'Add 2').click()
  await expect(detail.locator('.photoGrid img')).toHaveCount(2)
  await expect(v).not.toContainText('Group.jpg')
  await p.setViewportSize({ width: 1440, height: 960 })
  await device(p, 1)
  await btn(v.locator('nav'), 'Photos').click()
  await btn(v, /^Morning /).click()
  await expect(detail.locator('.photoGrid img[src^="data:image/jpeg"]')).toHaveCount(2)
  await detail.getByLabel('Show', { exact: true }).selectOption('Group shots')
  await expect(detail).toContainText('People unknown in 2 photos')
  await device(p, 0)
  await btn(v, 'Undo').click()
  await expect(detail).toContainText('No photos yet')
  await clean(p)
})

test('A dropped folder reads all batches, sorts numeric names and offers at most the first 300. Empty folders can be replaced before saving', async ({
  page: p,
}) => {
  await start(p)
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Photos').click()
  await btn(v, 'Add photos').click()
  await btn(m, /^Curate a folder/).click()
  const empty = await p.evaluateHandle(() => {
    const transfer = new DataTransfer()
    transfer.items.add(new File(['fictional'], 'notes.txt', { type: 'text/plain' }))
    return transfer
  })
  await m.locator('.folderPicker').dispatchEvent('drop', { dataTransfer: empty })
  await expect(m).toContainText('No photos in that folder. Try another.')
  await btn(m, 'Choose another folder').click()
  const dataTransfer = await p.evaluateHandle(async () => {
    const canvas = document.createElement('canvas')
    canvas.width = canvas.height = 10
    const photo = await new Promise<Blob>((done) => canvas.toBlob((b) => done(b!)))
    const files = Array.from({ length: 302 }, (_, i) => {
      const name = 'Lake ' + (302 - i) + '.png'
      return {
        name,
        fullPath: '/Card/DCIM/' + name,
        isFile: true,
        file: (got: (file: File) => void) => got(new File([photo], name, { type: 'image/png' })),
      }
    })
    const directory = (name: string, children: unknown[]) => ({
      name,
      isDirectory: true,
      createReader: () => ({
        readEntries: (done: (batch: unknown[]) => void) => done(children.splice(0, 100)),
      }),
    })
    const transfer = new DataTransfer()
    Object.defineProperty(transfer, 'items', {
      value: [{ webkitGetAsEntry: () => directory('Card', [directory('DCIM', files)]) }],
    })
    return transfer
  })
  await m.locator('.folderPicker').dispatchEvent('drop', { dataTransfer })
  await expect(m).toContainText('Card · the first 300 photos')
  const photos = m.locator('.curatedFolder')
  await expect(photos.locator('img')).toHaveCount(300, { timeout: 18000 })
  await expect(photos.getByRole('button').first()).toHaveText('Lake 1.png')
  await expect(photos.getByRole('button').last()).toHaveText('Lake 300.png')
  await expect(btn(photos, 'Lake 301.png')).toHaveCount(0)
  await btn(m, 'Hide similar shots').click()
  await expect(photos.locator('img')).toHaveCount(1)
  await btn(photos, 'Lake 1.png').click()
  await btn(m, 'Cancel').click()
  await expect(v.locator('.photoCollection .photoCell')).toHaveCount(6)
  await clean(p)
})
