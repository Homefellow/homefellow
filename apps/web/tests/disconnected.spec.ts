import { openScenario, test, expect, view, btn, clean, start } from './helpers'
import type { Page } from '@playwright/test'

async function restore(p: Page, layout = 'phone', width = 402, height = 874) {
  await p.setViewportSize({ width, height })
  await openScenario(p, '/?scene=restored&layout=' + layout + '&fit=1')
  const v = view(p)
  await expect(v.getByRole('heading', { level: 1 })).toHaveText(
    'This device was restored from a backup.',
    { timeout: 15000 },
  )
  await expect(btn(v, 'See what’s here')).toHaveCount(0)
  await expect(v).not.toContainText('Biscuit')
  return v
}
test('A keyless restored phone joins through a new local invitation', async ({ page: p }) => {
  const v = await restore(p)
  await btn(v, 'I have an invite').click()
  await btn(v, 'Back').click()
  await btn(v, 'I have an invite').click()
  await expect(btn(v, 'Accept local invite')).toBeDisabled()
  await btn(v, 'A grown-up').click()
  await btn(v, 'Accept local invite').click()
  await btn(v, 'Jo').click()
  await btn(v, 'Go to Today').click()
  await expect(v.getByText('Dentist').first()).toBeVisible()
  await clean(p)
})
test('Recover a copy on a tablet using the existing local demo key', async ({ page: p }) => {
  const v = await restore(p, 'tablet', 834, 1194)
  await btn(v, 'Use a recovery code').click()
  await btn(v, 'Recover a local copy').click()
  await btn(v, 'Yes').click()
  await expect(btn(v, 'Eli')).toHaveCount(0)
  await btn(v, 'Sam').click()
  await btn(v, 'Go to Today').click()
  await expect(v.getByText('Dentist').first()).toBeVisible()
  await clean(p)
})
test('Cancel and clear a keyless copy without changing the saved household', async ({ page: p }) => {
  await start(p)
  const v = await restore(p, 'mac', 1440, 960)
  await btn(v, 'Start fresh').click()
  await btn(v, 'Cancel').click()
  await btn(v, 'Start fresh').click()
  await btn(v, 'Remove this copy').click()
  await expect(v.getByText('This copy is empty')).toBeVisible()
  await btn(v, 'Switch to Sam').click()
  await expect(v.getByText('Dentist').first()).toBeVisible()
  await p.goto('/')
  await expect(view(p).getByText('Dentist').first()).toBeVisible()
  await p.getByLabel('Device', { exact: true }).selectOption('1')
  await expect(view(p).getByText('Dentist').first()).toBeVisible()
  await clean(p)
})
