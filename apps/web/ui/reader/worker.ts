// The worker receives a freshly drawn image. The original file, name and
// camera metadata never enter it. Its memory lasts for just one scan.
import { findVIN } from './vin'
import { scanRequest, type ScanKind } from './types'

declare function importScripts(path: string): void
declare const ZXingWASM: typeof import('zxing-wasm/reader')

type TessAPI = {
  Init(dataPath: null, language: string, mode: number, config: string): number
  SetVariable(key: string, value: string): void
  SetImageFile(orientation: number, angle: number): number
  Recognize(monitor: null): number
  GetUTF8Text(): string
  Clear(): void
}
type Engine = {
  FS: { writeFile(path: string, data: Uint8Array | string): void; unlink(path: string): void }
  TessBaseAPI: new () => TessAPI
}
declare function TesseractCore(options: {
  wasmBinary: ArrayBuffer
  printErr: () => void
}): Promise<Engine>

async function bytes(file: string) {
  const response = await fetch('/reader/' + file, { redirect: 'error' })
  if (!response.ok) throw Error('Missing reader file')
  return response.arrayBuffer()
}

async function loadText() {
  importScripts('/reader/text.js')
  const [wasmBinary, english] = await Promise.all([bytes('text.wasm'), bytes('eng.traineddata')])
  const core = await TesseractCore({ wasmBinary, printErr: () => {} })
  const fs = core.FS
  fs.writeFile('/eng.traineddata', new Uint8Array(english))
  fs.writeFile('/config', 'load_system_dawg 0\nload_freq_dawg 0\n')
  const api = new core.TessBaseAPI()
  if (api.Init(null, 'eng', 1, '/config') !== 0) throw Error('Could not load reader')
  fs.unlink('/eng.traineddata')
  api.SetVariable('tessedit_pageseg_mode', '6')
  return (image: Uint8Array) => {
    fs.writeFile('/input', image)
    try {
      if (api.SetImageFile(1, 0) !== 0 || api.Recognize(null) !== 0) return []
      return api
        .GetUTF8Text()
        .split(/\r?\n/)
        .map((line) => line.trim())
        .filter(Boolean)
    } finally {
      api.Clear()
      fs.unlink('/input')
    }
  }
}
let recognize: Awaited<ReturnType<typeof loadText>> | undefined
let ready = false

async function codes(image: Uint8Array, vin: boolean) {
  if (!ready) {
    importScripts('/reader/code.js')
    const wasmBinary = await bytes('code.wasm')
    ZXingWASM.prepareZXingModule({ overrides: { wasmBinary, locateFile: () => '/reader/code.wasm' } })
    ready = true
  }
  const results = await ZXingWASM.readBarcodes(image, {
    formats: vin ? ['Code39', 'Code128', 'DataMatrix', 'QRCode'] : ['QRCode'],
    maxNumberOfSymbols: 4,
  })
  return results.map((r) => r.text)
}
async function scan(kind: ScanKind, image: Uint8Array) {
  if (kind !== 'label') {
    const rows = await codes(image, kind === 'vin')
    if (kind !== 'vin') return rows.slice(0, 1)
    for (const code of rows) {
      const match = findVIN(code)
      if (match) return [match]
    }
  }
  recognize ??= await loadText()
  const lines = recognize(image)
  if (kind === 'vin') {
    const vin = findVIN(lines.join(' '))
    return vin ? [vin] : []
  }
  return lines
}
self.onmessage = async ({ data }: MessageEvent<unknown>) => {
  try {
    if (!scanRequest(data)) throw Error()
    self.postMessage(await scan(data.kind, data.image))
  } catch {
    self.postMessage(null)
  }
}
