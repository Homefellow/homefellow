import { btn, clean, dialog, expect, start, test, view } from './helpers'

for (const [layout, width, height] of [
  ['phone', 320, 640],
  ['tablet', 1194, 834],
  ['mac', 1440, 960],
] as const) {
  test(
    layout + ' names the room on a question about one of two furnaces and retains separate drafts',
    async ({ page: p }) => {
      const engines: string[] = []
      p.on('request', (r) => {
        if (/\/ask\/.*\.(gguf|wasm)$/.test(r.url())) engines.push(r.url())
      })
      await start(p, layout, width, height)
      const v = view(p),
        m = dialog(v),
        q = m.getByRole('searchbox'),
        page = v.locator('.entityPage')
      const about = () => btn(page, 'Ask about the furnace').click()
      const topic = (name: string) => btn(m, 'About ' + name)
      const question = m.getByRole('textbox', { name: 'Question' })
      const home = () => btn(v.locator('nav'), 'Household').click()
      const back = () => btn(page.locator('.entityBar'), 'Back').click()
      const add = () => btn(v.locator('.home .pageHeader'), 'Add').click()
      await home()
      await add()
      await q.fill('basement')
      await btn(m, /^The furnace/).click()
      await about()
      await expect(topic('the furnace')).toBeVisible()
      await question.fill('When did we change the filter?')
      await btn(m, 'Close').click()
      await back()
      await add()
      await q.fill('Furnace')
      await btn(m, 'Furnace').click()
      await btn(m, 'Add another').click()
      await btn(m, 'Trane').click()
      await btn(m, 'Room').click()
      await btn(m, 'Attic').click()
      await btn(m, 'Add the furnace').click()
      await about()
      await expect(btn(m, /^About Trane furnace \(Attic\)$/i)).toBeVisible()
      await expect(
        m.getByRole('heading', { name: /^Ask about Trane furnace \(Attic\)$/i }),
      ).toBeVisible()
      await expect(question).toHaveValue('')
      for (const label of [
        'What details have we saved?',
        'What’s linked to this page?',
        'Any upcoming events or to-dos?',
      ]) {
        await btn(m, label).click()
        await expect(question).toHaveValue(label)
        const ready = m.getByRole('button', { name: /^(Set up Ask|Send question)$/, disabled: false })
        await expect(ready).toHaveCount(1)
        await question.clear()
        await expect(question).toHaveValue('')
        await expect(ready).toHaveCount(0)
      }
      await question.fill('Which filter goes here?')
      await btn(m, 'Close').click()
      await back()
      await add()
      await q.fill('basement')
      await btn(m, /^The furnace/).click()
      await about()
      await expect(topic('Carrier furnace (basement)')).toBeVisible()
      await expect(question).toHaveValue('When did we change the filter?')
      await expect(m).not.toContainText('Trane')
      await topic('Carrier furnace (basement)').click()
      await expect(question).toHaveValue('When did we change the filter?')
      await expect(m.getByRole('heading', { name: 'Ask about your home' })).toBeVisible()
      await expect(btn(m, 'What details have we saved?')).toHaveCount(0)
      expect(engines).toEqual([])
      await clean(p)
    },
  )
}

test('Same company and coverage use the single named patient. The number stays out of Ask and long drafts remain editable', async ({
  page: p,
}) => {
  await start(p, 'phone', 375, 740)
  const v = view(p),
    m = dialog(v),
    page = v.locator('.entityPage')
  await btn(v.locator('nav'), 'Household').click()
  for (const person of ['Sam', 'Eli']) {
    await btn(v.locator('.home .pageHeader'), 'Add').click()
    await m.getByRole('searchbox').fill('Aetna')
    await btn(m, 'Aetna Insurance company').click()
    await m.getByLabel('Insurance type', { exact: true }).selectOption('health_insurance')
    if (person === 'Eli') await btn(m, 'Add another').click()
    await btn(m.locator('.targets'), person).click()
    await btn(m, 'Add policy or contact details').click()
    await expect(m.getByRole('heading', { name: 'Policy or member number' })).toBeVisible()
    await m.getByLabel('Number', { exact: true }).fill('SAMPLE-' + person + '-1198')
    await btn(m, 'Add Aetna').click()
    await expect(page).toContainText('••••1198')
    await btn(page, 'Ask about Aetna').click()
    const subject = person === 'Sam' ? 'Aetna' : 'Aetna (Health insurance, Eli)'
    await expect(btn(m, 'About ' + subject)).toBeVisible()
    await expect(m).not.toContainText('1198')
    if (person === 'Sam') {
      await btn(m, 'Close').click()
      await btn(page.locator('.entityBar'), 'Back').click()
    }
  }
  const question = m.getByRole('textbox', { name: 'Question' })
  const draft = 'é'.repeat(990)
  await question.fill(draft)
  await expect(question).toHaveAttribute('aria-invalid', 'true')
  await expect(btn(m, 'Set up Ask')).toBeDisabled()
  await expect(m).toContainText('Shorten the question')
  await btn(m, 'About Aetna (Health insurance, Eli)').click()
  await expect(question).toHaveValue(draft)
  await expect(btn(m, 'Set up Ask')).toBeEnabled()
  await expect(m).not.toContainText('1198')
  await clean(p)
})
