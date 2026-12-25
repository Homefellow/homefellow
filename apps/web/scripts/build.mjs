import { bundle } from './ui-imports.mjs'
import { offline } from './offline.mjs'
import { copyFileSync, cpSync, mkdirSync, existsSync, renameSync, rmSync } from 'node:fs'
import { gzipSync, gunzipSync } from 'node:zlib'
import { createHash } from 'node:crypto'
import { writeFileSync, readFileSync } from 'node:fs'
// Optional speech and model test assets never replace the running demo.
const localAcceptance = process.argv.includes('--local-acceptance')
const out = localAcceptance ? '.build/local-acceptance' : '.build/ui'
rmSync(out, { recursive: true, force: true })
mkdirSync(out, { recursive: true })

await bundle({
  entryPoints: ['ui/main.tsx', 'ui/prepare.ts', 'ui/catchUp.ts'],
  outdir: out,
  bundle: true,
  minify: true,
  format: 'esm',
  target: 'es2022',
  define: {
    'process.env.NODE_ENV': '"production"',
    HF_VERSION: JSON.stringify(readFileSync('../../VERSION', 'utf8').trim()),
  },
  external: ['/art/*'],
  legalComments: 'linked',
})
const runtime = 'node_modules/@wllama/wllama'
const compat = runtime + '-compat'
const release = JSON.parse(readFileSync('ui/ask/release.json', 'utf8'))
for (const dir of [runtime, compat]) {
  const { version } = JSON.parse(readFileSync(dir + '/package.json', 'utf8'))
  if ('@wllama/wllama@' + version !== release.runtime)
    throw Error('The main and compatibility engines must match the pinned Ask release.')
}
mkdirSync(out + '/ask', { recursive: true })
function cache(source, target, release) {
  const prefix = JSON.parse(readFileSync(source + 'manifest.json', 'utf8'))
  const bytes = readFileSync(source + 'tools.bin')
  if (
    prefix.runtime !== release.runtime ||
    prefix.model !== release.sha256 ||
    !Number.isInteger(prefix.tokens) ||
    prefix.tokens < 1 ||
    prefix.tokens >= 6144 ||
    !/^[0-9a-f]{64}$/.test(prefix.tools) ||
    bytes.length !== prefix.bytes ||
    createHash('sha256').update(bytes).digest('hex') !== prefix.sha256
  )
    throw Error('Run node scripts/prepare-ask.mjs to rebuild the Ask tool cache.')
  writeFileSync(out + '/ask/' + target, bytes)
  return prefix
}
const compact = JSON.parse(readFileSync('ui/ask/compact.json', 'utf8'))
if (compact.runtime !== release.runtime) throw Error('Ask runtimes must match')
const prefix =
  process.env.HF_WEB_ASK_PREFIX === '1' ? cache('.build/ask-tools/', 'tools.bin', release) : null
const smallPrefix =
  process.env.HF_WEB_ASK_COMPACT_PREFIX === '1'
    ? cache('.build/ask-compact/', 'compact.bin', compact)
    : null
await bundle({
  entryPoints: ['ui/ask/model.js', 'ui/ask/digest.js'],
  outdir: out + '/ask',
  bundle: true,
  minify: true,
  format: 'esm',
  target: 'es2022',
  external: ['./runtime.js'],
  define: {
    __ASK_COMPACT_PREFIX__: JSON.stringify(smallPrefix),
    __ASK_TOOL_PREFIX__: JSON.stringify(prefix),
  },
  legalComments: 'linked',
})
// Each URL has its own module-local session and storage keys.
copyFileSync(out + '/ask/model.js', out + '/ask/compact.js')
mkdirSync(out + '/agent')
for (const file of ['oi-kit.js', 'oi-kit_bg.wasm']) {
  copyFileSync('.build/agent/' + file, out + '/agent/' + file)
}
copyFileSync(runtime + '/esm/index.min.js', out + '/ask/runtime.js')
copyFileSync(runtime + '/esm/wasm/wllama.wasm', out + '/ask/runtime.wasm')
copyFileSync(compat + '/wasm/wllama.wasm', out + '/ask/compat.wasm')
copyFileSync(runtime + '/LICENCE', out + '/ask/runtime-license.txt')
copyFileSync('../../LICENSE-APACHE', out + '/ask/model-license.txt')
copyFileSync('../../LICENSE-MIT', out + '/homefellow-license.txt')
copyFileSync('licenses/english-package.txt', out + '/english-package.txt')
copyFileSync('node_modules/@noble/hashes/LICENSE', out + '/ask/hash-license.txt')
if (process.env.HF_WEB_ASK_LAB === '1') {
  await bundle({
    entryPoints: ['ui/ask/lab.js'],
    bundle: true,
    format: 'esm',
    target: 'es2022',
    minify: true,
    external: ['./model.js'],
    outdir: out + '/ask',
  })
  for (const file of ['lab.html', 'lab.css']) copyFileSync('ui/ask/' + file, out + '/ask/' + file)
}
const voice = out + '/voice'
mkdirSync(voice)
if (process.env.HF_WEB_VOICE === '1') {
  copyFileSync(out + '/ask/digest.js', voice + '/digest.js')
  copyFileSync('node_modules/@noble/hashes/LICENSE', voice + '/hash-license.txt')
  const source = '.build/voice/'
  const manifest = JSON.parse(readFileSync(source + 'available.json', 'utf8'))
  if (
    manifest.runtime !==
    JSON.parse(readFileSync('node_modules/onnxruntime-web/package.json', 'utf8')).version
  )
    throw Error('After updating ONNX Runtime, run npm run prepare:voice')
  for (const id of ['listen', 'speak']) {
    const pack = manifest.packs.find((p) => p.kind === id)
    const bin = readFileSync(source + id + '.bin')
    if (
      !pack ||
      pack.bytes !== bin.length ||
      createHash('sha256').update(bin).digest('hex') !== pack.sha256
    )
      throw Error('Invalid speech pack. Run npm run prepare:voice')
    writeFileSync(voice + '/' + id + '.bin', bin)
    copyFileSync(source + id + '-license.txt', voice + '/' + id + '-license.txt')
  }
  for (const name of ['available.json', 'ort-notices.txt'])
    copyFileSync(source + name, voice + '/' + name)
  for (const name of ['onnxruntime-web.txt', 'flite.txt'])
    copyFileSync('licenses/' + name, voice + '/' + name)
  const { activationPatterns } = await import('./voice-patterns.mjs')
  const patterns = await activationPatterns(
    source,
    manifest.packs.find((p) => p.kind === 'listen'),
  )
  await bundle({
    entryPoints: ['ui/voice/worker.ts', 'ui/voice/capture.js'],
    define: { HF_ACTIVATION: JSON.stringify(patterns) },
    outdir: voice,
    bundle: true,
    minify: true,
    format: 'esm',
    target: 'es2022',
    legalComments: 'linked',
  })
  writeFileSync(voice + '/worker.js.gz', gzipSync(readFileSync(voice + '/worker.js')))
} else writeFileSync(voice + '/available.json', '{"packs":[]}')
copyFileSync('node_modules/fflate/LICENSE', out + '/ZIP-LICENSE.txt')
copyFileSync('node_modules/react/LICENSE', out + '/react-license.txt')
copyFileSync('node_modules/lucide-react/LICENSE', out + '/lucide-license.txt')
// Scans run in a short-lived worker. The web client requests these
// assets only for a scan or when saving the app for offline use.
const reader = out + '/reader/'
mkdirSync(reader)
await bundle({
  entryPoints: ['ui/reader/worker.ts'],
  outfile: reader + 'worker.js',
  bundle: true,
  minify: true,
  target: 'es2022',
})
const codes = 'node_modules/zxing-wasm/'
const text = 'node_modules/tesseract.js-core/'
copyFileSync(codes + 'dist/iife/reader/index.js', reader + 'code.js')
copyFileSync(codes + 'dist/reader/zxing_reader.wasm', reader + 'code.wasm')
copyFileSync(codes + 'LICENSE', reader + 'code-license.txt')
copyFileSync(text + 'LICENSE', reader + 'text-license.txt')
for (const ext of ['js', 'wasm']) {
  copyFileSync(text + 'tesseract-core-lstm.' + ext, reader + 'text.' + ext)
}
const english = readFileSync('node_modules/@tesseract.js-data/eng/4.0.0_best_int/eng.traineddata.gz')
writeFileSync(reader + 'eng.traineddata', gunzipSync(english))
writeFileSync(reader + 'eng.traineddata.gz', english)
copyFileSync('ui/index.html', out + '/index.html')
copyFileSync('.build/core.wasm', out + '/core.wasm')
copyFileSync('node_modules/@bjorn3/browser_wasi_shim/LICENSE-MIT', out + '/WASI-LICENSE.txt')
for (const dir of ['paintings', 'faces', 'fonts'])
  cpSync('../../assets/' + dir, out + '/art/' + dir, { recursive: true })
cpSync('ui/album', out + '/art/album', { recursive: true })
cpSync('ui/riveras', out + '/art/riveras', { recursive: true })
mkdirSync(out + '/local-reminders')
copyFileSync('ui/notification-click.js', out + '/local-reminders/click.js')
copyFileSync('../../assets/brand/crane-icon-light.svg', out + '/icon.svg')
copyFileSync('../../assets/brand/crane-mark.svg', out + '/crane.svg')
for (const name of [
  'core.wasm',
  'prepare.js',
  'catchUp.js',
  'main.css',
  'main.js',
  'ask/model.js',
  'ask/compact.js',
  'agent/oi-kit.js',
  'agent/oi-kit_bg.wasm',
  'ask/runtime.js',
  'ask/runtime.wasm',
  'ask/compat.wasm',
  'reader/text.wasm',
  'reader/code.wasm',
  'reader/text.js',
  'reader/code.js',
])
  writeFileSync(out + '/' + name + '.gz', gzipSync(readFileSync(out + '/' + name)))
await offline(out)
if (!localAcceptance) {
  rmSync('.build/last', { recursive: true, force: true })
  if (existsSync('dist')) renameSync('dist', '.build/last')
  renameSync(out, 'dist')
}
