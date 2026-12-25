import { build } from 'esbuild'

export async function bundle(options) {
  const { metafile } = await build({ ...options, metafile: true })
  checkUIImports(metafile.inputs, metafile.outputs)
}

// A shared widget that imports its page through a selector would recreate
// a runtime cycle. esbuild can leave erased { type T } imports as external
// inputs, so check external references that survive in the emitted bundles.
export function checkUIImports(inputs, outputs) {
  const emitted =
    outputs &&
    new Set(
      Object.values(outputs).flatMap((file) =>
        file.imports.filter((edge) => edge.external).map((edge) => edge.path),
      ),
    )
  // Tours and fixed examples belong to the lab shell. Include lazy
  // runtime edges in the direction check, even when they break a cycle.
  const lab = (path) => /^ui\/(?:lab[A-Z]\w*|lab|preview[A-Z]\w*|main|setup|removed)\.tsx?$/.test(path)
  const fixtures = /^(?:review\/|ui\/(?:ask\/lab\.js|(?:tour|capture)[A-Z.]))/
  const adapters = /^ui\/(?:slots|delivery|catchUp|client|core|deviceAccess|ask\/sessions)\.ts$/
  const asset = /^\.\.\/\.\.\/assets\/(?:design|faces|lists)\/[\w.-]+\.(?:json|txt)$/
  const art = /^\/art\/(?:[\w-]+\/)*[\w-]+\.(?:ttf|jpg|png|webp|svg)$/
  for (const [path, input] of Object.entries(inputs)) {
    if (!path.startsWith('ui/')) continue
    for (const { path: target, external } of input.imports) {
      if (external && emitted && !emitted.has(target)) continue
      // esbuild resolves local imports to paths relative to apps/web. Keep
      // lazy workers and optional bundles on the same side of this boundary.
      const allowed = external
        ? art.test(target) ||
          (path === 'ui/ask/model.js' && target === './runtime.js') ||
          (path === 'ui/ask/lab.js' && target === './model.js')
        : /^(?:ui|node_modules)\//.test(target) || asset.test(target)
      if (!allowed) throw Error('Unsupported runtime import: ' + path + ' -> ' + target)
      if (fixtures.test(target) || (!lab(path) && lab(target)))
        throw Error('Lab-only import: ' + path + ' -> ' + target)
      if (
        adapters.test(path) &&
        (/^ui\/.*\.tsx$/.test(target) || /^(?:node_modules\/)?react(?:-dom)?\//.test(target))
      )
        throw Error('Device adapter depends on a view: ' + path + ' -> ' + target)
    }
  }
  const seen = new Set()
  const visiting = []
  function visit(path) {
    if (!/^ui\/.*\.[jt]sx?$/.test(path) || seen.has(path)) return
    const back = visiting.indexOf(path)
    if (back >= 0) {
      throw Error('UI import cycle: ' + [...visiting.slice(back), path].join(' -> '))
    }
    visiting.push(path)
    for (const edge of inputs[path]?.imports ?? [])
      if (!edge.external && (edge.kind === 'import-statement' || edge.kind === 'require-call'))
        visit(edge.path)
    visiting.pop()
    seen.add(path)
  }
  for (const path of Object.keys(inputs)) visit(path)
}
