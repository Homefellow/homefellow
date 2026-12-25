import { openScenario, test, expect, btn, view, dialog, device, clean } from './helpers'
const demo = 'What’s on this weekend?'
test('The suggested question stays editable and the untagged calendar is isolated from the saved Riveras', async ({
  page: p,
}) => {
  const model: string[] = []
  p.on('request', (r) => {
    if (r.url().endsWith('.gguf')) model.push(r.url())
  })
  await p.clock.setFixedTime(new Date('2026-12-14T18:58:00Z'))
  await openScenario(p, '/?scene=askDemo&layout=phone')
  const v = view(p),
    family = v.locator('.cast'),
    nav = v.locator('nav'),
    input = v.getByLabel('Question', { exact: true })
  await expect(input).toHaveValue(demo, { timeout: 18000 })
  await input.fill('What is coming up?')
  await btn(v, 'Set up Ask').click()
  await expect(dialog(v).or(v.locator('.askSetup'))).toContainText('Ask')
  await expect(v.locator('.answer')).toHaveCount(0)
  await openScenario(p, '/?scene=askUntagged&layout=phone')
  await expect(input).toHaveValue('', { timeout: 18000 })
  await btn(nav, 'Household').click()
  await btn(family, 'Mango').click()
  const page = v.locator('.entityPage')
  await expect(page).toContainText('Dr Okafor')
  await btn(page, /Dr Okafor/)
    .first()
    .click()
  await expect(page).toContainText('555-0188')
  await btn(p, 'Preview controls').click()
  await device(p, 1)
  await btn(nav, 'Household').click()
  await expect(btn(family, 'Mango')).toHaveCount(1)
  await clean(p)
  await p.goto('/')
  await btn(p, 'Explore the Riveras').click()
  await btn(p, 'Skip intro').click()
  await btn(v.locator('nav'), 'Household').click({ timeout: 18000 })
  await expect(btn(family, 'Biscuit')).toBeVisible()
  await expect(btn(family, 'Mango')).toHaveCount(0)
  expect(model).toEqual([])
  await clean(p)
})
if (process.env.ASK_EXAMPLES === '1') {
  test('Real Ask looks up the untagged appointment and the extra cat using the pinned local model', async ({
    page: p,
  }, info) => {
    test.setTimeout(1_400_000)
    await p.clock.setFixedTime(new Date('2026-12-14T18:58:00Z'))
    const requests: URL[] = []
    p.on('request', (r) => {
      if (/^https?:/.test(r.url())) requests.push(new URL(r.url()))
    })
    await openScenario(p, '/?scene=askUntagged&layout=phone')
    const v = view(p),
      m = dialog(v),
      input = v.getByLabel('Question', { exact: true })
    await btn(v, /^Get Ask for this browser/).click({ timeout: 18000 })
    await btn(m, /^Download Ask · 1\.[34] GB$/).click()
    await btn(m, 'Open Ask').click({ timeout: 300000 })
    async function ask(question: string, label: string) {
      if (question) await input.fill(question)
      await btn(v, 'Send question').click()
      await expect(btn(v, 'Stop')).toBeVisible()
      await expect(btn(v, 'Stop')).toHaveCount(0, { timeout: 930000 })
      await expect(v.locator('[role=alert]')).toHaveCount(0)
      const words = await v.locator('.thread .prose').last().innerText()
      console.log(label, words)
      await v.screenshot({ path: info.outputPath(label + '.png') })
      await clean(p)
      return words
    }
    expect(await ask('Who is Mango’s vet?', 'cat')).toMatch(/Okafor/i)
    await btn(v, 'New chat').click()
    expect(await ask('When is Nora’s dentist cleaning?', 'cleaning')).toMatch(/23/)
    // This new household has distinct keys, speaker and prompt. Only
    // immutable weights may carry over from the previous example.
    await openScenario(p, '/?scene=askDemo&layout=phone')
    await expect(input).toHaveValue(demo, { timeout: 20000 })
    await expect(v.getByText('Checking this browser…').first()).toHaveCount(0)
    await expect(btn(v, /^Get Ask for this browser/)).toHaveCount(0)
    const weekend = await ask('', 'weekend')
    expect(weekend).not.toMatch(/Mango|Greenline|Okafor|sealants/i)
    expect(requests.filter((u) => u.pathname.endsWith('.gguf'))).toHaveLength(1)
    expect(requests.every((u) => u.origin === new URL(p.url()).origin)).toBe(true)
  })
}
