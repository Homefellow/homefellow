// Playwright accepts a test list even if some of its titles no longer exist.
// Check the exact result set as well as the runner's exit status.
import assert from 'node:assert/strict'
import { execFileSync, spawn, spawnSync } from 'node:child_process'
import { once } from 'node:events'
import {
  constants,
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs'
import { resolve } from 'node:path'
import { cases, validateResult } from './parity-ledger.mjs'
import { verify, compare } from './client-state.mjs'

const [suite = 'smoke', ...extra] = process.argv.slice(2)
const part = /^[1-6]$/.test(suite)
const files = suite === 'files'
assert(
  files
    ? extra.length && extra.every((name) => /^[a-z0-9-]+\.spec\.ts$/.test(name))
    : (part || ['plan', 'smoke', 'entry', 'visit'].includes(suite)) && !extra.length,
  'Choose plan, smoke, entry, visit, files followed by spec names or a shard number from 1 to 6',
)
const receipt = '.build/receipts/' + suite + '.json'
rmSync(receipt, { force: true })
const build = await verify()
const cli = 'node_modules/@playwright/test/cli.js'
const selection = 'tests/client-' + suite + '.txt'
const flags = files
  ? extra.map((file) => '/tests/' + file.replaceAll('.', '\\.') + '$')
  : part
    ? ['--shard=' + suite + '/6']
    : ['--test-list', selection]
const env = { ...process.env }
const observation = env.HF_VERIFY_PLAYWRIGHT
delete env.HF_VERIFY_PLAYWRIGHT
for (const key of Object.keys(env))
  if (/^(?:ASK_|VOICE_|HF_WEB_|HF_ASK_|PLAYWRIGHT_JSON_|PREVIEW$|BUILD_DIR$|GALLERY_DIR$)/.test(key))
    delete env[key]

function named(path = selection) {
  const expected = new Map()
  for (const line of readFileSync(path, 'utf8').trim().split(/\r?\n/)) {
    const [file, ...titles] = line.split(' › ')
    assert(file.endsWith('.spec.ts') && titles.length, 'Malformed test selection ' + line)
    for (const engine of ['chromium', 'webkit']) {
      const key = [engine, file.slice(0, -'.spec.ts'.length), titles.join(' / ')].join(' | ')
      assert(!expected.has(key), 'Duplicate selection ' + key)
      expected.set(key, {})
    }
  }
  return expected
}

function list(args) {
  const json = execFileSync(
    process.execPath,
    [cli, 'test', '--forbid-only', '--list', '--reporter=json', ...args],
    { env, encoding: 'utf8', maxBuffer: 16000000 },
  )
  const report = JSON.parse(json)
  assert.deepEqual(report.errors, [])
  const results = cases(report)
  for (const test of results.values()) test.optional = test.file === 'ask-speed'
  assert(results.size, 'Empty browser test plan')
  return results
}

async function save(details) {
  compare(build, await verify())
  mkdirSync('.build/receipts', { recursive: true })
  writeFileSync(receipt, JSON.stringify({ ...build, suite, ...details }, null, 2) + '\n')
}

if (suite === 'plan') {
  // Derive the entire inventory independently of each shard. Listing tests
  // cannot earn an execution result.
  const all = list([])
  await save({ inventory: [...all.keys()].sort() })
  console.log('Listed', all.size, 'browser cases. No tests executed.')
  process.exit(0)
}

const expected = part || files ? list(flags) : named()
if (files) {
  const planned = new Set(
    [...expected.values()].map(({ engine, file }) => engine + '/' + file + '.spec.ts'),
  )
  const requested = extra.flatMap((file) => ['chromium/' + file, 'webkit/' + file])
  assert.deepEqual(planned, new Set(requested), 'Missing or unexpected browser spec or project')
  // A full spec replaces the corresponding focused run. Require its
  // named journey even if other tests remain in the same file.
  for (const [file, shortcut] of Object.entries({
    'entry.spec.ts': 'entry',
    'service.spec.ts': 'visit',
  })) {
    if (extra.includes(file))
      for (const key of named('tests/client-' + shortcut + '.txt').keys())
        assert(expected.has(key), 'Missing focused browser case ' + key)
  }
}
assert(expected.size, 'Empty browser test selection')
mkdirSync('.build', { recursive: true })
// The two long smoke journeys contend in WebKit.
const hosted = process.env.GITHUB_ACTIONS === 'true'
const serial = hosted && suite === 'smoke'
let workers = serial ? 1 : 2
if (hosted && part) {
  // WebKit-only shards hit page load timeouts with four workers. Check
  // the listed projects because adding tests can move shard boundaries.
  const webkitOnly = [...expected.values()].every((test) => test.engine === 'webkit')
  workers = webkitOnly ? 3 : 4
}
const dir = mkdtempSync(resolve('.build/smoke-'))
const report = dir + '/tests.json'
const server = spawn(process.execPath, ['scripts/serve.mjs'], { env: { ...env, PORT: '0' } })
server.stderr.pipe(process.stderr)
try {
  const port = await Promise.race([
    once(server.stdout, 'data').then(
      ([line]) => /^Local preview on port (\d+)$/.exec(line.toString().trim())?.[1],
    ),
    once(server, 'exit').then(() => undefined),
  ])
  assert(port, 'Loopback server failed to start')
  const runner = spawn(
    process.execPath,
    [
      cli,
      'test',
      ...flags,
      '--forbid-only',
      ...(hosted ? ['--trace=off'] : []),
      '--workers=' + workers,
      '--global-timeout=' + (part ? 1800000 : serial ? 720000 : 360000),
      '--reporter=line,json',
      '--output=' + dir + '/artifacts',
    ],
    {
      stdio: 'inherit',
      env: { ...env, PREVIEW: 'http://127.0.0.1:' + port, PLAYWRIGHT_JSON_OUTPUT_FILE: report },
    },
  )
  const [code, signal] = await once(runner, 'exit')
  // The parent owns a private temporary directory and checks that the
  // source is still current before recording a case. Never replace a file.
  if (
    !hosted &&
    observation &&
    (files || suite === 'entry' || suite === 'visit') &&
    existsSync(report)
  ) {
    try {
      copyFileSync(report, observation, constants.COPYFILE_EXCL)
    } catch {
      console.warn('Could not share this report with the local verifier.')
    }
  }
  if (code !== 0 && !hosted && (files || suite === 'entry' || suite === 'visit')) {
    // Diagnose this attempt only. Keep the original failure even if a
    // browser crash left no usable report.
    spawnSync(
      'python3',
      ['-IB', '../../tools/verification/learning/learn.py', 'inspect', report, '--replay'],
      {
        stdio: 'inherit',
      },
    )
  }
  assert.equal(code, 0, 'Browser smoke failed. See ' + dir + (signal ? ' (' + signal + ')' : ''))
  const result = JSON.parse(readFileSync(report, 'utf8'))
  assert.deepEqual(result.config.shard, part ? { current: Number(suite), total: 6 } : null)
  validateResult(result, expected)
  const tests = [...cases(result)].map(([name, { run }]) => [name, run.results[0].status])
  assert(
    tests.some(([, status]) => status === 'passed'),
    'No completed browser tests',
  )
  await save({ tests, shard: result.config.shard, duration: result.stats.duration })
  console.log('Verified', expected.size, 'browser journeys for', build.app, 'in', report)
} finally {
  server.kill()
}
