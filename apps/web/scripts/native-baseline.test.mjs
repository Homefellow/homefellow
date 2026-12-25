import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { checkReference, latest } from './parity-ledger.mjs'

test('A fresh root cannot inherit a different native review', (t) => {
  const folder = mkdtempSync(join(tmpdir(), 'native-review-'))
  const previous = process.cwd()
  const original = process.env.HF_NATIVE_BASELINE
  t.after(() => {
    process.chdir(previous)
    if (original === undefined) delete process.env.HF_NATIVE_BASELINE
    else process.env.HF_NATIVE_BASELINE = original
    rmSync(folder, { recursive: true })
  })
  process.chdir(folder)
  const git = (...args) => execFileSync('git', args, { encoding: 'utf8' }).trim()
  git('init', '-q', '-b', 'main')
  writeFileSync('VERSION', 'example')
  git('add', 'VERSION')
  git('-c', 'user.name=Test', '-c', 'user.email=test@example.org', 'commit', '-qm', 'example')
  const id = git('rev-parse', 'HEAD')
  const ledger = 'Reviewed release/1.0 at `' + id + '`.'
  delete process.env.HF_NATIVE_BASELINE
  assert.throws(latest, /No parity result/)
  process.env.HF_NATIVE_BASELINE = id
  assert.equal(checkReference(ledger), id)
  assert.throws(() => checkReference(ledger.replace(id, '0'.repeat(40))), /Recheck the native/)
  git('branch', 'release/1.0')
  delete process.env.HF_NATIVE_BASELINE
  assert.throws(latest, /No parity result/)
  process.env.HF_NATIVE_BASELINE = '0'.repeat(40)
  assert.throws(latest, /No parity result/)
  process.env.HF_NATIVE_BASELINE = 'HEAD'
  assert.throws(latest, /full reviewed commit/)
})
