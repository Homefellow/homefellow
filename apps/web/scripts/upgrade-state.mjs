import assert from 'node:assert/strict'
import { readFileSync, realpathSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { bundleDigest, sha } from './review-state.mjs'
import { record } from './client-state.mjs'

export async function retained(path) {
  const dir = realpathSync(path)
  const file = dir === resolve('dist') ? record : join(dir, '..', 'client.json')
  const manifest = JSON.parse(readFileSync(file, 'utf8'))
  assert.match(manifest.revision, /^[0-9a-f]{40}$/, 'Expected a Git revision for this build')
  assert.match(manifest.source, /^[0-9a-f]{64}$/, 'Missing source fingerprint')
  assert.equal(await bundleDigest(dir), manifest.app, 'Build differs from its manifest')
  const bytes = (name) => sha(readFileSync(join(dir, name)))
  assert.equal(bytes('core.wasm'), manifest.wasm, 'Unexpected WASM')
  assert.equal(bytes('agent/oi-kit_bg.wasm'), manifest.agent, 'Unexpected agent')
  return { ...manifest, dir, main: bytes('main.js') }
}

export function transition(earlier, candidate, expected, current, reinstall) {
  assert.equal(candidate.revision, current.revision, 'Use a build of this checkout')
  assert.equal(candidate.source, current.source, 'Unexpected candidate sources')
  assert.equal(candidate.app, current.app, 'Unexpected candidate files')
  if (reinstall) {
    assert.equal(earlier.app, candidate.app, 'Reinstall requires identical files')
    assert.equal(earlier.revision, candidate.revision, 'Reinstall requires the same revision')
    return
  }
  assert.notEqual(earlier.app, candidate.app, 'Identical builds can only test a reinstall')
  assert.notEqual(earlier.revision, candidate.revision, 'Same revision')
  assert.notEqual(earlier.source, candidate.source, 'Same browser inputs')
  assert.equal(
    earlier.revision,
    expected,
    'Set HF_PREVIOUS_WEB_REVISION to the reviewed previous commit',
  )
}
