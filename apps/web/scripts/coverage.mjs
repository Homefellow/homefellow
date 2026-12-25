// Count the *inventory* only. Passing this check says nothing about a UI test.
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
const source = new Set()
for (const area of [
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
]) {
  const file = `../ios/Screens/${area}/${area.split('/').at(-1)}Places.swift`
  const swift = await readFile(file, 'utf8')
  const names = swift.match(/static let names = \[([\s\S]*?)\]/)?.[1]
  assert.ok(names, `Cannot find the inventory in ${file}`)
  for (const [, name] of names.matchAll(/"([\w-]+)"/g)) source.add(name)
}
const expected = ['verified', 'partial', 'missing', 'device-only', 'test fixture']
const rows = (await readFile('COVERAGE.md', 'utf8')).split('\n').filter((line) => line.startsWith('| `'))
const status = new Map()
for (const row of rows) {
  const [, cases, state, layout, evidence] = row.split('|').map((s) => s.trim())
  assert.ok(expected.includes(state) && layout && evidence, `Incomplete row: ${row}`)
  for (const [, name] of cases.matchAll(/`([\w-]+)`/g)) {
    assert.ok(!status.has(name), `Repeated scenario: ${name}`)
    status.set(name, state)
  }
}
assert.deepEqual(new Set(status.keys()), source, 'Refresh COVERAGE.md to match the Swift places')
console.log(source.size, 'unique Swift places accounted for')
for (const s of expected) console.log(s, [...status.values()].filter((item) => item === s).length)
