import type { Page } from '@playwright/test'
import { test, expect, start, btn, clean, device, dialog, view, openLists, listsTab } from './helpers'

async function add(p: Page, text: string) {
  const box = view(p).getByPlaceholder('Add to Groceries')
  await box.fill(text)
  await box.press('Enter')
  await saved(p)
}
const saved = (p: Page) => expect(p.locator('.stage')).toHaveAttribute('aria-busy', 'false')
const item = (p: Page, name: string) => view(p).getByRole('checkbox', { name, exact: true })

// Hold the actual worker's first input. Let it run the real Rust round
// on release, including encrypted delivery in both directions.
async function delay(p: Page, refused = false) {
  await p.addInitScript((refused) => {
    // A successful worker message can still be discarded. Observe the page's
    // WASI commands separately so a foreground retry cannot mask that failure.
    const encode = TextEncoder.prototype.encode
    TextEncoder.prototype.encode = function (input) {
      if (input?.startsWith('{"op":"sync",')) document.documentElement.dataset.foregroundSync = 'yes'
      return encode.call(this, input)
    }
    window.Worker = class extends Worker {
      constructor(url: string | URL, options?: WorkerOptions) {
        if (refused && String(url).endsWith('/catchUp.js'))
          throw new DOMException('No worker', 'NotSupportedError')
        super(url, options)
        if (!String(url).endsWith('/catchUp.js')) return
        this.addEventListener('message', ({ data }) => {
          if (data.image && data.report && !data.failed)
            document.documentElement.dataset.delivered = 'yes'
        })
        this.postMessage = (data, options) => {
          document.documentElement.dataset.waiting = 'yes'
          addEventListener('deliver', () => super.postMessage(data, options as Transferable[]), {
            once: true,
          })
        }
      }
    }
  }, refused)
}
const release = (p: Page) =>
  p.evaluate(() => {
    window.dispatchEvent(new Event('deliver'))
  })

async function reopen(p: Page, refused = false) {
  await start(p)
  await btn(p, 'Pause sync').click()
  await add(p, 'Golden pears')
  await device(p, 1)
  await expect(item(p, 'Golden pears')).toHaveCount(0)
  await add(p, 'Fig jam')
  await delay(p, refused)
  await p.reload()
  await expect(item(p, 'Golden pears')).toBeVisible()
  if (!refused) await expect(p.locator('html')).toHaveAttribute('data-waiting', 'yes')
}

test('While catching up, read saved Today and browse Household before two local devices finish their deliveries', async ({
  page: p,
}, info) => {
  await reopen(p)
  const v = view(p),
    note = v.getByText('Catching up…', { exact: true }),
    nav = v.locator('nav')
  await expect(item(p, 'Fig jam')).toHaveCount(0)
  await expect(note).toHaveCount(0)
  await expect(note).toBeVisible()
  await p.screenshot({ path: info.outputPath('catch-up.png') })
  await btn(nav, 'Household').click()
  await expect(v).toContainText('Home systems')
  await expect(note).toHaveCount(0)
  await btn(nav, 'Today').click()
  await expect(note).toBeVisible()
  await release(p)
  await expect(item(p, 'Fig jam')).toBeVisible()
  await expect(p.locator('html')).toHaveAttribute('data-delivered', 'yes')
  await expect(note).toHaveCount(0)
  await saved(p)
  await expect(p.locator('html')).not.toHaveAttribute('data-foreground-sync', 'yes')
  await device(p, 1)
  await expect(item(p, 'Golden pears')).toBeVisible()
  await p.reload()
  await expect(item(p, 'Fig jam')).toHaveCount(1)
  await expect(p.locator('html')).not.toHaveAttribute('data-waiting', 'yes')
  await clean(p)
})

test('Catching up stays readable at the largest size while the local copy is offline', async ({
  page: p,
}) => {
  await p.emulateMedia({ colorScheme: 'dark', reducedMotion: 'reduce' })
  await reopen(p)
  await p.getByLabel('Layout', { exact: true }).selectOption('phone')
  await p.getByLabel('Text size', { exact: true }).selectOption('largest')
  const v = view(p)
  await expect(v.locator('.viewport')).toHaveCSS('color-scheme', 'dark')
  const status = v.getByRole('status').filter({ hasText: 'Catching up' })
  await expect(status).toBeVisible()
  const box = v.getByRole('textbox', { name: 'Add to Groceries' })
  await box.fill('Plums')
  await box.press('Enter')
  await expect(item(p, 'Plums')).toHaveCount(1)
  await release(p)
  await expect(item(p, 'Fig jam')).toBeVisible()
  await expect(status).toHaveCount(0)
  await expect(item(p, 'Plums')).toHaveCount(1)
  await clean(p)
})

test('An edit during catch-up keeps the newest local copy when the old worker finishes', async ({
  page: p,
}) => {
  await reopen(p)
  await add(p, 'Lemons')
  await release(p)
  await expect(item(p, 'Fig jam')).toBeVisible()
  await device(p, 1)
  await expect(item(p, 'Lemons')).toBeVisible()
  await p.reload()
  for (const name of ['Golden pears', 'Fig jam', 'Lemons']) await expect(item(p, name)).toHaveCount(1)
  await clean(p)
})

test('If this browser cannot start a delivery worker the same mailbox still catches up', async ({
  page: p,
}) => {
  await reopen(p, true)
  await expect(item(p, 'Fig jam')).toBeVisible()
  await expect(p.locator('html')).toHaveAttribute('data-foreground-sync', 'yes')
  await device(p, 1)
  await expect(item(p, 'Golden pears')).toBeVisible()
  await clean(p)
})

test('Access changes queued with groceries are applied before showing the other copy', async ({
  page: p,
}) => {
  await start(p, 'phone')
  const v = view(p)
  await btn(p, 'Pause sync').click()
  await device(p, 1)
  await add(p, 'Golden pears')
  await btn(v, 'Settings').click()
  await btn(v, /^Household apps/).click()
  await dialog(v).getByRole('switch', { name: 'Lists', exact: true }).uncheck()
  await saved(p)
  await delay(p)
  await p.reload()
  await expect(v.getByText('Dentist').first()).toBeVisible()
  await expect(p.locator('html')).not.toHaveAttribute('data-waiting', 'yes')
  await expect(v.getByPlaceholder('Add to Groceries')).toHaveCount(0)
  await expect(item(p, 'Golden pears')).toHaveCount(0)
  await clean(p)
})

for (const layout of ['tablet', 'phone', 'mac']) {
  test(
    layout +
      ' catches up from the keyboard on a child’s device, preserving a modal draft and paused delivery',
    async ({ page: p }) => {
      await start(p, layout, 1440, 960)
      const v = view(p),
        m = dialog(v)
      await btn(p, 'Pause sync').click()
      const market = async () => {
        await openLists(v)
        await btn(v, /^Groceries/).click()
        await expect(v.getByRole('checkbox', { name: 'Apples', exact: true })).toBeVisible()
      }
      await market()
      const add = v.getByRole('textbox', { name: 'Add to Groceries' })
      await add.fill('Golden pears')
      await add.press('Enter')
      const pears = v.getByRole('checkbox', { name: 'Golden pears', exact: true })
      await expect(pears).toBeVisible()
      await device(p, 3)
      await market()
      await expect(pears).toHaveCount(0)
      await p.keyboard.press('Meta+Shift+t')
      await expect(m).toHaveAccessibleName('New to-do')
      const title = m.getByLabel('Title', { exact: true })
      await title.fill('Ask about the pears')
      await p.keyboard.press('Meta+r')
      await expect(title).toHaveValue('Ask about the pears')
      await expect(title).toBeFocused()
      await btn(m, 'Cancel').click()
      await btn(m, 'Discard').click()
      await expect(pears).toHaveCount(0)
      await v.locator('.device').focus()
      await p.keyboard.press('Meta+r')
      await expect(v).toContainText('Local copies synced')
      await expect(pears).toBeVisible()
      await expect(btn(p, 'Resume sync')).toBeVisible()
      await p.keyboard.press('Meta+Shift+e')
      await expect(m).toHaveAccessibleName('New event')
      await btn(m, 'Cancel').click()
      await clean(p)
    },
  )
}

test('A shared screen ignores the personal Catch Up Now and creation shortcuts', async ({ page: p }) => {
  await start(p, 'mac', 1440, 960)
  await btn(p, 'Pause sync').click()
  await device(p, 2)
  const v = view(p)
  await expect(v.locator('nav')).not.toContainText('Household')
  await v.locator('.device').focus()
  for (const key of ['Meta+Shift+e', 'Meta+Shift+t', 'Meta+n', 'Meta+r']) await p.keyboard.press(key)
  await expect(dialog(v)).toHaveCount(0)
  await expect(v).not.toContainText('Local copies synced')
  await expect(btn(p, 'Resume sync')).toBeVisible()
  await clean(p)
})

for (const stale of ['round', 'devices'] as const) {
  test(
    'An old delivery with the right device count cannot replace the current ' + stale,
    async ({ page: p }) => {
      await start(p)
      if (stale === 'devices') {
        await add(p, 'Previous household')
        await expect(item(p, 'Previous household')).toHaveCount(1)
        await p.evaluate(async () => {
          const db = await new Promise<IDBDatabase>((resolve, reject) => {
            const request = indexedDB.open('homefellow-local-demo')
            request.onsuccess = () => resolve(request.result)
            request.onerror = () => reject(request.error)
          })
          const tx = db.transaction('homes', 'readwrite')
          const rows = tx.objectStore('homes')
          const current = rows.get('riveras')
          current.onsuccess = () => rows.put(current.result.image, 'earlier')
          await new Promise<void>((resolve, reject) => {
            tx.oncomplete = () => resolve()
            tx.onabort = () => reject(tx.error)
          })
          db.close()
        })
        p.once('dialog', (dialog) => dialog.accept())
        await btn(p, 'Reset').click()
        await expect(item(p, 'Previous household')).toHaveCount(0)
        // An empty pane has no old item either. Wait for the new family on Today.
        await expect(p.getByLabel('Household', { exact: true })).toHaveValue('riveras')
        await expect(view(p).getByText('Dentist').first()).toBeVisible({ timeout: 15000 })
        await expect(p.getByLabel('Device', { exact: true })).toHaveValue('0')
        await saved(p)
        await expect(item(p, 'Previous household')).toHaveCount(0)
      }
      await btn(p, 'Pause sync').click()
      await add(p, 'Golden pears')
      await device(p, 1)
      await add(p, 'Fig jam')
      await p.addInitScript((stale) => {
        const old = async () => {
          const db = await new Promise<IDBDatabase>((resolve, reject) => {
            const request = indexedDB.open('homefellow-local-demo')
            request.onsuccess = () => resolve(request.result)
            request.onerror = () => reject(request.error)
          })
          const read = db.transaction('homes').objectStore('homes').get('earlier')
          const result = await new Promise<unknown>((resolve, reject) => {
            read.onsuccess = () => resolve(read.result)
            read.onerror = () => reject(read.error)
          })
          db.close()
          return result
        }
        window.Worker = class extends Worker {
          constructor(url: string | URL, options?: WorkerOptions) {
            super(url, options)
            if (!String(url).endsWith('/catchUp.js')) return
            this.postMessage = async (message) => {
              const image = stale === 'round' ? message.image : await old()
              const round = stale === 'round' ? 'previous' : message.round
              document.documentElement.dataset.stale = stale
              this.dispatchEvent(
                new MessageEvent('message', {
                  data: { image, round, report: { events: [], stopped: [] } },
                }),
              )
            }
          }
        }
      }, stale)
      await p.reload()
      await expect(p.locator('html')).toHaveAttribute('data-stale', stale)
      await expect(item(p, 'Fig jam')).toBeVisible()
      await expect(item(p, 'Previous household')).toHaveCount(0)
      await saved(p)
      await p.reload()
      for (const name of ['Golden pears', 'Fig jam']) await expect(item(p, name)).toHaveCount(1)
      await expect(p.locator('html')).not.toHaveAttribute('data-stale', stale)
      await clean(p)
    },
  )
}

test('One phone edit reaches the laptop and frame, a private list stays off the frame', async ({
  page: p,
}) => {
  await start(p, 'phone', 1520, 920)
  const v = view(p)
  const layout = p.getByLabel('Layout', { exact: true })
  const shared = 'Conference pears'
  const personal = 'Surprise party'
  await openLists(v)
  await btn(v, /^Groceries/).click()
  const input = v.getByRole('textbox', { name: 'Add to Groceries' })
  await input.fill(shared)
  await input.press('Enter')
  await expect(item(p, shared)).toHaveCount(1)
  await saved(p)
  await device(p, 1)
  await layout.selectOption('mac')
  await btn(v.locator('nav'), listsTab).click()
  await expect(item(p, shared)).toHaveCount(1)
  await btn(v.locator('.listIndex'), 'New list').click()
  const editor = dialog(v)
  await editor.getByLabel('Name').fill(personal)
  await editor.getByRole('switch', { name: /Private/ }).check()
  await btn(editor, 'Add list').click()
  await expect(btn(v.locator('.listIndex'), /^Surprise party/)).toHaveCount(1)
  await saved(p)
  await device(p, 2)
  await expect(layout).toHaveValue('frame')
  await btn(v.locator('nav'), listsTab).click()
  await expect(item(p, shared)).toHaveCount(1)
  await expect(v).not.toContainText(personal)
  await expect(btn(v, 'Ask')).toHaveCount(0)
  await device(p, 0)
  await layout.selectOption('tablet')
  await openLists(v)
  // Private lists are visible on the family’s personal devices.
  await expect(v.locator('.listIndex')).toContainText(personal)
  await btn(v, /^Groceries/).click()
  await expect(item(p, shared)).toHaveCount(1)
  await clean(p)
})
