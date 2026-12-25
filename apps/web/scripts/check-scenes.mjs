// Check saved gallery links independently from the guided journeys.
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { chromium, webkit } from '@playwright/test'
import sharp from 'sharp'
import { prepareZXingModule, readBarcodes } from 'zxing-wasm/reader'
import { capture, runWorkers } from '../review/capture.mjs'

const args = process.argv.slice(2)
// The gallery stores Chromium images. On WebKit compare the result of each
// link with a second WebKit session that navigates to the same screen.
const useWebKit = args.includes('--webkit')
const journeys = useWebKit || args.includes('--journeys')
const targets = args.filter((arg) => !['--journeys', '--webkit'].includes(arg))
const out = useWebKit ? '.build/webkit-check' : journeys ? '.build/journey-check' : '.build/scene-check'
const catalog = JSON.parse(readFileSync('gallery/pairs.json', 'utf8'))
for (const id of targets) if (!catalog.some((r) => r.id === id)) throw Error('Unknown comparison ' + id)
const queue = targets.length ? catalog.filter((r) => targets.includes(r.id)) : catalog
if (!queue.length || queue.some((r) => !/^\w+-\w+\.png$/.test(r.web) || !r.url.startsWith('/?scene=')))
  throw Error('Regenerate the local gallery first.')
rmSync(out, { recursive: true, force: true })
mkdirSync(out, { recursive: true })
const decode = (input) => sharp(input).removeAlpha().raw().toBuffer({ resolveWithObject: true })
// Keep real, independent pairing codes in the gallery. Both screenshots
// must scan, in the same place, and belong to different local attempts.
if (queue.some((r) => r.scene === 'joinFrame'))
  prepareZXingModule({
    overrides: {
      wasmBinary: readFileSync(new URL(import.meta.resolve('zxing-wasm/reader/zxing_reader.wasm'))),
    },
  })
async function pairing(input) {
  const bytes = typeof input === 'string' ? readFileSync(input) : input
  const codes = await readBarcodes(bytes, { formats: ['QRCode'] })
  if (codes.length !== 1 || !/^HF-NEAR-DEMO-1:[a-f0-9]{32}$/.test(codes[0].text))
    throw Error('Expected one readable local pairing code')
  return codes[0]
}
async function codeBounds(image, original) {
  const [a, b] = await Promise.all([pairing(image), pairing(original)])
  if (a.text === b.text) throw Error('A fresh visit reused a pairing code')
  if (JSON.stringify(a.position) !== JSON.stringify(b.position))
    throw Error('The pairing code moved or changed size')
  return a.position
}
async function difference(image, original, scene) {
  const [a, b] = await Promise.all([decode(image), decode(original)])
  if (a.info.width !== b.info.width || a.info.height !== b.info.height) return 1
  const code = scene === 'joinFrame' && (await codeBounds(image, original))
  let changes = 0
  for (let i = 0; i < a.data.length; i += 3) {
    if (
      Math.abs(a.data[i] - b.data[i]) > 24 ||
      Math.abs(a.data[i + 1] - b.data[i + 1]) > 24 ||
      Math.abs(a.data[i + 2] - b.data[i + 2]) > 24
    ) {
      if (code) {
        const x = (i / 3) % a.info.width
        const y = Math.floor(i / 3 / a.info.width)
        // Only the black/white modules change. Compare even the quiet zone.
        if (
          x >= code.topLeft.x &&
          x < code.bottomRight.x &&
          y >= code.topLeft.y &&
          y < code.bottomRight.y &&
          Math.abs(a.data[i] - b.data[i]) === 255 &&
          Math.abs(a.data[i + 1] - b.data[i + 1]) === 255 &&
          Math.abs(a.data[i + 2] - b.data[i + 2]) === 255
        )
          continue
      }
      changes++
    }
  }
  return changes / (a.info.width * a.info.height)
}

const server = spawn(process.execPath, ['scripts/serve.mjs'], { env: { ...process.env, PORT: '0' } })
server.stderr.pipe(process.stderr)
let browser
try {
  const host =
    'http://127.0.0.1:' + (await once(server.stdout, 'data'))[0].toString().trim().split(' ').pop()
  browser = await (useWebKit ? webkit : chromium).launch()
  const results = []
  async function check() {
    while (queue.length) {
      const row = queue.shift()
      try {
        const image = await capture(browser, host, row, true)
        const reference = journeys ? await capture(browser, host, row) : 'gallery/' + row.web
        const ratio = await difference(image, reference, row.scene)
        if (ratio >= 0.01) {
          writeFileSync(out + '/' + row.web, image)
          if (journeys) writeFileSync(out + '/walk-' + row.web, reference)
        }
        results.push({ scene: row.id, ratio, via: row.via })
        console.log(row.id, (100 * ratio).toFixed(3) + '%')
      } catch (e) {
        results.push({ scene: row.id, error: e.message })
        console.error(e.message)
      }
    }
  }
  await runWorkers(check, useWebKit ? 2 : 4)
  const flagged = results.filter((row) => row.error || row.ratio >= 0.01)
  writeFileSync(out + '/report.json', JSON.stringify(results, null, 2))
  console.log(
    results.length,
    'direct links checked,',
    results.filter((r) => r.via).length,
    'from an earlier screen,',
    flagged.length,
    'flagged for review',
  )
  if (flagged.length) throw Error('Inspect ' + out + '/report.json and the flagged images')
} finally {
  await browser?.close()
  server.kill()
}
