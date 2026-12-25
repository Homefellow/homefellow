import { test, expect, openDemo, view, dialog, btn, drag, clean } from './helpers'
import native from '../ui/ask/native-examples.json' with { type: 'json' }

test.describe('Chat gestures', () => {
  test.use({ hasTouch: true, isMobile: true, viewport: { width: 390, height: 844 } })
  test('Hide the keyboard, repeat a recorded question as an editable draft, search and swipe the conversation without closing Chats', async ({
    page: p,
  }) => {
    const transfers: string[] = []
    p.on('request', (r) => {
      if (/\.gguf|\.bin|ask\/.*\.wasm/.test(r.url())) transfers.push(r.url())
    })
    await openDemo(p, '/?scene=tryAsk&example=trip&inspect=1')
    const v = view(p),
      m = dialog(v),
      q = v.getByRole('textbox', { name: 'Question' })
    await q.tap()
    await q.fill('For later')
    await q.press('Enter')
    await expect(q).toHaveValue('For later\n')
    await btn(v, 'Hide keyboard').tap()
    await expect(q).not.toBeFocused()
    await expect(btn(v, 'Hide keyboard')).toHaveCount(0)
    await btn(v, native.vet.question).tap()
    const answer = v.locator('.answer .prose')
    await expect(answer).toHaveText(native.vet.answer, { timeout: 18000 })
    await answer.dispatchEvent('pointerdown', {
      isPrimary: true,
      pointerType: 'touch',
      button: 0,
      clientX: 80,
      clientY: 330,
    })
    await expect(m).toHaveAccessibleName('Answer')
    await expect(btn(m, 'Copy answer')).toBeVisible()
    await btn(m, 'Ask again').tap()
    await expect(q).toHaveValue(native.vet.question)
    await expect(v.locator('.questionBubble')).toHaveCount(1)
    await q.focus()
    await answer.tap()
    await expect(q).not.toBeFocused()
    await btn(v, 'More questions').tap()
    await expect(q).toHaveValue('For later\n')
    await btn(v, 'Chats').tap()
    const search = m.getByRole('searchbox')
    await search.fill('unrelated')
    await expect(m).toContainText('No matching chats')
    await btn(m, 'Cancel').tap()
    await expect(search).toHaveValue('')
    await expect(search).not.toBeFocused()
    const row = m.locator('.chatLine button.grow')
    await expect(row).toContainText('Biscuit')
    await search.fill('BÍSCUIT')
    await expect(row).toBeVisible()
    await row.tap()
    await expect(q).toHaveValue(native.vet.question)
    await btn(v, 'Chats').tap()
    await expect(search).toHaveValue('')
    await expect(row).toHaveAttribute('aria-current', 'true')
    await drag(p, row, -95)
    await expect(m).toHaveAccessibleName('Chats')
    await btn(m, /^Remove chat/).tap()
    await expect(m).toHaveAccessibleName('Delete this chat?')
    await btn(m, 'Close').tap()
    if (!(await m.isVisible())) await btn(v, 'Chats').tap()
    await row.dispatchEvent('pointerdown', {
      isPrimary: true,
      pointerType: 'touch',
      button: 0,
      clientX: 80,
      clientY: 210,
    })
    await expect(m).toHaveAccessibleName('Delete this chat?')
    await btn(m, 'Delete').tap()
    await p.reload()
    await btn(v, 'Chats').tap()
    await expect(m).toContainText('No chats yet.')
    await expect(search).toHaveCount(0)
    expect(transfers).toEqual([])
    await clean(p)
  })
  test('The largest text size keeps a multiline draft to two lines and leaves suggestions reachable', async ({
    page: p,
  }) => {
    await p.setViewportSize({ width: 320, height: 568 })
    await openDemo(p, '/?preview=1&layout=phone&fit=1&scene=ask&text=largest')
    const v = view(p),
      q = v.getByRole('textbox', { name: 'Question' })
    await expect(v.getByRole('heading', { name: /Ask about/ })).toBeVisible()
    await q.fill('A long question\nwith three lines\nand one more here,\nand more below.')
    const height = await q.evaluate((el) => {
      const style = getComputedStyle(el)
      return (
        (el.clientHeight - parseFloat(style.paddingTop) - parseFloat(style.paddingBottom)) /
        parseFloat(style.lineHeight)
      )
    })
    expect(height).toBeLessThanOrEqual(2.05)
    await btn(v, 'Hide keyboard').tap()
    const top = btn(v, native.trip.question)
    await top.scrollIntoViewIfNeeded()
    await expect(top).toBeInViewport({ ratio: 0.5 })
    await clean(p)
  })
})
