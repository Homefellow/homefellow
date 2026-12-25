// Build the optional, household-independent startup file. Use an ephemeral
// profile and CPU runtime. This script never reads a browser profile or chat.
import { chromium } from 'playwright'
import { build } from 'esbuild'
import { createHash } from 'node:crypto'
import { spawn } from 'node:child_process'
import { mkdir, readFile, rename, writeFile } from 'node:fs/promises'
import { resolve } from 'node:path'
import { createReadStream } from 'node:fs'

const small = process.argv.includes('--compact')
const dir = small ? '.build/ask-compact' : '.build/ask-tools'
const model = resolve(
  small
    ? process.env.HF_ASK_COMPACT || '.build/ask-08b-v1.gguf'
    : process.env.HF_ASK_GGUF || '.build/ask-2b-v1.gguf',
)
const release = JSON.parse(await readFile(small ? 'ui/ask/compact.json' : 'ui/ask/release.json', 'utf8'))
const hash = (bytes) => createHash('sha256').update(bytes).digest('hex')
await mkdir(dir, { recursive: true })
// Obtain only the actual Rust schema. No household fields cross into the generator.
await build({
  entryPoints: ['ui/core.ts', 'ui/riveras.ts'],
  bundle: true,
  format: 'esm',
  outdir: dir,
  outExtension: { '.js': '.mjs' },
})
const { open } = await import('../' + dir + '/core.mjs')
const { riveras } = await import('../' + dir + '/riveras.mjs')
const db = await open(undefined, await WebAssembly.compile(await readFile('dist/core.wasm')))
const today = '2026-12-18'
riveras((op, a, i) => db.call(op, a, i), today)
const { tools } = db.call('ask_describe', { today })
if (tools.length !== 13) throw Error('Review the new tool set before generating the cache.')
const checksum = createHash('sha256')
for await (const chunk of createReadStream(model)) checksum.update(chunk)
if (checksum.digest('hex') !== release.sha256) throw Error('Unexpected Ask GGUF')
const server = spawn(process.execPath, ['scripts/serve.mjs'], {
  env: { ...process.env, PORT: '0', BUILD_DIR: 'dist', HF_ASK_GGUF: '', HF_ASK_COMPACT: '' },
  stdio: ['ignore', 'pipe', 'inherit'],
})
let browser
try {
  const port = await new Promise((ok, fail) => {
    server.once('error', fail)
    server.once('exit', () => fail(Error('Loopback preview failed')))
    server.stdout.once('data', (chunk) => ok(Number(chunk.toString().trim().split(' ').pop())))
  })
  browser = await chromium.launch({ args: ['--disable-gpu'] })
  const page = await browser.newPage()
  page.on('console', (m) => {
    if (m.type() === 'log') console.log(m.text())
  })
  await page.goto('http://127.0.0.1:' + port + '/')
  await page.evaluate(() => {
    const input = document.createElement('input')
    input.type = 'file'
    input.id = 'fixture'
    document.body.appendChild(input)
  })
  await page.locator('#fixture').setInputFiles(model)
  const count = await page.evaluate(async (tools) => {
    const { Wllama } = await import('/ask/runtime.js')
    const file = document.querySelector('#fixture').files[0]
    const start = async () => {
      const w = new Wllama(
        { default: new URL('/ask/runtime.wasm', location.href).href },
        { suppressNativeLog: true },
      )
      w.setCompat({ wasm: new URL('/ask/compat.wasm', location.href).href })
      await w.loadModel([file], {
        n_threads: 3,
        n_ctx: 6144,
        n_parallel: 1,
        n_batch: 512,
        n_ubatch: 256,
        n_gpu_layers: 0,
        warmup: false,
      })
      return w
    }
    // Pinned llama.cpp v4 sequence. Refuse a different encoder.
    const tokens = (s) => {
      const [magic, version, count, tag, segments, n] = new Uint32Array(s.buffer, s.byteOffset, 6)
      if (
        magic !== 0x67677371 ||
        version !== 4 ||
        count !== n + 4 ||
        tag !== 0xffffffff ||
        segments !== 1 ||
        n > 6144
      )
        throw Error('Unexpected slot encoding')
      return Array.from(new Uint32Array(s.buffer, s.byteOffset + 24, n))
    }
    const marker = 'BoundaryForStaticToolSchemaOnly'
    const encoder = await start()
    let prefix
    try {
      console.log('Finding the boundary before the system message')
      await encoder.createChatCompletion({
        messages: [
          { role: 'system', content: marker },
          { role: 'user', content: 'Placeholder' },
        ],
        tools,
        temperature: 0,
        cache_prompt: true,
        stream: false,
        max_tokens: 1,
        chat_template_kwargs: { enable_thinking: false },
      })
      const all = tokens(await encoder.saveSlotState())
      const needle = await encoder.tokenize(marker)
      const hits = all.map((_, i) => i).filter((i) => needle.every((t, j) => all[i + j] === t))
      if (!needle.length || hits.length !== 1 || hits[0] < 1) throw Error('Unrecognized chat template')
      prefix = all.slice(0, hits[0])
    } finally {
      await encoder.exit()
    }
    // A fresh worker processes only the fixed tokens. Never trim or ship a live slot.
    console.log('Computing the public prefix of ' + prefix.length + ' tokens')
    const fresh = await start()
    try {
      await fresh.createCompletion({
        prompt: prefix,
        cache_prompt: true,
        temperature: 0,
        stream: false,
        max_tokens: 1,
      })
      const state = await fresh.saveSlotState()
      if (
        JSON.stringify(tokens(state)) !== JSON.stringify(prefix) ||
        (await fresh.restoreSlotState(state)) !== prefix.length
      )
        throw Error('Prefix failed round trip')
      window.snapshot = new Blob([state])
      return prefix.length
    } finally {
      await fresh.exit()
    }
  }, tools)
  const [output] = await Promise.all([
    page.waitForEvent('download'),
    page.evaluate(() => {
      const a = document.createElement('a')
      a.href = URL.createObjectURL(window.snapshot)
      a.download = 'tools.bin'
      a.click()
    }),
  ])
  await output.saveAs(dir + '/pending.bin')
  const bytes = await readFile(dir + '/pending.bin')
  const info = {
    model: release.sha256,
    runtime: release.runtime,
    tools: hash(JSON.stringify(tools)),
    tokens: count,
    bytes: bytes.length,
    sha256: hash(bytes),
  }
  await rename(dir + '/pending.bin', dir + '/tools.bin')
  await writeFile(dir + '/manifest.json', JSON.stringify(info, null, 2) + '\n')
  console.log(info)
} finally {
  server.kill()
  await browser?.close()
}
