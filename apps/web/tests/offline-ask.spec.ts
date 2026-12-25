import { opfsTest as test, btn, view, dialog, expect, clean, start, openDemo } from './helpers'

if (process.env.ASK_REAL === '1' && process.env.ASK_OFFLINE === '1') {
  test.use({ hasTouch: true, isMobile: true })
  test('A saved model reopens offline and answers a new question about the edited household', async ({
    page: p,
    browserName,
  }, info) => {
    test.setTimeout(1_550_000)
    const mark = Date.now()
    const compact = browserName === 'webkit'
    const models: string[] = []
    p.context().on('request', (req) => {
      if (req.url().endsWith('.gguf')) models.push(new URL(req.url()).pathname)
    })
    const v = view(p),
      m = dialog(v),
      nav = v.locator('nav')
    await start(p, 'auto', 390, 844)
    await btn(v, 'Settings').click()
    await btn(v, /^About/).click()
    await btn(v, 'Save app for offline use').click()
    await expect(btn(v, 'Remove offline app files')).toBeVisible({ timeout: 60000 })
    expect(models).toHaveLength(0)
    await p.reload()
    await btn(nav, 'Household').click()
    await btn(v, 'Biscuit').click()
    await btn(v.locator('.entityPage'), 'Edit').click()
    await m.getByLabel('Breed', { exact: true }).fill('Border collie')
    await btn(m, 'Save').click()
    await expect(v).toContainText('Border collie')
    await btn(v.locator('.entityBar'), 'Back').click()
    await btn(nav, 'Ask').click()
    await btn(v, 'Chats').click()
    await btn(m, /Ask uses/).click()
    await btn(m, compact ? 'Compact · 0.8B' : 'Standard · 2B').click()
    await btn(m, compact ? /^Download Ask · \d+ MB/ : /^Download Ask · 1\.[34] GB/).click()
    await expect(btn(m, 'Open Ask')).toBeVisible({ timeout: 240000 })
    await expect(m).not.toContainText('Ready until you reload')
    expect(models).toEqual([compact ? '/ask/ask-08b-v1.gguf' : '/ask/ask-2b-v1.gguf'])
    console.log(Math.round((Date.now() - mark) / 1000) + ' s · Saved model and app. Going offline.')
    await p.context().setOffline(true)
    try {
      await openDemo(p, '/?scene=tryAsk&example=trip&inspect=1')
      await v.getByLabel('Question', { exact: true }).fill('What breed is Biscuit?')
      await btn(v, 'Send question').tap()
      await expect(btn(v, 'Stop')).toBeVisible()
      await expect(btn(v, 'Stop')).toHaveCount(0, { timeout: 560000 })
      await expect(v.locator('.thread .prose').last()).toContainText(/border collie/i)
      await btn(v, 'Sources').first().click()
      await expect(v.locator('.trail')).toContainText('Biscuit')
      expect(models).toHaveLength(1)
      await p.screenshot({ path: info.outputPath('answer.png') })
      // A cold worker must be able to open the same saved file again,
      // even with no network or server-side model availability.
      const loaded = () =>
        p.evaluate(
          async (path) => (await import(path)).engineReady() as boolean,
          compact ? '/ask/compact.js' : '/ask/model.js',
        )
      await expect.poll(loaded).toBe(true)
      await btn(nav, 'Today').click()
      await btn(v, 'Settings').click()
      await btn(v, /^About/).click()
      await btn(m, /^Version/).click({ clickCount: 7 })
      const release = btn(m, 'Put the model away')
      await release.click()
      await expect(release).toBeDisabled()
      await expect(m).toContainText('Put away. It opens again with the next question.')
      expect(await loaded()).toBe(false)
      await btn(m, 'Ask’s model').click()
      const keep = m.getByRole('switch', { name: /Keep Ask ready/ })
      await expect(keep).toBeChecked()
      await expect(btn(m, 'Open Ask')).toBeEnabled()
      await keep.uncheck()
      await expect(keep).not.toBeChecked()
      await btn(m, 'Close').click()
      await btn(m, 'Close').click()
      await btn(v, 'Done').click()
      await btn(nav, 'Ask').click()
      await expect(v.locator('.thread .prose').last()).toContainText(/border collie/i)
      expect(await loaded()).toBe(false)
      await btn(v, 'More questions').click()
      await v.getByLabel('Question', { exact: true }).fill('What breed is Biscuit?')
      await btn(v, 'Send question').tap()
      await expect(btn(v, 'Stop')).toBeVisible()
      await expect.poll(loaded, { timeout: 240_000 }).toBe(true)
      await expect(btn(v, 'Stop')).toHaveCount(0, { timeout: 560_000 })
      await expect(v.locator('.thread .prose').last()).toContainText(/border collie/i)
      await expect.poll(loaded).toBe(false)
      await btn(v, 'Chats').click()
      await btn(m, /Ask uses/).click()
      await expect(keep).not.toBeChecked()
      await expect(btn(m, 'Remove download')).toBeEnabled()
      expect(models).toHaveLength(1)
      await clean(p)
      console.log(
        Math.round((Date.now() - mark) / 1000) +
          ' s · Answered from the changed household without a connection.',
      )
    } finally {
      await p.context().setOffline(false)
    }
  })
}
