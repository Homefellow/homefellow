import { readFile } from 'node:fs/promises'
import { test, expect, view, btn, clean, start, device, dialog, openScenario } from './helpers'
import type { Locator, Page } from '@playwright/test'

async function settings(v: Locator) {
  await btn(v, 'Settings').click()
  await btn(v, /^Recovery code/).click()
  return dialog(v)
}

// Let the backup commit between pressing and releasing the next button.
async function holdBackup(page: Page) {
  return page.evaluateHandle(async () => {
    const db = await new Promise<IDBDatabase>((resolve, reject) => {
      const request = indexedDB.open('homefellow-local-demo')
      request.onsuccess = () => resolve(request.result)
      request.onerror = () => reject(request.error)
    })
    const tx = db.transaction('heads')
    const heads = tx.objectStore('heads')
    let held = true
    const wait = () => {
      if (held) heads.count().onsuccess = wait
    }
    wait()
    tx.onabort = tx.oncomplete = () => db.close()
    return () => {
      held = false
    }
  })
}

test('Cancel or defer a recovery exercise, save and print only the practice sheet', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p)
  const m = await settings(v)
  const release = await holdBackup(p)
  try {
    await btn(m, 'Make a local backup').click()
    await expect(m.getByText('Saving changes in this browser…')).toBeVisible()
    await expect(m.getByText('Signed by this household.')).toBeHidden()
    await btn(m, 'Make a new recovery code').hover()
    await p.mouse.down()
  } finally {
    await release.evaluate((finish) => finish())
  }
  await expect(m.getByText('Signed by this household.')).toBeVisible()
  await p.mouse.up()
  await btn(m, 'Cancel').click()
  await btn(m, 'Make a new recovery code').click()
  await btn(m, 'Replace code').click()
  await expect(m.getByRole('listitem')).toHaveCount(0)
  await btn(m, 'Cancel').click()
  await expect(btn(m, 'Bring in this backup')).toBeEnabled()
  await btn(m, 'Write down the recovery words').click()
  await btn(m, 'Unlock demo').click()
  const words = m.getByRole('list', { name: '24 practice words' })
  await expect(words.getByRole('listitem')).toHaveCount(24)
  await expect(words.getByRole('listitem').last()).toHaveText('24Biscuit')
  await expect(m).toContainText('These examples cannot restore a household')
  await btn(m, 'Save or print').click()
  const download = p.waitForEvent('download')
  await btn(m, 'Save example as text').click()
  const saved = await readFile(await (await download).path(), 'utf-8')
  expect(saved).toMatch(/^Homefellow · Practice words only/)
  expect(saved).toContain('1. Riveras')
  expect(saved).toMatch(/24. Biscuit$/)
  await p.evaluate(() => {
    window.print = () => {
      document.body.dataset.printText = document.querySelector('pre.practicePrint')?.textContent ?? ''
    }
  })
  await btn(m, 'Print example').click()
  expect(await p.evaluate(() => document.body.dataset.printText)).toBe(saved)
  await expect(p.locator('pre.practicePrint')).toHaveCount(0)
  await btn(m, 'Later').click()
  await expect(btn(m, 'Bring in this backup')).toBeEnabled()
  await expect(m.getByRole('listitem')).toHaveCount(0)
  await clean(p)
})

test('A newly made key must be kept, survives interruption, then offers Later and clears its reminder', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p)
  const m = await settings(v)
  await btn(m, 'Make a new recovery code').click()
  await btn(m, 'Replace code').click()
  await btn(m, 'Unlock demo').click()
  await expect(btn(m, 'Later')).toHaveCount(0)
  await p.keyboard.press('Escape')
  await expect(m.getByRole('listitem')).toHaveCount(24)
  await p.reload()
  await p.getByLabel('Layout', { exact: true }).selectOption('phone')
  await btn(v, 'Settings').click()
  const reminder = btn(v, /^Keep your recovery code/)
  await expect(reminder).toBeVisible()
  await reminder.click()
  await btn(m, 'Unlock demo').click()
  await btn(m, 'Later').click()
  await btn(m, 'Close').click()
  await expect(reminder).toBeVisible()
  await btn(v, /^Recovery code/).click()
  await btn(m, 'Unlock demo').click()
  await btn(m, 'I’ve kept them safe').click()
  await btn(m, 'Close').click()
  await expect(reminder).toHaveCount(0)
  await expect(btn(v, /^Recovery code/)).toContainText('Kept in this browser')
  await clean(p)
})

test('A device switch relocks the sheet. A stale unlock cannot hide another grown-up’s change', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p)
  const m = await settings(v)
  await btn(m, 'Write down the recovery words').click()
  await btn(m, 'Unlock demo').click()
  await device(p, 3)
  await btn(v, 'Settings').click()
  await expect(btn(v, /^Recovery code/)).toHaveCount(0)
  await device(p, 2)
  await expect(btn(v, /^Recovery code/)).toHaveCount(0)
  await device(p, 0)
  await expect(m.getByRole('listitem')).toHaveCount(0)
  await expect(btn(m, 'Unlock demo')).toBeVisible()
  await device(p, 1)
  await settings(v)
  await btn(m, 'Make a new recovery code').click()
  await btn(m, 'Replace code').click()
  await btn(m, 'Unlock demo').click()
  await btn(m, 'I’ve kept them safe').click()
  await device(p, 0)
  await expect(m).toContainText('review the latest details')
  await expect(btn(m, 'Unlock demo')).toHaveCount(0)
  await btn(m, 'Close').click()
  await expect(m).toContainText('New recovery words were made on Jo')
  await btn(m, 'Got it').click()
  await expect(m).not.toContainText('The old words no longer work')
  await p.reload()
  await p.getByLabel('Layout', { exact: true }).selectOption('phone')
  await settings(v)
  await expect(btn(m, 'Got it')).toHaveCount(0)
  await clean(p)
})

test('The numbered recovery grid becomes one scrollable column on the smallest phone at largest type', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 320, height: 568 })
  await openScenario(p, '/?scene=recovery&layout=phone&fit=1&text=largest')
  const m = dialog(view(p))
  await btn(m, 'Write down the recovery words').click()
  await btn(m, 'Unlock demo').press('Enter')
  const words = m.getByRole('listitem')
  await expect(words).toHaveCount(24)
  expect(
    await words.evaluateAll((els) => new Set(els.map((el) => el.getBoundingClientRect().left)).size),
  ).toBe(1)
  await btn(m, 'I’ve kept them safe').scrollIntoViewIfNeeded()
  await expect(btn(m, 'I’ve kept them safe')).toBeInViewport()
  await clean(p)
  await btn(m, 'I’ve kept them safe').press('Enter')
  await expect(m).toContainText('Backups')
})

test('Automatic backups refresh on return after twenty hours and retain the separate manual copy', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const m = await settings(view(p))
  const daily = m.getByText(/· In this browser/)
  await expect(daily).toBeVisible()
  await expect(daily).toHaveText('Today · 12:58 pm · In this browser')
  await btn(m, 'Make a local backup').click()
  await expect(m.getByText('Signed by this household.')).toBeVisible()
  await btn(m, 'Open automatic backup').click()
  await expect(m).toContainText('already here')
  async function resume(hours: number) {
    await p.clock.setFixedTime(new Date(Date.parse('2026-12-14T18:58:00Z') + hours * 3600000))
    await p.evaluate(() => document.dispatchEvent(new Event('visibilitychange')))
  }
  await resume(19)
  // Chicago has crossed midnight. Check the actual backup time even
  // after the relative day has refreshed on visibilitychange.
  await expect(daily).toHaveText('Yesterday · 12:58 pm · In this browser')
  await resume(20)
  await expect(daily).toHaveText('Today · 8:58 am · In this browser')
  const updated = await daily.textContent()
  await btn(m, 'Make a new recovery code').click()
  await btn(m, 'Replace code').click()
  await btn(m, 'Unlock demo').click()
  await btn(m, 'I’ve kept them safe').click()
  await expect(m.getByText('Made with the previous key')).toBeVisible()
  await expect(btn(m, 'Bring in this backup')).toBeDisabled()
  await expect(btn(m, 'Open automatic backup')).toBeEnabled()
  await expect(daily).toHaveText(updated!)
  // A time correction must not suppress the next backup for days.
  await resume(-1)
  await expect(daily).toHaveText('Today · 11:58 am · In this browser')
  await expect(m.getByText('Made with the previous key')).toBeVisible()
  await clean(p)
})

test('Save a signed file, reject a changed one and restore with another grown-up after reload', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    m = await settings(v)
  const download = p.waitForEvent('download')
  await btn(m, 'Save a backup').click()
  const copy = await download
  expect(copy.suggestedFilename()).toBe('Homefellow-Demo.hfbackup')
  const buffer = await readFile(await copy.path())
  expect(buffer.includes('Biscuit')).toBe(false)
  await expect(m.getByText('Signed by this household.')).toBeVisible()
  await p.reload()
  await p.getByLabel('Layout', { exact: true }).selectOption('phone')
  await device(p, 1)
  await settings(v)
  async function choose(bytes: Buffer) {
    const picker = p.waitForEvent('filechooser')
    await btn(m, 'Bring in a backup').click()
    await (
      await picker
    ).setFiles({ name: 'Example.hfbackup', mimeType: 'application/octet-stream', buffer: bytes })
  }
  await choose(Buffer.alloc(0))
  await expect(m.getByRole('alert')).toContainText('empty')
  await expect(btn(m, 'Bring in this file')).toHaveCount(0)
  await choose(buffer.subarray(1))
  await expect(m.getByRole('alert')).toContainText('unchanged demo backup')
  await expect(btn(m, 'Bring in this file')).toHaveCount(0)
  await choose(buffer)
  await btn(m, 'Remove attachment').click()
  await expect(btn(m, 'Bring in this file')).toHaveCount(0)
  await choose(buffer)
  await btn(m, 'Bring in this file').click()
  await expect(m).toContainText('already here')
  await btn(m, 'Make a new recovery code').click()
  await btn(m, 'Replace code').click()
  await btn(m, 'Unlock demo').click()
  await btn(m, 'I’ve kept them safe').click()
  await choose(buffer)
  await expect(m.getByRole('alert')).toContainText('previous recovery code')
  await expect(btn(m, 'Bring in this file')).toHaveCount(0)
  await btn(m, 'Close').click()
  await clean(p)
})

test('Welcome uses an optional local backup and the numbered practice sheet before choosing a person', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p),
    m = await settings(v)
  const download = p.waitForEvent('download')
  await btn(m, 'Save a backup').click()
  const copy = await download
  await expect(m.getByText('Signed by this household.')).toBeVisible()
  await p.getByLabel('Household', { exact: true }).selectOption('welcome')
  await p.getByLabel('Layout', { exact: true }).selectOption('phone')
  await btn(v, 'Use a recovery code').click()
  await btn(v, 'Use 24 practice words').click()
  await expect(v.getByLabel(/^Practice word /)).toHaveCount(24)
  await expect(btn(v, 'Recover')).toBeDisabled()
  await btn(v, 'Paste example').click()
  await v.getByLabel('Practice word 24').selectOption('garden')
  await btn(v, 'Recover').click()
  await expect(v.getByRole('alert')).toContainText('These words don’t open')
  await btn(v, 'Try other words').click()
  await v.getByLabel('Practice word 24').selectOption('Biscuit')
  const picker = p.waitForEvent('filechooser')
  await btn(v, 'Attach a backup file (optional)').click()
  await (await picker).setFiles(await copy.path())
  await expect(v).toContainText('Backup from this household')
  await btn(v, 'Recover').click()
  await expect(v).toContainText('One verified demo backup attached.')
  await btn(v, 'Yes').click()
  await expect(v).toContainText('Which one are you?')
  await expect(btn(v, 'Eli')).toHaveCount(0)
  await btn(v, 'Jo').click()
  await btn(v, 'Go to Today').click()
  await expect(v.getByText('Dentist').first()).toBeVisible()
  await expect(p.getByLabel('Device', { exact: true })).toHaveValue('4')
  await clean(p)
})

test('A child declines recovery and joins through an invitation with no extra adult device', async ({
  page: p,
}) => {
  await start(p, 'mac', 1440, 960, true)
  const v = view(p)
  await btn(v, 'Use a recovery code').click()
  await btn(v, 'Recover a local copy').click()
  await btn(v, 'No').click()
  await expect(v).toContainText('needs an invitation')
  await expect(btn(v, 'Jo')).toHaveCount(0)
  await btn(v, 'I have an invite').click()
  await btn(v, 'A child').click()
  await btn(v, 'Accept local invite').click()
  await expect(btn(v, 'Sam')).toHaveCount(0)
  await btn(v, 'Eli').click()
  await expect(v.getByText('Dentist').first()).toBeVisible()
  await expect(p.getByLabel('Device', { exact: true })).toHaveValue('4')
  await clean(p)
})

test('An offline download warns before handing off a separate file and keeps the local copy', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p)
  const m = await settings(v)
  await btn(m, 'Make a local backup').click()
  await expect(m.getByText('Signed by this household.')).toBeVisible()
  await btn(m, 'Close').click()
  await btn(p, 'Pause sync').click()
  await btn(v, 'Done').click()
  const box = v.getByPlaceholder('Add to Groceries')
  await box.fill('Golden pears')
  await box.press('Enter')
  await expect(v.getByRole('checkbox', { name: 'Golden pears', exact: true })).toBeVisible()
  await settings(v)
  const downloads: string[] = []
  p.on('download', (item) => downloads.push(item.suggestedFilename()))
  await btn(m, 'Save a backup').click()
  await expect(m.getByRole('alert')).toContainText('missing changes')
  expect(downloads).toEqual([])
  await btn(m, 'Cancel').click()
  await btn(m, 'Save a backup').click()
  const prepared = p.waitForEvent('download')
  await btn(m, 'Download a separate copy').click()
  expect((await prepared).suggestedFilename()).toBe('Homefellow-Demo-Partial.hfbackup')
  await expect(m.getByText('Signed by this household.')).toBeVisible()
  await expect(m).not.toContainText('missing from this earlier backup')
  await btn(p, 'Resume sync').click()
  await clean(p)
})
