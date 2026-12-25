import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import {
  cases,
  checkCandidate,
  checkLedger as validateLedger,
  checkReference,
  latest,
  validateResult,
} from './parity-ledger.mjs'

const ledger = readFileSync('PARITY.md', 'utf8')
const candidate = process.env.HF_TEST_CLIENT
const checkLedger = (tests, text) => validateLedger(tests, text, candidate)
const list = JSON.parse(
  execFileSync(
    process.execPath,
    ['node_modules/@playwright/test/cli.js', 'test', '--list', '--reporter=json', '--forbid-only'],
    { encoding: 'utf8', maxBuffer: 16_000_000 },
  ),
)
const listed = cases(list)
for (const entry of listed.values()) entry.optional = entry.file === 'ask-speed'

function change(id, col, value) {
  const match = ledger.split('\n').find((line) => line.startsWith('| ' + id + ' |'))
  assert(match, 'Missing test subject ' + id)
  const row = match.split('|')
  row[col + 1] = ' ' + value + ' '
  return ledger.replace(match, row.join('|'))
}
function remove(id) {
  const row = ledger.split('\n').find((line) => line.startsWith('| ' + id + ' |'))
  assert(row)
  return ledger.replace(row, '')
}

test('A regression target must be an exact commit and keep the reviewed release', () => {
  assert.throws(() => checkCandidate(ledger, 'HEAD'), /complete client commit/)
  assert.throws(() => checkCandidate(ledger, '0'.repeat(40)), /Client commit changed/)
  assert.throws(
    () => checkCandidate(ledger.replace(latest(), '0'.repeat(40)), '0'.repeat(40)),
    /Recheck the native actions/,
  )
})

test('Review resolves against V1 code, two browser projects and the guide', () => {
  const review = checkLedger(listed, ledger)
  assert.equal(review.release, latest())
  assert(review.rows.get('visitor-roundtrip').checks.some((t) => t.title.startsWith('Touch phone / ')))
  assert(review.rows.get('visitor-roundtrip').checks.some((t) => t.title.startsWith('Desktop / ')))
  assert(review.limits.get('system-keys').type === 'system')
})
test('An unchanged set of screen names cannot approve an old release or an omitted action', () => {
  assert.throws(
    () => checkReference(ledger.replace(latest(), '0'.repeat(40))),
    /Recheck the native actions/,
  )
  assert.throws(
    () => checkLedger(listed, remove('visitor-roundtrip')),
    /Missing reviewed journey visitor-roundtrip/,
  )
  for (const state of ['unreviewed', 'missing', 'partial', 'system', 'device-only', 'test fixture'])
    assert.throws(
      () => checkLedger(listed, change('tab-history', 8, state)),
      /Unresolved journey|Missing place or fixture/,
    )
})
test('A journey needs a role, both sources, a specific action, an outcome and a real test title', () => {
  const invalid = [
    [1, 'Member', /audience/],
    [2, 'HomePlaces.swift', /unique source/],
    [3, 'deleted.tsx → launch the application', /unique source/],
    [3, 'main.tsx → open', /browser action/],
    [4, 'TBD', /Incomplete/],
    [5, 'pending review', /Incomplete/],
    [7, 'demo-entry#the same local session', /Missing chromium/],
    [7, 'demo-entry#Missing case for this flow', /Missing chromium/],
  ]
  for (const [column, value, reason] of invalid)
    assert.throws(() => checkLedger(listed, change('visitor-roundtrip', column, value)), reason)
})
test('Visitor checks require the direct trip link, real controls and both projects', () => {
  const unrelated = [...listed.values()].find(
    (t) => t.file === 'demo-entry' && t.title.startsWith('The proposal,'),
  )
  assert(unrelated)
  assert.throws(
    () => checkLedger(listed, change('visitor-roundtrip', 7, 'demo-entry#' + unrelated.title)),
    /Missing required .* path for visitor-roundtrip/,
  )
  const omitted = new Map(
    [...listed].filter(
      ([, t]) =>
        !(
          t.file === 'demo-entry' &&
          t.engine === 'webkit' &&
          t.title.startsWith('Touch phone / A trip recording')
        ),
    ),
  )
  assert.throws(() => checkLedger(omitted, ledger), /Missing required webkit path for visitor-roundtrip/)
})
test('Limits cannot silently disappear, excuse missing browser work or lose their local journey', () => {
  assert.throws(() => checkLedger(listed, remove('native-contacts')), /Missing or changed system limit/)
  assert.throws(
    () => checkLedger(listed, change('native-contacts', 4, 'Device only')),
    /Unexplained limit/,
  )
  assert.throws(
    () => checkLedger(listed, change('native-contacts', 5, 'places')),
    /Missing or changed system limit/,
  )
  assert.throws(
    () => checkLedger(listed, change('weather-service', 1, 'system')),
    /Missing or changed local limit/,
  )
})

function pass() {
  return {
    errors: [],
    stats: { flaky: 0, unexpected: 0 },
    suites: [
      {
        title: 'frame.spec.ts',
        specs: [
          {
            file: 'frame.spec.ts',
            title: 'Use the approved shared projection',
            tests: ['chromium', 'webkit'].map((projectName) => ({
              projectName,
              status: 'expected',
              expectedStatus: 'passed',
              results: [{ status: 'passed', errors: [] }],
            })),
          },
        ],
      },
    ],
  }
}
test('A summary count cannot hide a skipped, missing, failed, duplicate or retried case', () => {
  const wanted = cases(pass())
  validateResult(pass(), wanted)
  const mutations = [
    (report) => report.errors.push({ message: 'crash' }),
    (report) => report.stats.flaky++,
    (report) => report.stats.unexpected++,
    (_, tests) => tests.pop(),
    (_, tests) => tests.push(tests[0]),
    (_, tests) => {
      tests[0].status = 'skipped'
    },
    (_, tests) => {
      tests[0].expectedStatus = 'failed'
    },
    (_, tests) => {
      tests[0].results[0].status = 'failed'
    },
    (_, tests) => tests[0].results.splice(0, 1),
    (_, tests) => tests[0].results.push({ status: 'passed', errors: [] }),
    (_, tests) => tests[1].results[0].errors.push({ message: 'page error' }),
  ]
  for (const mutate of mutations) {
    const report = pass()
    mutate(report, report.suites[0].specs[0].tests)
    assert.throws(() => validateResult(report, wanted), assert.AssertionError)
  }
})
