import { test, expect } from '@playwright/test'
import { readFile } from 'node:fs/promises'
import { expectedToolTokens } from './helpers'

test('The optional speed test opens without downloading weights or reading a live household', async ({
  page: p,
}, info) => {
  test.skip(process.env.ASK_LAB !== '1')
  const requests: URL[] = []
  p.on('request', (r) => {
    if (r.url().startsWith('http')) requests.push(new URL(r.url()))
  })
  await p.goto('/ask/lab.html')
  await expect(p.locator('#status')).not.toContainText('Checking local')
  await expect(p.locator('#run')).toBeDisabled()
  await expect(p.locator('#threads')).toBeEnabled()
  for (const w of [1024, 390, 320]) {
    await p.setViewportSize({ width: w, height: 900 })
    expect(await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true)
    if (w !== 320) await p.screenshot({ path: info.outputPath('lab-' + w + '.png'), fullPage: true })
  }
  expect(requests.filter((u) => /gguf|tools.bin|core.wasm/.test(u.pathname))).toHaveLength(0)
  expect([...new Set(requests.map((u) => u.origin))]).toEqual([new URL(p.url()).origin])
})

test('The optimized speed test runs the real household lookup and records its cache hits', async ({
  page: p,
}, info) => {
  test.skip(process.env.ASK_LAB_REAL !== '1')
  test.setTimeout(1000000)
  await p.setViewportSize({ width: 990, height: 950 })
  const visited: string[] = []
  p.on('request', (r) => {
    if (r.url().startsWith('http')) visited.push(r.url())
  })
  await p.goto('/ask/lab.html')
  await p.locator('#threads').selectOption('2')
  const download = p.locator('#download')
  await expect(download).toBeVisible()
  await download.click()
  await expect(p.locator('#run')).toBeEnabled({ timeout: 240000 })
  await expect(p.locator('#prefix')).toHaveValue('1')
  await p.locator('#run').click()
  await expect(p.locator('#results article')).toBeVisible({ timeout: 700000 })
  await expect(p.locator('#answer')).toContainText(/cocker spaniel/i)
  await p.screenshot({ path: info.outputPath('lab-results.png'), fullPage: true })
  const result = p.waitForEvent('download')
  await p.locator('#export').click()
  const [row] = JSON.parse(await readFile(await (await result).path(), 'utf8'))
  console.log('Measured', JSON.stringify(row))
  expect(row.tools).toContain('entity_page')
  expect(row.cached).toBe(await expectedToolTokens())
  expect(row.threads).toBe(2)
  expect(row.firstTextMs).toBeGreaterThan(0)
  expect(row.elapsedMs).toBeGreaterThanOrEqual(row.firstTextMs)
  expect(visited.filter((url) => url.endsWith('tools.bin'))).toHaveLength(1)
  expect(visited.filter((url) => url.endsWith('.gguf'))).toHaveLength(1)
  expect([...new Set(visited.map((url) => new URL(url).origin))]).toEqual([new URL(p.url()).origin])
})
