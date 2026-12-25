// Keep the proof outside the served client so a receipt cannot hash itself.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { existsSync, readFileSync } from 'node:fs'
import { gunzipSync } from 'node:zlib'
import { bundleDigest, fingerprint, sha } from './review-state.mjs'

export const record = '.build/client.json'
export const source = () =>
  fingerprint(
    'src',
    'agent/src',
    'agent/Cargo.toml',
    'ui',
    'scripts',
    'tests',
    'licenses',
    'playwright.config.ts',
    'tsconfig.json',
    'package.json',
    'package-lock.json',
    'Cargo.toml',
    'Cargo.lock',
    '../../VERSION',
    '../../scripts/build_paths.py',
    '../../tools/harness/stars.json',
    '../../LICENSE-APACHE',
    '../../LICENSE-MIT',
    '../../rust-toolchain.toml',
    '../../Cargo.toml',
    '../../assets',
    ...['core', 'commands', 'protocol', 'mailbox', 'wake-client'].flatMap((pkg) =>
      ['src', 'Cargo.toml'].map((file) => '../../crates/' + pkg + '/' + file),
    ),
  )

function run(revision) {
  if (!process.env.GITHUB_RUN_ID) return null
  assert.equal(revision, process.env.GITHUB_SHA, 'Wrong browser test checkout')
  execFileSync('git', ['-C', '../..', 'diff', '--quiet', 'HEAD', '--'])
  return {
    tree: execFileSync('git', ['rev-parse', 'HEAD^{tree}'], { encoding: 'utf8' }).trim(),
    id: process.env.GITHUB_RUN_ID,
    attempt: process.env.GITHUB_RUN_ATTEMPT,
  }
}

export async function snapshot(inputs, dir = 'dist') {
  const revision = existsSync('../../.git')
    ? execFileSync('git', ['rev-parse', 'HEAD'], { encoding: 'utf8' }).trim()
    : 'archive'
  const read = (path) => readFileSync(dir + '/' + path)
  for (const file of [
    'main.js',
    'core.wasm',
    'prepare.js',
    'catchUp.js',
    'ask/model.js',
    'agent/oi-kit.js',
    'agent/oi-kit_bg.wasm',
  ]) {
    assert.equal(sha(gunzipSync(read(file + '.gz'))), sha(read(file)), 'Stale compressed ' + file)
  }
  return {
    revision,
    run: run(revision),
    source: inputs,
    node: process.version,
    wasm: sha(read('core.wasm')),
    agent: sha(read('agent/oi-kit_bg.wasm')),
    app: await bundleDigest(dir),
  }
}

export function compare(expected, actual) {
  assert.deepEqual(actual.run, expected.run, 'Stale browser run')
  for (const field of ['revision', 'source', 'node', 'wasm', 'agent', 'app']) {
    assert(
      actual[field] && actual[field] === expected[field],
      'Stale browser ' + field + '. Run npm run build.',
    )
  }
}

export async function verify() {
  assert(existsSync(record), 'Missing browser build record. Run npm run build.')
  const current = await snapshot(await source())
  compare(JSON.parse(readFileSync(record, 'utf8')), current)
  return current
}
