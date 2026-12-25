import { test, expect, start, btn, view, dialog, device, clean } from './helpers'
import { readFile } from 'node:fs/promises'
import native from '../ui/ask/native-examples.json' with { type: 'json' }
import { type TrailItem, trailItems, trailLabel } from '../ui/ask/trail'

test('A lookup trail keeps different dates, one chip per repeated target and optional no-result entries', () => {
  const today = '2026-12-14'
  const pet = { lookup: 'entity_page', entity: 'dog', name: 'Biscuit', found: true }
  const day = { lookup: 'whats_on', from: today, to: today, entity: 'dog', name: 'Biscuit', found: true }
  const search = { lookup: 'search', found: false, asked: 'flu jab' }
  const rows = [
    pet,
    pet,
    { ...pet, lookup: 'todos' },
    day,
    day,
    search,
    search,
    { ...day, from: '2026-12-15', to: '2026-12-15' },
  ]
  expect(trailItems(rows, today).map((c) => c.title)).toEqual([
    'Biscuit',
    'Biscuit, today',
    'Nothing about “flu jab”',
    'Biscuit, tomorrow',
  ])
  expect(trailItems(rows, today, false)).toHaveLength(3)
  expect(trailLabel({ lookup: 'whats_on', asked: 'Sunday', found: false }, today)).toBe(
    'Nothing on Sunday',
  )
  expect(
    trailLabel({ lookup: 'whats_on', from: '2026-12-19', to: '2026-12-20', found: true }, today),
  ).toBe('December 19 to 20')
  expect(trailLabel({ lookup: 'whats_on', asked: 'this weekend', found: true }, today)).toBe(
    'This weekend',
  )
  expect(trailLabel({ lookup: 'todos', found: false, name: 'Nora' }, today)).toBe('No to-dos about Nora')
})

test('A record and when its work was done stay two chips in either order', () => {
  const today = '2026-12-14'
  const page = { lookup: 'entity_page', entity: 'dog', name: 'Biscuit', found: true }
  const done = {
    lookup: 'last_done',
    entity: 'dog',
    name: 'Biscuit',
    found: true,
    matched: 'Biscuit grooming → a note about Biscuit',
  }
  const titles = (rows: TrailItem[]) => trailItems(rows, today).map((c) => [c.title, c.row.entity])
  const both = [
    ['Biscuit', 'dog'],
    ['a note about Biscuit', 'dog'],
  ]
  expect(titles([page, done, done])).toEqual(both)
  expect(titles([done, page, done, page])).toEqual([both[1], both[0]])
})

test('Version unlocks local measurements. Only an explicit Copy includes a question, lookups and an answer', async ({
  page: p,
}) => {
  test.setTimeout(75000)
  await p.addInitScript(() => {
    // Intercept the OS handoff in this isolated page. No file leaves it.
    Object.defineProperties(navigator, {
      canShare: {
        value: (data: ShareData) =>
          data.files?.length === 1 && data.files[0].type === 'application/json',
      },
      share: {
        value: async ({ files }: ShareData) => {
          const file = files![0]
          sessionStorage.setItem(file.name, await file.text())
        },
      },
    })
    Object.defineProperty(navigator, 'clipboard', {
      value: { writeText: async (text: string) => sessionStorage.setItem('copied', text) },
    })
  })
  await start(p, 'phone')
  const v = view(p),
    m = dialog(v),
    nav = v.locator('nav')
  const section = m.getByRole('heading', { name: 'For testing' })
  const working = m.getByRole('switch', { name: 'Show Ask’s working' })
  const noHits = m.getByRole('switch', { name: 'Show lookups that found nothing' })
  const meter = m.getByRole('switch', { name: 'Show the frame meter' })
  const about = async () => {
    await btn(nav, 'Today').click()
    await btn(v, 'Settings').click()
    await btn(v, /^About/).click()
  }
  const exit = async () => {
    await btn(m, 'Close').click()
    await btn(v, 'Done').click()
  }
  const readLog = async (name: string) => {
    const event = p.waitForEvent('download')
    await btn(m, 'Download ' + name + ' log').click()
    const file = await event
    const data = await readFile(await file.path(), 'utf-8')
    expect(data).not.toMatch(
      /Rivera|Eli|Biscuit|Paws|Jo\b|Sam\b|phone number|555-0142|entity_page|[a-f0-9]{32}/i,
    )
    const shared = () =>
      p.evaluate((key) => sessionStorage.getItem(key), name.toLowerCase() + '-log.json')
    expect(await shared()).toBeNull()
    await btn(m, 'Share the ' + name + ' log').click()
    await expect.poll(shared).not.toBeNull()
    const sent = (await shared())!
    expect(sent).not.toMatch(
      /Rivera|Eli|Biscuit|Paws|Jo\b|Sam\b|phone number|555-0142|entity_page|[a-f0-9]{32}/i,
    )
    // The frame meter can append another sample between buttons.
    expect(JSON.parse(sent)).toEqual(expect.arrayContaining(JSON.parse(data)))
    return JSON.parse(data)
  }
  await btn(nav, 'Ask').click()
  await btn(v, native.vet.question).click()
  await expect(v.locator('.answer .prose')).toHaveText(native.vet.answer, { timeout: 18000 })
  await expect(v.locator('.askWorking')).toHaveCount(0)
  await about()
  const version = btn(m, /^Version/)
  await version.click({ clickCount: 6 })
  await expect(section).toHaveCount(0)
  await version.click()
  await expect(section).toBeVisible()
  await expect(btn(m, /Reset local household/)).toHaveCount(0)
  await expect(working).not.toBeChecked()
  await expect(noHits).toBeChecked()
  await noHits.uncheck()
  await working.check()
  await meter.check()
  await expect(v.locator('.frameMeter')).toContainText(/dropped.*ms avg/)
  const frames = await readLog('frame')
  expect(frames[0].frames).toBeGreaterThan(0)
  const runs = await readLog('Ask')
  expect(runs).toHaveLength(1)
  expect(runs[0]).toMatchObject({ recorded: native.vet.run.calls, steps: 2 })
  await meter.uncheck()
  await expect(v.locator('.frameMeter')).toHaveCount(0)
  await exit()
  await btn(nav, 'Ask').click()
  const details = v.locator('.askWorking')
  await expect(details).toContainText('Homefellow Ask 2B · recorded')
  await expect(details).toContainText('Recorded calls')
  await expect(details.locator('code')).toHaveCount(2)
  await expect(details.locator('code').first()).toContainText(/entity_page.*Biscuit.*ms.*rows/)
  await btn(details, 'Copy the workings').click()
  const copied = await p.evaluate(() => sessionStorage.getItem('copied'))
  for (const item of [native.vet.question, native.vet.answer, 'entity_page', 'Paws & Claws'])
    expect(copied).toContain(item)
  await v.locator('.answer .prose').click({ button: 'right' })
  await expect(btn(m, 'Copy the workings')).toBeVisible()
  await btn(m, 'Close').click()
  await btn(v, 'Sources').click()
  await btn(v.locator('.trail'), 'Paws & Claws').click()
  await expect(v.locator('.entityPage')).toContainText('(312) 555-0142')
  await device(p, 1)
  await about()
  await expect(section).toHaveCount(0)
  await p.reload()
  await p.getByLabel('Layout', { exact: true }).selectOption('phone')
  await about()
  await expect(working).toBeChecked()
  await expect(noHits).not.toBeChecked()
  await expect(m).toContainText('No Ask measurements yet')
  await exit()
  await btn(nav, 'Ask').click()
  await btn(v, 'Chats').click()
  await btn(m, /^Who’s Biscuit/).click()
  await expect(details).toContainText('entity_page')
  await expect(details).not.toContainText('Recorded calls')
  await clean(p)
})
