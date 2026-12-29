import type { Page } from '@playwright/test'
import { explore, test, expect, start, btn, view, clean, device } from './helpers'

async function add(page: Page, text: string) {
  const box = view(page).getByPlaceholder('Add to Groceries')
  await box.fill(text)
  await box.press('Enter')
}
const item = (page: Page, text: string) => view(page).getByRole('checkbox', { name: text, exact: true })
const saved = (page: Page) => expect(page.locator('.stage')).toHaveAttribute('aria-busy', 'false')

// Fill just the household store. Let IndexedDB run the real head delete,
// unique-index check, transaction rollback and later commit on both engines.
async function fillStorage(page: Page, once = false) {
  await saved(page)
  const reset = await page.evaluateHandle((once) => {
    const put = IDBObjectStore.prototype.put
    IDBObjectStore.prototype.put = function (value, key) {
      if (this.name === 'homes') {
        if (once) IDBObjectStore.prototype.put = put
        throw new DOMException('Full', 'QuotaExceededError')
      }
      return put.call(this, value, key)
    }
    return () => {
      IDBObjectStore.prototype.put = put
    }
  }, once)
  return () => reset.evaluate((restore) => restore())
}

test('A denied save stays recoverable with large type, dark appearance and a keyboard', async ({
  page: p,
}) => {
  await p.emulateMedia({ colorScheme: 'dark', reducedMotion: 'reduce' })
  await start(p, 'phone')
  await p.getByLabel('Text size', { exact: true }).selectOption('largest')
  const v = view(p)
  await expect(v.locator('.viewport')).toHaveCSS('color-scheme', 'dark')
  const release = await fillStorage(p)
  const field = v.getByRole('textbox', { name: 'Add to Groceries' })
  await field.fill('Damsons')
  await field.press('Enter')
  const notice = p.getByRole('alert')
  await expect(notice).toContainText('out of space')
  const retry = btn(notice, 'Try saving again')
  await retry.focus()
  await expect(retry).toBeInViewport({ ratio: 0.95 })
  await release()
  await p.keyboard.press('Enter')
  await expect(notice).toHaveCount(0)
  await saved(p)
  await p.reload()
  await expect(item(p, 'Damsons')).toHaveCount(1)
  await clean(p)
})

test('Out of space keeps an unsaved grocery here and retries the same change once after freeing space', async ({
  page: p,
}, info) => {
  await start(p, 'auto')
  const release = await fillStorage(p)
  await add(p, 'Golden pears')
  const notice = p.getByRole('alert'),
    retry = btn(notice, 'Try saving again')
  await expect(notice).toContainText('out of space')
  await expect(item(p, 'Golden pears')).toBeVisible()
  await expect(view(p).locator('.toast')).toHaveCount(0)
  await expect(p.getByLabel('Household', { exact: true })).toBeDisabled()
  await expect(btn(notice, 'Reload')).toHaveCount(0)
  await retry.click()
  await saved(p)
  await expect(notice).toContainText('only in this tab')
  await p.setViewportSize({ width: 320, height: 568 })
  await expect(view(p).locator('.viewport')).toHaveClass(/phone/)
  await expect(retry).toBeInViewport()
  await p.screenshot({ path: info.outputPath('space.png') })
  await release()
  await retry.click()
  await saved(p)
  await expect(notice).toHaveCount(0)
  await p.setViewportSize({ width: 1440, height: 960 })
  await expect(p.getByLabel('Household', { exact: true })).toBeEnabled()
  await device(p, 1)
  await expect(item(p, 'Golden pears')).toHaveCount(1)
  await p.reload()
  await expect(item(p, 'Golden pears')).toHaveCount(1)
  await add(p, 'Fig jam')
  await saved(p)
  await p.reload()
  await expect(item(p, 'Fig jam')).toBeVisible()
  await clean(p)
})

test('Setup retries one full transaction with all queued calendar changes and continues pairing only once', async ({
  page: p,
}) => {
  await start(p, 'phone', 1440, 960, true)
  const v = view(p),
    retry = btn(p.getByRole('alert'), 'Try saving again')
  await btn(v, 'Start a household').click()
  await v.getByLabel('Household name').fill('The Riveras')
  await btn(v, 'You').click()
  await v.getByLabel('Your name').fill('Sam')
  await btn(v, 'Add').click()
  await fillStorage(p, true)
  await btn(v, "It's just me").click()
  await expect(retry).toBeEnabled()
  await retry.click()
  await btn(v, 'Try a sample calendar').click()
  await v.getByLabel('Work', { exact: true }).selectOption('everything')
  await v.getByLabel('New events go to').selectOption('sample-work')
  await btn(v, 'Continue').click()
  await expect(v).toContainText('New events go to Work')
  await fillStorage(p, true)
  await btn(v, 'Next').click()
  await expect(retry).toBeFocused()
  await expect(btn(v, 'Kitchen screen')).toHaveCount(0)
  await retry.press('Enter')
  await expect(btn(v, 'Kitchen screen')).toBeVisible()
  await fillStorage(p, true)
  await btn(v, 'Kitchen screen').click()
  await expect(retry).toBeEnabled()
  await expect(btn(v, 'Go to Today')).toBeDisabled()
  await retry.click()
  await btn(v, 'Go to Today').click()
  await p.reload()
  await p.getByLabel('Layout', { exact: true }).selectOption('phone')
  await expect(p.getByLabel('Device', { exact: true }).locator('option')).toHaveText(['Sam', 'Kitchen'])
  await btn(v, 'Settings').click()
  await expect(v.getByLabel('New events go to').locator('option:checked')).toHaveText('Work')
  await btn(v, 'Connected calendars').click()
  for (const name of ['Family', 'Work'])
    await expect(v.getByLabel('Share ' + name)).toHaveValue('everything')
  await clean(p)
})

test('Retry after a full store checks whether another tab has advanced the household', async ({
  page: p,
  context,
}) => {
  await start(p)
  const other = await context.newPage()
  await other.clock.setFixedTime(new Date('2026-12-14T18:58:00Z'))
  await other.goto('/')
  await expect(view(other).getByText('Dentist').first()).toBeVisible()
  const release = await fillStorage(p)
  await add(p, 'Stale pears')
  const notice = p.getByRole('alert'),
    retry = btn(notice, 'Try saving again')
  await expect(retry).toBeEnabled()
  await release()
  await add(other, 'Fig jam')
  await saved(other)
  await retry.click()
  await expect(notice).toContainText('Another tab changed')
  await expect(retry).toHaveCount(0)
  await btn(notice, 'Reload').click()
  await expect(item(p, 'Fig jam')).toBeVisible()
  await expect(item(p, 'Stale pears')).toHaveCount(0)
  await other.close()
  await clean(p)
})

test('A paused connection stays quiet until a local change has waited thirty seconds on Today and Household', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 1440, height: 960 })
  await p.clock.install({ time: new Date('2026-12-14T18:58:00Z') })
  await p.goto('/')
  await explore(p)
  const v = view(p),
    note = v.locator('.syncNote'),
    nav = v.locator('nav')
  await btn(p, 'Pause sync').click()
  await p.clock.fastForward(31000)
  await expect(note).toHaveCount(0)
  await add(p, 'Golden pears')
  await saved(p)
  await p.clock.fastForward(24000)
  await expect(note).toHaveCount(0)
  await p.clock.fastForward(7000)
  await expect(note).toContainText('Changes will go out')
  await btn(nav, 'Household').click()
  await expect(note).toBeVisible()
  await btn(nav, 'Planner').click()
  await expect(note).toHaveCount(0)
  await device(p, 1)
  await expect(note).toHaveCount(0)
  await expect(item(p, 'Golden pears')).toHaveCount(0)
  await device(p, 0)
  await btn(nav, 'Today').click()
  await expect(note).toBeVisible()
  await btn(p, 'Resume sync').click()
  await expect(note).toHaveCount(0)
  await device(p, 1)
  await expect(item(p, 'Golden pears')).toBeVisible()
  await clean(p)
})

test('A blocked upgrade leaves the old reader intact and retries here once that tab closes', async ({
  page: p,
  context,
}) => {
  await start(p)
  await add(p, 'Conference pears')
  await saved(p)
  const prior = await context.newPage()
  await prior.goto('/?scene=welcome&preview=1')
  const release = await prior.evaluateHandle(async () => {
    const done = <T>(r: IDBRequest<T>) =>
      new Promise<T>((resolve, reject) => {
        r.onsuccess = () => resolve(r.result)
        r.onerror = () => reject(r.error)
      })
    const name = 'homefellow-local-demo'
    const current = await done(indexedDB.open(name))
    const record = await done(current.transaction('homes').objectStore('homes').get('riveras'))
    current.close()
    await done(indexedDB.deleteDatabase(name))
    const request = indexedDB.open(name, 1)
    request.onupgradeneeded = () => request.result.createObjectStore('homes').add(record, 'riveras')
    const held = await done(request)
    // The second open queues behind the abandoned upgrade.
    return async () => {
      held.close()
      const after = await done(indexedDB.open(name))
      const result = await done(after.transaction('homes').objectStore('homes').get('riveras'))
      after.close()
      return { version: after.version, unchanged: result.version === record.version }
    }
  })
  await p.reload()
  const notice = p.getByRole('alert')
  await expect(notice).toBeVisible()
  expect(await release.evaluate((close) => close())).toEqual({ version: 1, unchanged: true })
  await prior.close()
  await expect(notice).toContainText('Close the other Homefellow tabs')
  await btn(notice, 'Try again').click()
  await expect(item(p, 'Conference pears')).toHaveCount(1)
  await add(p, 'Rainier cherries')
  await saved(p)
  await p.reload()
  await expect(item(p, 'Conference pears')).toHaveCount(1)
  await expect(item(p, 'Rainier cherries')).toHaveCount(1)
  await clean(p)
})

test('An immediate reload and upgrading a saved v1 database retain the last typed change', async ({
  page: p,
}) => {
  await start(p)
  await add(p, 'Golden pears')
  await p.reload()
  await expect(item(p, 'Golden pears')).toBeVisible()
  await saved(p)
  // Reopen this test context’s own genuine WASM image in the first preview’s schema.
  await p.evaluate(async () => {
    const result = <T>(r: IDBRequest<T>) =>
      new Promise<T>((resolve, reject) => {
        r.onsuccess = () => resolve(r.result)
        r.onerror = () => reject(r.error)
      })
    const name = 'homefellow-local-demo'
    const current = await result(indexedDB.open(name))
    const image = await result(current.transaction('homes').objectStore('homes').get('riveras'))
    current.close()
    await result(indexedDB.deleteDatabase(name))
    const legacy = indexedDB.open(name, 1)
    legacy.onupgradeneeded = () => legacy.result.createObjectStore('homes').add(image, 'riveras')
    const db = await result(legacy)
    db.close()
  })
  await p.reload()
  await expect(item(p, 'Golden pears')).toBeVisible()
  await add(p, 'Rainier cherries')
  await saved(p)
  await p.reload()
  await expect(item(p, 'Golden pears')).toBeVisible()
  await expect(item(p, 'Rainier cherries')).toBeVisible()
  await clean(p)
})

test('Two tabs cannot overwrite an edit or bring back a reset household', async ({
  page: p,
  context,
  audit,
}) => {
  const other = await context.newPage()
  audit(other)
  await start(p)
  await other.clock.setFixedTime(new Date('2026-12-14T18:58:00Z'))
  await other.goto('/')
  await expect(view(other).getByText('Dentist').first()).toBeVisible()
  await add(p, 'Golden pears')
  await saved(p)
  await add(other, 'Stale addition')
  await expect(other.getByRole('alert')).toContainText('Another tab changed this demo')
  await btn(other, 'Reload').click()
  await expect(item(other, 'Golden pears')).toBeVisible()
  await expect(item(other, 'Stale addition')).toHaveCount(0)
  let prompt = ''
  p.once('dialog', (dialog) => {
    prompt = dialog.message()
    return dialog.accept()
  })
  await btn(p, 'Reset').click()
  expect(prompt).toContain('Reset the Riveras')
  await expect(item(p, 'Golden pears')).toHaveCount(0)
  // Erasing the old family and preparing a new one are separate operations.
  // Check both so that a blank screen cannot count as a successful reset.
  await expect(view(p).getByText('Dentist').first()).toBeVisible({ timeout: 15000 })
  await saved(p)
  await expect(item(p, 'Golden pears')).toHaveCount(0)
  await add(other, 'Stale after reset')
  await expect(other.getByRole('alert')).toContainText('Another tab changed this demo')
  await other.reload()
  await expect(view(other).getByText('Dentist').first()).toBeVisible()
  await expect(item(other, 'Golden pears')).toHaveCount(0)
  await expect(item(other, 'Stale after reset')).toHaveCount(0)
  await other.close()
  await clean(p)
})

test('Opening and editing a gallery scenario leaves saved data untouched', async ({ page: p }) => {
  await start(p)
  await add(p, 'Regular pears')
  await saved(p)
  await p.goto('/?scene=today&layout=mac&preview=1')
  // Named links build all four stores, just like Explore.
  await expect(view(p).getByText('Dentist').first()).toBeVisible({ timeout: 15000 })
  await expect(item(p, 'Regular pears')).toHaveCount(0)
  await add(p, 'Temporary cherries')
  await expect(item(p, 'Temporary cherries')).toBeVisible()
  await btn(p, 'Preview controls').click()
  await p.getByRole('link', { name: 'Temporary · Exit' }).click()
  await expect(item(p, 'Regular pears')).toBeVisible()
  await expect(item(p, 'Temporary cherries')).toHaveCount(0)
  await clean(p)
})

test('Preferences refused in this browser, recover the household from IndexedDB', async ({
  page: p,
}) => {
  await p.addInitScript(() => {
    Object.defineProperty(Storage.prototype, 'setItem', {
      value() {
        throw new DOMException('Preference storage disabled', 'SecurityError')
      },
    })
  })
  await start(p, 'phone', 385, 820, true)
  await p.getByLabel('Household name').fill('The Riveras')
  await expect(p.getByRole('status')).toContainText('preferences are blocked')
  await btn(p, 'Dismiss').click()
  await btn(p, 'Start a household').click()
  await btn(p, 'You').click()
  await p.getByLabel('Your name').fill('Sam')
  await btn(p, 'Add').click()
  await btn(p, "It's just me").click()
  await btn(p, 'Not now').click()
  await btn(p, 'Go to Today').click()
  await expect(p.getByText('What’s coming up first?')).toBeVisible()
  await add(p, 'Apricots')
  await saved(p)
  await p.reload()
  await btn(p, 'Return to your household').click()
  await expect(item(p, 'Apricots')).toBeVisible()
  await clean(p)
})

test('Temporary client remains usable with IndexedDB denied and explains data loss', async ({
  page: p,
}) => {
  await p.addInitScript(() => {
    Object.defineProperty(window, 'indexedDB', {
      get: () => {
        throw new DOMException('Database disabled', 'SecurityError')
      },
    })
  })
  await p.setViewportSize({ width: 375, height: 667 })
  await p.goto('/')
  await expect(p.getByRole('alert')).toContainText('Can’t open local demo storage')
  const temporary = p.getByRole('link', { name: 'Open temporary demo' })
  await expect(temporary).toBeVisible()
  await p.goto('/?scene=tryAsk')
  await expect(p.getByRole('alert')).toContainText('The Riveras couldn’t open')
  await temporary.click()
  await expect(p).toHaveURL(/scene=welcome/)
  await expect(p.getByText(/Reloading or closing/)).toBeVisible()
  await explore(p)
  await add(p, 'Apricots')
  await expect(item(p, 'Apricots')).toBeVisible()
  await p.reload()
  await explore(p)
  await expect(item(p, 'Apricots')).toHaveCount(0)
  await clean(p)
})

test('A lost local mailbox reports a failed sync without blocking edits or losing pending work', async ({
  page: p,
}) => {
  await start(p)
  async function attachMailbox(restore: boolean) {
    await saved(p)
    await p.evaluate(async (restore) => {
      const result = <T>(request: IDBRequest<T>) =>
        new Promise<T>((resolve, reject) => {
          request.onsuccess = () => resolve(request.result)
          request.onerror = () => reject(request.error)
        })
      const db = await result(indexedDB.open('homefellow-local-demo'))
      const tx = db.transaction('homes', 'readwrite')
      const homes = tx.objectStore('homes')
      const record = await result(homes.get('riveras'))
      const mailbox = ([key]: [string]) => key.startsWith('mail.sqlite')
      const files = record.image.files
      record.image.files = files.filter((entry: [string]) => !mailbox(entry))
      if (restore) {
        record.image.files.push(...(await result(homes.get('test-mailbox'))))
        homes.delete('test-mailbox')
      } else homes.put(files.filter(mailbox), 'test-mailbox')
      homes.put(record, 'riveras')
      await new Promise<void>((resolve, reject) => {
        tx.oncomplete = () => resolve()
        tx.onabort = () => reject(tx.error)
      })
      db.close()
    }, restore)
    await p.reload()
    await expect(view(p).getByText('Dentist').first()).toBeVisible()
  }
  await attachMailbox(false)
  await add(p, 'Gold kiwis')
  const notice = p.getByRole('alert')
  await expect(notice).toContainText('The local mailbox can’t find this household.')
  await btn(notice, 'Retry sync').click()
  await expect(notice).toContainText('keep editing locally')
  await add(p, 'Mango juice')
  await expect(item(p, 'Mango juice')).toBeVisible()
  await device(p, 1)
  await expect(item(p, 'Gold kiwis')).toHaveCount(0)
  await attachMailbox(true)
  await expect(notice).toHaveCount(0)
  await device(p, 1)
  for (const name of ['Gold kiwis', 'Mango juice']) await expect(item(p, name)).toBeVisible()
  await clean(p)
})

test('Reset only clears the visible setup draft or the household that has reached Week', async ({
  page: p,
}) => {
  await start(p, 'phone', 1440, 950, true)
  const v = view(p),
    reset = btn(p, 'Reset')
  const confirm = async (words: string, agree = true) => {
    const modal = p.waitForEvent('dialog')
    const click = reset.click()
    const d = await modal
    const message = d.message()
    if (agree) await d.accept()
    else await d.dismiss()
    await click
    expect(message).toContain(words)
  }
  await expect(reset).toBeDisabled()
  await v.getByLabel('Household name').fill('The Riveras')
  await confirm('Clear this setup draft?', false)
  await expect(v.getByLabel('Household name')).toHaveValue('The Riveras')
  await confirm('Clear this setup draft?')
  await expect(v.getByLabel('Household name')).toHaveValue('')
  const meet = async () => {
    await v.getByLabel('Household name').fill('The Riveras')
    await btn(v, 'Start a household').click()
    // Returning to Welcome resets the preview to Auto. On this desktop
    // the Mac page has already opened the first grown-up's input.
    await expect(p.getByLabel('Layout', { exact: true })).toHaveValue('auto')
    await expect(v.getByLabel('Your name')).toBeFocused()
    await v.getByLabel('Your name').fill('Sam')
    await btn(v, 'Add').click()
    await btn(v, "It's just me").click()
    await expect(btn(v, 'Try a sample calendar')).toBeVisible()
  }
  await meet()
  await btn(v, 'Not now').click()
  await btn(v, 'Kitchen screen').click()
  await expect(v).toContainText('Device joined')
  await confirm('Erase the household you just started')
  await expect(v.getByLabel('Household name')).toHaveValue('')
  await expect(reset).toBeDisabled()
  await meet()
  await btn(v, 'Not now').click()
  await btn(v, 'Enter your home').click()
  await expect(p.getByLabel('Device', { exact: true }).locator('option')).toHaveCount(1)
  await add(p, 'Fictional rice')
  await saved(p)
  await p.getByLabel('Household', { exact: true }).selectOption('welcome')
  await expect(reset).toBeDisabled()
  await btn(v, 'I have an invite').click()
  await confirm('Clear this setup draft?')
  await btn(v, 'Return to your household').click()
  await expect(item(p, 'Fictional rice')).toHaveCount(1)
  await confirm('Erase My household')
  await expect(btn(v, 'Start a household')).toBeVisible()
  await clean(p)
})

test('Holding Enter during Explore starts one household and cannot change the draft under the splash', async ({
  page: p,
}) => {
  const workers: string[] = []
  p.on('worker', (worker) => workers.push(new URL(worker.url()).pathname))
  let resume!: () => void
  const gate = new Promise<void>((done) => {
    resume = done
  })
  await p.route('**/prepare.js', async (route) => {
    await gate
    await route.continue()
  })
  await start(p, 'phone', 1280, 900, true)
  const waiting = p.waitForRequest('**/prepare.js')
  const button = btn(p, 'Explore the Riveras')
  await button.focus()
  await p.keyboard.press('Enter')
  await btn(p, 'Skip intro').press('Enter')
  await waiting
  await expect(p.locator('.splash')).toHaveText(/Opening the Riveras/)
  await expect(p.locator('.splash img')).toHaveAttribute('src', '/crane.svg')
  await expect(p.locator('.splash img')).toHaveCSS('width', '120px')
  const mark = (await p.locator('.splash img').boundingBox())!
  expect(mark.x + mark.width / 2).toBeCloseTo(640)
  expect(mark.y + mark.height / 2).toBeCloseTo(450)
  await p.keyboard.press('Enter')
  await p.keyboard.press('Enter')
  resume()
  await expect(view(p).getByText('Dentist').first()).toBeVisible({ timeout: 20000 })
  await saved(p)
  expect(workers.filter((path) => path === '/prepare.js')).toHaveLength(1)
  await clean(p)
})

test('Welcome shares one engine request with Explore and retries an incomplete response in place', async ({
  page: p,
}) => {
  // The opening overlay paints before Explore reads the saved copy. If the
  // prefetch fails during that read, Explore can already retry it silently.
  // Hold the response until Explore has actually joined the pending load.
  await p.addInitScript(() => {
    const get = IDBObjectStore.prototype.get
    IDBObjectStore.prototype.get = function (key) {
      const request = get.call(this, key)
      if (this.name === 'homes' && key === 'riveras')
        this.transaction.addEventListener('complete', () => {
          document.documentElement.dataset.copyChecked = 'true'
        })
      return request
    }
  })
  let release!: () => void
  const waiting = new Promise<void>((done) => {
    release = done
  })
  let requests = 0
  const extra: string[] = []
  p.on('request', (r) => {
    if (/^https?:/.test(r.url()) && /^\/(ask|voice)\//.test(new URL(r.url()).pathname))
      extra.push(r.url())
  })
  await p.route('**/core.wasm', async (route) => {
    requests++
    if (requests > 1) return route.continue()
    await waiting
    await route.fulfill({ contentType: 'text/html', body: 'Preview unavailable' })
  })
  await start(p, 'phone', 390, 844, true)
  await expect.poll(() => requests).toBe(1)
  await expect(p.getByLabel('Household name')).toBeEditable()
  await btn(p, 'Explore the Riveras').click()
  await btn(p, 'Skip intro').click()
  await expect(p.locator('.stage')).toHaveAttribute('inert', '')
  await expect(p.locator('html')).toHaveAttribute('data-copy-checked', 'true')
  release()
  const message = p.getByRole('alert')
  await expect(message).toContainText('load Homefellow’s local engine')
  await expect(message.getByRole('link')).toHaveCount(0)
  await btn(message, 'Try again').click()
  await expect(view(p).getByText('Dentist').first()).toBeVisible({ timeout: 20000 })
  await saved(p)
  expect(requests).toBe(2)
  expect(extra).toEqual([])
  await clean(p)
})

test('A gallery link or saved copy keeps Welcome inactive from the first render', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 402, height: 874 })
  await p.addInitScript(() => {
    const observer = new MutationObserver(() => {
      const stage = document.querySelector<HTMLElement>('.stage')
      if (!stage) return
      document.documentElement.dataset.firstStage = stage.inert ? 'loading' : 'active'
      observer.disconnect()
    })
    observer.observe(document, { subtree: true, childList: true })
  })
  await p.goto('/?scene=threeDays&layout=phone&preview=1#phone-threeDays')
  await expect(view(p).getByText('Next 3 days', { exact: true }).first()).toBeVisible({ timeout: 20000 })
  await expect(p.locator('html')).toHaveAttribute('data-first-stage', 'loading')
  await clean(p)
  await p.goto('/')
  await expect(btn(p, 'Explore the Riveras')).toBeVisible()
  await expect(p.locator('html')).toHaveAttribute('data-first-stage', 'active')
  await explore(p)
  await saved(p)
  await p.reload()
  await expect(view(p).getByText('Dentist').first()).toBeVisible({ timeout: 20000 })
  await expect(p.locator('html')).toHaveAttribute('data-first-stage', 'loading')
  await clean(p)
})
