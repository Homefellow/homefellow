import { readFile } from 'node:fs/promises'
import type { Page } from '@playwright/test'
import { test, expect, view, btn, clean, start, device, dialog } from './helpers'

async function issue(p: Page, child = false) {
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v)
  await btn(v, 'Settings').click()
  await btn(v, 'Invite someone').click()
  if (child) await btn(m, /^A child’s phone/).click()
  await btn(m, 'Send a link').click()
  const link = await m.getByLabel('Local invite link').inputValue()
  const url = new URL(link)
  expect(url.origin).toBe(new URL(p.url()).origin)
  expect(url.search).toBe('?scene=welcome')
  expect(url.hash).toMatch(/^#demo-invite-v1\/riveras\/[a-f0-9]{32}$/)
  return link
}

test('A direct link waits for consent, joins only a child, announces the named device once and refuses reuse', async ({
  page: p,
}) => {
  const link = await issue(p, true)
  const requests: string[] = []
  p.on('request', (r) => requests.push(r.url()))
  await p.setViewportSize({ width: 390, height: 844 })
  await p.goto(link)
  const v = view(p)
  await expect(v).toContainText('You’re already in the Riveras.')
  await expect(v).toContainText('A child’s invitation')
  await expect(btn(v, 'A grown-up')).toHaveCount(0)
  await p.reload()
  await expect(btn(v, 'Join this device')).toBeVisible()
  await v.getByLabel('Device type').selectOption('tablet')
  await btn(v, 'Join this device').click()
  await expect(btn(v, 'Nora')).toBeVisible()
  expect(p.url()).not.toContain('#demo-invite')
  expect(requests.filter((s) => s.includes(new URL(link).hash.slice(-32)))).toEqual([])
  await expect(btn(v, 'Jo')).toHaveCount(0)
  await btn(v, 'Nora').click()
  await btn(v, 'Settings').click()
  await expect(v).toContainText('Nora · This device')
  await expect(btn(v, 'Invite someone')).toHaveCount(0)
  await btn(p, 'Preview controls').click()
  await device(p, 0)
  await btn(p, 'Hide controls').click()
  await expect(v.getByRole('status')).toContainText(/Nora.s tablet joined the Riveras\./)
  await btn(v, 'View devices').click()
  await expect(btn(dialog(v), /^Nora.s tablet/)).toBeVisible()
  await p.reload()
  await expect(v.getByText('Dentist').first()).toBeVisible()
  await expect(btn(v, 'View devices')).toHaveCount(0)
  await clean(p)
  await p.goto(link)
  await expect(v.getByRole('alert')).toContainText('has been used or has run out')
  await expect(btn(v, 'Join this device')).toHaveCount(0)
  await btn(v, 'Back').click()
  expect(p.url()).not.toContain('#demo-invite')
})

test('Scan a saved code after reload, recover from the wrong file and spend the link on the same roster', async ({
  page: p,
}) => {
  const link = await issue(p)
  const v = view(p),
    m = dialog(v)
  await btn(m, 'Close link').click()
  await btn(m, 'Show a code to scan').click()
  const downloading = p.waitForEvent('download')
  await btn(m, 'Save code').click()
  const png = await readFile(await (await downloading).path())
  expect(png.toString()).not.toContain('Riveras')
  await clean(p)
  await p.reload()
  await expect(v.getByText('Dentist').first()).toBeVisible()
  await p.getByLabel('Household', { exact: true }).selectOption('welcome')
  await p.getByLabel('Layout', { exact: true }).selectOption('tablet')
  await btn(v, 'I have an invite').click()
  async function scan(buffer: Buffer) {
    const pick = p.waitForEvent('filechooser')
    await btn(v, 'Scan the code').click()
    await (await pick).setFiles({ name: 'Example.png', mimeType: 'image/png', buffer })
  }
  await scan(png.subarray(0, 18))
  await expect(v.getByRole('alert')).toContainText('Choose the saved PNG')
  await scan(png)
  await expect(v).toContainText('A grown-up’s invitation')
  await expect(btn(v, 'A child')).toHaveCount(0)
  await clean(p)
  await btn(v, 'Join this device').click()
  await expect(btn(v, 'Nora')).toHaveCount(0)
  await btn(v, 'Jo').click()
  await btn(v, 'Next').click()
  await btn(v, 'Not now').click()
  await expect(v.getByText('Dentist').first()).toBeVisible()
  await clean(p)
  await p.goto(link)
  await expect(v.getByRole('alert')).toContainText('has been used or has run out')
})

test('Paste only a matching local invitation, recheck expiration on join and offer another try', async ({
  page: p,
}) => {
  const link = await issue(p)
  const v = view(p)
  await p.getByLabel('Household', { exact: true }).selectOption('welcome')
  await p.getByLabel('Layout', { exact: true }).selectOption('mac')
  await btn(v, 'I have an invite').click()
  await btn(v, 'Paste invite').click()
  const input = v.getByLabel('Paste local invite link')
  await input.fill(link.replace('demo-invite-v1', 'other'))
  await input.press('Enter')
  await expect(v.getByRole('alert')).toContainText('isn’t a Homefellow demo invite')
  await expect(input).toHaveValue('')
  await input.fill(link)
  await btn(v, 'Check invite').click()
  await expect(v).toContainText('A grown-up’s invitation')
  await p.clock.setFixedTime(new Date('2026-12-15T18:58:01Z'))
  await btn(v, 'Join this device').click()
  await expect(v.getByRole('alert')).toContainText('has been used or has run out')
  await btn(v, 'Cancel').click()
  await expect(btn(v, 'Paste invite')).toBeVisible()
  await clean(p)
})

test('Opening an invitation without its household never seeds or joins a different copy', async ({
  page: p,
}) => {
  await p.goto('/?scene=welcome#demo-invite-v1/riveras/' + '1'.repeat(32))
  await expect(view(p).getByRole('alert')).toContainText('No local copy was found')
  await expect(btn(view(p), 'Join this device')).toHaveCount(0)
  await btn(view(p), 'Back').click()
  await p.reload()
  await expect(btn(view(p), 'Explore the Riveras')).toBeVisible()
  await clean(p)
})
