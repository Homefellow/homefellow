import { openDemo, test, expect, view, btn, clean } from './helpers'
import type { Page } from '@playwright/test'
import native from '../ui/ask/native-examples.json' with { type: 'json' }

const link = '/?scene=tryAsk&example=trip&inspect=1'
const field = (p: Page) => view(p).getByLabel('Question', { exact: true })
function transfers(p: Page) {
  const requests: string[] = []
  p.on('request', (r) => {
    if (/gguf|tools.bin|compact.bin|ask\/.*wasm|art\/(riveras|album)\//.test(r.url()))
      requests.push(r.url())
  })
  return requests
}
async function available(p: Page) {
  await p.route('**/ask/available.json', (r) => r.fulfill({ json: { available: true, compact: true } }))
}

test('Shared and compact layouts open on three single-tap questions and an empty composer', async ({
  page: p,
}) => {
  const requests = transfers(p)
  await available(p)
  for (const [width, height] of [
    [320, 568],
    [390, 844],
    [768, 1024],
    [1360, 800],
  ]) {
    await p.setViewportSize({ width, height })
    await openDemo(p, link)
    const v = view(p)
    const choices = v.getByRole('group', { name: 'Suggested questions' }).getByRole('button')
    await expect(choices).toHaveText([native.trip.question, native.vet.question, native.food.question])
    await expect(choices.first()).toBeInViewport({ ratio: 1 })
    await expect(field(p)).toHaveValue('')
    await expect(field(p)).toBeEditable()
    await expect(field(p)).toBeInViewport()
    await expect(v.locator('.askInspector,.thread,.askSetup,.modelLink,.riveraWelcome')).toHaveCount(0)
    await expect(v).not.toContainText(/Recorded example|Download|Science Museum|Ask live/)
    await clean(p)
  }
  expect(requests).toEqual([])
})

for (const entry of ['photos', 'ask']) {
  test(`Sam’s suggestions play without model setup after opening ${entry} directly`, async ({
    page: p,
  }) => {
    const requests = transfers(p)
    await available(p)
    await p.setViewportSize({ width: 393, height: 852 })
    await openDemo(p, '/?scene=' + entry)
    const v = view(p)
    if (entry === 'photos') {
      await btn(v, /^Kitchen frame/)
        .first()
        .click()
      await expect(v.locator('.photoGrid img').first()).toBeVisible()
      await btn(v.locator('nav'), 'Ask').click()
    }
    const choices = v.getByRole('group', { name: 'Suggested questions' }).getByRole('button')
    await expect(choices).toHaveText([native.trip.question, native.vet.question, native.food.question])
    await btn(v, native.vet.question).click()
    await expect(v.locator('.questionBubble')).toHaveText(native.vet.question)
    await expect(v.locator('.answer .prose')).toHaveText(native.vet.answer, { timeout: 16000 })
    await expect(v.locator('.askSetup,.modelLink')).toHaveCount(0)
    expect(requests.filter((url) => !url.includes('/art/album/'))).toEqual([])
    await clean(p)
  })
}

test('A tap streams through the real field trip lookups and phone sources without any model', async ({
  page: p,
}) => {
  const requests = transfers(p)
  await p.setViewportSize({ width: 390, height: 844 })
  await p.route('**/ask/available.json', (r) =>
    r.fulfill({ json: { available: false, compact: false } }),
  )
  await openDemo(p, link)
  const v = view(p),
    thread = v.locator('.thread')
  // No model download. A recording still needs the real oi-kit machine.
  const agent = p.waitForResponse('**/agent/oi-kit_bg.wasm')
  await btn(v, native.trip.question).click()
  expect((await agent).ok()).toBe(true)
  await expect(btn(v, 'Stop')).toBeVisible()
  await expect(thread.locator('.questionBubble')).toHaveText(native.trip.question)
  await expect(thread.locator('.thinking')).toBeVisible()
  await expect(thread.locator('.answer')).toHaveCount(0)
  const steps = thread.locator('.askSteps li')
  await expect(steps).toHaveCount(1)
  await expect(steps.first()).toContainText('Searched for “Eli field trip”')
  await expect(steps.first()).toContainText('Eli’s field trip')
  await expect(steps.first()).toBeInViewport()
  const first = Date.now()
  await expect(steps).toHaveCount(2)
  expect(Date.now() - first).toBeGreaterThan(1500)
  await expect(steps.last()).toContainText('Looked up Eli')
  await expect(steps.last()).toContainText('Pack a lunch for Eli')
  await expect(steps.last()).toBeInViewport()
  await expect(thread.locator('.prose')).toHaveCount(0)
  await expect(btn(v, 'Sources')).toHaveAttribute('aria-expanded', 'false')
  await expect(thread.locator('.prose')).toBeVisible()
  expect((await thread.locator('.prose').innerText()).length).toBeLessThan(native.trip.answer.length)
  await btn(v, 'Sources').click()
  await expect(thread.locator('.trail')).toContainText('Eli field trip')
  await expect(thread.locator('.answer .prose')).toHaveText(native.trip.answer, { timeout: 10000 })
  await expect(btn(v, 'Sources')).toHaveAttribute('aria-expanded', 'true')
  await expect(thread.locator('.askRecords')).toContainText('Science Museum')
  await expect(thread.locator('.askRecords')).toContainText('Pack a lunch for Eli')
  await expect(steps).toHaveCount(2)
  await expect(v).not.toContainText('Under the hood')
  await expect(v.locator('.askSetup,.modelLink')).toHaveCount(0)
  expect(requests).toEqual([])
  await clean(p)
})

test('Typed text identical to a starter and custom follow-ups go to the real download flow', async ({
  page: p,
}) => {
  const requests = transfers(p)
  await available(p)
  await p.setViewportSize({ width: 390, height: 844 })
  await openDemo(p, '/?scene=tryAsk')
  const v = view(p)
  await field(p).fill(native.vet.question)
  await expect(v.locator('.askSetup')).toHaveCount(0)
  await btn(v, 'Set up Ask').click()
  await expect(btn(v, /Download & ask/)).toBeEnabled()
  await expect(v.locator('.thread')).toHaveCount(0)
  await btn(v, 'Cancel').click()
  await field(p).fill('A draft for later')
  await btn(v, native.vet.question).click()
  await expect(v.locator('.answer .prose')).toHaveText(native.vet.answer, { timeout: 16000 })
  await expect(v.locator('.askSteps li')).toHaveText([
    /Looked up Biscuit.*Paws & Claws \(vet\)/,
    /Looked up Paws & Claws.*555-0142/,
  ])
  await expect(v.locator('.askInspector')).toHaveCount(0)
  await btn(v, 'Sources').click()
  await expect(v.locator('.askRecords')).toContainText('Paws & Claws')
  await field(p).fill('Where is the clinic?')
  await btn(v, 'Set up Ask').click()
  await expect(btn(v, /Download & ask/)).toBeEnabled()
  await expect(field(p)).toHaveValue('Where is the clinic?')
  await btn(v, 'Cancel').click()
  await btn(v, 'More questions').click()
  await expect(field(p)).toHaveValue('A draft for later')
  expect(requests).toEqual([])
  await clean(p)
})

test('A suggestion can be stopped before its first tool. No write or second turn is queued', async ({
  page: p,
}) => {
  const requests = transfers(p)
  await p.setViewportSize({ width: 390, height: 844 })
  await openDemo(p, '/?scene=tryAsk&example=food')
  const v = view(p)
  await btn(v, native.food.question).dblclick()
  await btn(v, 'Stop').click()
  await expect(v.locator('.answer')).toContainText('Stopped.')
  await expect(v.locator('.questionBubble')).toHaveCount(1)
  await expect(v.locator('.proposals')).toHaveCount(0)
  await btn(v, 'More questions').click()
  await expect(btn(v, native.food.question)).toBeVisible()
  expect(requests).toEqual([])
  await clean(p)
})

test('Stopping between lookups keeps the second call and answer out of the conversation', async ({
  page: p,
}) => {
  await p.setViewportSize({ width: 320, height: 568 })
  await openDemo(p, link)
  const v = view(p)
  await btn(v, native.trip.question).click()
  await expect(v.locator('.askSteps li')).toHaveCount(1)
  await btn(v, 'Stop').click()
  await expect(v.locator('.answer')).toContainText('Stopped.')
  await expect(v.locator('.prose')).toHaveCount(0)
  await expect(v).not.toContainText('Looked up Eli')
  await btn(v, 'More questions').click()
  await expect(btn(v, native.trip.question)).toBeVisible()
})

test('Grocery approval updates the real list, then Undo restores it. Auto Add cannot use the recording', async ({
  page: p,
}) => {
  const requests = transfers(p)
  await p.setViewportSize({ width: 390, height: 844 })
  await openDemo(p, '/?scene=tryAsk&example=food&inspect=1')
  const v = view(p),
    nav = v.locator('nav')
  await btn(v, native.food.question).click()
  await expect(v.locator('.answer .prose')).toHaveText(native.food.answer, { timeout: 9500 })
  await expect(v.locator('.askSteps li')).toContainText('Prepared a change for approval')
  await expect(btn(v, 'Add 3 items')).toBeEnabled()
  await expect(v).not.toContainText('Under the hood')
  const list = async () => {
    await btn(nav, 'Apps').click()
    if (await v.locator('.appLibrary').isVisible()) await btn(v.locator('.appLibrary'), /^Lists/).click()
    if (!(await v.locator('.shopping').isVisible())) await btn(v, /^Groceries/).click()
    return v.locator('.shopping')
  }
  await expect(await list()).not.toContainText('cilantro')
  await btn(nav, 'Ask').click()
  await btn(v, 'Add 3 items').click()
  await expect(await list()).toContainText('cilantro')
  await btn(nav, 'Ask').click()
  await btn(v.locator('.proposals'), 'Undo').click()
  await expect(await list()).not.toContainText('cilantro')
  await btn(nav, 'Ask').click()
  await btn(v, 'More questions').click()
  await expect(btn(v, native.food.question)).toBeVisible()
  await btn(v, 'Chats').click()
  await btn(v, /Ask uses/).click()
  await v.getByLabel('When Ask suggests a change').selectOption('auto_add')
  await btn(v, 'Close').click()
  await expect(btn(v, native.food.question)).toHaveCount(0)
  expect(requests).toEqual([])
  await clean(p)
})

test('Review keeps the edited groceries across a resize, then Undo removes exactly those items', async ({
  page: p,
}) => {
  const requests = transfers(p)
  await p.setViewportSize({ width: 390, height: 844 })
  await openDemo(p, '/?scene=tryAsk&example=food&inspect=1')
  const v = view(p),
    cards = v.locator('.proposals'),
    nav = v.locator('nav')
  await btn(v, native.food.question).click()
  await expect(btn(cards, 'Add 3 items')).toBeEnabled({ timeout: 15000 })
  await btn(cards, 'Edit').click()
  const dialog = v.getByRole('dialog', { name: 'Review change' })
  const items = dialog.getByLabel('Items', { exact: true })
  await expect(items).toHaveValue(/cilantro/i)
  await items.fill(', ')
  await expect(btn(dialog, 'Confirm')).toBeDisabled()
  const edited = 'Oat crackers, Blue plums'
  await items.fill(edited)
  await p.setViewportSize({ width: 1024, height: 768 })
  await expect(items).toHaveValue(edited)
  await btn(dialog, 'Confirm').click()
  await expect(cards).toContainText(edited)
  await expect(cards).not.toContainText('cilantro')
  await p.setViewportSize({ width: 390, height: 844 })
  const groceries = async () => {
    await btn(nav, 'Apps').click()
    if (await v.locator('.appLibrary').isVisible()) await btn(v.locator('.appLibrary'), /^Lists/).click()
    if (!(await v.locator('.shopping').isVisible())) await btn(v, /^Groceries/).click()
    return v.locator('.shopping')
  }
  const list = await groceries()
  await expect(list).toContainText('Oat crackers')
  await expect(list).toContainText('Blue plums')
  await expect(list).not.toContainText('cilantro')
  await btn(nav, 'Ask').click()
  await btn(cards, 'Undo').click()
  await expect(cards).toContainText('Undone')
  await expect(await groceries()).not.toContainText(/Oat crackers|Blue plums|cilantro/)
  expect(requests).toEqual([])
  await clean(p)
})

test('Desktop suggestions use the normal turn, chips and chat history', async ({ page: p }) => {
  const requests = transfers(p)
  await openDemo(p, link)
  const v = view(p)
  await btn(v, native.vet.question).click()
  await expect(v.locator('.trail')).toContainText('Biscuit')
  await expect(v.locator('.answer .prose')).toHaveText(native.vet.answer, { timeout: 16000 })
  await expect(v.locator('.thread .askRecords')).toContainText('Paws & Claws')
  await expect(v.locator('.thread .trail')).toContainText('Paws & Claws')
  await expect(v).not.toContainText('Under the hood')
  await btn(v, 'New chat').click()
  await expect(field(p)).toHaveValue('')
  await v.locator('.chatHistory button').first().click()
  await expect(v.locator('.answer .prose')).toHaveText(native.vet.answer)
  expect(requests).toEqual([])
  await clean(p)
})

test('From the direct Ask link, Today keeps its own household question and restores the recorded chat and draft', async ({
  page: p,
}) => {
  const requests = transfers(p)
  await available(p)
  await p.setViewportSize({ width: 1440, height: 960 })
  await openDemo(p, link)
  const v = view(p),
    nav = v.locator('nav'),
    m = v.getByRole('dialog', { name: 'Ask', exact: true })
  const topic = btn(m, 'About The Riveras')
  const fieldInSheet = m.getByRole('textbox', { name: 'Question' })
  await btn(v, native.trip.question).click()
  await expect(v.locator('.answer .prose')).toHaveText(native.trip.answer, { timeout: 16000 })
  await field(p).fill('A follow-up on the trip')
  await btn(nav, 'Today').click()
  const quick = btn(v.locator('.boardTools'), 'Ask')
  await quick.click()
  await expect(topic).toBeVisible()
  await expect(v.locator('.inspector')).toHaveCount(0)
  await expect(btn(m, 'Open in Ask')).toHaveCount(0)
  await expect(fieldInSheet).toHaveValue('')
  await expect(m.getByRole('heading', { name: 'Ask about The Riveras' })).toBeVisible()
  await btn(m, 'What needs doing this week?').click()
  await expect(fieldInSheet).toHaveValue('What needs doing this week?')
  await fieldInSheet.fill('A question from Today')
  await p.keyboard.press('Escape')
  await expect(m).toHaveCount(0)
  await expect(quick).toBeFocused()
  await btn(nav, 'Ask').click()
  await expect(field(p)).toHaveValue('A follow-up on the trip')
  await expect(v.locator('.answer .prose')).toHaveText(native.trip.answer)
  await btn(nav, 'Today').click()
  await p.keyboard.press('Meta+k')
  await expect(fieldInSheet).toHaveValue('A question from Today')
  await topic.click()
  await expect(topic).toHaveCount(0)
  await expect(fieldInSheet).toHaveValue('A question from Today')
  await expect(fieldInSheet).toBeFocused()
  await btn(m, 'Close').click()
  await btn(nav, 'Ask').click()
  await expect(field(p)).toHaveValue('A follow-up on the trip')
  await btn(v, 'New chat').click()
  await expect(v.getByRole('group', { name: 'Suggested questions' }).getByRole('button')).toHaveText([
    native.trip.question,
    native.vet.question,
    native.food.question,
  ])
  expect(requests.filter((r) => !r.includes('/art/'))).toEqual([])
  await clean(p)
})

if (process.env.ASK_TOUR_REAL === '1') {
  test('A custom follow-up after playback uses the actual browser model and fresh sources', async ({
    page: p,
  }) => {
    test.setTimeout(650000)
    const requests = transfers(p)
    await p.setViewportSize({ width: 390, height: 844 })
    await p.addInitScript(() => Object.defineProperty(navigator, 'maxTouchPoints', { value: 1 }))
    await openDemo(p, link)
    const v = view(p)
    await btn(v, native.trip.question).click()
    await expect(v.locator('.answer .prose')).toHaveText(native.trip.answer, { timeout: 15000 })
    expect(requests).toEqual([])
    const readAloud = process.env.VOICE_REAL === '1'
    if (readAloud) {
      await btn(v, 'Voice').click()
      await btn(v, 'Get Voice').click()
      await btn(v, /^Download Read aloud/).click()
      await expect(btn(v, 'Remove Read aloud')).toBeVisible({ timeout: 90000 })
      await v.getByLabel('Read answers aloud').selectOption('always')
      await btn(v, 'Close').click()
      await btn(v, 'Back to chat').click()
      await expect(v.locator('.answer .prose')).toHaveText(native.trip.answer)
    }
    await field(p).fill('Who’s Biscuit’s vet?')
    await btn(v, 'Set up Ask').click()
    await expect(btn(v, /Download & ask/)).toBeEnabled()
    expect(requests).toEqual([])
    await btn(v, /Download & ask/).click()
    const reply = v.locator('.thread .answer').nth(1)
    await expect(reply.locator('.prose')).toContainText('Paws & Claws', { timeout: 550000 })
    if (readAloud) {
      await expect(v.getByText('Speaking…', { exact: true })).toBeVisible({ timeout: 90000 })
      await btn(v, 'Stop playback').click()
      await expect(btn(v, 'Stop playback')).toHaveCount(0)
    }
    await btn(reply, 'Sources').click()
    await expect(reply.locator('.askRecords')).toContainText('Biscuit')
    await expect(reply.locator('.askSteps')).toContainText('Biscuit')
    await expect(reply).not.toContainText('Under the hood')
    await expect(v.locator('.questionBubble')).toHaveCount(2)
    expect(requests.filter((r) => r.endsWith('.gguf'))).toHaveLength(1)
    await clean(p)
  })
}

test('A failed oi-kit load cannot play the recording or create a grocery draft', async ({ page: p }) => {
  const url = '**/agent/oi-kit_bg.wasm'
  const requests = transfers(p)
  await p.route(url, (r) => r.fulfill({ contentType: 'application/wasm', body: 'incomplete' }), {
    times: 1,
  })
  await openDemo(p, link)
  const v = view(p)
  await btn(v, native.food.question).click()
  await expect(v.getByRole('alert')).toContainText('couldn’t load the agent')
  await expect(btn(v, 'Add 3 items')).toHaveCount(0)
  await expect(v).not.toContainText(native.food.answer)
  await btn(v, 'New chat').click()
  await btn(v, native.food.question).click()
  await expect(btn(v, 'Add 3 items')).toBeEnabled({ timeout: 15000 })
  expect(requests).toEqual([])
  await clean(p)
})
