// A local acceptance run. Verify the real suite and the release's journey
// references independently of the screen inventory and gallery.
import assert from 'node:assert/strict'
import { spawn, execFileSync } from 'node:child_process'
import { once } from 'node:events'
import { existsSync, mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import {
  cases,
  checkCandidate,
  checkLedger,
  checkReference,
  latest,
  validateResult,
} from './parity-ledger.mjs'
import { fingerprint, sha } from './review-state.mjs'

const args = process.argv.slice(2)
const regression = args[0] === '--candidate'
const candidate = regression ? args.splice(0, 2)[1] : undefined
if (regression) {
  assert(candidate && /^[a-f0-9]{40}$/.test(candidate), 'Supply the complete client commit')
  console.log('Client regression only. No native parity verdict.', candidate)
}
const run = args.includes('--run')
const browser = run || args.includes('--browser')
const live = run || args.includes('--live')
const lint = args.includes('--lint')
assert(
  args.every((a) => ['--run', '--browser', '--live', '--lint', '--resume'].includes(a)) &&
    !(lint && (browser || live)) &&
    (!args.includes('--resume') || browser || live),
  'Usage: check:parity [--lint | (--run | --browser | --live) [--resume]]',
)
const verify = !(browser || live || lint)
const out = candidate ? '.build/regression/' + candidate : '.build/acceptance'
const engines = ['chromium', 'webkit']
const cli = resolve('node_modules/@playwright/test/cli.js')
const env = { ...process.env }
for (const key of Object.keys(env))
  if (/^(?:ASK_|VOICE_|HF_WEB_|HF_ASK_|PLAYWRIGHT_JSON_|PREVIEW$|BUILD_DIR$|GALLERY_DIR$)/.test(key))
    delete env[key]
const parse = (path) => JSON.parse(readFileSync(path, 'utf8'))
const save = (path, value) => {
  writeFileSync(path + '.tmp', JSON.stringify(value, null, 2) + '\n')
  renameSync(path + '.tmp', path)
}
const workers = Number(process.env.HF_PARITY_WORKERS || 4)
assert(Number.isInteger(workers) && workers >= 1 && workers <= 12, 'Choose 1–12 workers')
const shards = 16
const list = (flags = [], extra = {}) =>
  cases(
    JSON.parse(
      execFileSync(
        process.execPath,
        [cli, 'test', '--forbid-only', '--list', '--reporter=json', ...flags],
        { encoding: 'utf8', env: { ...env, ...extra }, maxBuffer: 16_000_000 },
      ),
    ),
  )
const all = list()
for (const test of all.values()) test.optional = test.file === 'ask-speed'
const ledger = checkLedger(all, undefined, candidate)
console.log(
  ledger.release,
  ledger.sections + ' app sections,',
  ledger.rows.size + ' journeys,',
  ledger.places + ' places,',
  ledger.limits.size + ' explained limits',
)
const source = () =>
  fingerprint(
    'src',
    'ui',
    'scripts',
    'tests',
    'review',
    'licenses',
    'playwright.config.ts',
    'PARITY.md',
    'package.json',
    'package-lock.json',
    'Cargo.toml',
    'Cargo.lock',
    '../../VERSION',
    '../../scripts/test.sh',
    '../../docs/app.md',
    '../../docs/architecture.md',
    '../../docs/product.md',
  )
const app = 'dist'
const full = '.build/local-acceptance'

const standard = []
for (const engine of engines)
  for (let n = 1; n <= shards; n++) {
    const flags = ['--project', engine, '--fully-parallel', '--shard=' + n + '/' + shards]
    standard.push({ key: engine + '-' + n, flags })
  }
const demos = []
function model(key, engine, file, fragment, settings, build = full) {
  const flags = [file + '\\.spec\\.ts$', '--project', engine]
  if (fragment) flags.push('--grep', fragment)
  demos.push({ key, flags, settings, build })
}
for (const engine of engines) {
  model(
    'metered-' + engine,
    engine,
    'ask-first',
    'One mobile transfer',
    {
      ASK_FIRST: '1',
      ASK_METERED: '1',
      ...(engine === 'webkit' ? { ASK_IPHONE: '1' } : {}),
    },
    app,
  )
  model('offline-' + engine, engine, 'offline-ask', '', { ASK_REAL: '1', ASK_OFFLINE: '1' })
  model('voice-' + engine, engine, 'local-speech', '', { VOICE_REAL: '1' })
  model('speech-' + engine, engine, 'local-model', '', {
    ASK_REAL: '1',
    VOICE_REAL: '1',
    ASK_CHECK_PREFIX: '1',
  })
  model('hub-' + engine, engine, 'hub-ask', 'Real hub', { ASK_HUB: '1' })
  model('computer-' + engine, engine, 'ask-computer', 'Real computer', { ASK_COMPUTER: '1' })
  model('measure-' + engine, engine, 'ask-measure', 'Real speed', { ASK_MEASURE: '1' })
  model('page-' + engine, engine, 'local-model', '', { ASK_REAL: '1', ASK_PAGE: '1' })
  model('lab-' + engine, engine, 'ask-speed', '', {
    ASK_LAB: '1',
    ASK_LAB_REAL: '1',
  })
}
model('visitor', 'chromium', 'ask-tour', 'custom follow-up', { ASK_TOUR_REAL: '1', VOICE_REAL: '1' })
model('iphone', 'webkit', 'ask-first', 'First question runs', { ASK_FIRST: '1', ASK_IPHONE: '1' }, app)
model('edited', 'chromium', 'ask-examples', 'Real Ask', { ASK_EXAMPLES: '1' })
model('saved', 'chromium', 'local-model', '', { ASK_REAL: '1', ASK_COMPAT: 'saved', ASK_RESUME: '1' })
model('mobile', 'webkit', 'local-model', '', {
  ASK_REAL: '1',
  ASK_COMPAT: '1',
  ASK_MOBILE: '1',
  ASK_CHECK_PREFIX: '1',
})
model('simd', 'chromium', 'local-model', '', { ASK_REAL: '1', ASK_COMPAT: 'simd' })
model('mac-stop', 'chromium', 'local-model', '', { ASK_REAL: '1', ASK_COMPAT: '1', ASK_MAC_STOP: '1' })

const localSettings = {
  HF_WEB_ASK_LAB: '1',
  HF_WEB_ASK_PREFIX: '1',
  HF_WEB_ASK_COMPACT_PREFIX: '1',
  HF_WEB_VOICE: '1',
}
const rootHash = await source()
function validInputs() {
  assert.equal(latest(), ledger.release, 'Release changed during this review')
  if (candidate) checkCandidate(readFileSync('PARITY.md', 'utf8'), candidate)
  return source().then((value) => assert.equal(value, rootHash, 'Source changed during this review'))
}
async function execute(command, argv, options = {}) {
  const child = spawn(command, argv, { env, stdio: 'inherit', ...options })
  const [code, signal] = await once(child, 'exit')
  assert.equal(code, 0, command + ' ' + argv.join(' ') + ' ended with ' + (signal || code))
}
const localEnv = {
  ...env,
  HF_ASK_GGUF: process.env.HF_ASK_GGUF,
  HF_ASK_COMPACT: process.env.HF_ASK_COMPACT,
}
if (live)
  assert(
    localEnv.HF_ASK_GGUF && localEnv.HF_ASK_COMPACT,
    'Use the two pinned local weights for live Ask. No automatic download.',
  )
if (browser) await execute('bash', ['scripts/test.sh', 'browser'], { cwd: '../..' })
if (live)
  await execute(process.execPath, ['scripts/build.mjs', '--local-acceptance'], {
    env: { ...env, ...localSettings },
  })
if (lint) {
  let count = 0
  for (const demo of demos) {
    const selected = list(demo.flags, demo.settings)
    assert(selected.size > 0, 'Missing live checks for ' + demo.key)
    count += selected.size
  }
  console.log(all.size, 'standard cases,', count, 'live cases listed. No results verified.')
} else {
  assert(existsSync(app + '/core.wasm'), 'Run the browser checks to build the client first.')
  if (verify) {
    assert(existsSync(out), 'No local results. Run --browser and --live for this target first.')
    assert(existsSync(full + '/core.wasm'), 'Missing live build. Run --live for this target first.')
  }
  const appHash = await fingerprint(app)
  const liveHash = live || verify ? await fingerprint(full) : undefined
  const wasi = sha(readFileSync('.build/core.wasm'))
  assert.equal(wasi, sha(readFileSync(app + '/core.wasm')), 'Build the app from the current WASI core')
  if (liveHash)
    assert.equal(
      wasi,
      sha(readFileSync(full + '/core.wasm')),
      'Rebuild the live app against the same WASI core',
    )
  const session = { release: ledger.release, candidate, source: rootHash, app: appHash }
  if (!verify) mkdirSync(out, { recursive: true })
  const readResults = (job, folder) => {
    const report = parse(folder + '/tests.json')
    const actual = cases(report)
    const expected = job.settings
      ? list(job.flags, job.settings)
      : new Map([...actual.keys()].map((k) => [k, all.get(k)]))
    assert(expected.size > 0, 'Empty browser check ' + job.key)
    for (const [key, row] of expected)
      assert(
        row && row.engine === job.flags[job.flags.indexOf('--project') + 1],
        'Unexpected browser case ' + key,
      )
    validateResult(report, expected)
    return actual
  }
  async function inspect(job, shouldRun) {
    const path = out + '/' + job.key
    const stamp = path + '/evidence.json'
    const base = {
      ...session,
      build: job.build,
      flags: job.flags,
      settings: job.settings,
      live: job.settings ? liveHash : undefined,
    }
    const summary = async () => ({
      ...JSON.parse(JSON.stringify(base)),
      digest: await fingerprint(path + '/tests.json'),
    })
    if (!shouldRun) {
      assert(existsSync(stamp), 'Missing evidence for ' + job.key)
      assert.deepEqual(parse(stamp), await summary(), 'Outdated browser evidence. Rerun ' + job.key)
    } else if (
      args.includes('--resume') &&
      existsSync(stamp) &&
      existsSync(path + '/tests.json') &&
      JSON.stringify(parse(stamp)) === JSON.stringify(await summary())
    ) {
      console.log('Rechecking', job.key)
    } else {
      console.log('Running', job.key)
      mkdirSync(path, { recursive: true })
      rmSync(stamp, { force: true })
      const target = resolve(path + '/tests.json')
      rmSync(target, { force: true })
      const server = spawn(process.execPath, ['scripts/serve.mjs'], {
        env: { ...(job.settings ? localEnv : env), PORT: '0', BUILD_DIR: resolve(job.build || app) },
      })
      server.stderr.pipe(process.stderr)
      try {
        const port = await Promise.race([
          once(server.stdout, 'data').then(
            ([line]) => /^Local preview on port (\d+)$/.exec(line.toString().trim())?.[1],
          ),
          once(server, 'exit').then(() => undefined),
        ])
        assert(port, 'Loopback server failed to start')
        const command = [
          'test',
          ...job.flags,
          '--forbid-only',
          '--workers=' + (job.settings ? 1 : workers),
          '--reporter=line,json',
          '--output=' + path + '/artifacts',
        ]
        if (job.settings) command.push('--trace', 'off')
        await execute(process.execPath, [cli, ...command], {
          env: {
            ...env,
            ...job.settings,
            PREVIEW: 'http://127.0.0.1:' + port,
            PLAYWRIGHT_JSON_OUTPUT_FILE: target,
          },
        })
      } finally {
        server.kill()
      }
      const verified = readResults(job, path)
      await validInputs()
      save(stamp, await summary())
      return verified
    }
    return readResults(job, path)
  }

  if (browser || verify) {
    const received = new Set()
    let passed = 0
    for (const job of standard) {
      const results = await inspect(job, browser)
      for (const [key, value] of results) {
        assert(!received.has(key), 'Duplicate browser proof ' + key)
        received.add(key)
        if (value.run.results[0].status === 'passed') passed++
      }
    }
    assert.deepEqual(received, new Set(all.keys()), 'Incomplete browser suite')
    console.log(
      passed,
      'standard tests passed,',
      received.size - passed,
      'optional lab cases reserved for the live checks',
    )
  }
  if (live || verify) {
    let passed = 0
    for (const job of demos) passed += (await inspect(job, live)).size
    console.log(passed, 'local model, speech and lab checks passed')
  }
  await validInputs()
  assert.equal(appHash, await fingerprint(app), 'Browser build changed during verification')
  if (liveHash) assert.equal(liveHash, await fingerprint(full), 'Live build changed during verification')
  if (!candidate) checkReference(readFileSync('PARITY.md', 'utf8'))
  if (verify || run)
    console.log(
      candidate
        ? 'Regression evidence matches client ' + candidate + ' and these browser builds.'
        : 'Journey evidence matches this release and these browser builds.',
    )
  else console.log('Verify the same target without suite flags after running both suites.')
}
