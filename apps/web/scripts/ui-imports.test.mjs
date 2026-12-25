import assert from 'node:assert/strict'
import test from 'node:test'
import { resolve } from 'node:path'
import { bundle, checkUIImports } from './ui-imports.mjs'

const edge = (path, kind = 'import-statement') => ({ kind, path })
test('independent pages can share a row and load code on demand', () => {
  checkUIImports({
    'ui/today.tsx': { imports: [edge('ui/row.tsx'), edge('ui/frame.tsx', 'dynamic-import')] },
    'ui/frame.tsx': { imports: [edge('ui/row.tsx'), edge('ui/today.tsx')] },
    'ui/row.tsx': { imports: [] },
  })
})
test('a widget cannot depend on a page which renders it', () => {
  assert.throws(
    () =>
      checkUIImports({
        'ui/today.tsx': { imports: [edge('ui/row.tsx')] },
        'ui/row.tsx': { imports: [edge('ui/selector.ts')] },
        'ui/selector.ts': { imports: [edge('ui/today.tsx')] },
      }),
    /today.tsx -> ui\/row.tsx -> ui\/selector.ts -> ui\/today.tsx/,
  )
})

test('Entry tours can open a pane, but device and app code cannot import the controls', () => {
  checkUIImports({
    'ui/labPanes.tsx': { imports: [edge('ui/previewEntry.ts'), edge('ui/device.tsx')] },
    'ui/previewEntry.ts': { imports: [edge('ui/previewRoutes.ts')] },
  })
  for (const [from, target] of [
    ['ui/device.tsx', 'ui/previewEntry.ts'],
    ['ui/paneLayout.ts', 'ui/labOpening.ts'],
    ['ui/store.ts', 'ui/labFixtures.ts'],
    ['ui/deviceSave.ts', 'ui/ask/lab.js'],
    ['ui/today.tsx', 'review/capture.js'],
    ['ui/maintenance.ts', 'ui/tour.ts'],
    ['ui/slots.ts', 'ui/today.tsx'],
    ['ui/ask/sessions.ts', 'node_modules/react/index.js'],
  ]) {
    for (const kind of ['import-statement', 'dynamic-import'])
      assert.throws(
        () => checkUIImports({ [from]: { imports: [edge(target, kind)] } }),
        /import|adapter/,
      )
  }
})

test('all bundles can read runtime assets and cannot import author tools or another product', () => {
  checkUIImports({
    'ui/prepare.ts': {
      imports: [
        edge('../../assets/design/tokens.json'),
        edge('../../assets/lists/vpic-left-out.txt'),
        edge('node_modules/react/index.js'),
      ],
    },
    'ui/ask/model.js': { imports: [{ ...edge('./runtime.js'), external: true }] },
  })
  for (const target of [
    'tests/helpers.ts',
    'scripts/prepare-ask.mjs',
    '../android/app/app.ts',
    '../../tools/bench_studio/app.js',
    '../../tools/finetune/model.json',
    '../../services/web/src/metrics.ts',
    '../../assets/lists/build.py',
  ]) {
    for (const kind of ['import-statement', 'dynamic-import']) {
      assert.throws(
        () => checkUIImports({ 'ui/ask/model.js': { imports: [edge(target, kind)] } }),
        /runtime import/,
      )
    }
  }
})

test('only shipped model and artwork may be left outside the runtime graph', () => {
  const external = (path) => ({ ...edge(path), external: true })
  checkUIImports({
    'ui/ask/model.js': { imports: [external('./runtime.js')] },
    'ui/ask/lab.js': { imports: [external('./model.js')] },
    'ui/river.css': { imports: [external('/art/river.jpg')] },
  })
  for (const to of ['./other.js', './model.js', '/art/../tool.js', '../../tools/metrics.py'])
    assert.throws(
      () => checkUIImports({ 'ui/example.js': { imports: [external(to)] } }),
      /runtime import/,
    )
})

test('an erased type in the input is harmless unless it reaches an output', () => {
  const item = { ...edge('./private'), external: true }
  const inputs = { 'ui/contracts.ts': { imports: [item] } }
  checkUIImports(inputs, { 'ui.js': { imports: [] } })
  assert.throws(
    () => checkUIImports(inputs, { 'ui.js': { imports: [] }, 'worker.js': { imports: [item] } }),
    /runtime import/,
  )
})

test('the offline worker build checks resolved dependencies', async () => {
  // Simulate a new import using the UI directory and a real build tool.
  const app = resolve(import.meta.dirname, '..')
  await assert.rejects(
    bundle({
      absWorkingDir: app,
      bundle: true,
      write: false,
      platform: 'node',
      stdin: {
        contents: "import './scripts/review-state.mjs'",
        resolveDir: app,
        sourcefile: 'ui/offline-worker.js',
      },
    }),
    /runtime import/,
  )
})
