// New browser context for each sample. Measure actual painted controls and
// successful input, including reading the household, without opening Ask.
import { strict as assert } from 'node:assert'
import { once } from 'node:events'
import { spawn } from 'node:child_process'
import { chromium, webkit } from '@playwright/test'

const runs = Number(process.env.SAMPLES || 3)
assert.ok(Number.isInteger(runs) && runs > 0)
const local = process.env.PREVIEW
  ? null
  : spawn(process.execPath, ['scripts/serve.mjs'], {
      env: { ...process.env, PORT: '0', BUILD_DIR: 'dist', HF_ASK_GGUF: '' },
    })
try {
  local?.stderr.pipe(process.stderr)
  const base =
    process.env.PREVIEW ||
    'http://127.0.0.1:' + (await once(local.stdout, 'data'))[0].toString().trim().split(' ').pop()
  const origin = new URL(base).origin
  for (const engine of [chromium, webkit]) {
    const browser = await engine.launch()
    try {
      for (const [layout, width, height] of [
        ['phone', 390, 844],
        ['mac', 1440, 900],
      ]) {
        const times = []
        for (let i = 0; i < runs; i++) {
          const context = await browser.newContext({
            viewport: { width, height },
            timezoneId: 'America/Chicago',
            locale: 'en-US',
            hasTouch: layout === 'phone',
            isMobile: layout === 'phone',
          })
          try {
            const p = await context.newPage()
            const errors = [],
              requests = []
            p.on('pageerror', (e) => errors.push(e.message))
            p.on('console', (m) => {
              if (m.type() === 'error') errors.push(m.text().slice(0, 200))
            })
            p.on('request', (req) => {
              const url = new URL(req.url())
              if (!['http:', 'https:'].includes(url.protocol)) return
              requests.push(url.pathname)
              if (
                url.origin !== origin ||
                req.method() !== 'GET' ||
                url.search ||
                /^\/(ask|voice)\//.test(url.pathname)
              )
                errors.push('Unexpected startup request ' + url.pathname)
            })
            await p.goto(origin, { waitUntil: 'domcontentloaded' })
            await p.getByRole('button', { name: 'Explore the Riveras' }).waitFor()
            const welcome = await p.evaluate(async () => {
              await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))
              const now = performance.now()
              window.maxFrameGap = 0
              let previous = now
              function measure() {
                const next = performance.now()
                window.maxFrameGap = Math.max(window.maxFrameGap, next - previous)
                previous = next
                requestAnimationFrame(measure)
              }
              requestAnimationFrame(measure)
              Array.from(document.querySelectorAll('button'))
                .find((b) => b.textContent.includes('Explore the Riveras'))
                .click()
              return now
            })
            await p.getByRole('button', { name: 'Skip intro' }).click()
            await p.locator('.device .board').waitFor()
            const input = p.getByLabel('Add to Groceries', { exact: true })
            await input.fill('Apples')
            assert.equal(await input.inputValue(), 'Apples')
            const { total, bytes, maxGap } = await p.evaluate(async () => {
              await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))
              const resources = performance.getEntriesByType('resource')
              return {
                total: performance.now(),
                maxGap: Math.round(window.maxFrameGap),
                bytes: resources.reduce((n, r) => n + (r.encodedBodySize || 0), 0),
              }
            })
            const actual = await p.locator('.viewport').getAttribute('data-layout')
            assert.equal(actual, layout)
            assert.ok(requests.includes('/core.wasm'))
            assert.deepEqual(errors, [])
            times.push({
              welcome: Math.round(welcome),
              board: Math.round(total - welcome),
              total: Math.round(total),
              maxGap,
              requests: requests.length,
              resourceBytes: bytes,
            })
          } finally {
            await context.close()
          }
        }
        const median = Object.fromEntries(
          Object.keys(times[0]).map((key) => [
            key,
            times.map((row) => row[key]).sort((a, b) => a - b)[Math.floor(times.length / 2)],
          ]),
        )
        console.log(
          JSON.stringify({
            engine: engine.name(),
            version: browser.version(),
            layout,
            width,
            height,
            runs,
            median,
            times,
          }),
        )
      }
    } finally {
      await browser.close()
    }
  }
} finally {
  local?.kill()
}
