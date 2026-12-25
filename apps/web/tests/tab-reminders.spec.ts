import type { Locator, Page } from '@playwright/test'
import { btn, clean, device, dialog, expect, explore, openScenario, scene, test, view } from './helpers'

type AlertData = {
  title: string
  body: string
  closed: boolean
  click?: () => void
  actions?: { action: string }[]
  data?: { client: string; token: string }
}
type Stub = { alerts: AlertData[]; asked: number }
declare global {
  interface Window {
    reminderTest: Stub
  }
}

test.describe('A small touch phone', () => {
  test.use({ viewport: { width: 320, height: 568 }, hasTouch: true })
  test('Every first reminder choice is visible at the largest size and deferring preserves Undo', async ({
    page: p,
  }) => {
    await openScenario(p, '/?scene=newTodo&layout=phone&fit=1&text=largest')
    const v = view(p),
      m = dialog(v)
    await m.getByLabel('Title').fill('Pack an umbrella')
    await btn(m, 'By a day').tap()
    await btn(m, 'Add to-do').tap()
    for (const name of ['Turn on reminders', 'Preview reminders', 'Not now', 'Undo'])
      await expect(btn(m, name)).toBeInViewport({ ratio: 0.97 })
    await btn(m, 'Not now').tap()
    await expect(v.locator('[data-recent]')).toContainText('Pack an umbrella')
    await btn(v, 'Undo').tap()
    await expect(v.locator('.widget.todos')).not.toContainText('Pack an umbrella')
    await clean(p)
  })
})

// The real core clock, assignment, plan and click handler stay in use.
// Intercept the permission prompt and the last step into the operating system.
async function begin(p: Page, answer: 'granted' | 'denied' | 'unavailable' = 'granted', worker = false) {
  await p.addInitScript(
    ({ answer, worker }) => {
      const state: Stub = (window.reminderTest = { alerts: [], asked: 0 })
      class Alert {
        static permission: NotificationPermission = 'default'
        static async requestPermission() {
          state.asked++
          return (this.permission = answer === 'granted' ? 'granted' : 'denied')
        }
        item: AlertData
        onclick?: () => void
        constructor(title: string, options: NotificationOptions) {
          this.item = { title, body: options.body || '', closed: false, click: () => this.onclick?.() }
          state.alerts.push(this.item)
        }
        close() {
          this.item.closed = true
        }
      }
      Object.defineProperty(window, 'Notification', {
        value: answer === 'unavailable' ? undefined : Alert,
      })
      if (!worker) Object.defineProperty(navigator, 'serviceWorker', { value: undefined })
      else if (typeof ServiceWorkerRegistration !== 'undefined') {
        const proto = ServiceWorkerRegistration.prototype
        Object.defineProperty(proto, 'showNotification', {
          value: async (title: string, options: AlertData) => {
            state.alerts.push({ ...options, title, closed: false })
          },
        })
        Object.defineProperty(proto, 'getNotifications', {
          value: async ({ tag }: { tag: string }) =>
            state.alerts
              .filter((item) => 'tag' in item && item.tag === tag)
              .map((item) => ({
                close: () => {
                  item.closed = true
                },
              })),
        })
      }
    },
    { answer, worker },
  )
  await p.setViewportSize({ width: 1500, height: 920 })
  await p.clock.install({ time: new Date('2026-12-14T18:58:00Z') })
  await p.goto('/')
  await p.getByLabel('Layout', { exact: true }).selectOption('phone')
  await explore(p)
  return view(p)
}
async function offered(p: Page, v: Locator) {
  const m = dialog(v)
  await btn(v, 'Add to To-dos').click()
  await m.getByLabel('Title').fill('Check the calendar')
  await btn(m, 'By a day').click()
  await btn(m, 'Add to-do').click()
  await expect(btn(m, 'Turn on reminders')).toBeVisible()
  expect(await p.evaluate(() => window.reminderTest.asked)).toBe(0)
  await btn(m, 'Turn on reminders').click()
  await expect(m.getByLabel('Morning time')).toHaveValue('08:00')
}
async function morning(p: Page, day = '16') {
  await p.clock.setSystemTime(new Date('2026-12-' + day + 'T13:59:07Z'))
  await p.clock.fastForward('00:20')
  await expect(p.locator('.morningReminder')).toHaveCount(0)
  await p.clock.fastForward('00:45')
}

test('An allowed alert opens its task after a draft is closed. The same browser keeps Jo and Kitchen separate', async ({
  page: p,
}) => {
  const v = await begin(p),
    m = dialog(v)
  await offered(p, v)
  await expect(m.getByRole('switch', { name: /Browser alerts/ })).toBeChecked()
  await btn(m, 'Done').click()
  await btn(p, 'Side by side').click()
  await p.getByLabel('Second device').selectOption('1')
  const jo = p.locator('.pane[data-device="1"]')
  await btn(v, 'Add to To-dos').click()
  await m.getByLabel('Title').fill('Finish this draft')
  await morning(p)
  await expect.poll(() => p.evaluate(() => window.reminderTest.alerts.length)).toBe(1)
  expect(await p.evaluate(() => window.reminderTest.asked)).toBe(1)
  expect(await p.evaluate(() => window.reminderTest.alerts[0].title)).toBe('Pack a lunch for Eli')
  expect(await p.evaluate(() => window.reminderTest.alerts[0].body)).toBe('Due today')
  await p.evaluate(() => window.reminderTest.alerts[0].click!())
  await expect(m.getByLabel('Title')).toHaveValue('Finish this draft')
  await btn(m, 'Cancel').click()
  await btn(m, 'Discard').click()
  await expect(m).toContainText('Pack a lunch for Eli')
  await expect(jo.locator('.morningReminder')).toHaveCount(0)
  await btn(m, 'Done').click()
  await expect(jo.locator('.widget.todos')).not.toContainText('Pack a lunch for Eli')
  await btn(v, 'Undo').click()
  await expect(jo.locator('.widget.todos')).toContainText('Pack a lunch for Eli')
  await p.clock.fastForward('01:00')
  expect(await p.evaluate(() => window.reminderTest.alerts.length)).toBe(1)
  await p.getByLabel('Second device').selectOption('2')
  await expect(p.locator('.pane[data-device="2"] .morningReminder')).toHaveCount(0)
  await clean(p)
})

test('The morning a to-do starts showing, only its assigned child gets the tab alert at the chosen local time', async ({
  page: p,
}) => {
  const sam = await begin(p),
    m = dialog(sam)
  await btn(sam, 'Add to To-dos').click()
  await m.getByLabel('Title').fill('Pack the trumpet')
  await btn(m, 'By a day').click()
  await btn(m, 'Tuesday, December 22, 2026').click()
  await btn(m, 'Eli').click()
  await btn(m, 'Add to-do').click()
  await btn(m, 'Preview reminders').click()
  await expect(m).not.toContainText('Pack the trumpet')
  await m.getByRole('switch', { name: 'Show in this tab' }).check()
  await btn(m, 'Done').click()
  await btn(p, 'Side by side').click()
  await p.getByLabel('Second device').selectOption('3')
  const eli = p.locator('.pane[data-device="3"]')
  await btn(eli.locator('.widget.todos'), 'All to-dos').click()
  await btn(eli, 'Reminders').click()
  const plan = dialog(eli)
  await plan.getByLabel('Morning time').fill('07:10')
  await expect(plan).toContainText('December 15 · 7:10 am · Due December 22')
  await expect(plan).toContainText('December 22 · 7:10 am · Due today')
  await plan.getByRole('switch', { name: 'Show in this tab' }).check()
  await btn(plan, 'Done').click()
  await p.clock.setSystemTime(new Date('2026-12-15T13:09:07Z'))
  await p.clock.fastForward('00:20')
  await expect(p.locator('.morningReminder')).toHaveCount(0)
  await p.clock.fastForward('00:45')
  const notice = eli.locator('.morningReminder')
  await expect(notice).toContainText('Pack the trumpet')
  await expect(notice).toContainText('Due December 22')
  await expect(btn(notice, 'Skip this time')).toHaveCount(0)
  await expect(sam.locator('.morningReminder')).toHaveCount(0)
  await btn(notice, 'Done').click()
  await expect(eli.getByRole('status')).toContainText('Done')
  await btn(sam.locator('.widget.todos'), 'All to-dos').click()
  await btn(sam, /^Done lately/).click()
  await btn(sam, /^Pack the trumpet/).click()
  await expect(m).toContainText('Done December 15 by Eli')
  await p.clock.fastForward('01:00:00')
  await expect(p.locator('.morningReminder')).toHaveCount(0)
  expect(await p.evaluate(() => window.reminderTest)).toEqual({ asked: 0, alerts: [] })
  await clean(p)
})

test('A grown-up can open a reward from an opted-in alert. The screen gets no alert of its own', async ({
  page: p,
}) => {
  const sam = await begin(p)
  await btn(sam, 'Settings').click()
  await btn(sam, 'Preview reminders').click()
  await dialog(sam).getByRole('switch', { name: 'Show in this tab' }).check()
  await btn(dialog(sam), 'Allow browser alerts').click()
  await btn(dialog(sam), 'Done').click()
  await btn(sam, 'Done').click()
  await btn(p, 'Side by side').click()
  const kitchen = p.locator('.pane[data-device="2"]')
  await btn(kitchen.locator('nav'), 'Chores').click()
  const eli = kitchen.getByRole('region', { name: 'Eli’s chores' })
  await btn(eli, /^Feed Biscuit/).click()
  await btn(eli, /^Make the bed/).click()
  await expect(dialog(kitchen)).toContainText('Eli reached movie night')
  await expect
    .poll(() => p.evaluate(() => window.reminderTest.alerts.map((a) => a.title)))
    .toEqual(['Eli reached movie night'])
  await p.evaluate(() => window.reminderTest.alerts[0].click!())
  await expect(btn(sam, 'Mark given')).toBeVisible()
  await expect(kitchen.locator('.rewardPreview')).toHaveCount(0)
  await clean(p)
})

for (const answer of ['denied', 'unavailable'] as const)
  test(
    'With browser alerts ' +
      answer +
      ', tab reminders still allow Skip and Undo without a second prompt',
    async ({ page: p }) => {
      const v = await begin(p, answer),
        m = dialog(v)
      await offered(p, v)
      await expect(m).toContainText(
        answer === 'denied' ? 'Browser alerts are blocked' : 'Browser alerts aren’t available',
      )
      await btn(m, 'Done').click()
      await morning(p, '19')
      const notice = v.locator('.morningReminder')
      await expect(notice).toContainText('Take Biscuit to the groomer')
      await expect(notice).toContainText('Due this week')
      await btn(notice, 'Skip this time').click()
      await expect(v.getByRole('status')).toContainText('Skipped')
      await expect(v.locator('.widget.todos')).not.toContainText('Take Biscuit to the groomer')
      await btn(v, 'Undo').click()
      await expect(v.locator('.widget.todos')).toContainText('Take Biscuit to the groomer')
      expect(await p.evaluate(() => window.reminderTest)).toEqual({
        asked: answer === 'denied' ? 1 : 0,
        alerts: [],
      })
      await clean(p)
    },
  )

test('A remote tick withdraws a pending alert. Late clicks and a device switch cannot act on the next round', async ({
  page: p,
}) => {
  const v = await begin(p),
    m = dialog(v)
  await scene(p, 'reminders')
  await m.getByRole('switch', { name: 'Show in this tab' }).check()
  await btn(m, 'Allow browser alerts').click()
  await btn(m, 'Done').click()
  await btn(p, 'Side by side').click()
  await p.getByLabel('Second device').selectOption('1')
  const jo = p.locator('.pane[data-device="1"]')
  await morning(p, '19')
  await expect(v.locator('.morningReminder')).toContainText('Take Biscuit to the groomer')
  await jo.getByRole('checkbox', { name: 'Complete Take Biscuit to the groomer' }).click()
  await expect(v.locator('.morningReminder')).toHaveCount(0)
  await expect.poll(() => p.evaluate(() => window.reminderTest.alerts[0]?.closed)).toBe(true)
  await p.evaluate(() => window.reminderTest.alerts[0].click!())
  await expect(m).toHaveCount(0)
  await btn(jo, 'Undo').click()
  await expect(v.locator('.morningReminder')).toHaveCount(0)
  await morning(p, '23')
  await expect(v.locator('.morningReminder')).toContainText('Change the furnace filter')
  await btn(p, 'Side by side').click()
  await device(p, 2)
  await expect.poll(() => p.evaluate(() => window.reminderTest.alerts[1]?.closed)).toBe(true)
  await p.evaluate(() => window.reminderTest.alerts[1].click!())
  await expect(m).toHaveCount(0)
  await clean(p)
})

test('A worker delivers only to its own tab and only once. Done uses the current plan and supports Undo', async ({
  page: p,
  browserName,
}) => {
  const v = await begin(p, 'granted', true)
  await offered(p, v)
  await btn(dialog(v), 'Done').click()
  await expect
    .poll(() =>
      p.evaluate(
        async () => (await navigator.serviceWorker.getRegistration('/local-reminders/'))?.active?.state,
      ),
    )
    .toBe('activated')
  await p.context().setOffline(true)
  await morning(p)
  await expect
    .poll(() => p.evaluate(() => window.reminderTest.alerts[0]?.actions))
    .toEqual([{ action: 'done', title: 'Done' }])
  const data = await p.evaluate(() => window.reminderTest.alerts[0].data!)
  expect(Object.keys(data).sort()).toEqual(['client', 'token'])
  const click = async () => {
    // Playwright can execute inside the real click worker on Chromium.
    // WebKit exercises the real registration and the tab's message boundary.
    if (browserName === 'webkit')
      return p.evaluate(async (data) => {
        const reg = await navigator.serviceWorker.getRegistration('/local-reminders/')
        navigator.serviceWorker.dispatchEvent(
          new MessageEvent('message', {
            data: { token: data.token, action: 'done' },
            source: reg!.active,
            origin: location.origin,
          }),
        )
      }, data)
    const worker = p
      .context()
      .serviceWorkers()
      .find((w) => w.url().endsWith('/local-reminders/click.js'))!
    await worker.evaluate((data) => {
      let work: Promise<void> | undefined
      self.dispatchEvent(
        Object.assign(new Event('notificationclick'), {
          action: 'done',
          notification: { data, close: () => {} },
          waitUntil: (result: Promise<void>) => {
            work = result
          },
        }),
      )
      return work
    }, data)
  }
  await click()
  await expect(v.getByRole('status')).toContainText('Done')
  await expect(v.locator('.widget.todos')).not.toContainText('Pack a lunch for Eli')
  await btn(v, 'Undo').click()
  await click()
  await p.clock.fastForward('00:20')
  await expect(v.locator('.widget.todos')).toContainText('Pack a lunch for Eli')
  await p.context().setOffline(false)
  await clean(p)
})
