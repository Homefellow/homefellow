import { test, expect, view, dialog, start, clean, btn, device, openScenario } from './helpers'
import type { Locator, Page } from '@playwright/test'

async function openBook(v: Locator) {
  await btn(v.locator('nav'), 'Apps').click()
  await btn(v.locator('.appLibrary'), 'Address book').click()
}
async function twoBooks(p: Page) {
  await start(p, 'phone', 1500, 960)
  await btn(p, 'Side by side').click()
  await p.getByLabel('Second device').selectOption('1')
  const sam = view(p),
    jo = p.locator('.pane[data-device="1"]')
  for (const v of [sam, jo]) await openBook(v)
  return [sam, jo]
}
async function importer(v: Locator) {
  await btn(v, 'Address book options').click()
  await btn(dialog(v), 'Import CSV').click()
  return dialog(v)
}
function choose(m: Locator, body: Buffer | string, name = 'addresses.csv') {
  return m.locator('[type=file]').setInputFiles({
    name,
    mimeType: name.endsWith('tsv') ? 'text/tab-separated-values' : 'text/csv',
    buffer: Buffer.isBuffer(body) ? body : Buffer.from(body),
  })
}
const heading = 'Label,Street 1,City,Region,Postal Code,Tags,Verified On'
const line = 'Aunt Sarah,7 Hill Road,Chicago,IL,60611,Book club,'
test('A preview explains changes, missing information, bad dates and duplicates, then saves only the valid rows', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p)
  await openBook(v)
  const m = await importer(v)
  const data = [
    '\ufeff' + heading,
    line,
    'Aunt Sarah,4 Hill Road,Chicago,IL,60611,,',
    ',Street,Chicago,IL,60622,,',
    'Example family,9 Winter St,Chicago,IL,60612,,2026-02-31',
    'The Parkers,,,,,,',
  ].join('\r\n')
  await choose(m, data)
  await expect(m).toContainText('1 new · 1 to update')
  await expect(m).toContainText('3 can’t be added')
  await expect(m).toContainText('Changes street and tags')
  await expect(m).toContainText('The same household as row 2')
  await expect(m).toContainText('No name')
  await expect(m).toContainText('The date can’t be read')
  await expect(m).toContainText('Missing an address')
  await expect(m).not.toContainText(/duplicate_of_row|no_label|bad_date|Street1/)
  await btn(m, 'Cancel').click()
  await expect(v.locator('.contactList')).not.toContainText('The Parkers')
  await importer(v)
  await choose(m, data)
  await btn(m, 'Import').click()
  await expect(m).toContainText('Added 1, updated 1')
  await btn(m, 'Done').click()
  await device(p, 1)
  await openBook(v)
  await expect(btn(v, /The Parkers/)).toContainText('Missing an address')
  await expect(v).not.toContainText('Example family')
  await btn(v, /Aunt Sarah/).click()
  await expect(v).toContainText('7 Hill Road')
  await expect(v).toContainText('Book club')
  await expect(v).toContainText('Received November 22')
  await expect(v).toContainText('Prefers a call on Sundays.')
  await clean(p)
})
test('UTF-16 TSV and Windows CSV keep accented names and punctuation and bring back cards only by request', async ({
  page: p,
}) => {
  await start(p, 'mac')
  const v = view(p)
  await btn(v.locator('nav'), 'Address book').click()
  const m = await importer(v)
  const file =
    'Name\tStreet\tCity\tZIP\tGreeting\r\nJosé Rivera\t45 Pond St\tSpringfield\t62702\tJo’s family'
  const win = Buffer.from(file.replaceAll('\t', ',').replace('’', '\u0092'), 'latin1')
  const text = Buffer.from('\ufeff' + file, 'utf16le')
  for (const b of [text, Buffer.from(text).swap16()]) {
    await choose(m, b, 'example.tsv')
    await expect(m).toContainText('José Rivera')
    await expect(m).toContainText('1 new')
  }
  await choose(m, win)
  await expect(m).toContainText('José Rivera')
  await m.getByRole('switch', { name: /2026/ }).click()
  await btn(m, 'Import').click()
  await btn(m, 'Done').click()
  await btn(v, /José Rivera/).click()
  const page = v.locator('.contactPage')
  await expect(page).toContainText('Jo’s family')
  await page.getByRole('checkbox', { name: 'Received' }).check()
  await btn(v, 'Address book options').click()
  await btn(m, 'Remove').click()
  await btn(m, 'Remove').click()
  await expect(v.locator('.contactList')).not.toContainText('José Rivera')
  await importer(v)
  await choose(m, text, 'example.tsv')
  await expect(m).toContainText('1 removed before')
  await expect(m).toContainText('Removed before')
  await btn(m, 'Cancel').click()
  await expect(v.locator('.contactList')).not.toContainText('José Rivera')
  await importer(v)
  await choose(m, win)
  await m.getByRole('switch', { name: 'Bring back removed households' }).check()
  await btn(m, 'Import').click()
  await expect(m).toContainText('1 brought back')
  await btn(m, 'Done').click()
  await btn(v, /José Rivera/).click()
  await expect(page).toContainText('Received December 14')
  await expect(page).toContainText('Jo’s family')
  await clean(p)
})
test('A preview must acknowledge the new street before replacing another phone’s update', async ({
  page: p,
}) => {
  const [sam, jo] = await twoBooks(p)
  const m = await importer(sam)
  await choose(m, heading + '\n' + line)
  await expect(m).toContainText('1 to update')
  await btn(jo, /Aunt Sarah/).click()
  await btn(jo, 'Edit household').click()
  await dialog(jo).getByLabel('Street', { exact: true }).fill('28 Grove Lane')
  await btn(dialog(jo), 'Save').click()
  await expect(m).toContainText('28 Grove Lane → 7 Hill Road')
  await expect(btn(m, 'Import')).toBeDisabled()
  await btn(m, 'Use this preview').click()
  await btn(m, 'Import').click()
  await expect(m).toContainText('Added 0, updated 1')
  await btn(m, 'Done').click()
  await expect(jo).toContainText('7 Hill Road')
  await clean(p)
})
test('When the matched household goes away a new row needs another look', async ({ page: p }) => {
  const [sam, jo] = await twoBooks(p)
  const m = await importer(sam)
  await choose(m, heading + '\n' + line)
  await expect(m).toContainText('1 to update')
  await btn(jo, /Aunt Sarah/).click()
  await btn(jo, 'Remove Aunt Sarah').click()
  await btn(dialog(jo), 'Remove').click()
  await expect(m).toContainText('1 new')
  await expect(btn(m, 'Import')).toBeDisabled()
  await btn(m, 'Use this preview').click()
  await expect(btn(m, 'Import')).toBeEnabled()
  await btn(m, 'Cancel').click()
  await expect(sam.locator('.contactList')).not.toContainText('Aunt Sarah')
  await clean(p)
})
test('Stale changes and removals respect both phones, while card totals distinguish sent and received', async ({
  page: p,
}) => {
  const [sam, jo] = await twoBooks(p)
  const marks = sam.getByRole('group', { name: '2027 cards for Coach Dana' })
  const summary = sam.locator('.yearCaption')
  await btn(sam, '2027').click()
  await expect(summary).toHaveText('Nobody on the list yet')
  await btn(marks, 'Received').click()
  await expect(summary).toHaveText('0 on the list · 0 sent · 1 received')
  await btn(marks, 'Sent').click()
  await expect(summary).toHaveText('1 on the list · 1 sent · 1 received')
  await btn(marks, 'On the list').click()
  await expect(summary).toHaveText('0 on the list · 0 sent · 1 received')
  for (const v of [sam, jo]) {
    await btn(v, /Aunt Sarah/).click()
    await btn(v, 'Edit household').click()
  }
  await dialog(sam).getByLabel('Street', { exact: true }).fill('8 North Court')
  await dialog(jo).getByLabel('Street', { exact: true }).fill('7 South Court')
  for (const v of [jo, sam]) await btn(dialog(v), 'Save').click()
  await expect(sam).toContainText('This household changed')
  await expect(dialog(sam).getByLabel('Street', { exact: true })).toHaveValue('8 North Court')
  await btn(dialog(sam), 'Cancel').click()
  await expect(sam).toContainText('7 South Court')
  await btn(sam, 'Remove Aunt Sarah').click()
  await btn(jo, 'Edit household').click()
  await dialog(jo).getByLabel('Greeting', { exact: true }).fill('Hello Sarah')
  await btn(dialog(jo), 'Save').click()
  await expect(btn(dialog(sam), 'Remove')).toBeDisabled()
  await btn(dialog(sam), 'Close').click()
  await expect(sam).toContainText('Hello Sarah')
  await clean(p)
})
test('A replacement preview wins a race with an older file, including after invalid input', async ({
  page: p,
}) => {
  await p.addInitScript(() => {
    const read = File.prototype.arrayBuffer
    File.prototype.arrayBuffer = async function () {
      if (this.name === 'older.csv')
        await new Promise<void>((resolve) =>
          window.addEventListener('readOlder', () => resolve(), { once: true }),
        )
      return read.call(this)
    }
  })
  await start(p, 'phone')
  const v = view(p)
  await openBook(v)
  const m = await importer(v)
  await choose(m, 'Name\nDo not add', 'older.csv')
  await expect(m).toContainText('Reading the file')
  await expect(btn(m, 'Import')).toBeDisabled()
  await choose(m, 'Name\nNewer household', 'newer.csv')
  await expect(m).toContainText('Newer household')
  await p.evaluate(() => window.dispatchEvent(new Event('readOlder')))
  await btn(m, 'Import').click()
  await btn(m, 'Done').click()
  await expect(v).toContainText('Newer household')
  await expect(v).not.toContainText('Do not add')
  await importer(v)
  await choose(m, '')
  await expect(m.getByRole('alert')).toContainText('empty')
  await expect(btn(m, 'Import')).toBeDisabled()
  await choose(m, 'Name\nNext household')
  await expect(m).toContainText('Next household')
  await btn(m, 'Cancel').click()
  await clean(p)
})
test('The largest phone keeps the address filter readable and wraps the name and card controls', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 320, height: 568 })
  await openScenario(p, '/?scene=contacts&layout=phone&text=largest&fit=1')
  const v = view(p),
    index = v.locator('.contactList')
  const filter = btn(index, 'No address')
  await expect(filter).toHaveAccessibleDescription('Missing an address')
  await expect(filter).toHaveText('No address')
  await expect(filter).toBeInViewport({ ratio: 1 })
  await expect(index.getByRole('searchbox')).toHaveAttribute('placeholder', 'Search')
  await filter.click()
  await expect(index).toContainText('The Nguyens')
  await filter.click()
  await btn(index, /The Miller Family/).click()
  await expect(v.locator('.bookBar')).toContainText('Household')
  await expect(v.locator('h1')).toHaveText('The Miller Family')
  const checks = v.locator('.cardMarks')
  const sent = btn(checks, 'Sent'),
    received = btn(checks, 'Received')
  expect((await received.boundingBox())!.y).toBeGreaterThan((await sent.boundingBox())!.y)
  await received.click()
  await expect(received).toHaveAttribute('aria-pressed', 'true')
  await btn(v, 'Edit household').click()
  await dialog(v).getByLabel('Greeting', { exact: true }).fill('Alex and Priya')
  await btn(dialog(v), 'Save').click()
  await expect(v.locator('.contactPage')).toContainText('Alex and Priya')
  await clean(p)
})
