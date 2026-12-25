import { fileDigest } from '../contracts/digest'
import { chunk as validChunk, timings, prompt } from '../contracts/inference'
import { runAgent } from './agent'
// No conversation is packaged, uploaded or saved by the inference runtime.
import { cpuThreads, createSession, matchesPrefix, modelOptions, readPrefix } from './inference.js'
import { appleMobile } from './device'
import standard from './release.json'
import small from './compact.json'
// Separate module instances keep saved files, resume offsets and sessions independent.
const compact = new URL(import.meta.url).pathname.endsWith('/compact.js')
const release = compact ? small : standard
let mode = compact ? 'off' : 'short'
// Use the same baseline SIMD and exception tests as the pinned constructor.
// Older browsers can have core WASM and still lack these inference features.
import { checkEnvironmentCompatible, needCompat } from '@wllama/wllama/src/utils.ts'
export const modelBytes = release.bytes
const model = new URL(compact ? './ask-08b-v1.gguf' : './ask-2b-v1.gguf', import.meta.url).href
const modelKey = (hash) => 'homefellow-ask-' + hash
const key = modelKey(release.sha256)
let folder,
  saved = false,
  inMemory,
  verified,
  toolsFile
// The precomputed slot needs an extra 94 MB buffer plus copies during
// verification and restore. On iOS spend CPU time on the first prompt instead.
const manifest = compact ? __ASK_COMPACT_PREFIX__ : __ASK_TOOL_PREFIX__
const info = appleMobile ? null : manifest
const toolsUrl = new URL(compact ? './compact.bin' : './tools.bin', import.meta.url).href
const toolsKey = key + '-tools-' + manifest?.sha256
const session = createSession(loadWeights, loadPrefix)
export function hasTools() {
  return !!toolsFile
}
export function extraBytes() {
  return info && !toolsFile ? info.bytes : 0
}
async function forgetTools() {
  toolsFile = undefined
  if (manifest) {
    partial.delete(toolsKey)
    rememberTag(toolsKey, null)
    await folder?.removeEntry(toolsKey).catch(() => {})
  }
}
async function loadPrefix(tools, signal) {
  if (!toolsFile) return
  try {
    if (!(await matchesPrefix(info, release, tools))) return
    const bytes = await readPrefix(toolsFile, info, signal)
    if (bytes) return { bytes, count: info.tokens }
  } catch {
    signal.throwIfAborted()
  }
  await forgetTools()
}

const optOut = key + '-manual'
export function modelState() {
  return inMemory ? 'memory' : session.ready() ? 'ready' : saved ? 'stored' : 'new'
}
export function savedProgress() {
  return saved || inMemory ? modelBytes : partial.get(key)?.size || 0
}
export function allowAutomatic(on) {
  try {
    if (on) localStorage.removeItem(optOut)
    else localStorage.setItem(optOut, '1')
  } catch {}
}
import { connectionBlocked } from '../network'
export { connectionBlocked }
export function canSave() {
  return (
    !!folder &&
    !!window.crossOriginIsolated &&
    typeof FileSystemFileHandle !== 'undefined' &&
    typeof FileSystemFileHandle.prototype.createWritable === 'function'
  )
}

// Speed estimates (including "4g") tell us nothing about the physical network.
function wifi() {
  const link = navigator.connection
  return navigator.onLine && link?.type === 'wifi' && !link.saveData && !link.metered
}
export function canStartAutomatically() {
  try {
    return (
      canSave() &&
      wifi() &&
      document.visibilityState === 'visible' &&
      !document.prerendering &&
      !localStorage.getItem(optOut)
    )
  } catch {
    return false
  }
}

// An interrupted transfer is kept under the same versioned key. Only an
// exact-length file counts as saved. A partial file also needs its strong ETag.
const partial = new Map()
const tagKey = (name) => name + '-partial-etag'
function rememberTag(name, tag) {
  try {
    if (tag) localStorage.setItem(tagKey(name), tag)
    else localStorage.removeItem(tagKey(name))
  } catch {}
}
async function cached(name, size) {
  partial.delete(name)
  try {
    const file = await (await folder.getFileHandle(name)).getFile()
    if (file.size === size) return file
    const etag = localStorage.getItem(tagKey(name))
    if (file.size > 0 && file.size < size && etag && /^"[^"]+"$/.test(etag))
      partial.set(name, { size: file.size, etag })
  } catch {}
}

// Check for another model without opening it or fetching it. Its own
// runtime still checks the file size and verifies the digest before use.
export async function hasLocalFile(hash) {
  if (!folder) return false
  try {
    await folder.getFileHandle(modelKey(hash))
    return true
  } catch {
    return false
  }
}

export async function checkModel() {
  try {
    folder ??= await navigator.storage.getDirectory()
    saved = !!(await cached(key, modelBytes))
    if (info && !inMemory) toolsFile = await cached(toolsKey, info.bytes)
  } catch {}
}
// WebKit can materialize several complete buffers for Response.blob() on a
// transformed stream. Seal bounded parts as we go, and join Blob references.
async function temporaryFile(stream, signal) {
  const reader = stream.getReader()
  const blobs = []
  let pieces = [],
    count = 0
  try {
    for (;;) {
      const { done, value } = await reader.read()
      signal.throwIfAborted()
      if (!done) {
        pieces.push(value)
        count += value.byteLength
      }
      if (done || count >= 4 * 1024 * 1024) {
        if (count) blobs.push(new Blob(pieces))
        pieces = []
        count = 0
      }
      if (done) return new Blob(blobs)
    }
  } finally {
    await reader.cancel().catch(() => {})
    reader.releaseLock()
  }
}
// Keep the existing file intact until a complete file or a longer, contiguous
// prefix has been written. No range request can append to a different release.
async function download(url, name, size, signal, automatic, inspect, report, temporary) {
  signal.throwIfAborted()
  let output, handle, res
  let previous = partial.get(name)
  if (!temporary && canSave()) {
    try {
      handle = await folder.getFileHandle(name, { create: true })
      output = await handle.createWritable({ keepExistingData: !!previous })
    } catch (error) {
      if (automatic) throw error
      throw new DOMException('This browser couldn’t save Ask.', 'QuotaExceededError')
    }
  }
  if (!output) {
    if (automatic) throw Error('This browser can’t save the model.')
    previous = undefined
  }
  try {
    inspect()
    signal.throwIfAborted()
    const headers = previous ? { Range: 'bytes=' + previous.size + '-', 'If-Range': previous.etag } : {}
    res = await fetch(url, { signal, redirect: 'error', headers })
    const etag = res.headers.get('ETag')
    let count = 0
    if (previous && res.status === 206) {
      const expected = 'bytes ' + previous.size + '-' + (size - 1) + '/' + size
      if (res.headers.get('Content-Range') !== expected || etag !== previous.etag) {
        // Never use those bytes. Next attempt must start from zero.
        rememberTag(name, null)
        throw Error('Invalid partial response.')
      }
      count = previous.size
      await output.seek(count)
    } else if (res.status === 200) {
      // If-Range failed or ranges aren’t supported. Reuse this full response.
      if (previous) {
        await output.truncate(0)
        rememberTag(name, null)
      }
    } else {
      if (previous && [412, 416].includes(res.status)) rememberTag(name, null)
      throw Error('Download interrupted.')
    }
    if (!res.body) throw Error('Missing download.')
    const start = count
    report(count)
    let shown = -1
    const data = res.body.pipeThrough(
      new TransformStream({
        transform(chunk, next) {
          inspect()
          signal.throwIfAborted()
          count += chunk.byteLength
          if (count > size) throw Error('Unexpected download size.')
          const mb = Math.floor(count / 1e6)
          if (mb !== shown || count === size) {
            shown = mb
            report(count)
          }
          next.enqueue(chunk)
        },
        flush() {
          if (count !== size) throw Error('Download interrupted.')
        },
      }),
      { signal },
    )
    if (!output) return appleMobile ? await temporaryFile(data, signal) : await new Response(data).blob()
    try {
      await data.pipeTo(output, { signal, preventAbort: true })
    } catch (error) {
      // close() commits only the bytes actually accepted by the file stream.
      // On write errors close fails too, so the previous checkpoint survives.
      if (count > start && count < size && etag && /^"[^"]+"$/.test(etag)) {
        await output.close()
        rememberTag(name, etag)
      }
      throw error
    }
    rememberTag(name, null)
    partial.delete(name)
    return await handle.getFile()
  } catch (error) {
    await res?.body?.cancel().catch(() => {})
    await output?.abort().catch(() => {})
    throw error
  }
}

async function forgetFile() {
  await forgetTools()
  verified = undefined
  saved = false
  inMemory = undefined
  rememberTag(key, null)
  partial.delete(key)
  try {
    await folder?.removeEntry(key)
  } catch (e) {
    if (e.name !== 'NotFoundError') throw e
  }
}
async function checkFile(file, signal, progress) {
  if (verified === file) return
  if (
    verified &&
    verified.size === file.size &&
    file.lastModified &&
    verified.lastModified === file.lastModified
  )
    return
  signal.throwIfAborted()
  const digest = await fileDigest(new URL('./digest.js', import.meta.url), file, signal, progress)
  signal.throwIfAborted()
  if (digest !== release.sha256) {
    await forgetFile()
    throw Error('The file failed its checksum. Download it again to continue.')
  }
  verified = file === inMemory ? file : { size: file.size, lastModified: file.lastModified }
}
const mainURL = new URL('./runtime.wasm', import.meta.url).href
const compatURL = new URL('./compat.wasm', import.meta.url).href
async function newRuntime() {
  try {
    await checkEnvironmentCompatible()
  } catch {
    throw Error(
      'Ask needs WebAssembly SIMD and exception handling. Update your browser or device software to use the model. Everything else still works without it.',
    )
  }
  const { Wllama, CacheManager } = await import('./runtime.js').catch(() => {
    throw Error(
      'The local Ask software couldn’t open. Reconnect to this preview and reload the page. Your saved model is unchanged.',
    )
  })
  // Wllama constructs an OPFS cache even for loadModel([verifiedBlob]).
  // With no OPFS API we own the temporary Blob. Give the library an empty,
  // read-only cache so it can open that Blob without another copy.
  const cacheManager = navigator.storage?.getDirectory
    ? undefined
    : new CacheManager([
        {
          isSupported: () => true,
          read: async () => null,
          getSize: async () => -1,
          list: async () => [],
          delete: async () => {},
          write: async () => {
            throw Error('Model storage is unavailable in this tab.')
          },
        },
      ])
  const w = new Wllama(
    { default: mainURL },
    { cacheManager, suppressNativeLog: true, logger: { debug() {}, log() {}, warn() {}, error() {} } },
  )
  // wllama selects its compatibility engine when JSPI or relaxed SIMD
  // is missing. Its default points to a CDN. Both builds live here.
  w.setCompat({ wasm: new URL('./compat.wasm', import.meta.url).href })
  const { wasmPath, compat } = w.getWorkerResources()
  if (wasmPath !== (compat ? compatURL : mainURL))
    throw Error('Ask needs a local copy of its browser engine. Reload this preview.')
  return { w, wasmPath, compat }
}
// Use the library's exact feature selection before transferring a gigabyte.
// HEAD verifies the asset without loading an extra copy into mobile memory.
async function checkRuntime(signal) {
  const { wasmPath, compat } = await newRuntime()
  let response
  try {
    response = await fetch(wasmPath, { method: 'HEAD', mode: 'same-origin', redirect: 'error', signal })
  } catch {
    signal.throwIfAborted()
  }
  if (
    !response?.ok ||
    !response.headers.get('content-type')?.startsWith('application/wasm') ||
    response.headers.get('content-length') === '0'
  )
    throw Error(
      'This preview couldn’t reach the local Ask ' +
        (compat ? 'compatibility ' : '') +
        'engine. Reconnect and try again. The model download hasn’t started.',
    )
}
function loadError(error, compat) {
  const reason = String(error?.message || error)
  const name = compat ? 'Ask’s compatibility engine' : 'Ask'
  if (error instanceof RangeError || /memory|allocat|out of bounds|buffer size|OOM/i.test(reason))
    return Error(
      name +
        ' ran out of memory. Close other apps and tabs and try again. If it still fails, use a device with more memory. The model file passed verification.',
    )
  if (/compile|unsupported|not support|webassembly|SIMD|exception handling|JSPI/i.test(reason))
    return Error(
      name +
        ' couldn’t start WebAssembly here. Update your browser or device software and try again. The model file passed verification.',
    )
  if (/fetch|network|failed to load|http|blocked/i.test(reason))
    return Error(
      'The model passed verification, but the browser couldn’t load the local Ask engine. Reconnect to this preview and reload the page.',
    )
  return Error(
    name +
      ' couldn’t start on this device. The model passed verification. Close other apps and tabs to free memory, then try again.',
  )
}
export async function prepareModel(controller, automatic, update, temporary = false, once) {
  // Never fall back to an in-memory transfer in the background. A partial
  // file may only be resumed into durable storage, never joined with RAM.
  if (automatic && (temporary || once))
    throw Error('Temporary and metered downloads must be started by hand.')
  const { signal } = controller
  const link = navigator.connection
  const guardWifi = automatic || wifi()
  function inspect() {
    if (connectionBlocked(once) || (guardWifi && !wifi())) controller.abort('network')
    if (automatic && (document.visibilityState !== 'visible' || document.prerendering))
      controller.abort('away')
  }
  const leave = () => controller.abort('away')
  const transfer = async () => {
    await checkModel()
    const modelNeeded = !saved && !inMemory && !session.ready()
    if (!modelNeeded && (!extraBytes() || automatic)) return
    if (automatic && !canStartAutomatically()) controller.abort('network')
    let total = (modelNeeded ? modelBytes : 0) + extraBytes()
    let skipPrefix = false
    if (!temporary && canSave() && navigator.storage.estimate) {
      const { quota, usage } = await navigator.storage.estimate()
      if (modelNeeded && quota - usage >= modelBytes && quota - usage < total) {
        skipPrefix = true
        total = modelBytes
      }
      if (quota - usage < total)
        throw new DOMException('Not enough space to save Ask.', 'QuotaExceededError')
    }
    inspect()
    signal.throwIfAborted()
    await checkRuntime(signal)
    inspect()
    signal.throwIfAborted()
    if (modelNeeded) {
      const file = await download(
        model,
        key,
        modelBytes,
        signal,
        automatic,
        inspect,
        (count) => update(count, total, false),
        temporary,
      )
      if (file instanceof File) saved = true
      else inMemory = file
      await checkFile(file, signal, (pct) => update(pct, 100, true))
    }
    // The optional package is fetched only with download consent, never
    // because a question was submitted or a cached model was discovered.
    if (extraBytes() && !skipPrefix) {
      try {
        inspect()
        signal.throwIfAborted()
        const file = await download(
          toolsUrl,
          toolsKey,
          info.bytes,
          signal,
          automatic,
          inspect,
          (count) => update((modelNeeded ? modelBytes : 0) + count, total, false),
          temporary || !!inMemory,
        )
        if (!(await readPrefix(file, info, signal))) {
          await forgetTools()
          throw Error('Invalid tool cache')
        }
        toolsFile = file
      } catch {
        signal.throwIfAborted()
        throw Error('Ask is ready. The optional faster startup file could not be saved.')
      }
    }
  }
  link?.addEventListener?.('change', inspect)
  window.addEventListener('offline', inspect)
  document.addEventListener('visibilitychange', inspect)
  window.addEventListener('pagehide', leave)
  try {
    if (!navigator.locks) return await transfer()
    return await navigator.locks.request(key, { ifAvailable: true }, async (lock) => {
      if (!lock) throw Error('Ask is downloading in another tab.')
      return transfer()
    })
  } finally {
    link?.removeEventListener?.('change', inspect)
    window.removeEventListener('offline', inspect)
    document.removeEventListener('visibilitychange', inspect)
    window.removeEventListener('pagehide', leave)
    await checkModel()
  }
}
async function loadWeights(signal, progress, trial) {
  // Submitting a question must never trigger a model download.
  let file = inMemory
  if (saved) {
    try {
      file = await (await folder.getFileHandle(key)).getFile()
    } catch {}
  }
  if (file?.size !== modelBytes) {
    saved = false
    inMemory = undefined
    throw Error('The browser cleared the model. Download it again to continue.')
  }
  await checkFile(file, signal, (pct) => progress('Checking the download · ' + pct + '%'))
  signal.throwIfAborted()
  progress('Opening Ask on this device…')
  const { w, compat } = await newRuntime()
  signal.throwIfAborted()
  // Wllama's abortSignal covers generation only. Explicitly exit if the
  // user stops while the engine is fetching, compiling or reading weights.
  const cancel = () => void w.exit().catch(() => {})
  signal.addEventListener('abort', cancel, { once: true })
  try {
    const start = performance.now()
    await w.loadModel(
      [file],
      modelOptions(
        trial?.threads ?? cpuThreads(navigator),
        trial?.gpuLayers,
        appleMobile,
        trial ? 'off' : mode,
      ),
    )
    trial?.loaded(performance.now() - start, w.getNumThreads(), compat)
    signal.throwIfAborted()
    return w
  } catch (error) {
    await w.exit().catch(() => {})
    signal.throwIfAborted()
    throw loadError(error, compat)
  } finally {
    signal.removeEventListener('abort', cancel)
  }
}

// On capable desktops, overlap opening verified weights with typing the first
// question. No automatic transfer of the model, startup file or household data.
let working = false
export async function warmWeights() {
  if (
    working ||
    !saved ||
    appleMobile ||
    needCompat() ||
    !(navigator.deviceMemory >= 8) ||
    navigator.maxTouchPoints ||
    document.visibilityState !== 'visible' ||
    document.prerendering ||
    connectionBlocked()
  )
    return
  await session.warm()
}
window.addEventListener('pagehide', () => {
  if (!working) void session.release()
})
export function engineReady() {
  return session.ready()
}
export async function releaseSession() {
  if (working) throw Error('Stop the question first.')
  await session.release()
}
export async function unload() {
  if (working) throw Error('Stop the question first.')
  await session.release()
  inMemory = undefined
  verified = undefined
  toolsFile = undefined
}
export async function removeModel() {
  if (working) throw Error('Stop the question first.')
  await session.release()
  await forgetFile()
}
async function complete(engine, options, progress, onText, timed, maxPerRound) {
  const reply = { role: 'assistant', content: '' }
  let thinking = false
  let finish
  await engine.createChatCompletion({
    ...options,
    stream: true,
    return_progress: true,
    onData(chunk) {
      if (options.abortSignal.aborted) return
      if (!validChunk(chunk)) throw Error('Ask couldn’t read the model response.')
      if (timings(chunk.timings)) timed?.(chunk.timings)
      const stats = chunk.prompt_progress
      if (
        prompt(stats) &&
        stats.total > stats.cache &&
        stats.processed >= stats.cache &&
        stats.processed <= stats.total
      ) {
        const pct = Math.floor((100 * (stats.processed - stats.cache)) / (stats.total - stats.cache))
        if (options.messages.length === 2 && stats.total - stats.cache > 100)
          progress('Getting ready · ' + pct + '%')
        else if (stats.total - stats.cache > 100) progress('Reading the results · ' + pct + '%')
      }
      const choice = chunk.choices?.[0]
      if (!choice) return
      if (choice.finish_reason) finish = choice.finish_reason
      const delta = choice.delta
      if (delta?.reasoning_content && !thinking) {
        thinking = true
        progress('Thinking…')
      }
      if (delta?.content) {
        reply.content += delta.content
        onText(reply.content)
      }
      // Reassemble structured tool deltas. Never act on partial calls or parse prose.
      for (const part of delta?.tool_calls || []) {
        if (part.index >= maxPerRound) throw Error('Ask reached the lookup limit.')
        const calls = (reply.tool_calls ??= [])
        const call = (calls[part.index] ??= {
          type: 'function',
          id: '',
          function: { name: '', arguments: '' },
        })
        if (part.id) call.id = part.id
        if (part.function?.name) call.function.name += part.function.name
        if (part.function?.arguments) call.function.arguments += part.function.arguments
      }
    },
  })
  if (finish === 'length') throw Error('Ask reached its answer limit. Try a shorter question.')
  if (finish !== 'stop' && finish !== 'tool_calls') throw Error('Ask couldn’t finish that answer.')
  return reply
}

export async function ask(
  description,
  question,
  signal,
  progress,
  tool,
  onText,
  trial,
  onRound,
  onTiming,
) {
  if (working) throw Error('Another device is using Ask in this tab.')
  // A benchmark may request a fresh session, independent of the app's warm slot.
  const active = trial
    ? createSession(
        (s, p) => loadWeights(s, p, trial),
        trial.usePrefix ? loadPrefix : async () => undefined,
      )
    : session
  working = true
  const { tools, max_per_round } = description
  const thinking =
    compact || trial || !['short', 'full'].includes(description.thinking) ? 'off' : description.thinking
  // Do not wait for a busy worker to finish the current batch. The next
  // turn opens a fresh context after an interruption.
  const stop = () => void active.release()
  signal.addEventListener('abort', stop, { once: true })
  try {
    signal.throwIfAborted()
    // Wllama chooses the reasoning budget when loading weights. Changing
    // it must replace even a warmed session. Keep the verified file.
    if (!trial && mode !== thinking) {
      await active.release()
      mode = thinking
      signal.throwIfAborted()
    }
    const engine = await active.open(description, signal, progress)
    return await runAgent(
      description,
      question,
      signal,
      async ({ round, messages }) => {
        onRound?.(round)
        progress(round > 1 ? 'Reviewing the results…' : 'Checking the family records…')
        const reply = await complete(
          engine,
          {
            messages,
            tools,
            temperature: 0,
            cache_prompt: true,
            chat_template_kwargs: { enable_thinking: thinking !== 'off' },
            max_tokens: thinking === 'full' ? 3072 : thinking === 'short' ? 640 : 320,
            abortSignal: signal,
          },
          progress,
          onText,
          trial ? (value) => trial.timed(value) : onTiming,
          max_per_round,
        )
        if (reply.tool_calls?.length && reply.content) onText('')
        return reply
      },
      tool,
    )
  } catch (error) {
    // A failed worker can no longer be trusted for the next turn. Preserve verified files.
    if (!signal.aborted) await active.release()
    if (!signal.aborted && /memory|allocat|out of bounds|buffer size|OOM/i.test(error?.message || ''))
      throw new DOMException(
        'Ask ran out of memory. Close other apps and tabs, then try again. Your model passed verification.',
        'QuotaExceededError',
      )
    throw error
  } finally {
    signal.removeEventListener('abort', stop)
    if (signal.aborted || trial) await active.release()
    working = false
  }
}
