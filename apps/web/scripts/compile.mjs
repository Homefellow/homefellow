import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { readFileSync, rmSync, writeFileSync } from 'node:fs'
import { record, source, snapshot } from './client-state.mjs'
import { sha } from './review-state.mjs'

rmSync(record, { force: true })
const inputs = await source()
console.time('WASI build')
execFileSync('bash', ['scripts/core.sh'], { stdio: 'inherit' })
console.timeEnd('WASI build')
const wasm = sha(readFileSync('.build/core.wasm'))
console.time('oi-kit build')
execFileSync('bash', ['scripts/agent.sh'], { stdio: 'inherit' })
console.timeEnd('oi-kit build')
const agent = sha(readFileSync('.build/agent/oi-kit_bg.wasm'))
console.time('UI build')
execFileSync(process.execPath, ['scripts/build.mjs'], { stdio: 'inherit' })
console.timeEnd('UI build')
const built = await snapshot(await source())
assert.equal(built.wasm, wasm, 'The UI contains a different WASI build')
assert.equal(built.agent, agent, 'The UI contains a different oi-kit build')
assert.equal(built.source, inputs, 'Inputs changed during the build')
writeFileSync(record, JSON.stringify(built, null, 2) + '\n')
console.log('Browser build', built)
