import type { Locator, Page } from '@playwright/test'
import sharp from 'sharp'
import { test, expect, btn, clean, dialog, view, start } from './helpers'
import { barcode, video, tracks } from './optics'

async function image(code: Locator) {
  return Buffer.from(
    await code.evaluate((c: HTMLCanvasElement) => c.toDataURL().split(',')[1]),
    'base64',
  )
}
async function photo(p: Page, v: Locator, code: Buffer, name = 'Scan the code') {
  const buffer = await sharp(code)
    .resize(611, 611)
    .rotate(7, { background: 'white' })
    .jpeg({ quality: 74 })
    .toBuffer()
  const picker = p.waitForEvent('filechooser')
  await btn(v, name).click()
  await (await picker).setFiles({ name: 'Code.jpg', mimeType: 'image/jpeg', buffer })
}
test('An invitation photo and a camera scan both wait for consent. A QR link cannot navigate. The child code works once', async ({
  page: p,
}, info) => {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  await btn(v, 'Settings').click()
  await btn(v, 'Invite someone').click()
  await btn(m, /^A child’s phone/).click()
  await btn(m, 'Show a code to scan').click()
  const code = await image(m.getByRole('img', { name: 'Single-use local invitation code' }))
  await video(p, code)
  await p.reload()
  await expect(v.getByText('Dentist').first()).toBeVisible()
  const welcome = async () => {
    await p.getByLabel('Household', { exact: true }).selectOption('welcome')
    await p.getByLabel('Layout', { exact: true }).selectOption('phone')
    await btn(v, 'I have an invite').click()
  }
  await welcome()
  const files: string[] = []
  p.on('request', (r) => files.push(new URL(r.url()).pathname))
  const here = p.url()
  await photo(p, v, await barcode('QRCode', new URL('/unrelated', here).toString()))
  await expect(v.getByRole('alert')).toContainText('isn’t a Homefellow demo invitation')
  expect(p.url()).toBe(here)
  await photo(p, v, code)
  await expect(v).toContainText('A child’s invitation')
  await btn(v, 'Cancel').click()
  await expect.poll(() => tracks(p)).toEqual([])
  await btn(v, 'Scan with camera').click()
  await expect(v).toContainText('A child’s invitation')
  await expect.poll(() => tracks(p)).toEqual(['ended'])
  await expect(btn(v, 'A grown-up')).toHaveCount(0)
  await p.screenshot({ path: info.outputPath('child.png') })
  await btn(v, 'Join this device').click()
  await expect(btn(v, 'Jo')).toHaveCount(0)
  await btn(v, 'Nora').click()
  await expect(v.getByText('Dentist').first()).toBeVisible()
  await welcome()
  await photo(p, v, code)
  await expect(v.getByRole('alert')).toContainText('has been used or has run out')
  await expect(btn(v, 'Join this device')).toHaveCount(0)
  expect(files).toContain('/reader/code.wasm')
  expect(files.filter((f) => /reader\/(text|eng)|unrelated|\.(bin|gguf)$/.test(f))).toEqual([])
  await btn(v, 'Back').click()
  await expect(btn(v, 'I have an invite')).toBeVisible()
  await clean(p)
})

test('Pairing photos can only read the current local device. A stale code cannot start another comparison', async ({
  page: p,
}, info) => {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  await btn(v, 'Settings').click()
  await btn(v, 'Devices').click()
  await btn(m, /^Add a device side by side/).click()
  const show = async () => {
    await btn(m, 'Show this device’s code').click()
    return image(m.getByRole('img', { name: 'Local pairing code' }))
  }
  const scan = (code: Buffer) => photo(p, m, code, 'Choose a photo of the pairing code')
  const first = await show()
  await scan(await barcode('QRCode', 'HF-DEMO-1:' + '7'.repeat(32)))
  await expect(m.getByRole('alert')).toContainText('isn’t this device’s')
  await scan(first)
  const numbers = m.locator('.numbers strong')
  await expect(numbers.first()).toHaveText(/^\d{3} \d{3}$/)
  await expect(numbers.last()).toHaveText(await numbers.first().innerText())
  await btn(m, 'They don’t match').click()
  const second = await show()
  await scan(first)
  await expect(m.getByRole('alert')).toContainText('isn’t this device’s')
  await expect(numbers).toHaveCount(0)
  await p.screenshot({ path: info.outputPath('invalid-pair.png') })
  await scan(second)
  await expect(numbers.first()).toHaveText(/^\d{3} \d{3}$/)
  await expect(numbers.last()).toHaveText(await numbers.first().innerText())
  await btn(m, 'Nora').click()
  await btn(m, 'Add').click()
  await btn(m, 'Open this device').click()
  await btn(v, 'Settings').click()
  await expect(v).toContainText('Nora · This device')
  await clean(p)
})
