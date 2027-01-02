// Local edit feedback. The same Playwright tests, build checks and result
// validation as the ordinary browser suite, with a smaller named selection.
import assert from 'node:assert/strict'
import { execFileSync, spawn } from 'node:child_process'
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
import { compare, verify } from '../../apps/web/scripts/client-state.mjs'
import { cases, validateResult } from '../../apps/web/scripts/parity-ledger.mjs'

process.chdir('apps/web')
const expected = new Map()
const check = process.argv.length === 3 && process.argv[2] === '--check'
const manifest = new URL('./journeys.json', import.meta.url)
const tests = check
  ? [...new Set(Object.values(JSON.parse(readFileSync(manifest, 'utf8'))))]
  : process.argv.slice(2)
assert(tests.length, 'Expected at least one named journey')
for (const test of tests) {
  const [file, ...titles] = test.split(' › ')
  assert(/^[a-z0-9-]+\.spec\.ts$/.test(file) && titles.length && !/[\r\n]/.test(test))
  for (const engine of ['chromium', 'webkit']) {
    const name = [engine, file.slice(0, -'.spec.ts'.length), titles.join(' / ')].join(' | ')
    assert(!expected.has(name), 'Duplicate journey ' + name)
    expected.set(name, {})
  }
}

const cli = 'node_modules/@playwright/test/cli.js'
const env = { ...process.env }
const observation = env.HF_VERIFY_PLAYWRIGHT
for (const key of Object.keys(env))
  if (
    /^(?:ASK_|VOICE_|HF_WEB_|HF_ASK_|HF_VERIFY_PLAYWRIGHT|PLAYWRIGHT_JSON_|PREVIEW$|BUILD_DIR$|GALLERY_DIR$)/.test(
      key,
    )
  )
    delete env[key]

if (check) {
  const report = JSON.parse(
    execFileSync(process.execPath, [cli, 'test', '--forbid-only', '--list', '--reporter=json'], {
      env,
      encoding: 'utf8',
      maxBuffer: 16000000,
    }),
  )
  assert.deepEqual(report.errors, [])
  const available = cases(report)
  for (const key of expected.keys()) assert(available.has(key), 'Missing browser case ' + key)
  console.log('Listed', expected.size, 'focused browser cases. No tests executed.')
  process.exit(0)
}

const build = await verify()
mkdirSync('.build', { recursive: true })
const dir = mkdtempSync(resolve('.build/journeys-'))
const report = dir + '/results.json'
const list = dir + '/tests.txt'
writeFileSync(list, tests.join('\n') + '\n')
const server = spawn(process.execPath, ['scripts/serve.mjs'], { env: { ...env, PORT: '0' } })
server.stderr.pipe(process.stderr)
try {
  const port = await Promise.race([
    once(server.stdout, 'data', { signal: AbortSignal.timeout(15000) }).then(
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
      '--test-list',
      list,
      '--forbid-only',
      '--workers=2',
      '--global-timeout=1200000',
      '--reporter=line,json',
      '--output=' + dir + '/artifacts',
    ],
    {
      env: { ...env, PREVIEW: 'http://127.0.0.1:' + port, PLAYWRIGHT_JSON_OUTPUT_FILE: report },
      stdio: 'inherit',
    },
  )
  const [code] = await once(runner, 'exit')
  compare(build, await verify())
  if (code === 0) {
    const result = JSON.parse(readFileSync(report, 'utf8'))
    assert.equal(result.stats.expected, expected.size, 'Incomplete browser summary')
    assert.equal(result.stats.skipped, 0, 'Skipped browser case')
    validateResult(result, expected)
    for (const { run } of cases(result).values()) assert.equal(run.results[0].retry, 0)
  }
  if (observation && !env.CI && !env.GITHUB_ACTIONS && existsSync(report)) {
    try {
      copyFileSync(report, observation, constants.COPYFILE_EXCL)
    } catch {
      console.warn('Could not share the report with local verification.')
    }
  }
  assert.equal(code, 0, 'Browser journey failed. See ' + dir)
  console.log('Verified', expected.size, 'focused browser journeys')
  rmSync(dir, { recursive: true, force: true })
} finally {
  server.kill()
}
