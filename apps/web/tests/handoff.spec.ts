import { test, expect, view, start, btn, dialog, device, scene, clean } from './helpers'
import type { Locator } from '@playwright/test'

async function drop(v: Locator, name: string, body: string, size = 0) {
  await v.locator('.device').evaluate(
    (target, { name, body, size }) => {
      const transfer = new DataTransfer()
      transfer.items.add(
        new File([size ? new Uint8Array(size) : body], name, {
          type: name.endsWith('.csv') ? 'text/csv' : 'image/png',
        }),
      )
      target.dispatchEvent(
        new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer: transfer }),
      )
    },
    { name, body, size },
  )
}
test('Incoming CSV previews on a personal device and respects file size, role and enabled apps', async ({
  page: p,
}) => {
  await start(p, 'phone', 1370, 990)
  const v = view(p),
    m = dialog(v),
    share = btn(p, 'Share into Homefellow')
  await share.click()
  await btn(m, /Sample households/).click()
  await expect(m).toContainText(/new · \d+ to update/)
  await btn(m, 'Cancel').click()
  await btn(m, 'Close').click()
  await scene(p, 'contacts')
  await expect(v).not.toContainText('The Parkers')
  await scene(p, 'appSettings')
  await m.getByRole('switch', { name: 'Address book' }).click()
  await btn(m, 'Close').click()
  await btn(v, 'Done').click()
  await device(p, 3)
  await share.click()
  await btn(m, /Sample households/).click()
  await expect(m).toContainText('A grown-up can turn on Address book')
  await expect(btn(m, 'Turn on Address book')).toHaveCount(0)
  await device(p, 0)
  await drop(v, 'book.csv', '', 1024 * 1024 + 1)
  await expect(m).toContainText('too large to import')
  await btn(m, 'Close').click()
  const sample = 'Name,Street,City,State,ZIP\nThe Parkers,55 Lake Lane,Springfield,IL,62701'
  await drop(v, 'fictional.csv', sample)
  await btn(m, 'Not now').click()
  await drop(v, 'fictional.csv', sample)
  await btn(m, 'Turn on Address book').click()
  await expect(m).toContainText('1 new')
  await btn(m, 'Import').click()
  await expect(m).toContainText('Added 1')
  await btn(m, 'Done').click()
  await expect(btn(v, /^The Parkers/)).toBeVisible()
  await device(p, 3)
  await expect(m).toContainText('A grown-up can import this file')
  await device(p, 2)
  await expect(share).toHaveCount(0)
  await drop(v, 'fictional.csv', sample)
  await expect(m).toHaveCount(0)
  await clean(p)
})
test('Photo handoff uses bundled sample photos, honors the app switch and supports new and existing collections', async ({
  page: p,
}) => {
  await start(p, 'tablet', 1320, 1220)
  const v = view(p),
    m = dialog(v),
    share = btn(p, 'Share into Homefellow')
  await scene(p, 'appSettings')
  await v.getByRole('switch', { name: 'Photos', exact: true }).click()
  await scene(p, 'today')
  await drop(v, 'example.png', 'not an actual image')
  await expect(m).toContainText('haven’t been read')
  await btn(m, 'Use sample photos').click()
  await btn(m, 'Turn on Photos').click()
  await expect(m).toContainText('3 photos')
  await btn(m, 'Sam').click()
  await expect(m).toContainText('2 photos')
  await btn(m, 'New collection').click()
  await m.getByLabel('Title').fill('Saturday together')
  await btn(m, 'Create').click()
  await expect(v.locator('.photoGrid img')).toHaveCount(2)
  await device(p, 3)
  await share.click()
  await btn(m, /Three sample photos/).click()
  await expect(btn(m, 'New collection')).toHaveCount(0)
  await btn(m, /Saturday together.*Add 1 photo/).click()
  // The picker itself shows three images. Wait for the import to close it
  // before checking the collection and switching away from Eli's device.
  await expect(m).toHaveCount(0)
  await expect(v.locator('.photoGrid img')).toHaveCount(3)
  await device(p, 0)
  await expect(v.locator('.photoGrid img')).toHaveCount(3)
  await share.click()
  await btn(m, /Three sample photos/).click()
  await expect(m).toContainText('Already here')
  await clean(p)
})

// The same real image bytes are supplied to each simulated device. Keep a
// count on File.slice to prove exactly when the picker may read the inputs.
async function pictures(v: Locator, kind: 'drop' | 'paste', amount = 2) {
  await v.locator('.device').evaluate(
    async (target, { kind, amount }) => {
      const transfer = new DataTransfer()
      const c = document.createElement('canvas')
      c.width = 66
      c.height = 48
      const ctx = c.getContext('2d')!
      for (let i = 0; i < amount; i++) {
        ctx.fillStyle = ['#726', '#a77', '#213'][i]
        ctx.fillRect(0, 0, c.width, c.height)
        const photo = await new Promise<Blob>((resolve) => c.toBlob((b) => resolve(b!)))
        transfer.items.add(new File([photo], 'from-' + i + '.png', { type: 'image/png' }))
      }
      if (kind === 'drop')
        target.dispatchEvent(
          new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer: transfer }),
        )
      else {
        const paste = new Event('paste', { bubbles: true, cancelable: true })
        Object.defineProperty(paste, 'clipboardData', { value: transfer })
        target.dispatchEvent(paste)
      }
    },
    { kind, amount },
  )
}

test('Dropped images wait for review and app access. Kitchen reads none, Sam creates the collection and Eli adds only a missing proof', async ({
  page: p,
}) => {
  await p.addInitScript(() => {
    const slice = File.prototype.slice
    File.prototype.slice = function (...args) {
      if (this.name.startsWith('from-'))
        sessionStorage.setItem('reads', String(Number(sessionStorage.getItem('reads')) + 1))
      return slice.apply(this, args)
    }
  })
  const reads = () => p.evaluate(() => Number(sessionStorage.getItem('reads')))
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  await scene(p, 'appSettings')
  await v.getByRole('switch', { name: 'Photos', exact: true }).click()
  await scene(p, 'today')
  await device(p, 2)
  await pictures(v, 'drop')
  await pictures(v, 'paste')
  await expect(m).toHaveCount(0)
  await device(p, 3)
  await pictures(v, 'paste')
  await btn(m, 'Review 2 photos').click()
  await expect(m).toContainText('A grown-up can turn on Photos')
  await expect(btn(m, 'Turn on Photos')).toHaveCount(0)
  await btn(m, 'Not now').click()
  await btn(m, 'Close').click()
  await device(p, 0)
  await pictures(v, 'drop')
  await expect(m).toContainText('haven’t been read')
  await btn(m, 'Review 2 photos').click()
  await expect(m).toContainText('Turn on Photos to save these?')
  expect(await reads()).toBe(0)
  await btn(m, 'Turn on Photos').click()
  await expect(m.locator('.pickedPreviews img')).toHaveCount(2)
  expect(await reads()).toBeGreaterThan(0)
  await btn(m, 'Photo 2').click()
  await btn(m, 'New collection').click()
  await expect(m).toContainText('1 photo')
  await m.getByLabel('Title').fill('From a friend')
  await btn(m, 'Cancel').click()
  await expect(btn(m, 'Photo 2')).toHaveAttribute('aria-pressed', 'false')
  await expect(m).not.toContainText('From a friend')
  await btn(m, 'New collection').click()
  await m.getByLabel('Title').fill('From a friend')
  await btn(m, 'Create').click()
  await expect(v.locator('.photoCollection .photoCell')).toHaveCount(1)
  await expect(v.locator('h1')).toHaveText('From a friend')
  await device(p, 3)
  await pictures(v, 'paste')
  await btn(m, 'Review 2 photos').click()
  await expect(m.locator('.pickedPreviews img')).toHaveCount(2)
  await expect(btn(m, 'New collection')).toHaveCount(0)
  await btn(m, /^From a friend.*Add 2 photos/).click()
  await expect(v).toContainText('Added 1 photo. 1 was here already.')
  await expect(v.locator('.photoCollection .photoCell')).toHaveCount(2)
  await device(p, 0)
  await expect(v.locator('.photoCollection .photoCell')).toHaveCount(2)
  await p.reload()
  await scene(p, 'photos')
  await btn(v, /^From a friend/).click()
  await expect(v.locator('.photoGrid img[src^="data:image/jpeg"]')).toHaveCount(2)
  await clean(p)
})

test('The Share into Homefellow file picker accepts multiple photos and an extensionless CSV through the same reviews', async ({
  page: p,
}) => {
  await start(p, 'mac')
  const v = view(p),
    m = dialog(v),
    share = btn(p, 'Share into Homefellow')
  await share.click()
  const picker = p.waitForEvent('filechooser')
  await btn(m, 'Choose files').click()
  await (await picker).setFiles(['ui/album/jo.jpg', 'ui/album/nora.jpg'])
  await expect(m.locator('.pickedPreviews img')).toHaveCount(2)
  await btn(m, /^Summer at the lake.*Add 2 photos/).click()
  await expect(v.locator('.photoCollection .photoCell')).toHaveCount(4)
  await btn(v, 'Undo').click()
  await expect(v.locator('.photoCollection .photoCell')).toHaveCount(2)
  await share.click()
  await m.getByLabel('Shared files').setInputFiles({
    name: 'households',
    mimeType: 'application/csv',
    buffer: Buffer.from('Name,City\nThe Parkers,Springfield'),
  })
  await expect(m).toContainText('1 new')
  await btn(m, 'Import').click()
  await expect(m).toContainText('Added 1')
  await btn(m, 'Done').click()
  await expect(btn(v, /^The Parkers/)).toBeVisible()
  await clean(p)
})
