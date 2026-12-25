// This file is also used by the standalone benchmark. All state is per tab.
export function cpuThreads({ hardwareConcurrency, deviceMemory, maxTouchPoints }) {
  const logical = Math.max(1, hardwareConcurrency || 4)
  const cap = maxTouchPoints || deviceMemory < 8 ? 2 : 4
  return Math.min(cap, Math.max(1, Math.floor(logical / 2)))
}

export function modelOptions(threads, gpuLayers = 0, lowMemory = false, thinking = 'off') {
  return {
    // Ask's Short cap and the model's own reasoning channel. Wllama
    // separates reasoning from the answer before it reaches the UI.
    ...(thinking === 'off' ? {} : { reasoning: true, reasoning_format: 'deepseek' }),
    ...(thinking === 'short' ? { reasoning_budget_tokens: 128 } : {}),
    n_ctx: 6144,
    n_parallel: 1,
    // Bound scratch buffers during prompt ingestion while preserving the
    // same context, tool schemas and generation limits.
    n_batch: lowMemory ? 128 : 512,
    n_ubatch: lowMemory ? 64 : 256,
    n_threads: lowMemory ? Math.min(threads, 2) : threads,
    n_gpu_layers: gpuLayers,
    warmup: false,
    log_level: 4,
  }
}

export async function digest(bytes) {
  const hash = new Uint8Array(await crypto.subtle.digest('SHA-256', bytes))
  return Array.from(hash, (n) => n.toString(16).padStart(2, '0')).join('')
}

// The model hash pins the actual chat template. Only the serialized tool definitions
// and the template's fixed delimiters precede the system message in this release.
export async function matchesPrefix(info, release, tools) {
  return (
    !!info &&
    info.model === release.sha256 &&
    info.runtime === release.runtime &&
    info.tools === (await digest(new TextEncoder().encode(JSON.stringify(tools))))
  )
}

export async function readPrefix(file, info, signal) {
  if (!info || file?.size !== info.bytes) return
  signal.throwIfAborted()
  const data = new Uint8Array(await file.arrayBuffer())
  signal.throwIfAborted()
  if ((await digest(data)) !== info.sha256) return
  signal.throwIfAborted()
  return data
}

// The only saved state accepted here was produced at build time, in a new
// worker, with no household prompt. The application never saves a live slot.
export function createSession(load, prefix) {
  let engine, identity, owner, warming, opening
  const close = async () => {
    const old = engine
    engine = identity = owner = undefined
    if (old) await old.exit().catch(() => {})
  }
  async function warm() {
    if (engine || warming || opening) return
    const entry = { controller: new AbortController() }
    warming = entry
    entry.done = load(entry.controller.signal, () => {})
      .then(async (w) => {
        if (entry.controller.signal.aborted) await w.exit()
        else engine = w
      })
      .catch(() => {})
      .finally(() => {
        if (warming === entry) warming = undefined
      })
    return entry.done
  }
  async function release() {
    opening = undefined
    const pending = warming
    pending?.controller.abort()
    await Promise.all([pending?.done, close()])
  }
  async function open(description, signal, progress) {
    if (opening) throw Error('Ask is already opening.')
    const attempt = (opening = {})
    const current = () => {
      signal.throwIfAborted()
      if (opening !== attempt) throw new DOMException('Ask closed', 'AbortError')
    }
    const acquire = async () => {
      const loaded = await load(signal, progress)
      if (opening !== attempt || signal.aborted) {
        await loaded.exit().catch(() => {})
        current()
      }
      engine = loaded
    }
    try {
      const signature = JSON.stringify([description.system, description.tools])
      const pending = warming
      if (pending) {
        progress('Opening Ask on this device…')
        await pending.done
      }
      current()
      if (engine && identity === signature && owner === description.scope) return engine
      // The scope is an opaque in-memory token. It never enters the prompt
      // or the saved public prefix. A new session gets a fresh worker.
      const snapshot = await prefix(description.tools, signal)
      current()
      if (identity && (!snapshot || owner !== description.scope)) await close()
      current()
      if (!engine) await acquire()
      current()
      if (snapshot) {
        progress('Getting ready…')
        try {
          if ((await engine.restoreSlotState(snapshot.bytes)) !== snapshot.count)
            throw Error('Incomplete slot')
        } catch {
          current()
          await close()
          current()
          await acquire()
        }
      }
      current()
      identity = signature
      owner = description.scope
      return engine
    } finally {
      if (opening === attempt) opening = undefined
    }
  }
  return { open, warm, release, ready: () => !!engine }
}
