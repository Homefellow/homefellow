import type { Page } from '@playwright/test'
import { test, expect, start, btn, view, clean } from './helpers'

const item = (p: Page, text: string) => view(p).getByRole('checkbox', { name: text, exact: true })
const saved = (p: Page) => expect(p.locator('.stage')).toHaveAttribute('aria-busy', 'false')
const household = (p: Page) => p.getByLabel('Household', { exact: true })
async function add(p: Page, text: string) {
  const box = view(p).getByPlaceholder('Add to Groceries')
  await box.fill(text)
  await box.press('Enter')
  await expect(item(p, text)).toBeVisible()
  await saved(p)
}
// Setup has its own Dentist appointment. Wait for the sample household's Today screen.
const today = (p: Page) =>
  expect(view(p).locator('.today').getByText('Dentist').first()).toBeVisible({ timeout: 15000 })
async function reset(p: Page) {
  p.once('dialog', (dialog) => dialog.accept())
  await btn(p, 'Reset').click()
}
// Stop at Week, where Setup reopens its saved household whenever it mounts.
async function setUp(p: Page) {
  const v = view(p)
  await v.getByLabel('Household name').fill('The Cedars')
  await btn(v, 'Start a household').click()
  await v.getByLabel('Your name').fill('Sam')
  await btn(v, 'Add').click()
  await btn(v, "It's just me").click()
  await expect(btn(v, 'Try a sample calendar')).toBeVisible()
}
async function finishSetup(p: Page) {
  await btn(view(p), 'Not now').click()
  await btn(view(p), 'Enter your home').click()
  await expect(household(p)).toHaveValue('new')
}

// Read each slot's version and whether it holds a household, not its contents.
const stored = (p: Page) =>
  p.evaluate(async () => {
    const result = <T>(r: IDBRequest<T>) =>
      new Promise<T>((resolve, reject) => {
        r.onsuccess = () => resolve(r.result)
        r.onerror = () => reject(r.error)
      })
    const db = await result(indexedDB.open('homefellow-local-demo'))
    const homes = db.transaction('homes').objectStore('homes')
    const [slots, records] = await Promise.all([result(homes.getAllKeys()), result(homes.getAll())])
    db.close()
    const rows = slots.map((slot, i) => [
      slot,
      { version: records[i].version, home: !!records[i].image },
    ])
    return Object.fromEntries(rows) as Record<'riveras' | 'new', { version: string; home: boolean }>
  })
const erased = { version: expect.any(String), home: false }

type Watched = Window & {
  opens: { erased: number; prepared: number; personal: number; setup: number }
  refuse: () => void
  unwatch: () => void
}
// Count what this page opens and leave its first example workers waiting
// until refuse(). Added nodes show a Setup that came and went between checks.
function watch(waiting: number) {
  const opens = { erased: 0, prepared: 0, personal: 0, setup: 0 }
  const Original = Worker
  const { get, put } = IDBObjectStore.prototype
  let held: Worker
  window.Worker = class extends Original {
    constructor(url: string | URL, options?: WorkerOptions) {
      super(url, options)
      if (!String(url).endsWith('/prepare.js') || ++opens.prepared > waiting) return
      held = this
      this.postMessage = () => {}
    }
  }
  IDBObjectStore.prototype.get = function (key) {
    if (this.name === 'homes' && key === 'new') opens.personal++
    return get.call(this, key)
  }
  IDBObjectStore.prototype.put = function (value, key) {
    if (this.name === 'homes' && key === 'new') opens.personal++
    if (this.name === 'homes' && key === 'riveras' && !value.image)
      this.transaction.addEventListener('complete', () => opens.erased++)
    return put.call(this, value, key)
  }
  const observer = new MutationObserver((changes) => {
    for (const node of changes.flatMap((change) => [...change.addedNodes]))
      if (node instanceof Element && (node.matches('.setup') || node.querySelector('.setup')))
        opens.setup++
  })
  observer.observe(document, { childList: true, subtree: true })
  Object.assign(window, {
    opens,
    refuse: () => held.dispatchEvent(new Event('error')),
    unwatch() {
      window.Worker = Original
      Object.assign(IDBObjectStore.prototype, { get, put })
      observer.disconnect()
    },
  })
}
const opens = (p: Page) => p.evaluate(() => (window as unknown as Watched).opens)
const unwatch = (p: Page) => p.evaluate(() => (window as unknown as Watched).unwatch())
// The old family is gone and nothing else has taken its place while the worker waits.
async function refuse(p: Page, prepared = 1) {
  await expect.poll(async () => (await opens(p)).prepared).toBe(prepared)
  await expect(p.locator('.stage')).toHaveAttribute('inert', '')
  await expect(p.locator('.device, .setup, [role=alert]')).toHaveCount(0)
  await p.evaluate(() => (window as unknown as Watched).refuse())
}

test('A failed sample reset keeps unfinished setup closed until a retry or a fresh launch opens one new family', async ({
  page: p,
}) => {
  await start(p, 'mac', 1440, 960, true)
  await setUp(p)
  await household(p).selectOption('riveras')
  await today(p)
  await add(p, 'Golden pears')
  const before = await stored(p),
    problem = p.getByRole('alert')
  await p.evaluate(watch, 2)
  p.once('dialog', (dialog) => dialog.dismiss())
  await btn(p, 'Reset').click()
  await expect(item(p, 'Golden pears')).toBeVisible()
  expect(await stored(p)).toEqual(before)
  await reset(p)
  for (const prepared of [1, 2]) {
    await refuse(p, prepared)
    await expect(problem).toContainText('The Riveras couldn’t open')
    await expect(problem).toContainText('The old copy was erased.')
    await expect(problem).toContainText('Unable to open the example worker.')
    await expect(problem.getByRole('heading')).toBeFocused()
    await expect(household(p)).toHaveValue('riveras')
    await expect(btn(p, 'Reset')).toBeDisabled()
    expect(await opens(p)).toEqual({ erased: 1, prepared, personal: 0, setup: 0 })
    expect(await stored(p)).toEqual({ ...before, riveras: erased })
    if (prepared === 1) await btn(problem, 'Try again').press('Enter')
  }
  // A new page can't tell that a reset caused this, so it says only what it knows.
  await p.addInitScript(watch, 1)
  await p.reload()
  await refuse(p)
  await expect(problem).toContainText('The Riveras couldn’t open')
  await expect(problem).not.toContainText('erased')
  await btn(problem, 'Try again').click()
  await today(p)
  await saved(p)
  await expect(household(p)).toHaveValue('riveras')
  await expect(p.getByLabel('Device', { exact: true })).toHaveValue('0')
  await expect(item(p, 'Golden pears')).toHaveCount(0)
  expect(await opens(p)).toEqual({ erased: 0, prepared: 2, personal: 0, setup: 0 })
  await add(p, 'Fig jam')
  await p.reload()
  await expect(item(p, 'Fig jam')).toHaveCount(1)
  await expect(item(p, 'Golden pears')).toHaveCount(0)
  expect(await opens(p)).toEqual({ erased: 0, prepared: 0, personal: 0, setup: 0 })
  expect((await stored(p)).new).toEqual(before.new)
  await household(p).selectOption('welcome')
  await expect(btn(view(p), 'Try a sample calendar')).toBeVisible()
  await expect(btn(view(p), 'Not now')).toBeEnabled()
  await clean(p)
})

test('Leaving a failed sample reset resumes setup with its choices, or finds the household another tab finished instead', async ({
  page: p,
  context,
  audit,
}) => {
  await start(p, 'mac', 1440, 960, true)
  await setUp(p)
  const v = view(p),
    problem = p.getByRole('alert'),
    work = (page: Page) => view(page).getByLabel('Work', { exact: true }),
    sam = (page: Page) => btn(view(page).getByRole('group', { name: 'Owner of Work' }), 'Sam')
  async function choices(page: Page) {
    await expect(work(page)).toHaveValue('busy_only')
    await expect(sam(page)).toHaveAttribute('aria-pressed', 'true')
  }
  await btn(v, 'Try a sample calendar').click()
  await sam(p).click()
  await work(p).selectOption('busy_only')
  await choices(p)
  await household(p).selectOption('riveras')
  await today(p)
  await saved(p)
  const before = await stored(p)
  await p.evaluate(watch, 1)
  await reset(p)
  await refuse(p)
  await expect(btn(problem, 'Resume setup')).toBeVisible()
  await expect(btn(problem, 'Return to welcome')).toHaveCount(0)
  // Resume from a second tab, so this one keeps waiting with what it read earlier.
  const other = await context.newPage()
  audit(other)
  await other.addInitScript(watch, 1)
  await other.setViewportSize({ width: 1440, height: 960 })
  await other.clock.setFixedTime(new Date('2026-12-14T18:58:00Z'))
  await other.goto('/?layout=mac')
  await refuse(other)
  await btn(other.getByRole('alert'), 'Resume setup').press('Enter')
  await choices(other)
  await clean(other)
  await other.reload()
  await choices(other)
  expect(await opens(other)).toMatchObject({ erased: 0, prepared: 0 })
  expect(await stored(other)).toEqual({ ...before, riveras: erased })
  await btn(view(other), 'Continue').click()
  await btn(view(other), 'Next').click()
  await btn(view(other), 'Enter your home').click()
  await add(other, 'Cedar pears')
  const completed = await stored(other)
  await other.close()
  await btn(problem, 'Resume setup').click()
  await expect(btn(v, 'Return to your household')).toBeVisible()
  await expect(btn(p, 'Reset')).toBeDisabled()
  await clean(p)
  expect(await opens(p)).toMatchObject({ erased: 1, prepared: 1 })
  expect(await stored(p)).toEqual(completed)
  await unwatch(p)
  await btn(v, 'Return to your household').click()
  await expect(item(p, 'Cedar pears')).toBeVisible()
  await expect(household(p)).toHaveValue('new')
  await clean(p)
})

test('Leaving a failed sample reset stays on Welcome after a reload instead of preparing another family for an unfinished invite', async ({
  page: p,
}) => {
  await start(p, 'mac', 1440, 960, true)
  const v = view(p),
    invite = btn(v, 'I have an invite'),
    accept = btn(v, 'Accept local invite')
  const name = v.getByLabel('Household name')
  await name.fill('The Cedars')
  await invite.click()
  await expect(accept).toBeVisible({ timeout: 15000 })
  await household(p).selectOption('riveras')
  await today(p)
  await saved(p)
  await p.evaluate(watch, 1)
  await reset(p)
  await refuse(p)
  await btn(p.getByRole('alert'), 'Return to welcome').click()
  await expect(invite).toBeVisible()
  await expect(name).toHaveValue('The Cedars')
  await clean(p)
  expect(await opens(p)).toMatchObject({ erased: 1, prepared: 1 })
  const left = await stored(p)
  expect(left).toEqual({ riveras: erased })
  await p.addInitScript(watch, 0)
  await p.reload()
  await expect(invite).toBeVisible()
  await saved(p)
  expect(await opens(p)).toMatchObject({ prepared: 0 })
  expect(await stored(p)).toEqual(left)
  await expect(name).toHaveValue('The Cedars')
  await clean(p)
})

// Fail just one read, leaving both stored households untouched.
function refuseRead(slot: string) {
  const get = IDBObjectStore.prototype.get
  IDBObjectStore.prototype.get = function (key) {
    if (this.name !== 'homes' || key !== slot) return get.call(this, key)
    IDBObjectStore.prototype.get = get
    throw new DOMException('Read refused', 'UnknownError')
  }
}

test('A sample link preserves My household across resets and Retry follows the selected family', async ({
  page: p,
}) => {
  // The link, immediate reset and retry each prepare four devices.
  // Leave room for all three starts without changing any individual deadline.
  test.setTimeout(75_000)
  await start(p, 'mac', 1440, 960, true)
  await setUp(p)
  await finishSetup(p)
  await add(p, 'Personal pears')
  await p.goto('/?scene=groceries')
  await expect(view(p).locator('.shopping')).toBeVisible({ timeout: 15000 })
  await expect(p).toHaveURL(/scene=groceries/)
  await expect(household(p)).toHaveValue('riveras')
  await saved(p)
  await p.evaluate(watch, 0)
  await reset(p)
  await expect.poll(async () => (await opens(p)).prepared).toBe(1)
  await today(p)
  await expect(p).toHaveURL(/scene=groceries/)
  await saved(p)
  await unwatch(p)
  await p.evaluate(watch, 1)
  await reset(p)
  await refuse(p)
  await btn(p.getByRole('alert'), 'Try again').click()
  await expect.poll(async () => (await opens(p)).prepared).toBe(2)
  await today(p)
  await expect(p).toHaveURL(/scene=groceries/)
  await saved(p)
  await expect(household(p)).toHaveValue('riveras')
  // Either reset would show here if it had made the Riveras the saved choice.
  await p.goto('/')
  await expect(item(p, 'Personal pears')).toBeVisible()
  await expect(household(p)).toHaveValue('new')

  // Now switch households from the failure card. Refuse the personal read
  // once to make sure Retry cannot go back to the erased example.
  await household(p).selectOption('riveras')
  await today(p)
  await saved(p)
  await p.evaluate(watch, 1)
  await reset(p)
  await refuse(p)
  const problem = p.getByRole('alert')
  await expect(problem).toContainText('The Riveras couldn’t open')
  expect(await opens(p)).toMatchObject({ personal: 0, setup: 0 })
  await p.evaluate(refuseRead, 'new')
  await household(p).selectOption('new')
  await expect(problem).toContainText('My household couldn’t open')
  await expect(problem).toContainText('Read refused')
  await expect(problem).not.toContainText('erased')
  await expect(household(p)).toHaveValue('new')
  await btn(problem, 'Try again').click()
  await expect(item(p, 'Personal pears')).toBeVisible()
  await expect(household(p)).toHaveValue('new')
  expect(await opens(p)).toMatchObject({ erased: 1, prepared: 1, setup: 0 })
  await unwatch(p)

  // Declining to retry a broken link shouldn't change which family opens next.
  await p.addInitScript(refuseRead, 'riveras')
  await p.goto('/?scene=groceries')
  await expect(problem).toContainText('Read refused')
  await btn(problem, 'Return to welcome').click()
  await expect(btn(view(p), 'Return to your household')).toBeVisible()
  await expect(p).not.toHaveURL(/scene=/)
  await p.reload()
  await expect(item(p, 'Personal pears')).toBeVisible()
  await expect(household(p)).toHaveValue('new')
  await clean(p)
})

// Let a second tab's write commit while the reset is waiting for the store.
const hold = (p: Page) =>
  p.evaluateHandle(async () => {
    const db = await new Promise<IDBDatabase>((resolve, reject) => {
      const request = indexedDB.open('homefellow-local-demo')
      request.onsuccess = () => resolve(request.result)
      request.onerror = () => reject(request.error)
    })
    const tx = db.transaction(['homes', 'heads'], 'readwrite')
    const homes = tx.objectStore('homes')
    let ready = false
    const wait = () => {
      if (!ready) tx.objectStore('heads').count().onsuccess = wait
      else
        homes.get('riveras').onsuccess = ({ target }) => {
          const record = (target as IDBRequest).result
          const version = crypto.randomUUID()
          tx.objectStore('heads').delete(['riveras', record.version])
          tx.objectStore('heads').add({ slot: 'riveras', version })
          homes.put({ ...record, version }, 'riveras')
        }
    }
    wait()
    tx.onabort = tx.oncomplete = () => db.close()
    return () => {
      ready = true
    }
  })
test('A refused erase keeps edits and later saves, and Undo waits while Reset competes with another tab', async ({
  page: p,
}) => {
  await p.clock.install({ time: new Date('2026-12-14T18:58:00Z') })
  await start(p, 'tablet', 1512, 1180)
  await add(p, 'Golden pears')
  await test.step('Keep the original family after a storage error', async () => {
    const before = await stored(p)
    // Refuse only the erased sample. Every other save still reaches IndexedDB.
    await p.evaluate(() => {
      const put = IDBObjectStore.prototype.put
      IDBObjectStore.prototype.put = function (value, key) {
        if (this.name !== 'homes' || key !== 'riveras' || value.image) return put.call(this, value, key)
        IDBObjectStore.prototype.put = put
        throw new DOMException('Full', 'QuotaExceededError')
      }
    })
    await reset(p)
    await expect(p.getByRole('alert')).toContainText('Full')
    await saved(p)
    await expect(household(p)).toHaveValue('riveras')
    await expect(item(p, 'Golden pears')).toBeVisible()
    expect(await stored(p)).toEqual(before)
    await btn(p.getByRole('alert'), 'Dismiss').click()
    await add(p, 'Fig jam')
  })
  const v = view(p),
    undo = v.getByText('Undo', { exact: true }),
    tasks = v.locator('.widget.todos'),
    stamps = tasks.getByRole('checkbox', { name: 'Complete Buy stamps' }),
    groomer = tasks.getByRole('checkbox', { name: 'Complete Take Biscuit to the groomer' })
  async function pressUndo() {
    await p.evaluate(() => (document.activeElement as HTMLElement | null)?.blur())
    await p.keyboard.press('Control+z')
  }
  // Keep the eight-second Undo offer open through both keystrokes.
  await p.clock.pauseAt(new Date('2026-12-14T18:59:00Z'))
  // Show that the shortcut works here before relying on it doing nothing.
  await stamps.click()
  await expect(undo).toBeVisible()
  await saved(p)
  await pressUndo()
  await expect(undo).toHaveCount(0)
  await expect(stamps).not.toBeChecked()
  await stamps.click()
  await expect(undo).toBeVisible()
  await saved(p)
  const release = await hold(p)
  try {
    await reset(p)
    await expect(p.locator('.splash')).toHaveText('Resetting…')
    await expect(undo).toBeVisible()
    await pressUndo()
    await expect(v.getByText('Undone', { exact: true })).toHaveCount(0)
    await expect(undo).toBeVisible()
  } finally {
    await release.evaluate((go) => go())
    await release.dispose()
    await p.clock.resume()
  }
  await expect(p.getByRole('alert')).toContainText('Another tab changed this demo')
  await saved(p)
  await expect(item(p, 'Golden pears')).toBeVisible()
  await expect(tasks.getByRole('checkbox', { name: /Not done after all .*Buy stamps/ })).toBeChecked()
  await p.reload()
  await expect(item(p, 'Golden pears')).toBeVisible()
  await expect(item(p, 'Fig jam')).toBeVisible()
  await expect(stamps).toHaveCount(0)
  await expect(groomer).toBeVisible()
  await clean(p)
})
