import { weights } from './weights.mjs'
// Loopback only. Serve compiled artifacts and the curated gallery, without directory listings.
import { createServer } from 'node:http'
import { createReadStream, statSync, realpathSync, existsSync } from 'node:fs'
import { resolve, extname } from 'node:path'
const types = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript',
  '.css': 'text/css',
  '.json': 'application/json',
  '.wasm': 'application/wasm',
  '.jpg': 'image/jpeg',
  '.png': 'image/png',
  '.webp': 'image/webp',
  '.svg': 'image/svg+xml',
  '.ttf': 'font/ttf',
  '.txt': 'text/plain',
}
const app = resolve(process.env.BUILD_DIR || 'dist'),
  gallery = resolve(process.env.GALLERY_DIR || 'gallery')
const model = await weights(process.env.HF_ASK_GGUF).catch((e) => {
  console.error('Optional Ask unavailable.', e.message)
})
const compact = await weights(process.env.HF_ASK_COMPACT, true).catch((e) => {
  console.error('Compact Ask unavailable.', e.message)
})
const server = createServer((req, res) => {
  res.setHeader('Cross-Origin-Opener-Policy', 'same-origin')
  res.setHeader('Cross-Origin-Embedder-Policy', 'require-corp')
  res.setHeader('Cross-Origin-Resource-Policy', 'same-origin')
  res.setHeader('Referrer-Policy', 'no-referrer')
  res.setHeader(
    'Content-Security-Policy',
    "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; worker-src 'self' blob:; connect-src 'self' blob:; base-uri 'none'; object-src 'none'; form-action 'none'; frame-ancestors 'self'",
  )
  res.setHeader('X-Content-Type-Options', 'nosniff')
  res.setHeader('Permissions-Policy', 'microphone=(self), camera=(self), geolocation=()')
  try {
    if (!['GET', 'HEAD'].includes(req.method)) {
      res.writeHead(405).end()
      return
    }
    let path = new URL(req.url, 'http://localhost').pathname
    if (path === '/ask/available.json') {
      res
        .writeHead(200, { 'Content-Type': 'application/json', 'Cache-Control': 'no-store' })
        .end(JSON.stringify({ available: !!model, compact: !!compact }))
      return
    }
    if (path === '/ask/ask-08b-v1.gguf' && compact) {
      compact(req, res).catch(() => res.destroy())
      return
    }
    if (path === '/ask/ask-2b-v1.gguf' && model) {
      model(req, res).catch(() => res.destroy())
      return
    }
    if (path === '/gallery') {
      res.writeHead(302, { location: '/gallery/' }).end()
      return
    }
    if (path === '/gallery/' && !existsSync(resolve(gallery, 'index.html'))) {
      res.writeHead(200, { 'Content-Type': types['.html'], 'Cache-Control': 'no-store' })
      res.end(`<!doctype html>
<html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Homefellow · Comparison gallery</title>
<style>body{background:#f6f0e6;color:#102043;font:1.1rem/1.5 system-ui;margin:10vh auto;padding:1rem;max-width:31rem}
h1{font:2.15rem/1.1 Georgia,serif}a{color:inherit}code{background:#fff;padding:.12em .35em;border-radius:.3em}</style>
<main><h1>Comparison gallery</h1>
<p>This build has no screenshots yet. Run <code>npm run gallery</code> in <code>apps/web</code> after building the browser client, then reload this page.</p>
<p><a href="/">Open Homefellow</a></p></main></html>`)
      return
    }
    const isGallery = path.startsWith('/gallery/'),
      base = isGallery ? gallery : app
    path = path.slice(isGallery ? 9 : 1) || 'index.html'
    const type =
      !isGallery &&
      (path === 'reader/eng.traineddata' ||
        /^(voice\/(listen|speak)|ask\/(tools|compact))\.bin$/.test(path))
        ? 'application/octet-stream'
        : types[extname(path)]
    if (!type || !/^([a-z0-9_-]+\/)*[a-z0-9_-][\w.\-]*$/i.test(path)) throw Error()
    const root = realpathSync(base)
    let file = resolve(root, path)
    const gzip = /\bgzip\b/.test(req.headers['accept-encoding']) && existsSync(file + '.gz')
    if (gzip) file += '.gz'
    if (!realpathSync(file).startsWith(root + '/') || !statSync(file).isFile()) throw Error()
    const size = statSync(file).size
    res.writeHead(200, {
      'Content-Type': type,
      'Cache-Control': 'no-cache',
      'Content-Length': size,
      Vary: 'Accept-Encoding',
      ...(gzip ? { 'Content-Encoding': 'gzip' } : {}),
    })
    if (req.method === 'HEAD') res.end()
    else
      createReadStream(file)
        .on('error', () => res.destroy())
        .pipe(res)
  } catch {
    res.writeHead(404).end()
  }
})
server.listen(Number(process.env.PORT || 8927), '127.0.0.1', () =>
  console.log('Local preview on port', server.address().port),
)
