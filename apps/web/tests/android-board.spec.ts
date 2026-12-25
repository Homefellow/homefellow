import { devices } from '@playwright/test'
import { test, expect, btn, view, clean, dialog, start, openDemo, openScenario } from './helpers'
import native from '../ui/ask/native-examples.json' with { type: 'json' }

test.describe('Android Today and Ask', () => {
  test.use({ userAgent: devices['Pixel 7'].userAgent, hasTouch: true, isMobile: true })

  test('A short Android phone keeps the household portraits and first starter visible at the direct Ask link', async ({
    page: p,
  }) => {
    await p.setViewportSize({ width: 360, height: 640 })
    await p.clock.setFixedTime(new Date('2026-12-14T18:58:00Z'))
    await openDemo(p, '/?scene=tryAsk&example=trip&inspect=1')
    const v = view(p),
      nav = v.locator('nav')
    const faces = v.locator('.chatFaces .face')
    await expect(faces).toHaveCount(5)
    await expect(faces.last()).toBeInViewport({ ratio: 1 })
    await expect(btn(v, native.trip.question)).toBeInViewport({ ratio: 1 })
    await expect(v.getByLabel('Question', { exact: true })).toBeInViewport()
    await expect(btn(nav, 'Ask')).toHaveAttribute('aria-current', 'page')
    await btn(nav, 'Planner').tap()
    const week = v.locator('.weekRows')
    await expect(week.locator('.weekDayArrow')).toHaveCount(7)
    await btn(week, /Today, Monday/).tap()
    const date = v.locator('.dayTools').getByRole('heading')
    await expect(date).toHaveText('Mon, Dec 14')
    await expect(date).toHaveAccessibleName('Monday, December 14')
    await clean(p)
  })

  test('Today orders people by the chart and searches pages, recurring work and events in place', async ({
    page: p,
  }) => {
    await start(p, 'auto', 390, 844)
    const v = view(p),
      top = v.locator('.boardHeader'),
      filters = top.locator('.peopleFilters'),
      r = v.locator('.placeResults'),
      m = dialog(v)
    const names = ['All', 'Jo', 'Sam', 'Eli', 'Nora', 'Biscuit']
    await expect(filters.getByRole('button')).toHaveCount(names.length)
    for (const [i, name] of names.entries())
      await expect(filters.getByRole('button').nth(i)).toHaveAccessibleName(name)
    await btn(filters, 'Eli').tap()
    await expect(v.locator('.schedule')).toContainText('Dentist')
    await expect(v.locator('.schedule')).not.toContainText('Soccer')
    await btn(top, 'Search').tap()
    const query = top.getByRole('searchbox')
    await expect(query).toBeFocused()
    await expect(top.getByRole('heading', { name: 'Monday' })).toBeVisible()
    await query.fill('Biscuit')
    await expect(top.getByRole('heading')).toHaveCount(0)
    await expect(r).toContainText('Was due Saturday')
    const task = btn(r, /Take Biscuit to the groomer/)
    await expect(task).toContainText('Every 8 weeks, next the week of December 13')
    await task.tap()
    await expect(m).toContainText('Take Biscuit to the groomer')
    await p.keyboard.press('Escape')
    await expect(query).toHaveValue('Biscuit')
    await btn(r, /^Biscuit’s grooming Tomorrow/).tap()
    await expect(m).toContainText('Biscuit’s grooming')
    await p.keyboard.press('Escape')
    await btn(r, 'Biscuit Cocker spaniel').tap()
    await expect(v.locator('.entityPage')).toContainText('Cocker spaniel')
    await btn(v, 'Back').tap()
    await expect(query).toHaveValue('Biscuit')
    await btn(top, 'Cancel').tap()
    await expect(btn(filters, 'Eli')).toHaveAttribute('aria-pressed', 'true')
    await expect(v.locator('.schedule')).toContainText('Dentist')
    await expect(r).toHaveCount(0)
    await clean(p)
  })

  test('The anchored menu opens each editor, with a keyboard-free Add sheet and easy cancellation', async ({
    page: p,
  }) => {
    await start(p, 'auto', 360, 640)
    const v = view(p),
      top = v.locator('.boardHeader'),
      add = btn(top, 'Add'),
      m = dialog(v)
    await add.tap()
    await expect(m.getByRole('button')).toHaveText(['New event', 'New to-do', 'Add to Home'])
    const trigger = (await add.boundingBox())!,
      menu = (await m.boundingBox())!
    expect(Math.abs(menu.x - trigger.x)).toBeLessThan(2)
    expect(menu.y).toBeGreaterThanOrEqual(trigger.y + trigger.height)
    await btn(m, 'Add to Home').tap()
    const q = m.getByRole('searchbox')
    await expect(q).not.toBeFocused()
    await expect(btn(m, /^Someone In the family/)).toBeInViewport()
    await q.fill('Fridge')
    await expect(m).toContainText('Fridge')
    await btn(m, 'Cancel').tap()
    await expect(m).toHaveCount(0)
    await p.setViewportSize({ width: 1194, height: 834 })
    await expect(btn(top, 'Customize Today')).toHaveText('Customize')
    for (const label of ['New event', 'New to-do']) {
      await add.press('Enter')
      await btn(m, label).press('Enter')
      await expect(m.getByRole('textbox').first()).toBeVisible()
      await p.keyboard.press('Escape')
      await expect(m).toHaveCount(0)
    }
    await p.keyboard.press('Control+f')
    await expect(top.getByRole('searchbox')).toBeFocused()
    await p.keyboard.press('Escape')
    await expect(top.getByRole('searchbox')).toHaveCount(0)
    await clean(p)
  })

  test('An 840 dp chat index keeps the recording, selected conversation and unsent follow-up when folding', async ({
    page: p,
  }) => {
    const requests: string[] = []
    p.on('request', (r) => {
      if (/gguf|tools\.bin|compact\.bin|ask\/.*wasm/.test(r.url())) requests.push(r.url())
    })
    await p.setViewportSize({ width: 839, height: 1194 })
    await openDemo(p, '/?scene=tryAsk&example=trip&inspect=1')
    const v = view(p),
      m = dialog(v),
      chats = v.locator('.askPage > .chats'),
      question = v.getByLabel('Question', { exact: true })
    const starters = v.getByRole('group', { name: 'Suggested questions' }).getByRole('button')
    await expect(starters).toHaveText([native.trip.question, native.vet.question, native.food.question])
    const boxes = await starters.evaluateAll((rows) => rows.map((row) => row.getBoundingClientRect().y))
    expect(new Set(boxes).size).toBe(1)
    expect((await question.boundingBox())!.y).toBeLessThan(boxes[0])
    await btn(v, 'Chats').tap()
    await expect(m).toContainText('No chats yet')
    await p.setViewportSize({ width: 840, height: 1194 })
    await expect(m).toHaveCount(0)
    await expect(chats).toContainText('No chats yet')
    await expect(btn(v, 'Chats')).toHaveCount(0)
    expect((await chats.boundingBox())!.width).toBe(360)
    await btn(v, native.trip.question).tap()
    await expect(v.locator('.thread .trail')).toContainText('Eli field trip')
    await expect(v.locator('.thread .askRecords')).toContainText('Pack a lunch for Eli')
    await p.setViewportSize({ width: 1194, height: 834 })
    const answer = v.locator('.answer .prose')
    await expect(answer).toHaveText(native.trip.answer, { timeout: 16000 })
    await btn(chats, 'New chat').tap()
    await expect(starters).toHaveCount(3)
    await chats.locator('.chatHistory button').first().tap()
    await expect(answer).toHaveText(native.trip.answer)
    const draft = 'Who should pack lunch?'
    await question.fill(draft)
    await p.setViewportSize({ width: 360, height: 640 })
    await expect(chats).toHaveCount(0)
    await expect(btn(v, 'Chats')).toBeVisible()
    await expect(question).toHaveValue(draft)
    await expect(answer).toHaveText(native.trip.answer)
    await btn(v.locator('nav'), 'Household').tap()
    await expect(v.locator('.areaPanel')).toHaveCount(8)
    await btn(v.locator('nav'), 'Ask').tap()
    await expect(question).toHaveValue(draft)
    await expect(answer).toHaveText(native.trip.answer)
    expect(requests).toEqual([])
    await clean(p)
  })

  test('At large type the tablet keeps one chat pane and scrolls to every starter', async ({
    page: p,
  }) => {
    await p.setViewportSize({ width: 1024, height: 768 })
    await openScenario(p, '/?scene=ask&fit=1&text=largest')
    const v = view(p)
    await expect(btn(v, 'Chats')).toBeVisible()
    const choice = btn(v, native.food.question)
    await choice.scrollIntoViewIfNeeded()
    await expect(choice).toBeInViewport()
    await clean(p)
  })
})
