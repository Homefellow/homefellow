// A historical review needs its own source, even on a clean candidate.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'

export function nativeBaseline() {
  const pin = process.env.HF_NATIVE_BASELINE
  assert(pin !== undefined, 'Set HF_NATIVE_BASELINE for historical comparison. No parity result.')
  assert.match(pin, /^[a-f0-9]{40}$/, 'HF_NATIVE_BASELINE must be the full reviewed commit')
  let revision
  try {
    revision = execFileSync('git', ['rev-parse', '--verify', '--quiet', pin + '^{commit}'], {
      encoding: 'utf8',
    }).trim()
  } catch {
    throw new Error(
      'Native comparison unavailable. Set HF_NATIVE_BASELINE to the full reviewed commit in a checkout containing it. No parity result. Use npm run test:smoke for current-build checks.',
    )
  }
  assert.equal(revision, pin, 'Expected a commit, not a tag object')
  return revision
}
