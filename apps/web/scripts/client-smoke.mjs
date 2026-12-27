// Playwright accepts a test list even if some of its titles no longer exist.
// Check the exact result set as well as the runner's exit status.
import assert from 'node:assert/strict'
import { execFileSync, spawn } from 'node:child_process'
import { once } from 'node:events'
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { cases, validateResult } from './parity-ledger.mjs'
import { verify, compare } from './client-state.mjs'

const [suite = 'smoke', ...extra] = process.argv.slice(2)
const part = /^[1-6]$/.test(suite)
assert(
  (part || ['plan', 'smoke', 'entry', 'visit'].includes(suite)) && !extra.length,
  'Choose plan, smoke, entry, visit or a shard number from 1 to 6',
)
const receipt = '.build/receipts/' + suite + '.json'
rmSync(receipt, { force: true })
const build = await verify()
const cli = 'node_modules/@playwright/test/cli.js'
const selection = 'tests/client-' + suite + '.txt'
const flags = part ? ['--shard=' + suite + '/6'] : ['--test-list', selection]
const env = { ...process.env }
for (const key of Object.keys(env))
  if (/^(?:ASK_|VOICE_|HF_WEB_|HF_ASK_|PLAYWRIGHT_JSON_|PREVIEW$|BUILD_DIR$|GALLERY_DIR$)/.test(key))
    delete env[key]

function named() {
  const expected = new Map()
  for (const line of readFileSync(selection, 'utf8').trim().split(/\r?\n/)) {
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

const expected = part ? list(flags) : named()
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
