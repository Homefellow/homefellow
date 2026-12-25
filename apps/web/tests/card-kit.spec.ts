import { btn, clean, dialog, expect, scene, start, test, opfsTest, view, device } from './helpers'
import { photoName } from '../ui/kitFiles'
import { unzipSync } from 'fflate'
import { readFile } from 'node:fs/promises'
import type { Page } from '@playwright/test'

test('Card kit names keep the safe caption stem and order even with punctuation and accents', () => {
  expect(photoName(0, ' At thé Lake, July!')).toBe('01-at-the-lake-july.jpg')
  expect(photoName(12, '...//🌱')).toBe('13-photo.jpg')
  expect(photoName(4, 'g'.repeat(39) + ' 🌿 evening')).toBe('05-' + 'g'.repeat(39) + '.jpg')
  expect(photoName(6, 'a'.repeat(42))).toBe('07-' + 'a'.repeat(40) + '.jpg')
})

async function phone(p: Page) {
  await start(p, 'phone')
  await scene(p, 'photos')
  const v = view(p)
  await btn(v, /^2026 holiday cards/).click()
  await btn(v, 'Export card kit').click()
  return { v, m: dialog(v) }
}

test('The share sheet takes exactly the current files after a greeting change, a cleared selection or a cancelled share', async ({
  page: p,
}) => {
  await p.addInitScript(() => {
    Object.defineProperties(navigator, {
      canShare: { value: ({ files }: ShareData) => !!files?.length },
      share: {
        value: async ({ files }: ShareData) => {
          if (sessionStorage.getItem('cancel')) throw new DOMException('Cancel', 'AbortError')
          const entries = await Promise.all(
            (files || []).map(async (f) => [
              f.name,
              f.type.startsWith('text/')
                ? await f.text()
                : Array.from(new Uint8Array(await f.slice(0, 2).arrayBuffer())),
            ]),
          )
          sessionStorage.setItem('share', JSON.stringify(entries))
        },
      },
    })
  })
  const { m } = await phone(p)
  const share = btn(m, 'Share card kit')
  await expect(share).toBeVisible()
  await m.getByLabel('Greeting').fill('   Hello from the Riveras   ')
  await m.getByLabel('Addresses for').selectOption('avery')
  await m.getByRole('switch', { name: 'Only complete addresses' }).uncheck()
  await expect(m).toContainText('4 photos · 6 households')
  await p.evaluate(() => sessionStorage.setItem('cancel', 'yes'))
  await share.click()
  await expect(m).not.toContainText('Couldn’t open sharing')
  expect(await p.evaluate(() => sessionStorage.getItem('share'))).toBeNull()
  await p.evaluate(() => sessionStorage.removeItem('cancel'))
  await share.click()
  await expect.poll(() => p.evaluate(() => sessionStorage.getItem('share'))).toContain('card-notes.txt')
  const files = await p.evaluate(() => JSON.parse(sessionStorage.getItem('share')!))
  expect(files.map((f: string[]) => f[0])).toEqual([
    '01-golden-hour.jpg',
    '02-back-home.jpg',
    '03-summer-days.jpg',
    '04-under-the-stars.jpg',
    'recipients-avery-2026.csv',
    'card-notes.txt',
  ])
  expect(files[0][1]).toEqual([255, 216])
  expect(files[4][1]).toContain('Nguyens')
  expect(files[5][1]).toBe('Hello from the Riveras\n')
  for (const name of ['Golden hour', 'Back home', 'Summer days', 'Under the stars'])
    await btn(m, name).click()
  await expect(m).toContainText('Choose a photo or two.')
  await expect(share).toHaveCount(0)
  await expect(btn(m, 'Download card kit')).toBeDisabled()
  await m.getByRole('switch', { name: 'Add the card list' }).uncheck()
  await m.getByLabel('Greeting').fill('  ')
  await btn(m, 'Skipping stones').click()
  await share.click()
  await expect
    .poll(() => p.evaluate(() => JSON.parse(sessionStorage.getItem('share')!)))
    .toEqual([['01-skipping-stones.jpg', [255, 216]]])
  await clean(p)
})

test('Retry a broken asset and omit the list and notes from a ZIP when both are empty', async ({
  page: p,
}) => {
  let broken = true
  await p.route('**/art/album/sunset.jpg', (r) =>
    r.request().resourceType() === 'fetch' && broken
      ? r.fulfill({ contentType: 'image/jpeg', body: Buffer.from([255, 216, 255, 217]) })
      : r.continue(),
  )
  const { m } = await phone(p)
  await expect(m.getByRole('alert')).toContainText('Couldn’t prepare')
  await expect(btn(m, 'Download card kit')).toBeDisabled()
  broken = false
  await btn(m, 'Try again').click()
  await expect(btn(m, 'Download card kit')).toBeEnabled()
  await m.getByRole('switch', { name: 'Add the card list' }).uncheck()
  const link = p.waitForEvent('download')
  await btn(m, 'Download card kit').click()
  const files = unzipSync(new Uint8Array(await readFile(await (await link).path())))
  expect(Object.keys(files)).toHaveLength(4)
  expect(Object.keys(files).every((n) => n.endsWith('.jpg'))).toBe(true)
  expect(Buffer.from(files['01-golden-hour.jpg']).equals(await readFile('ui/album/sunset.jpg'))).toBe(
    true,
  )
  await clean(p)
})

// The chooser alone is substituted. The browser writes and reads actual
// directory entries in the test context's private origin filesystem.
async function mac(p: Page) {
  await p.addInitScript(() => {
    Object.defineProperty(window, 'showDirectoryPicker', {
      configurable: true,
      value: async () => {
        const root = await navigator.storage.getDirectory()
        if (sessionStorage.getItem('cancel')) throw new DOMException('Cancelled', 'AbortError')
        if (sessionStorage.getItem('wait'))
          return new Promise((resolve) => Object.assign(window, { resumeSave: () => resolve(root) }))
        return root
      },
    })
  })
  await start(p)
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Photos').click()
  await btn(v, 'Export card kit').click()
  return { v, m, save: btn(m, 'Save in a folder') }
}

opfsTest(
  'Mac saves to a separate numbered folder without overwriting an existing kit or file. Cancelling remains in review',
  async ({ page: p }) => {
    const { v, m, save } = await mac(p)
    await p.evaluate(async () => {
      const root = await navigator.storage.getDirectory()
      const dir = await root.getDirectoryHandle('card-kit-2026', { create: true })
      await dir.getFileHandle('keep-me', { create: true })
      await root.getFileHandle('card-kit-2026 2', { create: true })
      sessionStorage.setItem('cancel', 'yes')
    })
    await save.click()
    await expect(save).toBeEnabled()
    await expect(m).not.toContainText('Couldn’t save')
    await p.evaluate(() => sessionStorage.removeItem('cancel'))
    await m.getByLabel('Greeting').fill('Warm wishes')
    await save.click()
    await expect(v).toContainText('Saved 4 photos and 5 households')
    await expect(m).toHaveCount(0)
    const entries = await p.evaluate(async () => {
      const root = await navigator.storage.getDirectory()
      const existing = await root.getDirectoryHandle('card-kit-2026')
      const dir = await root.getDirectoryHandle('card-kit-2026 3')
      const file = async (name: string) => (await dir.getFileHandle(name)).getFile()
      return [
        (await existing.getFileHandle('keep-me')).name,
        (await root.getFileHandle('card-kit-2026 2')).name,
        (await file('01-golden-hour.jpg')).size,
        await (await file('card-notes.txt')).text(),
        (await file('recipients-shutterfly-2026.csv')).size > 0,
      ]
    })
    expect(entries).toEqual([
      'keep-me',
      'card-kit-2026 2',
      (await readFile('ui/album/sunset.jpg')).length,
      'Warm wishes\n',
      true,
    ])
    await clean(p)
  },
)

opfsTest(
  'Changing devices while the Mac folder picker is open cancels the pending export',
  async ({ page: p }) => {
    const { save } = await mac(p)
    await p.evaluate(() => sessionStorage.setItem('wait', 'yes'))
    await save.click()
    await p.waitForFunction(() => !!(window as any).resumeSave)
    await device(p, 1)
    await p.evaluate(() => (window as any).resumeSave())
    await device(p, 0)
    await expect(save).toBeEnabled()
    expect(
      await p.evaluate(async () => {
        const root = await navigator.storage.getDirectory()
        return root.getDirectoryHandle('card-kit-2026').then(
          () => true,
          () => false,
        )
      }),
    ).toBe(false)
    await clean(p)
  },
)

opfsTest(
  'A failed folder write removes partial files and leaves the reviewed ZIP available',
  async ({ page: p }) => {
    const { save, m } = await mac(p)
    await p.evaluate(() => {
      const create = FileSystemFileHandle.prototype.createWritable
      FileSystemFileHandle.prototype.createWritable = async function (options) {
        if (this.name === '02-back-home.jpg')
          throw new DOMException('Simulated refusal', 'NotAllowedError')
        return create.call(this, options)
      }
    })
    await save.click()
    await expect(m.getByRole('alert')).toContainText('Couldn’t save the folder')
    expect(
      await p.evaluate(async () => {
        const root = await navigator.storage.getDirectory()
        return root.getDirectoryHandle('card-kit-2026').then(
          () => true,
          () => false,
        )
      }),
    ).toBe(false)
    await expect(btn(m, 'Download card kit')).toBeEnabled()
    await btn(m, 'Close').click()
    await clean(p)
  },
)
