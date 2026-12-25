import { openScenario, test, expect, view, btn, clean, device, dialog, start } from './helpers'

for (const layout of ['phone', 'tablet', 'mac']) {
  test(
    'Ask on a computer at home on ' +
      layout +
      ' explains disclosure and refuses untested addresses without contacting them',
    async ({ page: p }) => {
      await p.setViewportSize({
        width: layout === 'phone' ? 375 : 1400,
        height: layout === 'phone' ? 667 : 960,
      })
      const transfers: string[] = []
      p.on('request', (r) => {
        if (r.url().includes('.example') || r.url().endsWith('.gguf')) transfers.push(r.url())
      })
      await p.route('**/ask/available.json', (r) =>
        r.fulfill({ json: { available: true, compact: true } }),
      )
      await openScenario(p, '/?scene=askModel&layout=' + layout + '&fit=1')
      const v = view(p),
        m = dialog(v)
      const home = btn(m, 'A computer at home'),
        local = btn(m, 'On this browser')
      await expect(local).toHaveAttribute('aria-pressed', 'true')
      await home.click()
      await expect(home).toHaveAttribute('aria-pressed', 'true')
      const form = m.getByRole('region', { name: 'Computer at home' })
      const address = form.getByLabel('Address', { exact: true }),
        model = form.getByLabel('Model', { exact: true }),
        check = btn(form, 'Test')
      await expect(address).toHaveValue('')
      await expect(check).toBeDisabled()
      await expect(form).toContainText(/household names including [^.]*Sam/)
      await address.fill('https://desktop.example/')
      await expect(form).toContainText('Ask will use https://desktop.example/v1')
      await expect(check).toBeDisabled()
      await model.fill('Other model')
      await check.click()
      await expect(form).toContainText('Nothing was sent to that address.')
      for (const invalid of [
        'https://user:secret@desktop.example/path',
        'https://desktop.example?secret',
        'file:///path',
        'https://no host',
      ]) {
        await address.fill(invalid)
        await check.click()
        await expect(form).toContainText('Check the address.')
        await expect(form).not.toContainText('Ask will use')
      }
      await btn(form, 'Use example').click()
      await expect(form).toContainText('Ask will use https://computer.example/v1')
      await expect(model).toHaveValue(/Homefellow Ask/)
      await model.fill('Another model')
      await check.click()
      await expect(form).toContainText('Check the model name.')
      await btn(form, 'Use example').click()
      await check.click()
      await expect(form).toContainText('Get the model on this browser')
      await expect(btn(form, 'Open Ask')).toHaveCount(0)
      await clean(p)
      await btn(form, 'Set up on this browser').click()
      await expect(btn(m, /^Download Ask ·/)).toBeVisible()
      await home.click()
      await expect(address).toHaveValue('')
      await local.click()
      await btn(m, 'How Ask works').click()
      await expect(m).toContainText('Where to find the address')
      await expect(m).toContainText('sends no household details')
      expect(await p.evaluate(() => JSON.stringify(localStorage))).not.toMatch(
        /desktop\.example|Another model|secret@/,
      )
      expect(transfers).toEqual([])
      await clean(p)
    },
  )
}

if (process.env.ASK_COMPUTER === '1') {
  test('Real computer example runs a private connection test before accepting local lookups on one device', async ({
    page: p,
  }, info) => {
    test.setTimeout(780000)
    const models: string[] = []
    p.on('request', (r) => {
      if (r.url().endsWith('.gguf') || r.url().includes('.example')) models.push(r.url())
    })
    await start(p, 'phone')
    const v = view(p),
      m = dialog(v),
      nav = v.locator('nav')
    await btn(nav, 'Ask').click()
    await btn(v, 'Chats').click()
    await btn(m, /Ask uses/).click()
    await btn(m, 'Standard · 2B').click()
    await btn(m, /^Download Ask · 1\.[34] GB$/).click()
    const temporary = btn(m, /^Download for this tab/),
      ready = btn(m, 'Open Ask')
    await expect(ready.or(temporary)).toBeVisible({ timeout: 225000 })
    if (await temporary.isVisible()) await temporary.click()
    await expect(ready).toBeVisible({ timeout: 225000 })
    await btn(m, 'A computer at home').click()
    await btn(m, 'Use example').click()
    await btn(m, 'Test').click()
    await btn(m, 'Stop test').click()
    await expect(m).toContainText('Test stopped.')
    await expect(ready).toHaveCount(0)
    await btn(m, 'Test').click({ timeout: 90000 })
    await expect(m).toContainText(/It answered in [\d.]+ s\./, { timeout: 210000 })
    await v.screenshot({ path: info.outputPath('connected.png') })
    await ready.click()
    await btn(v, 'Chats').click()
    await expect(m).toContainText('No chats yet')
    await expect(m).toContainText('A computer at home · Example')
    await btn(m, /Ask uses/).click()
    await expect(btn(m, 'A computer at home')).toHaveAttribute('aria-pressed', 'true')
    await ready.click()
    await v.getByLabel('Question', { exact: true }).fill('What breed is Biscuit?')
    await btn(v, 'Send question').click()
    await expect(v.locator('.thread .answer .prose')).toContainText(/cocker spaniel/i, {
      timeout: 360000,
    })
    await btn(v, 'Sources').first().click()
    await expect(v.locator('.trail')).toContainText('Biscuit')
    await v.screenshot({ path: info.outputPath('lookup.png') })
    await btn(v, 'Chats').click()
    await expect(m).not.toContainText('Say OK.')
    await device(p, 1)
    await btn(nav, 'Ask').click()
    await btn(v, 'Chats').click()
    await expect(m).toContainText('On this browser')
    await expect(m).not.toContainText('Biscuit')
    await device(p, 0)
    await btn(nav, 'Ask').click()
    await btn(v, 'Chats').click()
    await expect(m).toContainText('A computer at home · Example')
    await btn(m, /Ask uses/).click()
    await btn(m, 'On this browser').click()
    await ready.click()
    await btn(v, 'Chats').click()
    await expect(m).toContainText('On this browser')
    expect(models).toHaveLength(1)
    await clean(p)
  })
}
