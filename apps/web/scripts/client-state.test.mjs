import assert from 'node:assert/strict'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { gzipSync } from 'node:zlib'
import { retained, transition } from './upgrade-state.mjs'
import { snapshot, compare } from './client-state.mjs'

test('a replaced worker, older WASI, changed source or different revision invalidates a build', async (t) => {
  const app = mkdtempSync(join(tmpdir(), 'client-'))
  t.after(() => rmSync(app, { recursive: true, force: true }))
  mkdirSync(join(app, 'ask'))
  mkdirSync(join(app, 'agent'))
  const write = (name, data) => writeFileSync(join(app, name), data)
  for (const file of [
    'offline.js',
    'prepare.js',
    'catchUp.js',
    'main.js',
    'core.wasm',
    'agent/oi-kit.js',
    'agent/oi-kit_bg.wasm',
    'ask/model.js',
  ]) {
    write(file, 'current')
    if (file !== 'offline.js') write(file + '.gz', gzipSync('current'))
  }
  const current = await snapshot('inputs', app)
  compare(current, await snapshot('inputs', app))
  for (const key of ['revision', 'source', 'wasm', 'agent', 'app', 'node']) {
    assert.throws(() => compare({ ...current, [key]: 'other' }, current), /stale/i)
  }
  assert.throws(() => compare({ ...current, run: { id: 'other' } }, current), /Stale browser run/)
  write('core.wasm', 'old')
  await assert.rejects(snapshot('inputs', app), /core.wasm/)
  write('core.wasm.gz', gzipSync('old'))
  const stale = await snapshot('inputs', app)
  assert.throws(() => compare(current, stale), /wasm/)
  write('core.wasm', 'current')
  write('core.wasm.gz', gzipSync('current'))
  for (const file of [
    'offline.js',
    'catchUp.js',
    'prepare.js',
    'ask/model.js',
    'agent/oi-kit.js',
    'agent/oi-kit_bg.wasm',
  ]) {
    write(file, 'mismatch')
    if (file !== 'offline.js') write(file + '.gz', gzipSync('mismatch'))
    const changed = await snapshot('inputs', app)
    assert.throws(() => compare(current, changed), file.endsWith('.wasm') ? /agent/ : /app/)
    write(file, 'current')
    if (file !== 'offline.js') write(file + '.gz', gzipSync('current'))
  }
})

test('upgrade needs distinct retained builds and a reviewed predecessor', async (t) => {
  const folder = mkdtempSync(join(tmpdir(), 'retained-'))
  t.after(() => rmSync(folder, { recursive: true, force: true }))
  const app = join(folder, 'app')
  for (const name of ['agent', 'ask']) mkdirSync(join(app, name), { recursive: true })
  for (const name of [
    'main.js',
    'prepare.js',
    'core.wasm',
    'catchUp.js',
    'agent/oi-kit.js',
    'agent/oi-kit_bg.wasm',
    'ask/model.js',
  ]) {
    writeFileSync(join(app, name), 'candidate')
    writeFileSync(join(app, name + '.gz'), gzipSync('candidate'))
  }
  const current = { ...(await snapshot('a'.repeat(64), app)), revision: '1'.repeat(40) }
  writeFileSync(join(folder, 'client.json'), JSON.stringify(current))
  const copy = await retained(app)
  const old = { ...current, app: 'b'.repeat(64), source: 'c'.repeat(64), revision: '2'.repeat(40) }
  transition(old, copy, old.revision, current, false)
  transition(copy, current, undefined, current, true)
  assert.throws(() => transition(copy, current, old.revision, current, false), /Identical/)
  assert.throws(() => transition(old, copy, undefined, current, false), /HF_PREVIOUS/)
  assert.throws(() => transition(copy, old, old.revision, current, false), /checkout/)
  for (const key of ['app', 'source', 'revision'])
    assert.throws(() => transition({ ...old, [key]: current[key] }, copy, old.revision, current, false))
  writeFileSync(join(app, 'prepare.js'), 'old worker')
  await assert.rejects(retained(app), /differs/)
})
