import { btn, clean, expect, explore, openDemo, test, view } from './helpers'
import native from '../ui/ask/native-examples.json' with { type: 'json' }

test.use({ viewport: { width: 393, height: 852 }, hasTouch: true, isMobile: true })

test('Only the exact trip link offers the recording on a fresh visitor page', async ({ page }) => {
  const starter = btn(page, native.trip.question)
  await openDemo(page, '/?scene=tryAks&example=trip&inspect=1')
  await expect(btn(page, 'Explore the Riveras')).toBeVisible()
  await expect(starter).toHaveCount(0)
  await openDemo(page, '/?scene=tryAsk&example=trip&inspect=1')
  await expect(starter).toBeVisible()
  await clean(page)
})

test.describe('Returning to Ask with a keyboard', () => {
  test.use({ viewport: { width: 1440, height: 900 }, isMobile: false, hasTouch: false })

  test('The first available question field keeps focus for the next keystroke', async ({ page }) => {
    const link = '/?scene=tryAsk&example=trip&inspect=1'
    const pane = view(page)
    const question = pane.getByLabel('Question', { exact: true })
    await openDemo(page, link)
    await expect(question).toBeVisible()

    // Focus as soon as the returning household accepts input. A later locator
    // fill would silently refocus a replacement field and miss lost keystrokes.
    await page.addInitScript(() => {
      const observer = new MutationObserver(() => {
        const field = document.querySelector<HTMLTextAreaElement>(
          '.stage[aria-busy="false"] .pane textarea[aria-label="Question"]',
        )
        if (!field || field.closest('[inert]')) return
        observer.disconnect()
        field.focus()
      })
      observer.observe(document, {
        childList: true,
        subtree: true,
        attributeFilter: ['aria-busy', 'inert'],
      })
    })
    await openDemo(page, link)
    await expect(pane.getByRole('group', { name: 'Suggested questions' })).toBeVisible()
    const text = 'When is the next appointment?'
    await page.keyboard.insertText(text)
    await expect(question).toHaveValue(text)
    await expect(question).toBeFocused()
    await expect(btn(pane, 'Set up Ask')).toBeEnabled()
    await clean(page)
  })
})

test('The proposal, Photos, Ask and Explore use one Rivera history and grocery list', async ({
  page: p,
}) => {
  const requests: string[] = []
  p.on('request', (r) => {
    if (/gguf|tools.bin|compact.bin|ask\/.*wasm/.test(r.url())) requests.push(r.url())
  })
  const v = view(p),
    nav = v.locator('nav')
  // The cards render before the availability check finishes. Navigating away
  // mid-request can make WebKit report a cancelled fetch as a console error.
  async function openAsk(action: () => Promise<unknown>) {
    const [response] = await Promise.all([p.waitForResponse('**/ask/available.json'), action()])
    expect(response.ok()).toBe(true)
    expect(await response.json()).toMatchObject({ available: expect.any(Boolean) })
  }
  const cards = v.getByRole('group', { name: 'Suggested questions' }).getByRole('button')
  await openAsk(() => openDemo(p, '/?scene=tryAsk&example=trip&inspect=1'))
  await expect(cards).toHaveText([native.trip.question, native.vet.question, native.food.question])
  await btn(v, native.food.question).tap()
  await btn(v, 'Add 3 items').tap({ timeout: 15000 })
  await expect(v.locator('.proposals')).toContainText('Undo')
  await expect(p.locator('.stage')).toHaveAttribute('aria-busy', 'false')
  const after = [native.trip.question, native.vet.question, native.lake.question]
  await openDemo(p, '/?scene=photos')
  await expect(btn(v, /^Kitchen frame/).first()).toBeVisible()
  await openAsk(() => btn(nav, 'Ask').tap())
  await expect(cards).toHaveText(after)
  await btn(v, 'Chats').tap()
  await v.locator('.chatHistory button').first().tap()
  await expect(v.locator('.thread .questionBubble')).toHaveText(native.food.question)
  for (const name of ['ask', 'askDemo', 'askUntagged']) {
    await openAsk(() => openDemo(p, '/?scene=' + name))
    await expect(cards).toHaveText(after)
    await expect(v.getByLabel('Question', { exact: true })).toHaveValue('')
  }
  await openDemo(p, '/')
  await expect(v.getByText('Dentist').first()).toBeVisible()
  await openDemo(p, '/?scene=welcome')
  await explore(p)
  await expect(p).not.toHaveURL(/scene=welcome/)
  await p.reload()
  await expect(v.getByText('Dentist').first()).toBeVisible()
  await openAsk(() => btn(nav, 'Ask').tap())
  await expect(cards).toHaveText(after)
  await openDemo(p, '/?scene=groceries')
  await expect(v.locator('.shopping')).toContainText('cilantro')
  expect(requests).toEqual([])
  await clean(p)
})

for (const mobile of [true, false])
  test.describe(mobile ? 'Touch phone' : 'Desktop', () => {
    test.use({
      viewport: mobile ? { width: 375, height: 812 } : { width: 1440, height: 900 },
      isMobile: mobile,
      hasTouch: mobile,
    })
    test('A Rivera link keeps an active personal household and its list separate', async ({
      page: p,
    }) => {
      const v = view(p)
      await p.goto('/')
      await p.getByLabel('Household name').fill('The Cedars')
      await btn(p, 'Start a household').click()
      if (mobile) await btn(p, 'You').click()
      await p.getByLabel('Your name').fill('Alex')
      await btn(p, 'Add').click()
      await btn(p, "It's just me").click()
      await btn(p, 'Not now').click()
      await btn(p, mobile ? 'Go to Today' : 'Enter your home').click()
      const add = v.getByPlaceholder('Add to Groceries')
      await add.fill('Personal pears')
      await add.press('Enter')
      const pears = v.getByRole('checkbox', { name: 'Personal pears', exact: true })
      await expect(pears).toBeVisible()
      await expect(p.locator('.stage')).toHaveAttribute('aria-busy', 'false')
      for (const path of ['/?scene=tryAsk&example=trip&inspect=1', '/?scene=ask']) {
        await openDemo(p, path)
        await expect(btn(v, native.trip.question)).toBeVisible()
        await btn(v.locator('nav'), 'Today').click()
        await expect(v.getByText('Dentist').first()).toBeVisible()
        await expect(pears).toHaveCount(0)
        await openDemo(p, '/')
        await expect(pears).toBeVisible()
        await btn(v.locator('nav'), 'Ask').click()
        await expect(v.getByRole('group', { name: 'Suggested questions' })).toHaveCount(0)
      }
      await clean(p)
    })

    test('Fresh Explore and a returning Ask link keep all three recordings on the same household without downloading a model', async ({
      page: p,
    }) => {
      test.setTimeout(100000)
      const requests: string[] = []
      p.on('request', (r) => {
        if (/gguf|tools.bin|compact.bin|ask\/.*wasm/.test(r.url())) requests.push(r.url())
      })
      // Model availability must not turn a suggested recording into a live run.
      await p.route('**/ask/available.json', (r) =>
        r.fulfill({ json: { available: true, compact: true } }),
      )
      const v = view(p),
        nav = v.locator('nav')
      await openDemo(p, '/')
      await btn(p, 'Explore the Riveras').click()
      const intro = v.getByRole('region', { name: 'Meet the Riveras' })
      for (const title of ['Meet Sam', 'Meet Jo', 'Eli & Nora', 'And Biscuit', 'The week ahead']) {
        await expect(intro.getByRole('heading')).toHaveText(title)
        await intro.getByRole('img').evaluate((img: HTMLImageElement) => img.decode())
        await btn(intro, title === 'The week ahead' ? 'Open Homefellow' : 'Next').click()
      }
      await expect(v.getByText('Dentist').first()).toBeVisible({ timeout: 20000 })
      await btn(nav, 'Ask').click()
      const next = () => btn(v, mobile ? 'More questions' : 'New chat').click()
      for (const example of [native.trip, native.vet, native.food]) {
        await btn(v, example.question).click()
        await expect(v.locator('.thread .answer .prose')).toHaveText(example.answer, { timeout: 20000 })
        if (mobile || example === native.food)
          await expect(v.locator('.thread .askSteps li')).toHaveCount(example.run.steps.length)
        else {
          await expect(v.locator('.thread .trail button')).toHaveCount(example.run.steps.length)
          const trail = v.locator('.thread .trail')
          if (example === native.trip) {
            await expect(btn(trail, '“Eli field trip”')).toBeDisabled()
            await expect(btn(trail, 'Eli')).toBeEnabled()
          } else {
            await expect(btn(trail, 'Biscuit')).toBeEnabled()
            await expect(btn(trail, 'Paws & Claws')).toBeEnabled()
          }
          await expect(v.locator('.thread .askRecords')).toContainText(
            example === native.trip ? 'Science Museum' : 'Paws & Claws',
          )
        }
        await expect(v.locator('.askSetup,.modelLink')).toHaveCount(0)
        if (example !== native.food) await next()
      }
      await expect(btn(v, 'Add 3 items')).toBeEnabled()
      await btn(nav, 'Apps').click()
      await btn(v.locator('.appLinks'), 'Groceries').click()
      await expect(v.locator('.shopping')).not.toContainText('cilantro')
      await btn(nav, 'Ask').click()
      await btn(v, 'Add 3 items').click()
      await expect(v.locator('.proposals')).toContainText('Undo')
      await btn(nav, 'Apps').click()
      await expect(v.locator('.shopping')).toContainText('cilantro')
      await openDemo(p, '/?scene=tryAsk&example=trip&inspect=1')
      const cards = v.getByRole('group', { name: 'Suggested questions' }).getByRole('button')
      await expect(cards).toHaveText([native.trip.question, native.vet.question, native.lake.question])
      await v.getByLabel('Question', { exact: true }).fill('When is the next appointment?')
      await btn(v, 'Set up Ask').click()
      await expect(btn(v, /Download & ask/)).toBeEnabled()
      await btn(v, 'Cancel').click()
      await openDemo(p, '/')
      await expect(intro).toHaveCount(0)
      await expect(v.getByText('Dentist').first()).toBeVisible()
      await btn(nav, 'Apps').click()
      await btn(v.locator('.appLinks'), 'Groceries').click()
      await expect(v.locator('.shopping')).toContainText('cilantro')
      expect(requests).toEqual([])
      await clean(p)
    })

    test('A trip recording, a new household item and the Explore route keep the same local session', async ({
      page: p,
    }) => {
      test.setTimeout(90000)
      const requests: string[] = []
      p.on('request', (r) => {
        if (/gguf|tools.bin|compact.bin|ask\/.*wasm/.test(r.url())) requests.push(r.url())
      })
      const v = view(p),
        nav = v.locator('nav')
      const entry = '/?scene=tryAsk&example=trip&inspect=1'
      await openDemo(p, entry)
      const suggestions = v.getByRole('group', { name: 'Suggested questions' }).getByRole('button')
      await expect(suggestions).toHaveText([
        native.trip.question,
        native.vet.question,
        native.food.question,
      ])
      await btn(v, native.trip.question).click()
      await expect(v.locator('.answer .prose')).toHaveText(native.trip.answer, { timeout: 18000 })
      if (mobile) await expect(v.locator('.askSteps li')).toHaveCount(native.trip.run.steps.length)
      else await expect(v.locator('.thread .trail')).toContainText('Eli')
      await btn(nav, 'Household').click()
      const kitchen = async () => {
        if (mobile) await btn(v, /^Kitchen /).click()
        return v.getByRole('region', { name: 'Kitchen', exact: true })
      }
      await btn(await kitchen(), 'Oven').click()
      const modal = v.getByRole('dialog')
      await btn(modal, 'Samsung').click()
      await btn(modal, 'Save now').click()
      await expect(v.getByRole('region', { name: 'Kitchen', exact: true })).toContainText('Samsung')
      await btn(nav, 'Ask').click()
      await expect(v.locator('.answer .prose')).toHaveText(native.trip.answer)
      await btn(nav, 'Apps').click()
      await btn(v.locator('.appLibrary'), 'Photos').click()
      await btn(v.locator('.collectionList'), /^Kitchen frame/).click()
      await expect(v.locator('.photoGrid img').first()).toBeVisible()
      await btn(nav, 'Apps').click()
      await btn(v.locator('.appLinks'), 'Groceries').click()
      const list = v.getByLabel('Add to Groceries', { exact: true })
      await list.fill('Blue napkins')
      await list.press('Enter')
      await expect(v.getByRole('checkbox', { name: 'Blue napkins', exact: true })).toBeVisible()
      await btn(nav, 'Household').click()
      await expect(v.getByRole('region', { name: 'Kitchen', exact: true })).toContainText('Samsung')
      await btn(nav, 'Ask').click()
      await expect(v.locator('.answer .prose')).toHaveText(native.trip.answer)
      await openDemo(p, '/')
      await expect(v.getByText('Dentist').first()).toBeVisible()
      await openDemo(p, '/?scene=welcome')
      await explore(p)
      await btn(nav, 'Household').click()
      await expect(await kitchen()).toContainText('Samsung')
      await btn(nav, 'Apps').click()
      await btn(v.locator('.appLinks'), 'Groceries').click()
      await expect(v.getByRole('checkbox', { name: 'Blue napkins', exact: true })).toBeVisible()
      await openDemo(p, entry)
      await expect(suggestions).toHaveText([
        native.trip.question,
        native.vet.question,
        native.food.question,
      ])
      await btn(nav, 'Household').click()
      await btn(await kitchen(), /^The oven Samsung/).click()
      await expect(v.locator('.entityPage')).toContainText('Samsung')
      expect(requests).toEqual([])
      await clean(p)
    })
  })
