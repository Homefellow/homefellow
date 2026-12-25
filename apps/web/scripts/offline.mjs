import { bundle } from './ui-imports.mjs'
import { createHash } from 'node:crypto'
import { readdirSync, readFileSync } from 'node:fs'

// Only the static app can go in the offline copy. Ask weights, optional
// startup snapshots, speech packs, galleries and test pages stay out.
export async function offline(out) {
  const paths = [
    'index.html',
    'main.css',
    'main.js',
    'prepare.js',
    'catchUp.js',
    'core.wasm',
    'icon.svg',
    'crane.svg',
    'ask/model.js',
    'ask/compact.js',
    'agent/oi-kit.js',
    'agent/oi-kit_bg.wasm',
    'ask/runtime.js',
    'ask/digest.js',
    'ask/runtime.wasm',
    'ask/compat.wasm',
    'voice/available.json',
    ...readdirSync(out + '/reader')
      .filter((p) => !p.endsWith('.gz'))
      .map((p) => 'reader/' + p),
    ...readdirSync(out, { recursive: true }).filter((p) =>
      /^(?:art\/[\w/-]+\.(?:jpg|webp|ttf|json)|voice\/(?:capture|worker|digest)\.js|(?:(?:art\/fonts|voice|ask)\/)?[\w.-]+\.txt)$/.test(
        p,
      ),
    ),
  ]
  const sha = (bytes) => createHash('sha256').update(bytes).digest('hex')
  const files = Object.fromEntries(paths.sort().map((p) => ['/' + p, sha(readFileSync(out + '/' + p))]))
  const source = 'ui/offline-worker.js'
  const id = sha(JSON.stringify(files) + readFileSync(source, 'utf8'))
  await bundle({
    entryPoints: [source],
    outfile: out + '/offline.js',
    bundle: true,
    minify: true,
    target: 'es2022',
    define: { __FILES__: JSON.stringify(files), __BUILD__: JSON.stringify(id) },
  })
}
