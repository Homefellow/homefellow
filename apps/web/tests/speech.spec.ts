import { speechIndex } from './synthetic'
import { test, expect, start, view, btn, dialog, clean, device } from './helpers'
test('Voice without local files explains typing, preserves chat drafts and keeps Ask off the wall', async ({
  page: p,
}) => {
  const requests: string[] = []
  p.on('request', (r) => {
    if (r.url().includes('/voice/')) requests.push(new URL(r.url()).pathname)
  })
  await p.route('**/voice/available.json', (r) => r.fulfill({ json: { packs: [] } }))
  await start(p, 'phone', 1320, 900)
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Ask').click()
  await expect(btn(v, 'Voice')).toBeVisible()
  expect(requests).toEqual([])
  await btn(v, 'Voice').click()
  await expect(v).toContainText('speech is unavailable')
  await btn(v, 'Voice settings').click()
  await expect(m).toContainText('Speech files aren’t included')
  await btn(m, 'Close').click()
  await p.keyboard.press('Escape')
  await expect(v.getByLabel('Question', { exact: true })).toHaveValue('')
  await v.getByLabel('Question', { exact: true }).fill('Who’s Biscuit’s vet?')
  await expect(btn(v, 'Voice')).toHaveCount(0)
  await device(p, 2)
  await expect(btn(v.locator('nav'), 'Ask')).toHaveCount(0)
  await expect(p.locator('option[value=askVoice]')).toHaveCount(0)
  await device(p, 0)
  await expect(v.getByLabel('Question', { exact: true })).toHaveValue('Who’s Biscuit’s vet?')
  expect(requests).toEqual(['/voice/available.json'])
  await clean(p)
})
test('Voice respects metering, Data Saver, cancellation and incomplete files', async ({ page: p }) => {
  const requests: string[] = []
  const pack = {
    kind: 'listen',
    id: 'test',
    bytes: 59092058,
    index: speechIndex('listen', 59092058),
    sha256: '0'.repeat(64),
    notice: 'Synthetic test metadata',
  }
  await p.route('**/voice/available.json', (r) => r.fulfill({ json: { packs: [pack] } }))
  let release!: () => void
  const hold = new Promise<void>((resolve) => {
    release = resolve
  })
  await p.route('**/voice/listen.bin', async (r) => {
    requests.push('listen')
    if (requests.length === 1) await hold
    await r.fulfill({ body: 'incomplete' })
  })
  await p.addInitScript(() => {
    Object.defineProperty(navigator, 'connection', {
      value: Object.assign(new EventTarget(), { type: 'cellular', metered: false, saveData: false }),
    })
  })
  async function change(metered: boolean, saveData: boolean) {
    await p.evaluate(
      (state) => {
        const link = (navigator as Navigator & { connection: EventTarget }).connection
        Object.assign(link, state)
        link.dispatchEvent(new Event('change'))
      },
      { metered, saveData, type: 'wifi' },
    )
  }
  await start(p, 'tablet', 960, 1180)
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Ask').click()
  await btn(v, 'Voice').click()
  await btn(v, 'Get Voice').click()
  const download = btn(m, /Download Listen/)
  await expect(download).toBeDisabled()
  await change(true, false)
  await expect(download).toBeDisabled()
  await change(false, true)
  await expect(download).toBeDisabled()
  expect(requests).toEqual([])
  await change(false, false)
  await download.click()
  await expect.poll(() => requests.length).toBe(1)
  await btn(m, 'Stop download').click()
  release()
  await expect(m).toContainText('Download stopped')
  await download.click()
  await expect(m).toContainText('couldn’t be downloaded and verified')
  await expect(btn(m, 'Remove Listen')).toHaveCount(0)
  await btn(m, 'Close').click()
  await expect(btn(v, 'Start recording')).toHaveCount(0)
  await clean(p)
})
