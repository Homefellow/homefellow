// Exercise the gallery links with the same viewports and clock as the screenshots.
// Automated checks complement keyboard, touch and screen reader review.
import { chromium } from '@playwright/test'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { entryViews, runWorkers, withScene } from '../review/capture.mjs'
const out = '.build/accessibility'
const axes = 'node_modules/axe-core/axe.min.js'
const rows = JSON.parse(readFileSync('gallery/pairs.json', 'utf8'))
if (!rows.length || rows.some((row) => !/^\w+-\w+$/.test(row.id) || !row.url.startsWith('/?scene=')))
  throw Error('Regenerate the local gallery first.')
const requested = process.argv.slice(2)
const personal = ['today', 'dark', 'home', 'apps', 'event', 'newTodo', 'groceries', 'ask', 'settings']
const phone = [
  'welcome',
  'meet',
  'biscuit',
  'add',
  'carModel',
  'calendarWeek',
  'calendarMonth',
  'day',
  'newEvent',
  'todos',
  'chores',
  'lists',
  'contacts',
  'photos',
  'darkHome',
  'threeDays',
  'forecast',
  'collection',
  'eli',
  'honda',
]
const shared = [
  'today',
  'calendarWeek',
  'calendarMonth',
  'day',
  'chores',
  'groceries',
  'rest',
  'code',
  'night',
  'filter',
]
const queue = rows.filter(({ device, scene, id }) => {
  if (requested.length) return requested.includes('--all') || requested.includes(id)
  if (device === 'kitchen' || device === 'wall') return shared.includes(scene)
  return (
    (device === 'phone' && phone.includes(scene)) ||
    (device === 'phoneWide' &&
      ['groceries', 'editItem', 'carRenewal', 'welcome', 'newEvent'].includes(scene)) ||
    (['phone', 'tablet', 'wide', 'mac'].includes(device) && personal.includes(scene))
  )
})
for (const id of requested)
  if (id !== '--all' && !queue.some((row) => row.id === id)) throw Error('Unknown comparison ' + id)
queue.unshift(...entryViews(rows))
mkdirSync(out, { recursive: true })
async function audit(page) {
  return page.evaluate(async () => {
    const result = await window.axe.run(document, {
      runOnly: {
        type: 'tag',
        values: ['wcag2a', 'wcag2aa', 'wcag21aa', 'wcag21a', 'wcag22aa', 'best-practice'],
      },
      resultTypes: ['violations', 'incomplete'],
    })
    const violations = [],
      afterScroll = []
    for (const rule of result.violations) {
      const nodes = []
      for (const { target, failureSummary } of rule.nodes) {
        // A sticky footer can cut through a fully sized control at the
        // scroll edge. Retest that exact node, including any overlap that
        // remains after centering it. Record all such cases separately.
        if (
          rule.id === 'target-size' &&
          target.length === 1 &&
          failureSummary.includes('partially obscured')
        ) {
          const node = document.querySelector(target[0])
          if (node) {
            node.scrollIntoView({ block: 'center', inline: 'nearest', behavior: 'instant' })
            await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))
            const retry = await window.axe.run(node, {
              runOnly: { type: 'rule', values: ['target-size'] },
            })
            if (retry.passes.some((r) => r.id === rule.id) && !retry.violations.length) {
              afterScroll.push(target)
              continue
            }
          }
        }
        nodes.push({ target, notes: failureSummary })
      }
      if (nodes.length) violations.push({ id: rule.id, impact: rule.impact, help: rule.help, nodes })
    }
    return {
      violations,
      afterScroll,
      manual: result.incomplete.map(({ id, nodes }) => ({ id, targets: nodes.map((n) => n.target) })),
    }
  })
}
const server = spawn(process.execPath, ['scripts/serve.mjs'], { env: { ...process.env, PORT: '0' } })
server.stderr.pipe(process.stderr)
let browser
try {
  const host =
    'http://127.0.0.1:' + (await once(server.stdout, 'data'))[0].toString().trim().split(' ').pop()
  browser = await chromium.launch()
  const results = []
  async function run() {
    while (queue.length) {
      const row = queue.shift()
      const id = row.id
      try {
        const report = await withScene(browser, host, row, true, audit, axes)
        results.push({ id, ...report })
        console.log(id, report.violations.map((v) => v.id + '-' + v.nodes.length).join(' '))
      } catch (e) {
        results.push({ id, error: e.message })
        console.error(e.message)
      }
    }
  }
  await runWorkers(run, 3)
  const failed = results.filter((row) => row.error || row.violations.length)
  const manual = [...new Set(results.flatMap((row) => row.manual?.map((rule) => rule.id) || []))]
  const file = out + '/report.json'
  writeFileSync(file, JSON.stringify(results, null, 2))
  console.log(
    results.length,
    'pages checked,',
    failed.length,
    'failed,',
    results.flatMap((r) => r.afterScroll || []).length,
    'targets passed after scrolling',
  )
  console.log('Review incomplete checks manually in', file, manual.join(', '))
  if (failed.length) throw Error('Check the violations and errors in ' + file)
} finally {
  await browser?.close()
  server.kill()
}
