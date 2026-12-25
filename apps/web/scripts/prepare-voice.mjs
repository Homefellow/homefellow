// Optional. Download only the published archives named by the native voice catalog.
// Never copy sample recordings, archive paths or the voice encoder into the preview.
import {
  mkdirSync,
  readFileSync,
  writeFileSync,
  existsSync,
  renameSync,
  rmSync,
  copyFileSync,
} from 'node:fs'
import { createHash } from 'node:crypto'
import { execFileSync } from 'node:child_process'
import { InferenceSession, Tensor, env } from 'onnxruntime-web/wasm'
const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex')
const catalog = JSON.parse(readFileSync('../../assets/lists/voice_models.json', 'utf8')).models
const runtime = JSON.parse(readFileSync('node_modules/onnxruntime-web/package.json', 'utf8')).version
const folder = '.build/voice-new',
  destination = '.build/voice'
rmSync(folder, { recursive: true, force: true })
mkdirSync(folder, { recursive: true })
function download({ file, url, sha256: expected, bytes }) {
  const path = '.build/' + file
  const obtained = existsSync(path) ? path : path + '.part'
  if (!existsSync(path))
    execFileSync(
      'curl',
      [
        '--fail',
        '--location',
        '--proto',
        '=https',
        '--silent',
        '--show-error',
        '--retry',
        '2',
        '--output',
        obtained,
        url,
      ],
      { stdio: 'inherit' },
    )
  const content = readFileSync(obtained)
  if ((bytes && content.length !== bytes) || sha256(content) !== expected)
    throw Error('Unexpected contents in ' + obtained + '. Remove the file to retry.')
  if (obtained !== path) renameSync(obtained, path)
  return path
}
copyFileSync(
  download({
    file: 'ort-notices.txt',
    url:
      'https://raw.githubusercontent.com/microsoft/onnxruntime/v' + runtime + '/ThirdPartyNotices.txt',
    sha256: '143764b952fdb1a7c69ce653bfba74a7744d6a8a573bfb73e235fba356c83de3',
  }),
  folder + '/ort-notices.txt',
)

const files = {
  listen: ['encoder_model.ort', 'decoder_model_merged.ort', 'tokens.txt'],
  speak: [
    'lm_main.int8.onnx',
    'lm_flow.int8.onnx',
    'decoder.int8.onnx',
    'text_conditioner.onnx',
    'vocab.json',
    'token_scores.json',
  ],
}
async function stockVoices(encoder) {
  // Derive prompts from generated speech only. A visitor's voice never conditions TTS.
  env.wasm.numThreads = 1
  env.logLevel = 'error'
  const session = await InferenceSession.create(encoder, { executionProviders: ['wasm'] })
  const voices = {}
  for (const voice of ['slt', 'rms']) {
    const sound = execFileSync('ffmpeg', [
      '-loglevel',
      'error',
      '-f',
      'lavfi',
      '-i',
      `flite=text='We could have a picnic. Bring a blanket and something to eat.':voice=` + voice,
      '-ar',
      '24000',
      '-ac',
      '1',
      '-f',
      'f32le',
      'pipe:1',
    ])
    const pcm = new Float32Array(Uint8Array.from(sound).buffer)
    const { latents } = await session.run({ audio: new Tensor('float32', pcm, [1, 1, pcm.length]) })
    if (latents.dims[2] !== 1024) throw Error('Unexpected voice shape')
    voices[voice] = Buffer.from(latents.data.buffer, latents.data.byteOffset, latents.data.byteLength)
  }
  await session.release()
  return voices
}
const packs = []
for (const [kind, id] of [
  ['listen', 'moonshine-tiny-en'],
  ['speak', 'pocket-tts-int8'],
]) {
  const model = catalog.find((m) => m.id === id)
  console.log('Preparing', model.name)
  const archive = download(model)
  const scratch = '.build/voice-extract'
  rmSync(scratch, { recursive: true, force: true })
  mkdirSync(scratch)
  const names = [...files[kind], 'LICENSE']
  if (kind === 'speak') names.push('encoder.onnx')
  execFileSync('python3', [
    '-c',
    `
import pathlib, sys, tarfile
archive, dest, *required = sys.argv[1:]
with tarfile.open(archive, 'r:bz2') as t:
    for member in t:
        name = pathlib.PurePosixPath(member.name).name
        if member.isfile() and name in required:
            (pathlib.Path(dest)/name).write_bytes(t.extractfile(member).read())
            required.remove(name)
if required:
    raise SystemExit('Archive is missing ' + ', '.join(required))
`,
    archive,
    scratch,
    ...names,
  ])
  const parts = Object.fromEntries(files[kind].map((name) => [name, readFileSync(scratch + '/' + name)]))
  if (kind === 'speak') Object.assign(parts, await stockVoices(readFileSync(scratch + '/encoder.onnx')))
  parts.wasm = readFileSync('node_modules/onnxruntime-web/dist/ort-wasm-simd-threaded.wasm')
  const data = Buffer.concat(Object.values(parts))
  let start = 0
  const index = {}
  for (const [name, b] of Object.entries(parts)) {
    index[name] = [start, start + b.length]
    start += b.length
  }
  packs.push({ kind, id, notice: model.notice, index, bytes: data.length, sha256: sha256(data) })
  writeFileSync(folder + '/' + kind + '.bin', data)
  const attribution =
    model.notice +
    '\nSource: ' +
    model.url +
    '\nThese browser files repackage selected models with the local runtime.' +
    (kind === 'speak'
      ? '\nPocket TTS by Kyutai Labs. https://huggingface.co/kyutai/pocket-tts\nONNX export https://github.com/KevinAHM/pocket-tts-onnx-export\nPrompts generated from Flite synthetic speech, voices slt and rms.'
      : '')
  writeFileSync(
    folder + '/' + kind + '-license.txt',
    attribution + '\n\n' + readFileSync(scratch + '/LICENSE', 'utf8'),
  )
  rmSync(scratch, { recursive: true, force: true })
  console.log(kind, data.length, sha256(data))
}
writeFileSync(folder + '/available.json', JSON.stringify({ runtime, packs }))
rmSync(destination, { recursive: true, force: true })
renameSync(folder, destination)
console.log('Voice ready. Build with npm run ui:voice.')
