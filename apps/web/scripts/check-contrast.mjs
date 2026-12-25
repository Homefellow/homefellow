// Read visible text in the fixed fictional gallery, sampling rendered
// backgrounds under actual glyphs, including artwork, gradients and glass.
import { entryViews, withScene } from '../review/capture.mjs'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { chromium } from '@playwright/test'
import { readFileSync, writeFileSync } from 'node:fs'
import sharp from 'sharp'
const items = JSON.parse(readFileSync('gallery/pairs.json', 'utf8'))
if (!items.length || items.some((row) => !/^\w+-\w+$/.test(row.id) || !row.url.startsWith('/?scene=')))
  throw Error('Regenerate the local gallery first.')
const endOfSheet = process.argv.includes('--sheet-end')
const requested = process.argv.slice(2).filter((arg) => arg !== '--sheet-end')
const select = requested.length
  ? requested
  : [
      'phone-today',
      'phone-dark',
      'tablet-today',
      'wide-home',
      'mac-calendarWeek',
      'laptop-calendarMonth',
      'kitchen-eventOwn',
      'wall-eventBusy',
      'kitchen-dimmed',
      'wall-dimmed',
    ]
const manual = select.includes('--incomplete')
const ids = manual
  ? JSON.parse(readFileSync('.build/accessibility/report.json', 'utf8'))
      .filter((r) => r.manual?.some((a) => a.id === 'color-contrast'))
      .map((r) => r.id)
  : select
const queue = [...entryViews(items), ...items].filter(
  (row) => ids.includes('--all') || ids.includes(row.id),
)
if (!queue.length) throw Error('Choose at least one comparison')
if (!ids.includes('--all') && queue.length !== new Set(ids).size)
  throw Error('Unknown comparison. Use an ID from gallery/pairs.json.')
async function inspect(page) {
  if (endOfSheet) {
    const sheet = page.locator('.sheetBody:visible').last()
    if (!(await sheet.count())) throw Error('Choose a view containing a sheet.')
    await sheet.evaluate((el) => el.scrollTo({ top: el.scrollHeight, behavior: 'instant' }))
  }
  // Include the CSS opacity of each enclosing element and the dimming
  // applied to Family Screen. This is an estimate for manual inspection.
  const rects = await page.evaluate(() => {
    const root = document.body
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
    const range = document.createRange()
    const result = []
    const pen = document.createElement('canvas').getContext('2d', { willReadFrequently: true })
    const colors = new Map()
    while (walker.nextNode()) {
      const node = walker.currentNode
      const el = node.parentElement
      if (
        !node.textContent.trim() ||
        !el ||
        // A visible date, count or caption may have its own spoken
        // equivalent. Check the actual ink even in that case.
        el.closest('head,style,script,.srOnly,[hidden],[inert],:disabled,.devTab')
      )
        continue
      const style = getComputedStyle(el)
      if (style.visibility !== 'visible' || parseFloat(style.fontSize) < 8) continue
      let opacity = 1,
        brightness = 1
      let left = 0,
        top = 0,
        right = innerWidth,
        bottom = innerHeight
      for (let e = el; e; e = e.parentElement) {
        const css = getComputedStyle(e)
        // Hit testing alone also finds the overlay that contains an
        // offscreen row. Restrict this run to its own scrollable view
        // before identifying the glyphs, including partial lines.
        if (css.overflowX !== 'visible' || css.overflowY !== 'visible') {
          const box = e.getBoundingClientRect()
          if (css.overflowX !== 'visible') {
            left = Math.max(left, box.left)
            right = Math.min(right, box.right)
          }
          if (css.overflowY !== 'visible') {
            top = Math.max(top, box.top)
            bottom = Math.min(bottom, box.bottom)
          }
        }
        opacity *= Number(css.opacity)
        const f = /brightness\(([\d.]+)\)/.exec(css.filter)
        if (f) brightness *= Number(f[1])
      }
      const value = style.webkitTextFillColor || style.color
      if (!colors.has(value)) {
        pen.clearRect(0, 0, 1, 1)
        pen.fillStyle = value
        pen.fillRect(0, 0, 1, 1)
        colors.set(value, [...pen.getImageData(0, 0, 1, 1).data])
      }
      const [r, g, b, a] = colors.get(value)
      const alpha = (opacity * a) / 255
      if (alpha < 0.02) continue
      const font = parseFloat(style.fontSize)
      const large = font >= 24 || (Number(style.fontWeight) >= 700 && font >= 18.66)
      range.selectNodeContents(node)
      for (const line of range.getClientRects()) {
        const x = Math.max(Math.floor(left), Math.floor(line.x)),
          y = Math.max(Math.floor(top), Math.floor(line.y))
        const x2 = Math.min(Math.ceil(right), Math.ceil(line.right)),
          y2 = Math.min(Math.ceil(bottom), Math.ceil(line.bottom))
        if (x2 - x < 3 || y2 - y < 4) continue
        const at = document.elementFromPoint((x + x2) / 2, (y + y2) / 2)
        if (!at || (!el.contains(at) && !at.contains(el))) continue
        result.push({
          x,
          y,
          x2,
          y2,
          alpha,
          ink: [r * brightness, g * brightness, b * brightness],
          font,
          limit: large ? 3 : 4.5,
          tag: el.tagName.toLowerCase(),
          cls: el.className || el.parentElement?.className || '',
          text: node.textContent.trim().slice(0, 50),
        })
      }
    }
    return result
  })
  // Changing text fill preserves layout, thin borders, artwork, and
  // translucent materials. White versus black identifies likely glyph pixels.
  const masks = []
  for (const fill of ['transparent', 'white', 'black']) {
    const style = await page.addStyleTag({
      content:
        '*{-webkit-text-fill-color:' +
        fill +
        '!important; transition:none!important;animation:none!important} .devTab{visibility:hidden}',
    })
    masks.push(
      await sharp(await page.screenshot({ animations: 'disabled' }))
        .removeAlpha()
        .raw()
        .toBuffer(),
    )
    await style.evaluate((el) => el.remove())
  }
  const w = page.viewportSize().width
  const [bg, white, black] = masks
  const linear = (v) => (v <= 10.315 ? v / 3294.6 : Math.pow((v / 255 + 0.055) / 1.055, 2.4))
  const level = (r, g, b) => 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b) + 0.05
  let checked = 0
  const review = []
  for (const line of rects) {
    const { x, y, x2, y2, alpha: a, ink, limit } = line
    const ratios = []
    for (let i = x; i < x2; i++)
      for (let j = y; j < y2; j++) {
        const k = (j * w + i) * 3
        // Ignore borders, artwork and empty space inside each line box.
        if (white[k] - black[k] < 55) continue
        const r = bg[k],
          g = bg[k + 1],
          b = bg[k + 2],
          base = level(r, g, b)
        const text = level(ink[0] * a + (1 - a) * r, ink[1] * a + (1 - a) * g, ink[2] * a + (1 - a) * b)
        ratios.push(base < text ? text / base : base / text)
      }
    if (ratios.length < 4) continue
    checked++
    ratios.sort((a, b) => a - b)
    // A single edge pixel can belong to an adjacent run. Inspect the
    // lower two percent, with large text and body text kept distinct.
    const q = ratios[Math.floor(ratios.length * 0.02)]
    if (q < limit) review.push({ ...line, ratio: +q.toFixed(2), pixels: ratios.length })
  }
  return { checked, review }
}
const server = spawn(process.execPath, ['scripts/serve.mjs'], { env: { ...process.env, PORT: '0' } })
server.stderr.pipe(process.stderr)
const results = []
let browser
try {
  const host =
    'http://127.0.0.1:' + (await once(server.stdout, 'data'))[0].toString().trim().split(' ').pop()
  browser = await chromium.launch()
  async function run() {
    while (queue.length) {
      const row = queue.shift()
      const result = await withScene(browser, host, row, true, inspect)
      results.push({ id: row.id, ...result })
      console.log(
        row.id,
        result.checked,
        result.review.length,
        ...result.review.slice(0, 5).map((t) => t.text.slice(0, 20) + ' ' + t.ratio),
      )
    }
  }
  await Promise.all([run(), run()])
  results.sort((a, b) => a.id.localeCompare(b.id))
  writeFileSync('.build/contrast.json', JSON.stringify(results, null, 2))
  console.log(
    results.length,
    'views',
    results.reduce((a, r) => a + r.checked, 0),
    'visible text runs',
    results.reduce((a, r) => a + r.review.length, 0),
    'for review',
  )
} finally {
  await browser?.close()
  server.kill()
}
