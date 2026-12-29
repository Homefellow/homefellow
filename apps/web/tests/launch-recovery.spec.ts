import type { Page } from '@playwright/test'
import { test, expect, start, btn, view, clean, dialog, explore, device, scene } from './helpers'

type Damage = 'storage' | 'future' | 'restore' | 'read'

// Change an isolated test profile's file, not any household rows. Keep the previous
// image for retries. SQLite user_version is a big-endian word at byte 60.
async function file(p: Page, change: Damage, index = 1, slot = 'riveras') {
  await expect(p.locator('.stage')).toHaveAttribute('aria-busy', 'false')
  return p.evaluate(
    async ({ change, index, slot }) => {
      const request = <T>(r: IDBRequest<T>) =>
        new Promise<T>((resolve, reject) => {
          r.onsuccess = () => resolve(r.result)
          r.onerror = () => reject(r.error)
        })
      const db = await request(indexedDB.open('homefellow-local-demo'))
      const tx = db.transaction('homes', 'readwrite')
      const store = tx.objectStore('homes')
      const record = await request(store.get(slot))
      const files: [string, Uint8Array][] = record.image.files
      const filename = index === -1 ? 'mail.sqlite' : 'device-' + index + '.sqlite'
      const dbFile = files.find(([key]) => key === filename)!
      const backup = 'test-original-' + slot + '-' + index
      if (change === 'restore') {
        dbFile[1] = await request(store.get(backup))
        store.delete(backup)
      } else if (change !== 'read') {
        store.put(dbFile[1], backup)
        if (change === 'future') new DataView(dbFile[1].buffer, dbFile[1].byteOffset).setInt32(60, 99999)
        else dbFile[1][0] = 0
      }
      if (change !== 'read') store.put(record, slot)
      const stamp = {
        version: record.version,
        count: record.image.count,
        header: dbFile[1][0],
        photos: files.filter(([k]) => k.startsWith('device-' + index + '.files/')).length,
      }
      await new Promise<void>((yes, no) => {
        tx.oncomplete = () => yes()
        tx.onabort = () => no(tx.error)
      })
      db.close()
      return stamp
    },
    { change, index, slot },
  )
}
async function remember(p: Page) {
  await start(p)
  await view(p).getByPlaceholder('Add to Groceries').fill('Rivera peaches')
  await view(p).getByPlaceholder('Add to Groceries').press('Enter')
  await expect(peaches(p)).toBeVisible()
}
const peaches = (p: Page) => view(p).getByRole('checkbox', { name: 'Rivera peaches', exact: true })

test('Cancel leaves a failed copy intact. Retry uses its repaired file and the original household', async ({
  page: p,
}, info) => {
  await remember(p)
  const stamp = await file(p, 'storage')
  await p.setViewportSize({ width: 320, height: 568 })
  await p.reload()
  const m = dialog(p)
  await expect(m).toContainText('device 2')
  await expect(m).toContainText('The Riveras')
  await expect(btn(m, 'Try again')).toBeFocused()
  await p.screenshot({ path: info.outputPath('retry.png') })
  await btn(m, 'Start fresh').click()
  await expect(m).toContainText('other devices')
  await expect(btn(m, 'Cancel')).toBeFocused()
  await expect(btn(m, 'Reset local copy')).toBeInViewport()
  for (const button of await m.getByRole('button').all()) {
    expect((await button.boundingBox())!.height).toBeGreaterThanOrEqual(44)
  }
  await p.screenshot({ path: info.outputPath('confirm.png') })
  await p.keyboard.press('Escape')
  await expect(btn(m, 'Try again')).toBeFocused()
  await btn(m, 'Start fresh').click()
  await btn(m, 'Cancel').click()
  expect(await file(p, 'read')).toEqual(stamp)
  await btn(m, 'Try again').click()
  await expect(m).toContainText('device 2')
  // Behind the dialog, the page still says why nothing is open.
  await btn(m, 'Dismiss').click()
  const notice = p.getByRole('alert')
  await expect(notice).toContainText('Homefellow couldn’t open your home.')
  await btn(notice, 'Try again').click()
  await expect(m).toContainText('device 2')
  await file(p, 'restore')
  await btn(m, 'Try again').click()
  await expect(m).toHaveCount(0)
  await expect(peaches(p)).toBeVisible()
  await clean(p)
})
test('A second damaged device needs a separate decision before it can be cleared', async ({
  page: p,
}) => {
  await remember(p)
  await file(p, 'storage', 0)
  await file(p, 'storage', 3)
  await p.reload()
  const m = dialog(p)
  await expect(m).toContainText('device 1')
  await btn(m, 'Start fresh').click()
  await btn(m, 'Reset local copy').click()
  await expect(m).toContainText('device 4')
  await expect(btn(m, 'Reset local copy')).toHaveCount(0)
  expect((await file(p, 'read', 3)).header).toBe(0)
  await file(p, 'restore', 3)
  await btn(m, 'Try again').click()
  await expect(view(p).getByText('Soccer').first()).toBeVisible()
  await expect(peaches(p)).toBeVisible()
  await device(p, 0)
  await expect(view(p)).toContainText('This copy is empty')
  await device(p, 3)
  await expect(view(p)).not.toContainText('This copy is empty')
  await clean(p)
})
test('A failed mailbox never targets an individual copy for deletion', async ({ page: p }) => {
  await remember(p)
  const stamp = await file(p, 'storage', -1)
  await p.setViewportSize({ width: 834, height: 1194 })
  await p.reload()
  const m = dialog(p)
  await expect(m).toContainText('Nothing has been removed')
  await expect(btn(m, 'Start fresh')).toHaveCount(0)
  await expect(btn(m, 'Reset local copy')).toHaveCount(0)
  expect(await file(p, 'read', -1)).toEqual(stamp)
  await file(p, 'restore', -1)
  await btn(m, 'Try again').click()
  await expect(peaches(p)).toBeVisible()
  await clean(p)
})

test('Clearing a damaged Kitchen tablet removes its local photo without clearing the family', async ({
  page: p,
}, info) => {
  await remember(p)
  await device(p, 2)
  const v = view(p),
    m = dialog(v)
  await btn(v.locator('nav'), 'Apps').click()
  await btn(m, 'Family Screen help').click()
  await btn(m, 'Photo frame').click()
  await m.getByLabel('Grown-up code').fill('2468')
  await btn(m, 'Open photo frame').click()
  await btn(m, 'Add photos').click()
  await m.getByLabel('Choose photos from this device').setInputFiles('ui/album/jo.jpg')
  await btn(m, 'Add 1 photo').click()
  await btn(m, 'Done').click()
  const framePhotos = () =>
    p.evaluate(
      () =>
        new Promise<number>((resolve, reject) => {
          const request = indexedDB.open('homefellow-local-demo')
          request.onsuccess = () => {
            const db = request.result
            const count = db.transaction('frames').objectStore('frames').count()
            count.onsuccess = () => resolve(count.result)
            count.onerror = () => reject(count.error)
            db.close()
          }
          request.onerror = () => reject(request.error)
        }),
    )
  await file(p, 'storage', 2)
  expect(await framePhotos()).toBe(1)
  await p.setViewportSize({ width: 1194, height: 834 })
  await p.reload()
  const problem = dialog(p)
  await expect(problem).toContainText('device 3')
  await btn(problem, 'Start fresh').click()
  await expect(btn(problem, 'Cancel')).toBeFocused()
  await p.screenshot({ path: info.outputPath('tablet.png') })
  await btn(problem, 'Reset local copy').click()
  await expect(v).toContainText('This copy is empty')
  expect(await framePhotos()).toBe(0)
  await btn(v, 'Switch to Sam').click()
  await expect(peaches(p)).toBeVisible()
  await clean(p)
})
test('A newer database is retryable without offering reset, including on a direct Ask link', async ({
  page: p,
}, info) => {
  await remember(p)
  const stamp = await file(p, 'future')
  await p.goto('/?scene=tryAsk&example=trip&inspect=1')
  const m = dialog(p)
  await expect(m).toContainText('Update Homefellow')
  await p.screenshot({ path: info.outputPath('update.png') })
  await expect(btn(m, 'Start fresh')).toHaveCount(0)
  await expect(btn(m, 'Reset local copy')).toHaveCount(0)
  expect(await file(p, 'read')).toEqual(stamp)
  await btn(m, 'Dismiss').click()
  await expect(p.getByRole('alert')).toContainText('Update Homefellow to open your home.')
  await btn(p.getByRole('alert'), 'Try again').click()
  await expect(m).toContainText('Update Homefellow')
  await file(p, 'restore')
  await btn(m, 'Try again').click()
  await expect(view(p).getByLabel('Question', { exact: true })).toBeVisible()
  await btn(view(p).locator('nav'), 'Today').click()
  await expect(peaches(p)).toBeVisible()
  await clean(p)
})
test('Reset removes only one unreadable device, leaving a working household and a path to rejoin', async ({
  page: p,
}) => {
  await remember(p)
  const v = view(p)
  await p.getByLabel('Layout', { exact: true }).selectOption('phone')
  await scene(p, 'photos')
  await btn(v, 'New collection').click()
  await dialog(v).getByLabel('Title').fill('At home')
  await btn(dialog(v), 'Create').click()
  await btn(v, 'Add photos').first().click()
  await btn(dialog(v), /Golden hour Choose/).click()
  await btn(dialog(v), 'Add 1').click()
  await expect(v.locator('.photoGrid img')).toHaveCount(1)
  const stamp = await file(p, 'storage')
  expect(stamp.photos).toBeGreaterThan(0)
  await p.reload()
  const m = dialog(p)
  await btn(m, 'Start fresh').click()
  await btn(m, 'Reset local copy').click()
  await expect(view(p)).toContainText('This copy is empty')
  await expect(btn(view(p), 'Join again with an invite')).toBeVisible()
  const cleared = await file(p, 'read')
  expect(cleared.version).not.toBe(stamp.version)
  expect(cleared.count).toBe(stamp.count)
  expect(cleared.photos).toBe(0)
  await btn(view(p), 'Switch to Sam').click()
  await expect(peaches(p)).toBeVisible()
  expect((await file(p, 'read', 0)).photos).toBeGreaterThan(0)
  await p.reload()
  await expect(peaches(p)).toBeVisible()
  await device(p, 1)
  await expect(view(p)).toContainText('This copy is empty')
  await btn(view(p), 'Join again with an invite').click()
  await expect(p.getByLabel('Device', { exact: true })).toHaveValue('0')
  const invitation = view(p).locator('.settingsDetail')
  await btn(invitation, 'Jo').click()
  await btn(invitation, 'Join local device').click()
  await btn(invitation, 'Open this device').click()
  await expect(peaches(p)).toBeVisible()
  await clean(p)
})
test('A newer write from another tab prevents the old reset from clearing the repaired copy', async ({
  page: p,
  context,
}) => {
  await remember(p)
  const other = await context.newPage()
  await other.goto('/')
  await expect(peaches(other)).toBeVisible()
  await file(p, 'storage')
  await p.reload()
  const m = dialog(p)
  await btn(m, 'Start fresh').click()
  const box = view(other).getByPlaceholder('Add to Groceries')
  await box.fill('Rivera plums')
  await box.press('Enter')
  const plums = (page: Page) => view(page).getByRole('checkbox', { name: 'Rivera plums', exact: true })
  await expect(plums(other)).toBeVisible()
  const newer = await file(other, 'read')
  await btn(m, 'Reset local copy').click()
  await expect(m).toContainText('Another tab')
  expect(await file(p, 'read')).toEqual(newer)
  await btn(m, 'Try again').click()
  await expect(plums(p)).toBeVisible()
  await device(p, 1)
  await expect(plums(p)).toBeVisible()
  await clean(p)
})
test('Reset on the only device returns to setup without clearing the separate Riveras', async ({
  page: p,
}) => {
  await remember(p)
  await p.getByLabel('Household', { exact: true }).selectOption('welcome')
  await p.getByLabel('Household name').fill('Rivera cabin')
  await btn(p, 'Start a household').click()
  await expect(p.getByLabel('Your name')).toBeFocused()
  await p.getByLabel('Your name').fill('Sam')
  await btn(p, 'Add').click()
  await btn(p, "It's just me").click()
  await btn(p, 'Not now').click()
  await btn(p, 'Enter your home').click()
  await expect(p.getByText('What’s coming up first?')).toBeVisible()
  await file(p, 'storage', 0, 'new')
  await p.reload()
  const m = dialog(p)
  await expect(m).toContainText('My household')
  await btn(m, 'Start fresh').click()
  await expect(m).toContainText('only device')
  await btn(m, 'Reset local copy').click()
  await expect(btn(p, 'Start a household')).toBeVisible()
  await expect(btn(p, 'Return to your household')).toHaveCount(0)
  await explore(p)
  await expect(peaches(p)).toBeVisible()
  await clean(p)
})
