import { nativeBaseline } from './native-baseline.mjs'
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { readFileSync, readdirSync } from 'node:fs'

const read = (file) => readFileSync(file, 'utf8')
const git = (...args) => execFileSync('git', args, { encoding: 'utf8', maxBuffer: 16_000_000 }).trim()
const roots = ['apps/ios', 'apps/android/app/src/main', 'apps/macos', 'crates', 'assets']
const fixtures = new Set(['home-empty', 'meet-carkind', 'perf-seed', 'ask-demo', 'ask-seed-untagged'])

// Keep actions that share a Swift name, a test file or an app chapter
// independently visible. Extending the review is fine. Dropping an
// existing path requires an explicit change to this contract.
const requiredJourneys = `
visitor-root visitor-trip visitor-roundtrip visitor-separation places app-search
app-restore tab-history appearance-system palette calendar-colors type hourly-art
screen-art faces face-tray face-camera sheets discard keyboard-fit edge-back readable
preview-controls adaptive-shell split-width personal-split rotated-screen tablet-rail desktop-rail
inspectors deep-edit commands action-return board-reflow tablet-search desktop-detail
desktop-dates desktop-start motion welcome welcome-reload family draft-photo pets-first
old-car first-week first-town first-followup local-invite read-invite nearby-check nearby-code
recovery-card backup invite-identity invite-child await-copy refill early-name restored join-screen
my-board board-groceries board-order mac-layout now-next photo-card forecast weather-examples periods hours later photo-caption day
day-shared person-event source-event add-appointment event-series birthday task-forms
before assign mark book arrival large reminder-offer alert alert-denied eight-areas
new-board zero-roster later-list roster board-search area-care gone area-size layouts
family-pages combine-people child-page pet-page facts notes schedule vehicle-details service-interval equipment-pages
care-log care-conflict restock account policy reach-review page-chat date-leaf child-permissions add
add-draft member-kind duplicate catalog source-search filter heating appliance solar
label car scan-vin vin-entry lookup practice helper contact-picker looks-after change-links
open-questions answer filed-answer ask-start today-ask ask-examples download mobile-data mobile-model ask-history ask-steps
ask-save testing model-memory ask-hub ask-computer voice voice-turn voice-activation settings calendars town device-access
device-remove code-change residency about no-signal catch-up catch-up-command space local-storage reset-local offline check-update
old-copy launch-retry failed-copy overdue kitchen family-event changed-access stars screen-lists
say-it night local-frame help relock shopping regulars shopping-row child-chart jobs
reward chart-back addresses import contact-actions album proof curate protected-album
hub-pictures card-files folder-save incoming source-words uncertainty accessible-names
question-order choice-controls reversible crane shared-assets android-back android-board
android-ask android-planner android-rail android-areas android-apps android-tasks
android-editor android-wall release-scope
`
  .trim()
  .split(/\s+/)

const requiredLimits = {
  'calendar-store': ['system', 'calendars'],
  'system-keys': ['system', 'restored'],
  'owner-check': ['system', 'recovery-card'],
  alarms: ['system', 'alert-denied'],
  'screen-pinning': ['system', 'help'],
  'photo-store': ['system', 'curate'],
  'share-inbox': ['system', 'incoming'],
  'native-contacts': ['system', 'contact-picker'],
  'speech-api': ['system', 'voice'],
  'os-launch': ['system', 'download'],
  'native-update': ['system', 'check-update'],
  'device-transport': ['local', 'catch-up'],
  'clipboard-expiry': ['system', 'nearby-code'],
  'nearby-transport': ['local', 'nearby-check'],
  'working-secret': ['local', 'backup'],
  'weather-service': ['local', 'town'],
  'business-search': ['local', 'helper'],
  'vehicle-service': ['local', 'lookup'],
  'network-model': ['local', 'ask-computer'],
  'network-hub': ['local', 'hub-pictures'],
  outgoing: ['local', 'contact-actions'],
}

// These paths had the same screen names in earlier builds. Their tests
// must still reach the controls through normal navigation in both engines.
const requiredPaths = [
  ['visitor-root', 'rivera-welcome', /Riveras/],
  ['visitor-trip', 'ask-tour', /real field trip lookups/],
  ['visitor-trip', 'ask-tour', /real download flow/],
  ...['Touch phone', 'Desktop'].flatMap((profile) => [
    [
      'visitor-trip',
      'demo-entry',
      new RegExp('^' + profile + ' / Fresh Explore and a returning Ask link'),
    ],
    [
      'visitor-roundtrip',
      'demo-entry',
      new RegExp('^' + profile + ' / A trip recording, a new household item'),
    ],
    [
      'visitor-separation',
      'demo-entry',
      new RegExp('^' + profile + ' / A Rivera link keeps an active personal household'),
    ],
  ]),
  ['places', 'navigation', /keeps Lists under Apps/],
  ['eight-areas', 'household-board', /Explore, visit eight areas, save a partial fridge/],
  ['new-board', 'household-board', /single-person home starts empty/],
  ['later-list', 'household-board', /personal Later out of the household/],
]
export { nativeBaseline as latest }

function reviewedRelease(ledger) {
  const reviewed = /^Reviewed release\/1\.0 at `([0-9a-f]{40})`\./m.exec(ledger)?.[1]
  const release = nativeBaseline()
  assert.equal(
    reviewed,
    release,
    'Recheck the native actions, permissions, fixtures and shared core at the selected comparison commit.',
  )
  return release
}

export function checkReference(ledger) {
  const release = reviewedRelease(ledger)
  // A change to a callback can leave every named screen unchanged.
  const changed = git('diff', '--name-only', release, '--', ...roots.map((r) => ':/' + r))
  assert.equal(
    changed,
    '',
    'Review and reconcile differences from the selected comparison commit before accepting this client:\n' +
      changed,
  )
  return release
}

// A local client regression run can exercise an unlanded change in native or
// shared code. Bind all results to that exact clean commit. Never use them as
// evidence of agreement with the current native release.
export function checkCandidate(ledger, candidate) {
  const release = reviewedRelease(ledger)
  assert.match(candidate, /^[a-f0-9]{40}$/, 'Supply the complete client commit')
  assert.equal(git('rev-parse', 'HEAD'), candidate, 'Client commit changed')
  git('merge-base', '--is-ancestor', release, candidate)
  assert.equal(
    git('status', '--porcelain', '--untracked-files=all', '--', ':/'),
    '',
    'Run the regression check from a clean checkout',
  )
  return release
}

function places(release) {
  const source = new Set()
  const areas = [
    'Setup',
    'Today',
    'Home',
    'Home/Add',
    'Lists',
    'Contacts',
    'Photos',
    'Ask',
    'Settings',
    'Screen',
  ]
  for (const area of areas) {
    const path = 'apps/ios/Screens/' + area + '/' + area.split('/').at(-1) + 'Places.swift'
    const text = git('show', release + ':' + path)
    const list = text.match(/static let names = \[([\s\S]*?)\]/)?.[1]
    assert(list, 'Missing Swift inventory in ' + path)
    for (const [, name] of list.matchAll(/"([\w-]+)"/g)) source.add(name)
  }
  const reviewed = new Set()
  for (const line of read('COVERAGE.md').split('\n')) {
    if (!line.startsWith('| `')) continue
    const [, names, status] = line.split('|').map((s) => s.trim())
    for (const [, name] of names.matchAll(/`([\w-]+)`/g)) {
      assert(!reviewed.has(name), 'Duplicate Swift coverage for ' + name)
      assert.equal(
        status,
        fixtures.has(name) ? 'test fixture' : 'verified',
        'Unresolved Swift coverage for ' + name,
      )
      reviewed.add(name)
    }
  }
  assert.deepEqual(reviewed, source, 'COVERAGE.md and the live V1 inventories differ')
  return reviewed
}

function sourcePaths(release) {
  const native = git(
    'ls-tree',
    '-r',
    '--full-tree',
    '--name-only',
    release,
    '--',
    ...roots.map((r) => ':/' + r),
  )
    .split('\n')
    .filter((name) => /\.(swift|kt|rs)$/.test(name) && !name.endsWith('Places.swift'))
  const web = ['ui', 'src']
    .flatMap((dir) => readdirSync(dir, { recursive: true }).map((f) => dir + '/' + f))
    .filter((f) => /\.(ts|tsx|css|rs|js)$/.test(f))
  const resolve = (paths, ref) => {
    const found = paths.filter((path) => path === ref || path.endsWith('/' + ref))
    assert.equal(
      found.length,
      1,
      'Use a unique source suffix for ' + ref + (found.length ? ' (' + found.join(', ') + ')' : ''),
    )
    return found[0]
  }
  return {
    native: (refs) => refs.split(', ').map((ref) => resolve(native, ref)),
    web: (path) => resolve(web, path),
  }
}

export function cases(report) {
  const rows = new Map()
  function scan(groups, parents = []) {
    for (const suite of groups) {
      const chain = parents.concat(suite.title)
      scan(suite.suites ?? [], chain)
      for (const spec of suite.specs ?? []) {
        const file = spec.file.replace(/\.spec\.ts$/, '')
        for (const run of spec.tests) {
          const engine = run.projectName
          const title = chain.slice(1).concat(spec.title).join(' / ')
          const key = [engine, file, title].join(' | ')
          assert(!rows.has(key), 'Ambiguous browser case ' + key)
          rows.set(key, { engine, file, title, run })
        }
      }
    }
  }
  scan(report.suites)
  return rows
}

export function validateResult(report, expected) {
  assert.deepEqual(report.errors, [], 'Browser runner errors')
  assert.equal(report.stats.unexpected, 0, 'Unexpected browser results')
  assert.equal(report.stats.flaky, 0, 'Flaky browser results')
  const actual = cases(report)
  assert.deepEqual(new Set(actual.keys()), new Set(expected.keys()), 'Missing or extra browser results')
  for (const [key, { file, run }] of actual) {
    const lab = file === 'ask-speed' && expected.get(key).optional
    assert.equal(run.status, lab ? 'skipped' : 'expected', 'Incomplete browser case ' + key)
    assert.equal(run.results.length, 1, 'Missing or retried browser case ' + key)
    const wanted = lab ? 'skipped' : 'passed'
    assert.equal(run.expectedStatus, wanted, key)
    assert.equal(run.results[0].status, wanted, key)
    assert.deepEqual(run.results[0].errors, [], key)
  }
}

function sections(text) {
  const all = [...text.matchAll(/^#{2,4} (.+)$/gm)].map((m) => m[1])
  return all.filter((name) => name !== 'Contents' && !name.startsWith('The screens, in the order'))
}
const layouts = /^(?:Adult|Member|Child|Shared|New|Joining|Removed|Reviewer|Visitor) [PTMFA]+$/
const complete = (text) =>
  text.length > 9 && !/\b(TBD|FIXME|unreviewed|pending review|unknown gap)\b/i.test(text)
const proof = (evidence, tests, id) => {
  const matched = []
  for (const claim of evidence.split('<br>')) {
    const [file, title, extra] = claim.split('#')
    assert(
      /^[a-z0-9-]+$/.test(file) && title?.length >= 5 && extra === undefined,
      'Use suite#title for ' + id + ': ' + claim,
    )
    const subset = tests.filter((t) => t.file === file && t.title.split(' / ').at(-1) === title)
    for (const engine of ['chromium', 'webkit'])
      assert(
        subset.some((t) => t.engine === engine),
        'Missing ' + engine + ' case ' + claim + ' for ' + id,
      )
    matched.push(...subset)
  }
  return matched
}

// This check accounts for actual actions. A matching name or a screenshot
// cannot stand in for an assertion about a journey in both engines.
export function checkLedger(listed, ledger = read('PARITY.md'), candidate) {
  const release = candidate === undefined ? checkReference(ledger) : checkCandidate(ledger, candidate)
  const inventory = places(release)
  const source = sourcePaths(release)
  const rows = new Map(),
    limits = new Map(),
    mapped = new Set(),
    files = new Set(),
    reviewedSections = new Set()
  const tests = [...listed.values()].filter((t) => !t.optional)
  // The reviewed guide used older titles for the same journeys. Translate
  // historical headings only. Every current section still needs a row.
  const renamed = new Map([
    ['Rules a builder can check', 'Checking a screen'],
    ['What a builder must not do', 'Interaction design review'],
  ])
  const previous = sections(git('show', release + ':docs/app.md'))
  const docs = new Set([
    ...previous.map((title) => renamed.get(title) ?? title),
    ...sections(read('../../docs/app.md')),
  ])
  let section
  for (const line of ledger.split('\n')) {
    const heading = /^#{2,4} (.+)$/.exec(line)?.[1]
    if (heading) {
      section = heading
      continue
    }
    if (!line.startsWith('|')) continue
    assert(line.endsWith('|'), 'Incomplete ledger row ' + line)
    const fields = line
      .slice(1, -1)
      .split('|')
      .map((part) => part.trim())
    const [id, role, native, action, gap, expected, names, evidence, state] = fields
    if (['Limit', 'ID'].includes(id) || /^[:-]+$/.test(id)) continue
    assert(
      /^[a-z][a-z0-9-]+$/.test(id) && !rows.has(id) && !limits.has(id),
      'Invalid or duplicate identifier ' + id,
    )
    if (section === 'Limits') {
      const [, type, reference, operation, basis, related] = fields
      assert(
        fields.length === 6 &&
          ['system', 'local'].includes(type) &&
          complete(operation) &&
          complete(basis) &&
          basis.length >= 48,
        'Unexplained limit ' + id,
      )
      limits.set(id, { type, native: source.native(reference), operation, basis, related })
      continue
    }
    assert(
      fields.length === 9 &&
        layouts.test(role) &&
        complete(action) &&
        complete(gap) &&
        complete(expected),
      'Incomplete action, audience or result for ' + id,
    )
    assert(['verified', 'test fixture'].includes(state), 'Unresolved journey ' + id + ': ' + state)
    const paths = source.native(native)
    const [path, description] = action.split(' → ')
    assert(description && complete(description), 'Missing browser action for ' + id)
    assert(docs.has(section), 'Unknown guide section for ' + id)
    const web = source.web(path)
    const checks = proof(evidence, tests, id)
    for (const test of checks) files.add(test.file)
    assert(
      names && !(state === 'test fixture' && names === '-'),
      'Missing place or fixture name for ' + id,
    )
    if (names !== '-')
      for (const name of names.split(' ')) {
        assert(
          inventory.has(name) && !mapped.has(name),
          'Unknown or repeated place ' + name + ' in ' + id,
        )
        assert.equal(fixtures.has(name), state === 'test fixture', 'Wrong status for ' + name)
        mapped.add(name)
      }
    reviewedSections.add(section)
    rows.set(id, { native: paths, web, checks })
  }
  for (const id of requiredJourneys) assert(rows.has(id), 'Missing reviewed journey ' + id)
  for (const [id, file, title] of requiredPaths)
    for (const engine of ['chromium', 'webkit'])
      assert(
        rows.get(id).checks.some((t) => t.engine === engine && t.file === file && title.test(t.title)),
        'Missing required ' + engine + ' path for ' + id + ' in ' + file,
      )
  for (const [id, [type, related]] of Object.entries(requiredLimits)) {
    const limit = limits.get(id)
    assert(
      limit && limit.type === type && limit.related === related,
      'Missing or changed ' + type + ' limit ' + id,
    )
  }
  for (const section of docs)
    assert(reviewedSections.has(section), 'Unreviewed docs/app.md section ' + section)
  assert.deepEqual(mapped, inventory, 'Missing V1 places in the ledger')
  for (const [id, { related }] of limits) {
    assert(rows.get(related)?.checks.length, 'Limit without a local journey and evidence: ' + id)
  }
  assert.deepEqual(
    files,
    new Set(tests.map((t) => t.file)),
    'Link every browser journey suite to the ledger',
  )
  return { release, rows, limits, places: mapped.size, sections: docs.size }
}
