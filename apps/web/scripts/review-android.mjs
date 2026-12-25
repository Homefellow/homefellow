// Local comparisons at the Android emulator's logical dimensions. The normal
// gallery targets Apple layouts, including for its shared-screen controls.
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { readFile, mkdir, rm, writeFile } from 'node:fs/promises'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { chromium, devices, webkit } from '@playwright/test'
import sharp from 'sharp'
import { cases, position } from '../review/android-cases.mjs'
import { runWorkers, withScene } from '../review/capture.mjs'
import { fingerprint, sha } from './review-state.mjs'
import { nativeBaseline as release } from './native-baseline.mjs'

const folder = resolve(process.env.HF_ANDROID_REFERENCES || '.build/android/references')
const out = '.build/review-android'

const source = 'a78ecefa325edc129035fb8c267596a23546e40d'
assert.equal(release(), source, 'Check the current native release before comparing these screenshots')
const stamp = () =>
  fingerprint(
    'dist',
    'review',
    'scripts/native-baseline.mjs',
    'scripts/review-android.mjs',
    'scripts/serve.mjs',
  )
const manifest = out + '/manifest.json'
const indexPath = out + '/index.html'
assert.ok(
  process.argv.length === 2 || (process.argv.length === 3 && process.argv[2] === '--check'),
  'Usage: npm run review:android [-- --check]',
)
const native = async (row) => {
  const bytes = await readFile(resolve(folder, row.id + '.png'))
  assert.equal(sha(bytes), row.digest, 'Unreviewed image: ' + row.id)
  const info = await sharp(bytes).metadata()
  assert.equal(info.format, 'png')
  assert.equal(info.width, row.width * row.scale)
  assert.equal(info.height, row.height * row.scale)
  return bytes
}
for (const row of cases) await native(row)
console.log(cases.length, 'native originals verified')

async function verify(input) {
  const record = JSON.parse(await readFile(manifest))
  assert.equal(record.source, source)
  assert.equal(
    record.input,
    input,
    'The browser or comparison tools changed. Run npm run review:android.',
  )
  assert.equal(record.index, sha(await readFile(indexPath)), 'Comparison index changed')
  assert.deepEqual(
    record.cases.map(({ comparison, ...row }) => row),
    cases,
  )
  for (const { id, comparison } of record.cases) {
    assert.equal(sha(await readFile(out + '/' + id + '.png')), comparison, 'Changed comparison: ' + id)
  }
  for (const engine of [chromium, webkit]) {
    const viewer = await engine.launch()
    try {
      const page = await viewer.newPage()
      const problems = []
      page.on('pageerror', (e) => problems.push(e.message))
      await page.route(/^https?:/, (route) => {
        problems.push('Unexpected origin')
        return route.abort()
      })
      await page.goto(pathToFileURL(resolve(indexPath)).href)
      const result = await page.locator('section').evaluateAll(async (sections) => {
        const rows = []
        for (const section of sections) {
          const image = section.querySelector('img')
          image.loading = 'eager'
          await image.decode()
          rows.push([image.getAttribute('src'), image.naturalWidth, image.naturalHeight])
        }
        return rows
      })
      assert.deepEqual(
        result,
        cases.map((r) => [r.id + '.png', 2 * r.width + 6, r.height]),
      )
      for (const device of new Set(cases.map((r) => r.device))) {
        await page.getByRole('link', { name: device, exact: true }).click()
        assert.equal(new URL(page.url()).hash, '#' + device)
        assert.ok(await page.locator('section#' + device).isVisible())
      }
      assert.deepEqual(problems, [])
      console.log(engine.name(), result.length, 'pairs decoded and six device links checked')
    } finally {
      await viewer.close()
    }
  }
  assert.equal(release(), source)
  assert.equal(await stamp(), input)
}

const input = await stamp()
if (process.argv[2] === '--check') {
  await verify(input)
  process.exit(0)
}
await mkdir(out, { recursive: true })
// An interrupted capture must not leave an old success record behind.
await rm(manifest, { force: true })
const comparisons = new Map()

const server = spawn(process.execPath, ['scripts/serve.mjs'], {
  env: { ...process.env, PORT: '0', HF_ASK_GGUF: '', HF_ASK_COMPACT: '', BUILD_DIR: 'dist' },
  stdio: ['ignore', 'pipe', 'inherit'],
})
try {
  const port = Number((await once(server.stdout, 'data'))[0].toString().trim().split(' ').at(-1))
  assert(Number.isInteger(port) && port > 0)
  const host = 'http://127.0.0.1:' + port
  const browser = await chromium.launch()
  const android = {
    newPage: (options) =>
      browser.newPage({
        ...options,
        hasTouch: true,
        isMobile: true,
        userAgent: devices['Pixel 7'].userAgent,
      }),
  }
  let index = 0
  const failures = []
  try {
    await runWorkers(async () => {
      while (index < cases.length) {
        const row = cases[index++]
        const { width, height, id } = row
        try {
          const rendered = await withScene(android, host, row, true, (p) => position(p, row))
          const size = await sharp(rendered).metadata()
          assert.equal(size.width, width)
          assert.equal(size.height, height)
          const input = await sharp(await native(row))
            .resize(width, height)
            .png()
            .toBuffer()
          const both = await sharp({
            create: { width: width * 2 + 6, height, channels: 3, background: '#384359' },
          })
            .composite([
              { input, top: 0, left: 0 },
              { input: rendered, top: 0, left: width + 6 },
            ])
            .png()
            .toBuffer()
          await writeFile(out + '/' + id + '.png', both)
          comparisons.set(id, sha(both))
          console.log('PASS', id)
        } catch (e) {
          failures.push(id)
          console.error('FAIL', id, e.message)
        }
      }
    }, 3)
  } finally {
    await browser.close()
  }
  assert.deepEqual(failures, [])
} finally {
  server.kill()
}
assert.equal(release(), source)
const header =
  '<!doctype html><html lang="en"><meta charset="utf-8"><title>Homefellow on Android</title>' +
  '<style>body{margin:0;background:#efede6;color:#182447;font:16px system-ui}header{padding:16px;position:sticky;top:0;background:#fff}h1,h2{font-size:18px;margin:0 0 6px}section{text-align:center;margin:2em auto;scroll-margin-top:7em}a{color:inherit;margin-left:1em}img{width:100%;height:auto;vertical-align:top;box-shadow:0 3px 12px #12234218}</style>' +
  '<header><h1>Homefellow · Android 16 on the left, Chromium on the right</h1>Native build ' +
  source.slice(0, 8) +
  ' · Compare scale, controls and content. See review/ANDROID.md for fixture differences.' +
  [...new Set(cases.map((r) => r.device))]
    .map((device) => '<a href="#' + device + '">' + device + '</a>')
    .join('') +
  '</header><main>'
let last = ''
const sections = cases.map(({ id, width, height, device }) => {
  const link = last === device ? '' : ' id="' + device + '"'
  last = device
  return (
    '<section' +
    link +
    '><h2>' +
    id +
    ' · ' +
    width +
    ' × ' +
    height +
    '</h2><img loading="lazy" src="' +
    id +
    '.png" alt="' +
    id +
    ' in the emulator and browser" style="max-width:' +
    (width * 2 + 6) +
    'px" width="' +
    (width * 2 + 6) +
    '" height="' +
    height +
    '"></section>'
  )
})
const html = header + sections.join('\n') + '</main></html>'
await writeFile(indexPath, html)
assert.equal(await stamp(), input, 'The web build changed while taking screenshots')
await writeFile(
  manifest,
  JSON.stringify(
    {
      source,
      input,
      index: sha(html),
      cases: cases.map((row) => ({ ...row, comparison: comparisons.get(row.id) })),
    },
    null,
    2,
  ) + '\n',
)
await verify(input)
console.log('Inspect', out + '/index.html')
